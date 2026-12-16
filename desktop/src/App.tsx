import { useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  AppWindow,
  Clock,
  Cpu,
  Download,
  Film,
  FolderOpen,
  Gamepad2,
  HardDrive,
  Keyboard,
  Loader2,
  Monitor,
  Music,
  Palette,
  Pause,
  Play,
  RefreshCw,
  Save,
  Settings,
  SkipBack,
  SkipForward,
  Smile,
  Terminal,
  Thermometer,
  Trash2,
  Upload,
  Volume2,
  VolumeX,
  Wifi,
  X,
} from "lucide-react";
import type { GifProgressEvent, LiveState, MacroKind, MacroSlot, MarcoConfig, OtaProgressEvent } from "./types";
import { applyThemeToDocument } from "./lib/theme";
import { SettingsModal } from "./components/SettingsModal";
import { AppPickerModal } from "./components/AppPickerModal";
import { MarcoFaceCanvas } from "./components/MarcoFaceCanvas";
import { SparklineChart } from "./components/SparklineChart";

const DEFAULT_KNOB_ACTION: MacroSlot = {
  slot: 0,
  label: "Play/Pause",
  kind: "media",
  value: "play_pause",
};

const DEFAULT_CONFIG: MarcoConfig = {
  port: "COM10",
  baud: 460800,
  theme_mode: "dark",
  bg_color: "#0a0a0c",
  accent_color: "#0ea5e9",
  ui_scale: 100,
  minimize_to_tray: true,
  buzzer_enabled: true,
  youtube_focus_fallback: false,
  fonts: { tab: 1, macro_tile: 1, telemetry: 1, media: 1, status: 1 },
  joystick: { swap_xy: false, invert_x: false, invert_y: false },
  wifi: { connection_mode: "auto", paired: false, pair_token: "", device_ip: "", device_id: "" },
  bambu: {
    enabled: false,
    mode: "cloud",
    region: "us",
    cloud_email: "",
    cloud_uid: "",
    cloud_token: "",
    cloud_token_exp: 0,
    device_name: "",
    ip: "",
    serial: "",
    access_code: "",
  },
  tab_order: [0, 1, 2, 3, 4],
  knob_action: DEFAULT_KNOB_ACTION,
  macros: [],
};

const DEFAULT_STATE: LiveState = {
  connected: false,
  port: "COM10",
  cpu: 0, ctmp: 0, gpu: 0, gtmp: 0, ram: 0,
  ram_used_gb: 0, ram_total_gb: 0,
  disk_used_gb: 0, disk_total_gb: 0, disk_pct: 0,
  uptime_secs: 0, cpu_cores: 0,
  up: 0, dn: 0, vol: 0,
  song: "", art: "", play: false,
  pawnio_installed: false,
  face_pose: 0,
  face_boop: 0,
  time_str: "",
  date_str: "",
  gif_list: [],
  gif_active: "",
  fs_used: 0,
  fs_total: 0,
  yt_bridge_connected: false,
  fw_ver: "",
  transport: "none",
  wifi_ip: "",
  wifi_ssid: "",
  wifi_rssi: 0,
  wifi_ssids: [],
  wifi_paired: false,
  bambu: {
    connected: false,
    active: false,
    state: "IDLE",
    pct: 0,
    eta_min: 0,
    layer: 0,
    total_layers: 0,
    job: "",
    nozzle: 0,
    nozzle_tgt: 0,
    bed: 0,
    bed_tgt: 0,
    error: "",
  },
};

function formatUptime(secs: number): string {
  if (secs <= 0) return "--";
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (d > 0) return `${d}d ${h}h ${m}m`;
  if (h > 0) return `${h}h ${m}m`;
  return `${m}m`;
}

const HOTKEY_PRESETS: { name: string; label: string; keys: string }[] = [
  { name: "Discord Mute",     label: "Mute",     keys: "ctrl+shift+m" },
  { name: "Discord Deafen",   label: "Deafen",   keys: "ctrl+shift+d" },
  { name: "Screenshot Snip",  label: "Snip",     keys: "win+shift+s" },
  { name: "Show Desktop",     label: "Desktop",  keys: "win+d" },
  { name: "Task Manager",     label: "TaskMgr",  keys: "ctrl+shift+esc" },
  { name: "Lock PC",          label: "Lock PC",  keys: "win+l" },
  { name: "Restart GPU Drv",  label: "GPU Rst",  keys: "ctrl+win+shift+b" },
  { name: "Close Window",     label: "Close",    keys: "alt+f4" },
  { name: "Copy",             label: "Copy",     keys: "ctrl+c" },
  { name: "Paste",            label: "Paste",    keys: "ctrl+v" },
];

type ModKey = "ctrl" | "shift" | "alt" | "win";
const MOD_KEYS: { id: ModKey; label: string }[] = [
  { id: "ctrl", label: "Ctrl" },
  { id: "win", label: "Win" },
  { id: "shift", label: "Shift" },
  { id: "alt", label: "Alt" },
];

function formatRecordedKey(e: KeyboardEvent, pinnedMods: Set<ModKey>): string | null {
  const ignore = new Set(["Control", "Shift", "Alt", "Meta"]);
  if (ignore.has(e.key)) return null;

  const mods: string[] = [];
  if (e.ctrlKey || pinnedMods.has("ctrl")) mods.push("ctrl");
  if (e.metaKey || pinnedMods.has("win")) mods.push("win");
  if (e.shiftKey || pinnedMods.has("shift")) mods.push("shift");
  if (e.altKey || pinnedMods.has("alt")) mods.push("alt");

  let main = e.key.toLowerCase();
  if (main === " ") main = "space";
  else if (main === "escape") main = "esc";
  else if (main === "arrowup") main = "up";
  else if (main === "arrowdown") main = "down";
  else if (main === "arrowleft") main = "left";
  else if (main === "arrowright") main = "right";
  else if (/^key([a-z])$/i.test(e.code)) main = e.code.slice(3).toLowerCase();
  else if (/^digit([0-9])$/i.test(e.code)) main = e.code.slice(5);

  return [...mods, main].join("+");
}

