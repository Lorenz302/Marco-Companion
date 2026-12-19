use libloading::{Library, Symbol};
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Instant;
use sysinfo::{Disks, Networks, System};
use windows::core::PCWSTR;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE,
};
use winreg::enums::*;
use winreg::RegKey;

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct AdlSingleSensorData {
    supported: i32,
    value: i32,
}

#[repr(C)]
struct AdlPmLogDataOutput {
    size: i32,
    sensors: [AdlSingleSensorData; 256],
}

type AdlMainMalloc = unsafe extern "C" fn(i32) -> *mut c_void;
type Adl2CreateFn = unsafe extern "C" fn(AdlMainMalloc, i32, *mut *mut c_void) -> i32;
type Adl2PmLogFn = unsafe extern "C" fn(*mut c_void, i32, *mut AdlPmLogDataOutput) -> i32;

unsafe extern "C" fn adl_malloc(size: i32) -> *mut c_void {
    if size <= 0 {
        return std::ptr::null_mut();
    }
    let layout = std::alloc::Layout::from_size_align(size as usize, 8).unwrap();
    std::alloc::alloc_zeroed(layout) as *mut c_void
}

pub struct AmdAdl {
    _lib: Option<Library>,
    ctx: *mut c_void,
    pm_fn: Option<Adl2PmLogFn>,
}

unsafe impl Send for AmdAdl {}

impl AmdAdl {
    pub fn new() -> Self {
        unsafe {
            let Ok(lib) = Library::new("atiadlxx.dll") else {
                return Self { _lib: None, ctx: std::ptr::null_mut(), pm_fn: None };
            };
            let create: Result<Symbol<Adl2CreateFn>, _> = lib.get(b"ADL2_Main_Control_Create\0");
            let pmlog: Result<Symbol<Adl2PmLogFn>, _> = lib.get(b"ADL2_New_QueryPMLogData_Get\0");
            if let (Ok(create_fn), Ok(pm_sym)) = (create, pmlog) {
                let mut ctx: *mut c_void = std::ptr::null_mut();
                if create_fn(adl_malloc, 1, &mut ctx) == 0 && !ctx.is_null() {
                    let pm_fn = *pm_sym;
                    return Self { _lib: Some(lib), ctx, pm_fn: Some(pm_fn) };
                }
            }
            Self { _lib: None, ctx: std::ptr::null_mut(), pm_fn: None }
        }
    }

    pub fn read(&self) -> (i32, i32) {
        let Some(pm_fn) = self.pm_fn else {
            return (0, 0);
        };
        if self.ctx.is_null() {
            return (0, 0);
        }
        unsafe {
            let mut out = AdlPmLogDataOutput {
                size: std::mem::size_of::<AdlPmLogDataOutput>() as i32,
                sensors: [AdlSingleSensorData::default(); 256],
            };
            if pm_fn(self.ctx, 0, &mut out) == 0 {
                // ADL_PMLOG_TEMPERATURE_EDGE = 8, ADL_PMLOG_INFO_ACTIVITY_GFX = 19
                // (index 14 is ADL_PMLOG_FAN_RPM, not GPU utilization %)
                let temp = if out.sensors[8].supported != 0 { out.sensors[8].value } else { 0 };
                let raw_usage = if out.sensors[19].supported != 0 { out.sensors[19].value } else { 0 };
                let usage = if (0..=100).contains(&raw_usage) { raw_usage } else { 0 };
                return (temp, usage);
            }
        }
        (0, 0)
    }
}

// ============================================================================
// BUG-07 FIX: Native Windows PDH Reader (Matches Task Manager & TrafficMonitor!)
//   - GPU %: \GPU Engine(*)\Utilization Percentage (max across engine types: 3D, VideoDecode, Copy)
//   - CPU %: \Processor Information(_Total)\% Processor Utility
// ============================================================================
struct PdhMonitor {
    query: isize,
    gpu_counter: isize,
    cpu_counter: isize,
    primed: bool,
}

unsafe impl Send for PdhMonitor {}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl PdhMonitor {
    fn new() -> Self {
        unsafe {
            let mut query: isize = 0;
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return Self { query: 0, gpu_counter: 0, cpu_counter: 0, primed: false };
            }
            let mut gpu_counter: isize = 0;
            let gpu_path = to_wide(r"\GPU Engine(*)\Utilization Percentage");
            let _ = PdhAddEnglishCounterW(query, PCWSTR(gpu_path.as_ptr()), 0, &mut gpu_counter);

            let mut cpu_counter: isize = 0;
            let cpu_path = to_wide(r"\Processor Information(_Total)\% Processor Utility");
            let _ = PdhAddEnglishCounterW(query, PCWSTR(cpu_path.as_ptr()), 0, &mut cpu_counter);

            let _ = PdhCollectQueryData(query);
            Self { query, gpu_counter, cpu_counter, primed: true }
        }
    }

    fn read(&mut self) -> (Option<i32>, Option<i32>) {
        if self.query == 0 {
            return (None, None);
        }
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return (None, None);
            }
            if !self.primed {
                self.primed = true;
                return (None, None);
            }

            // 1. CPU % Processor Utility (exact Windows 11 Task Manager metric!)
            let mut cpu_pct = None;
            if self.cpu_counter != 0 {
                let mut val = PDH_FMT_COUNTERVALUE::default();
                if PdhGetFormattedCounterValue(self.cpu_counter, PDH_FMT_DOUBLE, None, &mut val) == 0 {
                    let v = val.Anonymous.doubleValue;
                    if v.is_finite() {
                        cpu_pct = Some(v.round().clamp(0.0, 100.0) as i32);
                    }
                }
            }

            // 2. GPU Engine Utilization (sum per engine type, take max — exact Task Manager formula!)
            let mut gpu_pct = None;
            if self.gpu_counter != 0 {
                let mut buf_size: u32 = 0;
                let mut item_count: u32 = 0;
                let _ = PdhGetFormattedCounterArrayW(
                    self.gpu_counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_size,
                    &mut item_count,
                    None,
                );
                if buf_size > 0 && item_count > 0 {
                    let mut raw_buf = vec![0u8; buf_size as usize];
                    let ptr = raw_buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
                    if PdhGetFormattedCounterArrayW(
                        self.gpu_counter,
                        PDH_FMT_DOUBLE,
                        &mut buf_size,
                        &mut item_count,
                        Some(ptr),
                    ) == 0
                    {
                        let items = std::slice::from_raw_parts(ptr, item_count as usize);
                        let mut by_engine: HashMap<String, f64> = HashMap::new();
                        for item in items {
                            let v = item.FmtValue.Anonymous.doubleValue;
                            if !v.is_finite() || v <= 0.0 {
                                continue;
                            }
                            let name = item.szName.to_string().unwrap_or_default().to_lowercase();
                            let eng = if let Some(idx) = name.find("engtype_") {
                                name[idx..].to_string()
                            } else {
                                "other".to_string()
                            };
                            *by_engine.entry(eng).or_insert(0.0) += v;
                        }
                        let max_eng = by_engine.values().copied().fold(0.0f64, f64::max);
                        gpu_pct = Some(max_eng.round().clamp(0.0, 100.0) as i32);
                    }
                }
            }

            (cpu_pct, gpu_pct)
        }
    }
}

impl Drop for PdhMonitor {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }
}

/// Optional HWiNFO64 Gadget Registry readout (HKCU\Software\HWiNFO64\VSB) for live CPU temp.
fn read_hwinfo_registry() -> (i32, i32, i32) {
    let mut cpu_t = 0;
    let mut gpu_t = 0;
    let mut gpu_u = 0;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(r"Software\HWiNFO64\VSB", KEY_READ) else {
        return (0, 0, 0);
    };

    for i in 0..128 {
        let Ok(label) = key.get_value::<String, _>(format!("Label{}", i)) else {
            break;
        };
        let raw = key
            .get_value::<String, _>(format!("ValueRaw{}", i))
            .unwrap_or_default()
            .replace(',', ".");
        let val = raw.parse::<f64>().unwrap_or(0.0).round() as i32;
        let low = label.to_lowercase();
        if cpu_t == 0 && (low.contains("cpu (tctl") || low.contains("cpu package") || low.contains("cpu die") || low.contains("core max")) {
            cpu_t = val;
        } else if gpu_t == 0 && (low.contains("gpu temperature") || low.contains("gpu edge")) {
            gpu_t = val;
        } else if gpu_u == 0 && (low.contains("gpu core load") || low.contains("gpu utilization")) {
            gpu_u = val;
        }
    }
    (cpu_t, gpu_t, gpu_u)
}