export function App() {
  const [config, setConfig] = useState<MarcoConfig>(DEFAULT_CONFIG);
  const [draftMacros, setDraftMacros] = useState<MacroSlot[]>([]);
  const [draftKnobAction, setDraftKnobAction] = useState<MacroSlot>(DEFAULT_KNOB_ACTION);
  const [state, setState] = useState<LiveState>(DEFAULT_STATE);
  const [ports, setPorts] = useState<string[]>(["COM10"]);
  const [logs, setLogs] = useState<string[]>([]);
  const [autoStart, setAutoStart] = useState(false);
  const [appVersion, setAppVersion] = useState("");
  const [autoStartError, setAutoStartError] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<"buddy" | "macros" | "telemetry" | "media" | "gifs" | "logs">("buddy");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<"appearance" | "display" | "general" | "addons" | "about">("appearance");
  const [savedBanner, setSavedBanner] = useState(false);
  const [recordingIdx, setRecordingIdx] = useState<number | null>(null);
  const [recMods, setRecMods] = useState<Set<ModKey>>(new Set());
  const [appPickerIdx, setAppPickerIdx] = useState<number | null>(null);
  const [installingPawnIo, setInstallingPawnIo] = useState(false);
  const [pawnIoMsg, setPawnIoMsg] = useState<string | null>(null);
  const [gifProgress, setGifProgress] = useState<GifProgressEvent | null>(null);
  const [gifStatusMsg, setGifStatusMsg] = useState<string | null>(null);
  const [gifIsError, setGifIsError] = useState(false);
  const [gifFillScreen, setGifFillScreen] = useState(true);
  const [gifSingleMode, setGifSingleMode] = useState(false);
  const [otaProgress, setOtaProgress] = useState<OtaProgressEvent | null>(null);
  const [otaStatusMsg, setOtaStatusMsg] = useState<string | null>(null);
  const [otaIsError, setOtaIsError] = useState(false);
  const [confirmResetGifs, setConfirmResetGifs] = useState(false);
  const [histCpu, setHistCpu] = useState<number[]>(() => Array(45).fill(0));
  const [histGpu, setHistGpu] = useState<number[]>(() => Array(45).fill(0));
  const [histRam, setHistRam] = useState<number[]>(() => Array(45).fill(0));
  const [histUp, setHistUp] = useState<number[]>(() => Array(45).fill(0));
  const [histDn, setHistDn] = useState<number[]>(() => Array(45).fill(0));
  const [peakCpuTemp, setPeakCpuTemp] = useState(0);
  const [peakGpuTemp, setPeakGpuTemp] = useState(0);
  const logEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    (async () => {
      try {
        const [cfg, st, pList, initLogs, autoS, ver] = await Promise.all([
          invoke<MarcoConfig>("get_config"),
          invoke<LiveState>("get_state"),
          invoke<string[]>("list_serial_ports"),
          invoke<string[]>("get_logs"),
          invoke<boolean>("get_auto_start"),
          getVersion().catch(() => ""),
        ]);
        const safeCfg: MarcoConfig = {
          ...DEFAULT_CONFIG,
          ...cfg,
          fonts: { ...DEFAULT_CONFIG.fonts, ...(cfg.fonts || {}) },
          joystick: { ...DEFAULT_CONFIG.joystick, ...(cfg.joystick || {}) },
          wifi: { ...DEFAULT_CONFIG.wifi, ...(cfg.wifi || {}) },
          bambu: { ...DEFAULT_CONFIG.bambu, ...(cfg.bambu || {}) },
          tab_order:
            Array.isArray(cfg.tab_order) && cfg.tab_order.length === 5
              ? cfg.tab_order
              : [0, 1, 2, 3, 4],
          knob_action: { ...DEFAULT_KNOB_ACTION, ...(cfg.knob_action || {}), slot: 0 },
        };
        setConfig(safeCfg);
        setDraftMacros(safeCfg.macros);
        setDraftKnobAction(safeCfg.knob_action);
        setState(st);
        setPorts(pList.length ? pList : [safeCfg.port]);
        setLogs(initLogs);
        setAutoStart(autoS);
        if (ver) setAppVersion(ver);
        applyThemeToDocument(safeCfg.theme_mode, safeCfg.bg_color, safeCfg.accent_color, safeCfg.ui_scale);
      } catch (e) {
        console.error(e);
      } finally {
        // Reveal window ONLY after dark theme has painted — zero white flashbang!
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            invoke("show_main_window").catch(() => {});
          });
        });
      }
    })();

    const unlistenState = listen<LiveState>("marco-state", (e) => {
      const s = e.payload;
      setState(s);
      if (s.connected) {
        setHistCpu((prev) => [...prev.slice(-59), s.cpu]);
        setHistGpu((prev) => [...prev.slice(-59), s.gpu]);
        setHistRam((prev) => [...prev.slice(-59), s.ram]);
        setHistUp((prev) => [...prev.slice(-59), s.up]);
        setHistDn((prev) => [...prev.slice(-59), s.dn]);
        if (s.ctmp > 0) setPeakCpuTemp((p) => Math.max(p, s.ctmp));
        if (s.gtmp > 0) setPeakGpuTemp((p) => Math.max(p, s.gtmp));
      }
    });
    const unlistenLog = listen<string>("marco-log", (e) => {
      setLogs((prev) => [...prev.slice(-120), e.payload]);
    });
    const unlistenGif = listen<GifProgressEvent>("marco-gif-progress", (e) => {
      setGifProgress(e.payload);
      if (e.payload.done) {
        if (e.payload.error) {
          setGifIsError(true);
          setGifStatusMsg(e.payload.error);
        } else {
          setGifIsError(false);
          setGifStatusMsg(`Uploaded "${e.payload.name}" — now playing full-screen on Marco!`);
        }
        window.setTimeout(() => setGifProgress(null), 1200);
      }
    });
    const unlistenOta = listen<OtaProgressEvent>("marco-ota-progress", (e) => {
      setOtaProgress(e.payload);
      if (e.payload.done) {
        if (e.payload.error) {
          setOtaIsError(true);
          setOtaStatusMsg(e.payload.error);
        } else {
          setOtaIsError(false);
          setOtaStatusMsg(e.payload.status || `Flashed "${e.payload.name}" — Marco rebooted into new firmware!`);
        }
        window.setTimeout(() => setOtaProgress(null), 1600);
      }
    });

    return () => {
      unlistenState.then((fn) => fn());
      unlistenLog.then((fn) => fn());
      unlistenGif.then((fn) => fn());
      unlistenOta.then((fn) => fn());
    };
  }, []);

  // Upgraded Keybind Recorder listener (merges physical modifiers + toggled Ctrl/Win/Shift/Alt pills!)
  useEffect(() => {
    if (recordingIdx === null) return;
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape" && !e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && recMods.size === 0) {
        setRecordingIdx(null);
        setRecMods(new Set());
        return;
      }
      const combo = formatRecordedKey(e, recMods);
      if (combo) {
        if (recordingIdx === -1) {
          setDraftKnobAction((prev) => ({ ...prev, value: combo }));
        } else {
          setDraftMacros((prev) =>
            prev.map((m, i) => (i === recordingIdx ? { ...m, value: combo } : m)),
          );
        }
        setRecordingIdx(null);
        setRecMods(new Set());
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recordingIdx, recMods]);

  useEffect(() => {
    if (activeTab === "logs") {
      logEndRef.current?.scrollIntoView({ behavior: "smooth" });
    }
  }, [logs, activeTab]);

  const persistConfig = async (next: MarcoConfig) => {
    setConfig(next);
    applyThemeToDocument(next.theme_mode, next.bg_color, next.accent_color, next.ui_scale);
    try {
      await invoke("save_config", { cfg: next });
    } catch (e) {
      console.error("save_config failed:", e);
    }
  };

  const openSettingsAt = (tab: "appearance" | "display" | "general" | "addons" | "about") => {
    setSettingsTab(tab);
    setSettingsOpen(true);
  };

  const handleSaveMacros = async () => {
    const next: MarcoConfig = { ...config, macros: draftMacros, knob_action: draftKnobAction };
    await persistConfig(next);
    setSavedBanner(true);
    window.setTimeout(() => setSavedBanner(false), 1800);
  };

  const handleToggleAutoStart = async (enabled: boolean) => {
    setAutoStartError(null);
    try {
      await invoke("set_auto_start", { enabled });
      const actual = await invoke<boolean>("get_auto_start");
      setAutoStart(actual);
    } catch (e) {
      setAutoStartError(String(e));
      const actual = await invoke<boolean>("get_auto_start").catch(() => autoStart);
      setAutoStart(actual);
    }
  };

  const handleRefreshPorts = async () => {
    const p = await invoke<string[]>("list_serial_ports");
    setPorts(p.length ? p : [config.port]);
  };

  const handleInstallPawnIo = async () => {
    setInstallingPawnIo(true);
    setPawnIoMsg(null);
    try {
      const msg = await invoke<string>("install_pawnio_driver");
      setPawnIoMsg(msg);
    } catch (e) {
      setPawnIoMsg(String(e));
    } finally {
      setInstallingPawnIo(false);
    }
  };

  const handleUploadGif = async () => {
    setGifStatusMsg(null);
    setGifIsError(false);
    try {
      const msg = await invoke<string>("pick_and_upload_gif", {
        fillScreen: gifFillScreen,
        singleGif: gifSingleMode,
      });
      if (msg !== "Cancelled") setGifStatusMsg(msg);
    } catch (e) {
      setGifIsError(true);
      setGifStatusMsg(String(e));
    }
  };

  const handleCancelGifUpload = async () => {
    await invoke("cancel_gif_upload").catch(() => {});
  };

  const toggleRecMod = (mod: ModKey) => {
    setRecMods((prev) => {
      const next = new Set(prev);
      if (next.has(mod)) next.delete(mod);
      else next.add(mod);
      return next;
    });
  };

  const updateMacroField = (idx: number, field: keyof MacroSlot, val: string) => {
    setDraftMacros((prev) =>
      prev.map((m, i) =>
        i === idx
          ? { ...m, [field]: field === "label" ? val.slice(0, 14) : val }
          : m,
      ),
    );
  };

  const applyHotkeyPreset = (idx: number, presetKeys: string) => {
    const found = HOTKEY_PRESETS.find((p) => p.keys === presetKeys);
    if (!found) return;
    setDraftMacros((prev) =>
      prev.map((m, i) => {
        if (i !== idx) return m;
        const keyNum = m.slot === 10 ? 0 : m.slot;
        return { ...m, value: found.keys, label: `${keyNum}: ${found.label}`.slice(0, 14) };
      }),
    );
  };

  const applyPickedApp = (name: string, path: string) => {
    if (appPickerIdx === null) return;
    if (appPickerIdx === -1) {
      setDraftKnobAction((prev) => ({ ...prev, value: path, label: name.slice(0, 14) }));
      setAppPickerIdx(null);
      return;
    }
    setDraftMacros((prev) =>
      prev.map((m, i) => {
        if (i !== appPickerIdx) return m;
        const keyNum = m.slot === 10 ? 0 : m.slot;
        return { ...m, value: path, label: `${keyNum}: ${name}`.slice(0, 14) };
      }),
    );
    setAppPickerIdx(null);
  };

  return (
    <div className="h-screen flex flex-col bg-zinc-950 text-zinc-100">
      {/* Header Bar */}
      <header className="flex items-center justify-between px-4 py-3 border-b border-zinc-800/80 bg-zinc-900/70">
        <div className="flex items-center gap-3">
          <img
            src="/avatar.png"
            alt="Lorenz302"
            className="w-10 h-10 rounded-xl border border-zinc-700 object-cover bg-zinc-800 shrink-0"
          />
          <div>
            <div className="flex items-center gap-2">
              <span className="font-bold tracking-tight text-zinc-100">MARCO</span>
              <span
                className={`w-2 h-2 rounded-full ${
                  state.connected ? "bg-emerald-400 shadow-[0_0_8px_#34d399]" : "bg-amber-400"
                }`}
              />
              <span className="text-xs font-medium text-zinc-200 flex items-center gap-1">
                {state.transport === "wifi" ? (
                  <>
                    <Wifi className="w-3.5 h-3.5 text-emerald-400" />
                    {state.wifi_ip || "Wi-Fi"}
                  </>
                ) : (
                  state.port
                )}
              </span>
              {state.fw_ver && (
                <span
                  title="Marco ESP32 Firmware Version"
                  className="px-1.5 py-0.5 rounded bg-zinc-800 text-[11px] text-zinc-400"
                >
                  FW {state.fw_ver}
                </span>
              )}
              <span
                className={`text-xs font-semibold ${
                  state.connected ? "text-emerald-400" : "text-amber-400"
                }`}
              >
                {state.connected ? "Connected" : "Waiting..."}
              </span>
            </div>
            <div className="text-[11px] text-zinc-500 mt-0.5">
              3.5&quot; Smart Deck &amp; Desk Buddy · {config.baud} baud
            </div>
          </div>
        </div>

        <div className="flex items-center gap-2">
          {state.time_str && (
            <div className="hidden xl:flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950/70 text-xs">
              <Clock className="w-3.5 h-3.5 text-sky-400" />
              <span className="text-zinc-200 font-semibold font-mono">{state.time_str}</span>
              {state.date_str && (
                <span className="text-zinc-500">· {state.date_str}</span>
              )}
            </div>
          )}

          <div className="hidden lg:flex items-center gap-2 px-3 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950/70 text-xs">
            <Cpu className="w-3.5 h-3.5 text-sky-400" />
            <span className="text-zinc-200 font-medium">
              {state.cpu}%{state.ctmp > 0 ? ` ${state.ctmp}°C` : ""}
            </span>
            <span className="text-zinc-600">|</span>
            <span className="text-zinc-400">GPU</span>
            <span className="text-zinc-200 font-medium">
              {state.gpu}%{state.gtmp > 0 ? ` ${state.gtmp}°C` : ""}
            </span>
          </div>

          <div className="hidden md:flex items-center gap-2 px-3 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950/70 text-xs">
            <Volume2 className="w-3.5 h-3.5 text-sky-400" />
            <span className="text-zinc-200 font-medium w-8">{state.vol}%</span>
            <div className="w-16 h-1.5 rounded-full bg-zinc-800 overflow-hidden">
              <div className="h-full bg-sky-500 transition-all" style={{ width: `${state.vol}%` }} />
            </div>
          </div>

          <button
            onClick={() => invoke("reconnect_serial", { port: config.port })}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-zinc-800 bg-zinc-900 hover:bg-zinc-800 text-xs font-medium text-zinc-200 transition-colors cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Reconnect
          </button>

          <button
            onClick={() => openSettingsAt("appearance")}
            title="Settings (Theme, Marco Fonts, Startup)"
            className="p-2 rounded-lg border border-zinc-800 bg-zinc-900 hover:bg-zinc-800 text-zinc-300 hover:text-sky-400 transition-colors cursor-pointer"
          >
            <Settings className="w-4 h-4" />
          </button>
        </div>
      </header>

      {/* Top Tab Bar — Matches Marco's exact 5-tab layout + Activity Log at the end! */}
      <nav className="flex items-center gap-1 px-4 border-b border-zinc-800/80 bg-zinc-900/40">
        {[
          { id: "buddy" as const, label: "Buddy", icon: Smile },
          { id: "macros" as const, label: "Macros", icon: Gamepad2 },
          { id: "telemetry" as const, label: "Telemetry", icon: Activity },
          { id: "media" as const, label: "Media", icon: Music },
          { id: "gifs" as const, label: "GIFs", icon: Film },
          { id: "logs" as const, label: "Activity Log", icon: Terminal },
        ].map(({ id, label, icon: Icon }) => {
          const active = activeTab === id;
          return (
            <button
              key={id}
              onClick={() => setActiveTab(id)}
              className={`flex items-center gap-2 px-3.5 py-2.5 text-xs font-semibold border-b-2 transition-colors cursor-pointer ${
                active
                  ? "border-sky-500 text-sky-400"
                  : "border-transparent text-zinc-400 hover:text-zinc-200"
              }`}
            >
              <Icon className="w-3.5 h-3.5" />
              {label}
            </button>
          );
        })}
      </nav>

      {/* Main Content */}
      <main className="flex-1 overflow-y-auto p-5">
        {/* TAB 1: BUDDY — Centered Live Real-Time Marco Mirror + 2x2 Quick Controls Below */}
        {activeTab === "buddy" && (
          <div className="max-w-4xl mx-auto space-y-4">
            {/* Centered Hero Marco Face Card — clean & non-repetitive! */}
            <div className="p-6 rounded-2xl border border-zinc-800 bg-zinc-900/75 flex flex-col items-center justify-center gap-4">
              <MarcoFaceCanvas
                pose={state.face_pose}
                connected={state.connected}
                onBoop={() => invoke("boop_marco").catch(() => {})}
              />

              <div className="text-center space-y-1">
                <div className="flex items-center justify-center gap-2">
                  <span
                    className={`px-2.5 py-0.5 rounded-full text-xs font-bold ${
                      state.connected
                        ? "bg-emerald-500/15 text-emerald-400"
                        : "bg-amber-500/15 text-amber-400"
                    }`}
                  >
                    {state.connected ? "PC LIVE · AWAKE" : "OFFLINE · SLEEPING"}
                  </span>
                  <span className="text-xs text-zinc-500 font-mono">
                    {state.transport === "wifi" ? `Wi-Fi · ${state.wifi_ip}` : state.port}
                  </span>
                </div>
                <p className="text-xs text-zinc-400">
                  Click Marco&apos;s face above (or press <strong className="text-zinc-200">OK / Joystick</strong>) to boop him — mirrored live from Marco&apos;s screen!
                </p>
              </div>
            </div>

            {/* 2x2 Quick Control Grid Below Marco */}
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-900/75 flex items-center justify-between gap-3">
                <div className="flex items-center gap-2.5">
                  {config.buzzer_enabled ? (
                    <Volume2 className="w-4 h-4 text-sky-400" />
                  ) : (
                    <VolumeX className="w-4 h-4 text-zinc-500" />
                  )}
                  <div>
                    <div className="text-xs font-semibold text-zinc-100">Buzzer SFX (Pin P5)</div>
                    <div className="text-[11px] text-zinc-500">
                      {config.buzzer_enabled ? "Tactile clicks & chirps ON" : "Muted"}
                    </div>
                  </div>
                </div>
                <button
                  onClick={() => persistConfig({ ...config, buzzer_enabled: !config.buzzer_enabled })}
                  className={`w-10 h-5 rounded-full transition-colors p-0.5 cursor-pointer shrink-0 ${
                    config.buzzer_enabled ? "bg-sky-500" : "bg-zinc-700"
                  }`}
                >
                  <div
                    className={`w-4 h-4 rounded-full bg-white transition-transform ${
                      config.buzzer_enabled ? "translate-x-5" : "translate-x-0"
                    }`}
                  />
                </button>
              </div>

              <button
                onClick={() => openSettingsAt("appearance")}
                className="w-full p-4 rounded-xl border border-zinc-800 bg-zinc-900/75 hover:border-sky-500/50 text-left flex items-center justify-between transition-colors cursor-pointer"
              >
                <div className="flex items-center gap-2.5">
                  <Palette className="w-4 h-4 text-sky-400" />
                  <div>
                    <div className="text-xs font-semibold text-zinc-100">Theme, Background &amp; RGB</div>
                    <div className="text-[11px] text-zinc-500">
                      {config.accent_color === "rgb" ? "RGB Rainbow Cycle Active" : `Accent ${config.accent_color}`}
                    </div>
                  </div>
                </div>
                <span className="text-xs text-sky-400 font-semibold">Edit →</span>
              </button>

              <button
                onClick={() => openSettingsAt("display")}
                className="w-full p-4 rounded-xl border border-zinc-800 bg-zinc-900/75 hover:border-sky-500/50 text-left flex items-center justify-between transition-colors cursor-pointer"
              >
                <div className="flex items-center gap-2.5">
                  <Monitor className="w-4 h-4 text-sky-400" />
                  <div>
                    <div className="text-xs font-semibold text-zinc-100">Marco 3.5&quot; Screen Fonts</div>
                    <div className="text-[11px] text-zinc-500">Per-section font size &amp; boldness</div>
                  </div>
                </div>
                <span className="text-xs text-sky-400 font-semibold">Customize →</span>
              </button>

              <button
                onClick={() => setActiveTab("macros")}
                className="w-full p-4 rounded-xl border border-zinc-800 bg-zinc-900/75 hover:border-sky-500/50 text-left flex items-center justify-between transition-colors cursor-pointer"
              >
                <div className="flex items-center gap-2.5">
                  <Gamepad2 className="w-4 h-4 text-sky-400" />
                  <div>
                    <div className="text-xs font-semibold text-zinc-100">10-Slot Macro Deck</div>
                    <div className="text-[11px] text-zinc-500">Keys 1–9 &amp; 0 · Zero re-flashing</div>
                  </div>
                </div>
                <span className="text-xs text-sky-400 font-semibold">Open →</span>
              </button>
            </div>
          </div>
        )}

        {/* TAB 2: MACROS */}
        {activeTab === "macros" && (
          <div className="max-w-5xl mx-auto space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h1 className="text-base font-semibold text-zinc-100">
                  Programmable Macro Deck (10 Slots: Keys 1–9 &amp; 0)
                </h1>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Record keybinds (toggle Win/Ctrl/Shift/Alt pills for OS shortcuts!), pick installed apps, or choose presets — then Save to sync live!
                </p>
              </div>
              <button
                onClick={handleSaveMacros}
                className="flex items-center gap-2 px-4 py-2 rounded-xl bg-sky-500 hover:bg-sky-400 text-zinc-950 text-xs font-bold transition-colors cursor-pointer shadow-lg shadow-sky-500/10"
              >
                <Save className="w-4 h-4" />
                {savedBanner ? "Synced to Marco!" : "Save & Sync to Marco"}
              </button>
            </div>

            {/* Dedicated Programmable Volume Knob Press (KY-040 SW) Card */}
            {(() => {
              const isKnobRec = recordingIdx === -1;
              return (
                <div
                  className={`p-4 rounded-xl border bg-zinc-900/75 transition-colors space-y-2.5 ${
                    isKnobRec ? "border-rose-500 shadow-[0_0_12px_rgb(244_63_94/0.25)]" : "border-sky-500/35"
                  }`}
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <span className="px-2 py-0.5 rounded-md bg-sky-500/20 border border-sky-500/40 text-sky-300 text-xs font-bold">
                        Volume Knob Press
                      </span>
                      <input
                        value={draftKnobAction.label}
                        onChange={(e) =>
                          setDraftKnobAction((prev) => ({ ...prev, label: e.target.value.slice(0, 14) }))
                        }
                        placeholder="Toast label..."
                        className="w-36 px-2.5 py-1 rounded-lg border border-zinc-800 bg-zinc-950 text-xs font-medium text-zinc-100 focus:outline-none focus:border-sky-500"
                      />
                      <span className="text-[11px] text-zinc-500 hidden sm:inline">
                        Pressing the rotary knob runs this action (default: Play / Pause)
                      </span>
                    </div>
                    <button
                      onClick={() => invoke("test_macro", { slot: draftKnobAction })}
                      className="flex items-center gap-1 px-2.5 py-1 rounded-lg border border-zinc-800 bg-zinc-950 hover:border-sky-500/50 text-[11px] font-medium text-zinc-300 hover:text-sky-300 transition-colors cursor-pointer"
                    >
                      <Play className="w-3 h-3" /> Test
                    </button>
                  </div>

                  <div className="flex items-center gap-2">
                    <select
                      value={draftKnobAction.kind}
                      onChange={(e) => {
                        if (isKnobRec) {
                          setRecordingIdx(null);
                          setRecMods(new Set());
                        }
                        const nextKind = e.target.value as MacroKind;
                        setDraftKnobAction((prev) => ({
                          ...prev,
                          kind: nextKind,
                          value: nextKind === "media" ? "play_pause" : prev.kind === "media" ? "" : prev.value,
                        }));
                      }}
                      className="px-2 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950 text-xs text-zinc-200 focus:outline-none focus:border-sky-500 shrink-0"
                    >
                      <option value="media">Media</option>
                      <option value="hotkey">Hotkey</option>
                      <option value="app">Launch App</option>
                      <option value="url">Open URL</option>
                    </select>

                    {draftKnobAction.kind === "media" ? (
                      <select
                        value={draftKnobAction.value || "play_pause"}
                        onChange={(e) =>
                          setDraftKnobAction((prev) => ({ ...prev, value: e.target.value }))
                        }
                        className="flex-1 px-2.5 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950 text-xs text-zinc-200 focus:outline-none focus:border-sky-500"
                      >
                        <option value="play_pause">Play / Pause</option>
                        <option value="mute">Mute Audio</option>
                        <option value="next">Next Track / Video</option>
                        <option value="prev">Previous Track / Video</option>
                        <option value="vol_up">Volume Up (+4%)</option>
                        <option value="vol_down">Volume Down (-4%)</option>
                      </select>
                    ) : (
                      <input
                        value={
                          isKnobRec
                            ? `${[...recMods].join("+")}${recMods.size ? "+" : ""}[press key...]`
                            : draftKnobAction.value
                        }
                        readOnly={isKnobRec}
                        onChange={(e) =>
                          setDraftKnobAction((prev) => ({ ...prev, value: e.target.value }))
                        }
                        placeholder={
                          draftKnobAction.kind === "hotkey"
                            ? "Click Record or choose preset"
                            : draftKnobAction.kind === "app"
                              ? "Click Pick App to choose"
                              : "https://youtube.com"
                        }
                        className={`flex-1 min-w-0 px-2.5 py-1.5 rounded-lg border bg-zinc-950 text-xs font-mono focus:outline-none ${
                          isKnobRec
                            ? "border-rose-500 text-rose-400"
                            : "border-zinc-800 text-zinc-200 focus:border-sky-500"
                        }`}
                      />
                    )}

                    {draftKnobAction.kind === "hotkey" && (
                      <>
                        <button
                          onClick={() => {
                            if (isKnobRec) {
                              setRecordingIdx(null);
                              setRecMods(new Set());
                            } else {
                              setRecMods(new Set());
                              setRecordingIdx(-1);
                            }
                          }}
                          title="Record keyboard shortcut"
                          className={`flex items-center gap-1 px-2.5 py-1.5 rounded-lg border text-xs font-semibold transition-colors cursor-pointer shrink-0 ${
                            isKnobRec
                              ? "border-rose-500 bg-rose-500/20 text-rose-300"
                              : "border-zinc-700 bg-zinc-950 hover:border-sky-500 text-zinc-200 hover:text-sky-300"
                          }`}
                        >
                          <Keyboard className="w-3.5 h-3.5" />
                          {isKnobRec ? "Stop" : "Record"}
                        </button>
                        <select
                          value=""
                          onChange={(e) => {
                            const found = HOTKEY_PRESETS.find((p) => p.keys === e.target.value);
                            if (found) {
                              setDraftKnobAction((prev) => ({
                                ...prev,
                                value: found.keys,
                                label: found.label.slice(0, 14),
                              }));
                            }
                          }}
                          title="Pick a common Windows/Discord shortcut"
                          className="w-20 px-1.5 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950 text-[11px] text-zinc-400 hover:text-zinc-200 focus:outline-none cursor-pointer shrink-0"
                        >
                          <option value="" disabled>Presets</option>
                          {HOTKEY_PRESETS.map((p) => (
                            <option key={p.keys} value={p.keys}>
                              {p.name}
                            </option>
                          ))}
                        </select>
                      </>
                    )}

                    {draftKnobAction.kind === "app" && (
                      <button
                        onClick={() => setAppPickerIdx(-1)}
                        className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-zinc-700 bg-zinc-950 hover:border-sky-500 text-xs font-semibold text-zinc-200 hover:text-sky-300 transition-colors cursor-pointer shrink-0"
                      >
                        <AppWindow className="w-3.5 h-3.5" />
                        Pick App
                      </button>
                    )}
                  </div>

                  {isKnobRec && (
                    <div className="flex flex-wrap items-center justify-between gap-2 pt-1 border-t border-zinc-800/80">
                      <div className="flex items-center gap-1.5">
                        <span className="text-[11px] text-zinc-400 mr-1">Modifiers:</span>
                        {MOD_KEYS.map((m) => {
                          const active = recMods.has(m.id);
                          return (
                            <button
                              key={m.id}
                              type="button"
                              onMouseDown={(e) => e.preventDefault()}
                              onClick={() => toggleRecMod(m.id)}
                              className={`px-2 py-0.5 rounded-md border text-[11px] font-semibold transition-colors cursor-pointer ${
                                active
                                  ? "border-sky-500 bg-sky-500/20 text-sky-300"
                                  : "border-zinc-700 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                              }`}
                            >
                              {m.label}
                            </button>
                          );
                        })}
                      </div>
                      <span className="text-[10px] text-zinc-500">Tap final key · Esc cancels</span>
                    </div>
                  )}
                </div>
              );
            })()}

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {draftMacros.map((slot, idx) => {
                const isRec = recordingIdx === idx;
                return (
                  <div
                    key={slot.slot}
                    className={`p-3.5 rounded-xl border bg-zinc-900/75 transition-colors space-y-2.5 ${
                      isRec ? "border-rose-500 shadow-[0_0_12px_rgb(244_63_94/0.25)]" : "border-zinc-800 hover:border-zinc-700"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2">
                        <span className="px-2 py-0.5 rounded-md bg-sky-500/15 border border-sky-500/30 text-sky-400 text-xs font-bold">
                          Key #{slot.slot === 10 ? 0 : slot.slot}
                        </span>
                        <input
                          value={slot.label}
                          onChange={(e) => updateMacroField(idx, "label", e.target.value)}
                          placeholder="Button label..."
                          className="w-36 px-2.5 py-1 rounded-lg border border-zinc-800 bg-zinc-950 text-xs font-medium text-zinc-100 focus:outline-none focus:border-sky-500"
                        />
                      </div>
                      <button
                        onClick={() => invoke("test_macro", { slot })}
                        className="flex items-center gap-1 px-2.5 py-1 rounded-lg border border-zinc-800 bg-zinc-950 hover:border-sky-500/50 text-[11px] font-medium text-zinc-300 hover:text-sky-300 transition-colors cursor-pointer"
                      >
                        <Play className="w-3 h-3" /> Test
                      </button>
                    </div>

                    <div className="flex items-center gap-2">
                      <select
                        value={slot.kind}
                        onChange={(e) => {
                          if (isRec) {
                            setRecordingIdx(null);
                            setRecMods(new Set());
                          }
                          updateMacroField(idx, "kind", e.target.value as MacroKind);
                        }}
                        className="px-2 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950 text-xs text-zinc-200 focus:outline-none focus:border-sky-500 shrink-0"
                      >
                        <option value="hotkey">Hotkey</option>
                        <option value="app">Launch App</option>
                        <option value="url">Open URL</option>
                        <option value="media">Media</option>
                      </select>

                      {slot.kind === "media" ? (
                        <select
                          value={slot.value || "play_pause"}
                          onChange={(e) => updateMacroField(idx, "value", e.target.value)}
                          className="flex-1 px-2.5 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950 text-xs text-zinc-200 focus:outline-none focus:border-sky-500"
                        >
                          <option value="play_pause">Play / Pause</option>
                          <option value="next">Next Track / Video</option>
                          <option value="prev">Previous Track / Video</option>
                          <option value="mute">Mute Audio</option>
                          <option value="vol_up">Volume Up (+4%)</option>
                          <option value="vol_down">Volume Down (-4%)</option>
                        </select>
                      ) : (
                        <input
                          value={
                            isRec
                              ? `${[...recMods].join("+")}${recMods.size ? "+" : ""}[press key...]`
                              : slot.value
                          }
                          readOnly={isRec}
                          onChange={(e) => updateMacroField(idx, "value", e.target.value)}
                          placeholder={
                            slot.kind === "hotkey"
                              ? "Click Record or choose preset"
                              : slot.kind === "app"
                                ? "Click Pick App to choose"
                                : "https://youtube.com"
                          }
                          className={`flex-1 min-w-0 px-2.5 py-1.5 rounded-lg border bg-zinc-950 text-xs font-mono focus:outline-none ${
                            isRec
                              ? "border-rose-500 text-rose-400"
                              : "border-zinc-800 text-zinc-200 focus:border-sky-500"
                          }`}
                        />
                      )}

                      {slot.kind === "hotkey" && (
                        <>
                          <button
                            onClick={() => {
                              if (isRec) {
                                setRecordingIdx(null);
                                setRecMods(new Set());
                              } else {
                                setRecMods(new Set());
                                setRecordingIdx(idx);
                              }
                            }}
                            title="Record keyboard shortcut"
                            className={`flex items-center gap-1 px-2.5 py-1.5 rounded-lg border text-xs font-semibold transition-colors cursor-pointer shrink-0 ${
                              isRec
                                ? "border-rose-500 bg-rose-500/20 text-rose-300"
                                : "border-zinc-700 bg-zinc-950 hover:border-sky-500 text-zinc-200 hover:text-sky-300"
                            }`}
                          >
                            <Keyboard className="w-3.5 h-3.5" />
                            {isRec ? "Stop" : "Record"}
                          </button>
                          <select
                            value=""
                            onChange={(e) => applyHotkeyPreset(idx, e.target.value)}
                            title="Pick a common Windows/Discord shortcut"
                            className="w-20 px-1.5 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950 text-[11px] text-zinc-400 hover:text-zinc-200 focus:outline-none cursor-pointer shrink-0"
                          >
                            <option value="" disabled>Presets</option>
                            {HOTKEY_PRESETS.map((p) => (
                              <option key={p.keys} value={p.keys}>
                                {p.name}
                              </option>
                            ))}
                          </select>
                        </>
                      )}

                      {slot.kind === "app" && (
                        <button
                          onClick={() => setAppPickerIdx(idx)}
                          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-zinc-700 bg-zinc-950 hover:border-sky-500 text-xs font-semibold text-zinc-200 hover:text-sky-300 transition-colors cursor-pointer shrink-0"
                        >
                          <AppWindow className="w-3.5 h-3.5" />
                          Pick App
                        </button>
                      )}
                    </div>

                    {/* Modifier Toggle Strip when Recording — handles Win+Ctrl+Shift+B without OS hijack! */}
                    {isRec && (
                      <div className="flex flex-wrap items-center justify-between gap-2 pt-1 border-t border-zinc-800/80">
                        <div className="flex items-center gap-1.5">
                          <span className="text-[11px] text-zinc-400 mr-1">Modifiers:</span>
                          {MOD_KEYS.map((m) => {
                            const active = recMods.has(m.id);
                            return (
                              <button
                                key={m.id}
                                type="button"
                                onMouseDown={(e) => e.preventDefault()}
                                onClick={() => toggleRecMod(m.id)}
                                className={`px-2 py-0.5 rounded-md border text-[11px] font-semibold transition-colors cursor-pointer ${
                                  active
                                    ? "border-sky-500 bg-sky-500/20 text-sky-300"
                                    : "border-zinc-700 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                                }`}
                              >
                                {m.label}
                              </button>
                            );
                          })}
                        </div>
                        <span className="text-[10px] text-zinc-500">Tap final key · Esc cancels</span>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        )}

        {/* TAB 3: TELEMETRY (Rich 60-Second Live Graphs + System Vitals Strip) */}
        {activeTab === "telemetry" && (
          <div className="max-w-5xl mx-auto space-y-4">
            {/* 2x2 Live Scrolling Graphs */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              {/* CPU Graph Card */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-3">
                <div className="flex items-center justify-between text-xs text-zinc-400">
                  <span className="font-semibold flex items-center gap-1.5">
                    <Cpu className="w-4 h-4 text-sky-400" />
                    CPU {state.cpu_cores > 0 ? `(${state.cpu_cores} Threads)` : ""}
                  </span>
                  <span className="text-[11px] text-zinc-500">60s Live</span>
                </div>
                <div className="flex items-baseline justify-between">
                  <span className="text-3xl font-bold text-zinc-100">{state.cpu}%</span>
                  <span className="text-lg font-semibold text-sky-400">
                    {state.ctmp > 0 ? `${state.ctmp}°C` : "-- °C"}
                  </span>
                </div>
                <SparklineChart values={histCpu} max={100} height={86} />
                {state.ctmp === 0 && !state.pawnio_installed && (
                  <button
                    onClick={handleInstallPawnIo}
                    disabled={installingPawnIo}
                    className="w-full flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg border border-sky-500/40 bg-sky-500/15 hover:bg-sky-500/25 disabled:opacity-60 text-sky-300 text-xs font-semibold transition-colors cursor-pointer"
                  >
                    {installingPawnIo ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" /> Installing PawnIO Driver...
                      </>
                    ) : (
                      <>
                        <Download className="w-3.5 h-3.5" /> Enable Built-In CPU °C (PawnIO)
                      </>
                    )}
                  </button>
                )}
                {pawnIoMsg && <div className="text-[11px] text-sky-400">{pawnIoMsg}</div>}
              </div>

              {/* GPU Graph Card */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-3">
                <div className="flex items-center justify-between text-xs text-zinc-400">
                  <span className="font-semibold flex items-center gap-1.5">
                    <Activity className="w-4 h-4 text-sky-400" />
                    GPU (AMD RX 6650 XT)
                  </span>
                  <span className="text-[11px] text-zinc-500">60s Live</span>
                </div>
                <div className="flex items-baseline justify-between">
                  <span className="text-3xl font-bold text-zinc-100">{state.gpu}%</span>
                  <span className="text-lg font-semibold text-sky-400">
                    {state.gtmp > 0 ? `${state.gtmp}°C` : "-- °C"}
                  </span>
                </div>
                <SparklineChart values={histGpu} max={100} height={86} />
              </div>

              {/* RAM Graph Card */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-3">
                <div className="flex items-center justify-between text-xs text-zinc-400">
                  <span className="font-semibold flex items-center gap-1.5">
                    <HardDrive className="w-4 h-4 text-sky-400" />
                    MEMORY (RAM)
                  </span>
                  <span className="text-[11px] font-mono text-zinc-400">
                    {state.ram_total_gb > 0
                      ? `${state.ram_used_gb.toFixed(1)} / ${state.ram_total_gb.toFixed(1)} GB`
                      : "60s Live"}
                  </span>
                </div>
                <div className="flex items-baseline justify-between">
                  <span className="text-3xl font-bold text-zinc-100">{state.ram}%</span>
                  <span className="text-xs text-zinc-500">
                    {state.ram_total_gb > 0
                      ? `${Math.max(0, state.ram_total_gb - state.ram_used_gb).toFixed(1)} GB free`
                      : ""}
                  </span>
                </div>
                <SparklineChart values={histRam} max={100} height={86} />
              </div>

              {/* Network Dual-Line Graph Card */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-3">
                <div className="flex items-center justify-between text-xs text-zinc-400">
                  <span className="font-semibold flex items-center gap-1.5">
                    <Wifi className="w-4 h-4 text-sky-400" />
                    NETWORK THROUGHPUT
                  </span>
                  <span className="text-[11px] text-zinc-500">Auto-scale Mb/s</span>
                </div>
                <div className="flex items-baseline justify-between">
                  <span className="text-xl font-bold font-mono text-sky-400">
                    ↑ {state.up.toFixed(1)} <span className="text-xs font-normal text-zinc-500">Mb/s</span>
                  </span>
                  <span className="text-xl font-bold font-mono text-emerald-400">
                    ↓ {state.dn.toFixed(1)} <span className="text-xs font-normal text-zinc-500">Mb/s</span>
                  </span>
                </div>
                <SparklineChart
                  values={histUp}
                  secondaryValues={histDn}
                  max={0}
                  height={86}
                  secondaryColor="#34d399"
                />
              </div>
            </div>

            {/* System Vitals Strip Below Graphs */}
            <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
              <div className="p-3.5 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-1">
                <div className="flex items-center gap-1.5 text-[11px] text-zinc-400 font-medium">
                  <Clock className="w-3.5 h-3.5 text-sky-400" /> PC Uptime
                </div>
                <div className="text-base font-bold font-mono text-zinc-100">
                  {formatUptime(state.uptime_secs)}
                </div>
              </div>

              <div className="p-3.5 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-1.5">
                <div className="flex items-center justify-between text-[11px] text-zinc-400 font-medium">
                  <span className="flex items-center gap-1.5">
                    <HardDrive className="w-3.5 h-3.5 text-sky-400" /> Drive C:
                  </span>
                  <span className="font-mono text-zinc-300">{state.disk_pct}%</span>
                </div>
                <div className="text-xs font-mono text-zinc-200">
                  {state.disk_total_gb > 0
                    ? `${Math.round(state.disk_used_gb)} / ${Math.round(state.disk_total_gb)} GB`
                    : "--"}
                </div>
                <div className="h-1.5 rounded-full bg-zinc-950 overflow-hidden">
                  <div className="h-full bg-sky-500 transition-all" style={{ width: `${state.disk_pct}%` }} />
                </div>
              </div>

              <div className="p-3.5 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-1">
                <div className="flex items-center gap-1.5 text-[11px] text-zinc-400 font-medium">
                  <Thermometer className="w-3.5 h-3.5 text-sky-400" /> CPU Session Peak
                </div>
                <div className="text-base font-bold font-mono text-zinc-100">
                  {peakCpuTemp > 0 ? `${peakCpuTemp}°C` : "-- °C"}
                </div>
              </div>

              <div className="p-3.5 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-1">
                <div className="flex items-center gap-1.5 text-[11px] text-zinc-400 font-medium">
                  <Thermometer className="w-3.5 h-3.5 text-sky-400" /> GPU Session Peak
                </div>
                <div className="text-base font-bold font-mono text-zinc-100">
                  {peakGpuTemp > 0 ? `${peakGpuTemp}°C` : "-- °C"}
                </div>
              </div>
            </div>
          </div>
        )}

        {/* TAB 4: MEDIA (Dedicated Now Playing, Volume & Silent YouTube Bridge) */}
        {activeTab === "media" && (
          <div className="max-w-5xl mx-auto space-y-4">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div className="p-5 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-4">
                <div className="flex items-center justify-between">
                  <span className="flex items-center gap-2 text-xs font-semibold text-zinc-400">
                    <Music className="w-4 h-4 text-sky-400" /> NOW PLAYING
                  </span>
                  <span
                    className={`px-2.5 py-0.5 rounded-full text-[11px] font-bold ${
                      state.play
                        ? "bg-emerald-500/15 text-emerald-400"
                        : "bg-zinc-800 text-zinc-400"
                    }`}
                  >
                    {state.play ? "PLAYING" : "PAUSED"}
                  </span>
                </div>

                <div>
                  <div className="text-lg font-semibold text-zinc-100 line-clamp-2">
                    {state.song || "Nothing Playing"}
                  </div>
                  <div className="text-xs text-zinc-400 mt-1 truncate">
                    {state.art || "Spotify / Vivaldi / Chrome YouTube"}
                  </div>
                </div>

                <div className="flex items-center gap-2 pt-1">
                  <button
                    onClick={() => invoke("media_control", { action: "prev" })}
                    className="flex items-center gap-1.5 px-3 py-2 rounded-xl border border-zinc-800 bg-zinc-950 hover:border-sky-500/50 text-xs font-medium text-zinc-200 transition-colors cursor-pointer"
                  >
                    <SkipBack className="w-3.5 h-3.5" /> Prev
                  </button>
                  <button
                    onClick={() => invoke("media_control", { action: "play_pause" })}
                    className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-sky-500 hover:bg-sky-400 text-zinc-950 text-xs font-bold transition-colors cursor-pointer"
                  >
                    {state.play ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
                    {state.play ? "Pause" : "Play"}
                  </button>
                  <button
                    onClick={() => invoke("media_control", { action: "next" })}
                    className="flex items-center gap-1.5 px-3 py-2 rounded-xl border border-zinc-800 bg-zinc-950 hover:border-sky-500/50 text-xs font-medium text-zinc-200 transition-colors cursor-pointer"
                  >
                    Next <SkipForward className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>

              <div className="p-5 rounded-xl border border-zinc-800 bg-zinc-900/75 flex flex-col justify-between space-y-4">
                <div className="space-y-3">
                  <div className="flex items-center justify-between">
                    <span className="flex items-center gap-2 text-xs font-semibold text-zinc-400">
                      <Volume2 className="w-4 h-4 text-sky-400" /> MASTER VOLUME (Synced with Knob)
                    </span>
                    <span className="text-lg font-bold text-sky-400">{state.vol}%</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={state.vol}
                    onChange={(e) => invoke("set_volume_from_ui", { vol: Number(e.target.value) })}
                    className="w-full marco-slider cursor-pointer"
                    style={{
                      background: `linear-gradient(to right, var(--color-sky-500) 0%, var(--color-sky-500) ${state.vol}%, rgb(63 63 70) ${state.vol}%, rgb(63 63 70) 100%)`,
                    }}
                  />
                </div>
                <div className="text-[11px] text-zinc-500">
                  Remote shortcuts on Marco&apos;s Media tab: <span className="font-mono text-zinc-300">[*] Prev · [OK] Play/Pause · [#] Next</span>
                </div>
              </div>
            </div>

            {/* Free Bundled Silent YouTube Bridge Extension Card — Live Status + Clean Numbered Steps */}
            <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2">
                  <span className="text-sm font-semibold text-zinc-100">
                    Silent Background YouTube Prev / Next (Free Local Extension)
                  </span>
                  <span
                    className={`px-2 py-0.5 rounded-full text-[11px] font-bold ${
                      state.yt_bridge_connected
                        ? "bg-emerald-500/15 text-emerald-400"
                        : "bg-amber-500/15 text-amber-400"
                    }`}
                  >
                    {state.yt_bridge_connected ? "Bridge Connected" : "Not Connected"}
                  </span>
                </div>
                <button
                  onClick={() => invoke("open_extension_folder").catch(console.error)}
                  className="flex items-center gap-2 px-3.5 py-2 rounded-xl border border-sky-500/40 bg-sky-500/15 hover:bg-sky-500/25 text-sky-300 text-xs font-semibold transition-colors cursor-pointer shrink-0"
                >
                  <FolderOpen className="w-4 h-4" /> Open Extension Folder
                </button>
              </div>
              <ol className="list-decimal list-inside space-y-1 text-xs text-zinc-400">
                <li>Open <span className="font-mono text-zinc-200">vivaldi://extensions</span> (or <span className="font-mono text-zinc-200">chrome://extensions</span>).</li>
                <li>Turn on <strong className="text-zinc-200">Developer mode</strong> in the top-right corner.</li>
                <li>Click <strong className="text-zinc-200">Open Extension Folder</strong> above — Windows will highlight the <span className="font-mono text-zinc-200">youtube-bridge</span> folder.</li>
                <li>Drag that <strong className="text-zinc-200">entire folder</strong> onto the Extensions page (or click <em>Reload ↻</em> to upgrade to v1.2.0!).</li>
              </ol>
            </div>
          </div>
        )}

        {/* TAB 5: GIFs — Upload, Auto-Optimize & Play Real Animated GIFs on Marco's 3.5" Screen! */}
        {activeTab === "gifs" && (
          <div className="max-w-5xl mx-auto space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h1 className="text-base font-semibold text-zinc-100">
                  Marco GIF Gallery (Stored on Marco Flash — Zero Re-Flashing)
                </h1>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Upload any <span className="font-mono text-zinc-300">.gif</span> — Marco Companion auto-resizes it cleanly for the 3.5&quot; screen and plays it at 15–30 FPS!
                </p>
              </div>
              <div className="flex items-center gap-2">
                <button
                  onClick={() => invoke("refresh_gifs").catch(() => {})}
                  className="flex items-center gap-1.5 px-3 py-2 rounded-xl border border-zinc-800 bg-zinc-900 hover:bg-zinc-800 text-xs font-medium text-zinc-200 transition-colors cursor-pointer"
                >
                  <RefreshCw className="w-3.5 h-3.5" /> Refresh
                </button>
                <button
                  onClick={handleUploadGif}
                  disabled={!state.connected || Boolean(gifProgress && !gifProgress.done)}
                  className="flex items-center gap-2 px-4 py-2 rounded-xl bg-sky-500 hover:bg-sky-400 disabled:opacity-50 text-zinc-950 text-xs font-bold transition-colors cursor-pointer shadow-lg shadow-sky-500/10"
                >
                  {gifProgress && !gifProgress.done ? (
                    <>
                      <Loader2 className="w-4 h-4 animate-spin" /> Uploading {gifProgress.pct}%
                    </>
                  ) : (
                    <>
                      <Upload className="w-4 h-4" /> Upload .GIF to Marco
                    </>
                  )}
                </button>
              </div>
            </div>

            {/* Upload Options: Fill/Fit + Multi-GIF vs Single GIF (~1.1 MB) */}
            <div className="p-3.5 rounded-xl border border-zinc-800 bg-zinc-900/75 flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-4">
                <div className="flex items-center gap-1.5">
                  <span className="text-[11px] font-medium text-zinc-400 mr-1">Framing:</span>
                  <button
                    onClick={() => setGifFillScreen(true)}
                    className={`px-2.5 py-1 rounded-lg border text-[11px] font-medium transition-colors cursor-pointer ${
                      gifFillScreen
                        ? "border-sky-500 bg-sky-500/15 text-sky-300"
                        : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    Fill Screen (3:2 Crop)
                  </button>
                  <button
                    onClick={() => setGifFillScreen(false)}
                    className={`px-2.5 py-1 rounded-lg border text-[11px] font-medium transition-colors cursor-pointer ${
                      !gifFillScreen
                        ? "border-sky-500 bg-sky-500/15 text-sky-300"
                        : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    Fit (No Crop)
                  </button>
                </div>

                <div className="flex items-center gap-1.5">
                  <span className="text-[11px] font-medium text-zinc-400 mr-1">Storage:</span>
                  <button
                    onClick={() => setGifSingleMode(false)}
                    className={`px-2.5 py-1 rounded-lg border text-[11px] font-medium transition-colors cursor-pointer ${
                      !gifSingleMode
                        ? "border-sky-500 bg-sky-500/15 text-sky-300"
                        : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    Multi-GIF (~420 KB)
                  </button>
                  <button
                    onClick={() => setGifSingleMode(true)}
                    className={`px-2.5 py-1 rounded-lg border text-[11px] font-medium transition-colors cursor-pointer ${
                      gifSingleMode
                        ? "border-sky-500 bg-sky-500/15 text-sky-300"
                        : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                    }`}
                  >
                    Single GIF (~1.1 MB)
                  </button>
                </div>
              </div>
              {gifSingleMode && (
                <span className="text-[11px] text-amber-400">
                  Uploading in Single GIF mode automatically clears existing GIFs to use full flash.
                </span>
              )}
            </div>

            {/* Storage Bar + 1-Click Reset GIF Storage */}
            {state.fs_total > 0 && (
              <div className="p-3.5 rounded-xl border border-zinc-800 bg-zinc-900/75 space-y-2">
                <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                  <span className="text-zinc-400 font-medium">Marco Onboard Flash Storage (LittleFS)</span>
                  <div className="flex items-center gap-3">
                    <span className="text-zinc-300 font-mono">
                      {Math.round(state.fs_used / 1024)} KB / {Math.round(state.fs_total / 1024)} KB
                    </span>
                    {!confirmResetGifs ? (
                      <button
                        onClick={() => setConfirmResetGifs(true)}
                        disabled={!state.connected}
                        className="px-2 py-0.5 rounded-md border border-zinc-700 bg-zinc-950 hover:border-rose-500/60 hover:text-rose-400 disabled:opacity-50 text-[11px] font-medium text-zinc-400 transition-colors cursor-pointer"
                      >
                        Reset Storage
                      </button>
                    ) : (
                      <div className="flex items-center gap-1.5">
                        <button
                          onClick={async () => {
                            setConfirmResetGifs(false);
                            setGifIsError(false);
                            setGifStatusMsg("Formatting Marco GIF flash storage...");
                            await invoke("reset_gif_storage").catch(() => {});
                          }}
                          className="px-2 py-0.5 rounded-md border border-rose-500 bg-rose-500/20 hover:bg-rose-500/30 text-rose-300 text-[11px] font-semibold cursor-pointer"
                        >
                          Confirm Clear All?
                        </button>
                        <button
                          onClick={() => setConfirmResetGifs(false)}
                          className="px-1.5 py-0.5 rounded-md text-[11px] text-zinc-400 hover:text-zinc-200 cursor-pointer"
                        >
                          Cancel
                        </button>
                      </div>
                    )}
                  </div>
                </div>
                <div className="h-2 rounded-full bg-zinc-950 overflow-hidden">
                  <div
                    className="h-full bg-sky-500 transition-all"
                    style={{ width: `${Math.min(100, Math.round((state.fs_used / Math.max(1, state.fs_total)) * 100))}%` }}
                  />
                </div>
              </div>
            )}

            {/* Live Upload Progress Bar with Cancel Button */}
            {gifProgress && (
              <div className="p-4 rounded-xl border border-sky-500/40 bg-sky-500/10 space-y-2">
                <div className="flex items-center justify-between gap-2 text-xs">
                  <span className="font-semibold text-sky-300">
                    Uploading {gifProgress.name} to Marco...
                  </span>
                  <div className="flex items-center gap-3">
                    <span className="font-mono font-bold text-sky-400">{gifProgress.pct}%</span>
                    {!gifProgress.done && (
                      <button
                        onClick={handleCancelGifUpload}
                        className="flex items-center gap-1 px-2 py-0.5 rounded-md border border-rose-500/50 bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 text-[11px] font-semibold cursor-pointer"
                      >
                        <X className="w-3 h-3" /> Cancel
                      </button>
                    )}
                  </div>
                </div>
                <div className="h-2 rounded-full bg-zinc-950 overflow-hidden">
                  <div className="h-full bg-sky-500 transition-all" style={{ width: `${gifProgress.pct}%` }} />
                </div>
              </div>
            )}

            {gifStatusMsg && (
              <div className={`text-xs px-1 ${gifIsError ? "text-rose-400 font-medium" : "text-sky-400"}`}>
                {gifStatusMsg}
              </div>
            )}

            {/* Saved GIFs Grid */}
            {state.gif_list.length === 0 ? (
              <div className="p-10 rounded-2xl border border-dashed border-zinc-800 bg-zinc-900/40 text-center space-y-2">
                <Film className="w-8 h-8 text-zinc-600 mx-auto" />
                <div className="text-sm font-semibold text-zinc-300">No GIFs on Marco yet</div>
                <div className="text-xs text-zinc-500">
                  Click <strong>Upload .GIF to Marco</strong> above to send any animated GIF (pixel art, anime loop, bongo cat, etc.)!
                </div>
              </div>
            ) : (
              <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-3">
                {state.gif_list.map((name) => {
                  const active = state.gif_active === name;
                  return (
                    <div
                      key={name}
                      className={`p-3.5 rounded-xl border bg-zinc-900/75 flex items-center justify-between gap-2 transition-colors ${
                        active ? "border-sky-500 bg-sky-500/10" : "border-zinc-800 hover:border-zinc-700"
                      }`}
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <Film className={`w-4 h-4 shrink-0 ${active ? "text-sky-400" : "text-zinc-500"}`} />
                        <div className="min-w-0">
                          <div className="text-xs font-semibold text-zinc-100 truncate">{name}</div>
                          <div className="text-[11px] text-zinc-500">
                            {active ? "Playing on Marco" : "Saved on Flash"}
                          </div>
                        </div>
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <button
                          onClick={() => invoke("select_gif", { name })}
                          className={`px-2.5 py-1 rounded-lg border text-[11px] font-semibold transition-colors cursor-pointer ${
                            active
                              ? "border-sky-500/40 bg-sky-500/20 text-sky-300"
                              : "border-zinc-700 bg-zinc-950 hover:border-sky-500 text-zinc-200"
                          }`}
                        >
                          {active ? "Playing" : "Play"}
                        </button>
                        <button
                          onClick={() => invoke("delete_gif", { name })}
                          title="Delete GIF from Marco"
                          className="p-1.5 rounded-lg border border-zinc-800 bg-zinc-950 hover:border-rose-500/50 text-zinc-400 hover:text-rose-400 transition-colors cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* TAB 6: ACTIVITY LOG */}
        {activeTab === "logs" && (
          <div className="max-w-5xl mx-auto h-full flex flex-col rounded-xl border border-zinc-800 bg-zinc-900/75 overflow-hidden">
            <div className="flex items-center justify-between px-4 py-2.5 border-b border-zinc-800">
              <span className="text-xs font-semibold text-zinc-300">Live Serial &amp; Action Log</span>
              <button
                onClick={async () => {
                  await invoke("clear_logs");
                  setLogs([]);
                }}
                className="flex items-center gap-1.5 text-xs text-zinc-400 hover:text-zinc-200 cursor-pointer"
              >
                <Trash2 className="w-3.5 h-3.5" /> Clear
              </button>
            </div>
            <div className="flex-1 overflow-y-auto p-4 font-mono text-xs text-zinc-300 space-y-1 bg-zinc-950/60">
              {logs.length === 0 ? (
                <div className="text-zinc-500">No events yet...</div>
              ) : (
                logs.map((line, i) => {
                  const low = line.toLowerCase();
                  const isErr =
                    low.includes("error") ||
                    low.includes("guru meditation") ||
                    low.includes("failed") ||
                    low.includes("lost") ||
                    low.includes("oom");
                  const isEsp = line.includes("[ESP32]");
                  return (
                    <div
                      key={i}
                      className={
                        isErr
                          ? "text-rose-400"
                          : isEsp
                            ? "text-sky-400"
                            : "text-zinc-300"
                      }
                    >
                      {line}
                    </div>
                  );
                })
              )}
              <div ref={logEndRef} />
            </div>
          </div>
        )}
      </main>

      {settingsOpen && (
        <SettingsModal
          config={config}
          ports={ports}
          connected={state.connected}
          appVersion={appVersion}
          fwVer={state.fw_ver}
          otaProgress={otaProgress}
          otaStatusMsg={otaStatusMsg}
          otaIsError={otaIsError}
          onStartOta={async () => {
            setOtaStatusMsg(null);
            setOtaIsError(false);
            try {
              const res = await invoke<string>("pick_and_start_ota");
              if (res && res !== "Cancelled") {
                setOtaStatusMsg(res);
              }
            } catch (err) {
              setOtaIsError(true);
              setOtaStatusMsg(String(err));
            }
          }}
          onCancelOta={() => {
            invoke("cancel_ota_upload").catch(console.error);
          }}
          autoStart={autoStart}
          autoStartError={autoStartError}
          transport={state.transport}
          wifiIp={state.wifi_ip}
          wifiSsid={state.wifi_ssid}
          wifiRssi={state.wifi_rssi}
          wifiSsids={state.wifi_ssids}
          wifiPaired={state.wifi_paired}
          onPairWifi={async (ssid, password) => {
            const msg = await invoke<string>("pair_marco_wifi", { ssid, password });
            const freshCfg = await invoke<MarcoConfig>("get_config");
            setConfig((prev) => ({ ...prev, wifi: { ...DEFAULT_CONFIG.wifi, ...(freshCfg.wifi || {}) } }));
            return msg;
          }}
          onRemoveWifi={async (ssid) => {
            await invoke("remove_marco_wifi", { ssid });
          }}
          onUnpairWifi={async () => {
            await invoke("unpair_marco_wifi");
            const freshCfg = await invoke<MarcoConfig>("get_config");
            setConfig((prev) => ({ ...prev, wifi: { ...DEFAULT_CONFIG.wifi, ...(freshCfg.wifi || {}) } }));
          }}
          bambu={state.bambu}
          pawnioInstalled={state.pawnio_installed}
          ytBridgeConnected={state.yt_bridge_connected}
          gpuTemp={state.gtmp}
          installingPawnIo={installingPawnIo}
          onInstallPawnIo={handleInstallPawnIo}
          initialTab={settingsTab}
          onUpdateConfig={persistConfig}
          onToggleAutoStart={handleToggleAutoStart}
          onRefreshPorts={handleRefreshPorts}
          onClose={() => setSettingsOpen(false)}
        />
      )}

      {appPickerIdx !== null && (
        <AppPickerModal
          onSelect={applyPickedApp}
          onClose={() => setAppPickerIdx(null)}
        />
      )}
    </div>
  );
}
export default App;