// ============================================================================
// Standalone Built-In CPU Temp Helper (LibreHardwareMonitorLib + PawnIO)
// Zero HWiNFO64 needed — streams live CPU (Tctl/Tdie / Package) °C over stdout!
// ============================================================================
const CREATE_NO_WINDOW: u32 = 0x08000000;

struct CpuHelper {
    child: Option<Child>,
    ctmp: Arc<AtomicI32>,
    pawnio: Arc<AtomicBool>,
}

fn find_sensor_helper(resource_dir: Option<&PathBuf>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(res) = resource_dir {
        candidates.push(res.join("resources").join("sensor-helper").join("marco-sensor-helper.exe"));
        candidates.push(res.join("sensor-helper").join("marco-sensor-helper.exe"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources").join("sensor-helper").join("marco-sensor-helper.exe"));
            candidates.push(dir.join("sensor-helper").join("marco-sensor-helper.exe"));
        }
    }
    candidates.push(PathBuf::from("resources/sensor-helper/marco-sensor-helper.exe"));
    candidates.push(PathBuf::from("src-tauri/resources/sensor-helper/marco-sensor-helper.exe"));
    candidates.into_iter().find(|p| p.exists())
}

pub fn is_pawnio_installed() -> bool {
    std::path::Path::new(r"C:\Program Files\PawnIO").exists()
        || std::path::Path::new(r"C:\Windows\System32\drivers\PawnIO.sys").exists()
}

impl CpuHelper {
    fn start(resource_dir: Option<&PathBuf>) -> Self {
        let ctmp = Arc::new(AtomicI32::new(0));
        let pawnio = Arc::new(AtomicBool::new(is_pawnio_installed()));

        let Some(helper_path) = find_sensor_helper(resource_dir) else {
            return Self { child: None, ctmp, pawnio };
        };

        let mut cmd = Command::new(&helper_path);
        if let Some(parent) = helper_path.parent() {
            cmd.current_dir(parent);
        }
        cmd.stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);

        match cmd.spawn() {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    let ctmp_bg = Arc::clone(&ctmp);
                    let pawnio_bg = Arc::clone(&pawnio);
                    thread::spawn(move || {
                        let reader = BufReader::new(stdout);
                        for line in reader.lines().flatten() {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                                if let Some(t) = v.get("ctmp").and_then(|x| x.as_i64()) {
                                    ctmp_bg.store(t as i32, Ordering::Relaxed);
                                }
                                if let Some(p) = v.get("pawnio").and_then(|x| x.as_bool()) {
                                    pawnio_bg.store(p, Ordering::Relaxed);
                                }
                            }
                        }
                    });
                }
                Self { child: Some(child), ctmp, pawnio }
            }
            Err(_) => Self { child: None, ctmp, pawnio },
        }
    }

    fn read(&self) -> (i32, bool) {
        let t = self.ctmp.load(Ordering::Relaxed);
        let p = self.pawnio.load(Ordering::Relaxed) || is_pawnio_installed();
        (t, p)
    }
}

impl Drop for CpuHelper {
    fn drop(&mut self) {
        if let Some(ref mut child) = self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub struct TelemetrySnapshot {
    pub cpu: i32,
    pub ctmp: i32,
    pub gpu: i32,
    pub gtmp: i32,
    pub ram: i32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub disk_pct: i32,
    pub uptime_secs: u64,
    pub cpu_cores: usize,
    pub up_mbps: f32,
    pub dn_mbps: f32,
    pub pawnio_installed: bool,
}

pub struct TelemetryReader {
    sys: System,
    networks: Networks,
    disks: Disks,
    adl: AmdAdl,
    pdh: PdhMonitor,
    cpu_helper: CpuHelper,
    last_net_time: Instant,
    last_disk_time: Instant,
}

impl TelemetryReader {
    pub fn new(resource_dir: Option<PathBuf>) -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let networks = Networks::new_with_refreshed_list();
        let disks = Disks::new_with_refreshed_list();
        let cpu_helper = CpuHelper::start(resource_dir.as_ref());
        Self {
            sys,
            networks,
            disks,
            adl: AmdAdl::new(),
            pdh: PdhMonitor::new(),
            cpu_helper,
            last_net_time: Instant::now(),
            last_disk_time: Instant::now(),
        }
    }

    pub fn sample(&mut self) -> TelemetrySnapshot {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.networks.refresh(true);
        if self.last_disk_time.elapsed().as_secs() >= 15 {
            self.disks.refresh(true);
            self.last_disk_time = Instant::now();
        }

        let (pdh_cpu, pdh_gpu) = self.pdh.read();

        let sys_cpu = self.sys.global_cpu_usage().round().clamp(0.0, 100.0) as i32;
        let cpu = pdh_cpu.unwrap_or(sys_cpu);

        let total_mem = self.sys.total_memory().max(1);
        let used_mem = self.sys.used_memory();
        let ram = ((used_mem as f64 / total_mem as f64) * 100.0).round().clamp(0.0, 100.0) as i32;
        let gb = 1024.0 * 1024.0 * 1024.0;
        let ram_used_gb = ((used_mem as f64 / gb) * 10.0).round() as f32 / 10.0;
        let ram_total_gb = ((total_mem as f64 / gb) * 10.0).round() as f32 / 10.0;

        let mut disk_used_gb = 0.0f32;
        let mut disk_total_gb = 0.0f32;
        let mut disk_pct = 0i32;
        if let Some(c_disk) = self
            .disks
            .iter()
            .find(|d| d.mount_point().to_string_lossy().to_uppercase().starts_with("C:"))
            .or_else(|| self.disks.first())
        {
            let tot = c_disk.total_space().max(1);
            let avail = c_disk.available_space();
            let used = tot.saturating_sub(avail);
            disk_total_gb = (tot as f64 / gb).round() as f32;
            disk_used_gb = (used as f64 / gb).round() as f32;
            disk_pct = ((used as f64 / tot as f64) * 100.0).round().clamp(0.0, 100.0) as i32;
        }

        let uptime_secs = System::uptime();
        let cpu_cores = self.sys.cpus().len();

        let dt = self.last_net_time.elapsed().as_secs_f64().max(0.1);
        self.last_net_time = Instant::now();
        let mut tx_bytes: u64 = 0;
        let mut rx_bytes: u64 = 0;
        for (_name, net) in &self.networks {
            tx_bytes = tx_bytes.saturating_add(net.transmitted());
            rx_bytes = rx_bytes.saturating_add(net.received());
        }
        let up_mbps = (((tx_bytes as f64) * 8.0) / (dt * 1_000_000.0) * 10.0).round() as f32 / 10.0;
        let dn_mbps = (((rx_bytes as f64) * 8.0) / (dt * 1_000_000.0) * 10.0).round() as f32 / 10.0;

        let (helper_ctmp, pawnio_installed) = self.cpu_helper.read();
        let (hw_cpu_t, mut gpu_t, hw_gpu_u) = read_hwinfo_registry();
        let cpu_t = if helper_ctmp > 0 { helper_ctmp } else { hw_cpu_t };

        let (adl_t, adl_u) = self.adl.read();
        if gpu_t == 0 {
            gpu_t = adl_t;
        }

        // Priority for GPU %: Windows PDH (matches Task Manager/TrafficMonitor!) -> HWiNFO -> AMD ADL
        let gpu_u = pdh_gpu
            .map(|p| p.max(adl_u))
            .unwrap_or_else(|| if hw_gpu_u > 0 { hw_gpu_u } else { adl_u })
            .clamp(0, 100);

        TelemetrySnapshot {
            cpu,
            ctmp: cpu_t,
            gpu: gpu_u,
            gtmp: gpu_t,
            ram,
            ram_used_gb,
            ram_total_gb,
            disk_used_gb,
            disk_total_gb,
            disk_pct,
            uptime_secs,
            cpu_cores,
            up_mbps,
            dn_mbps,
            pawnio_installed,
        }
    }
}
