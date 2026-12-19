"""
Marco — Milestone 3.2: PC Companion Core Engine
- Fixed Media & Volume control (BUG-02):
    * Direct Windows WASAPI Master Volume via pycaw (smooth 0-100% knob + +/-4% steps)
    * Direct Windows Media Session via winsdk (Play/Pause/Next/Prev works on Chrome YouTube & Spotify even when minimized/unfocused!)
    * Native user32.keybd_event(..., KEYEVENTF_EXTENDEDKEY) fallback
- Reads AMD RX 6650 XT GPU temp & usage via atiadlxx.dll (zero admin rights!)
- Reads CPU %, RAM %, Net Up/Down Mb/s via psutil + HWiNFO fallback for CPU temp
- Supports Hotkey, Launch App, Open URL, and Media macro types from macros.json
"""

import asyncio
import ctypes
import json
import mmap
import struct
import subprocess
import threading
import time
import webbrowser
import winreg
from pathlib import Path

import psutil
import serial
from pynput.keyboard import Controller as KeyController, Key

# Optional Windows Now Playing + direct Media Transport Control (winsdk)
try:
    from winsdk.windows.media.control import (
        GlobalSystemMediaTransportControlsSessionManager as MediaManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    )
    HAS_WINSDK = True
except Exception:
    HAS_WINSDK = False

# Optional direct Windows Master Volume (pycaw)
try:
    import comtypes
    from ctypes import POINTER, cast
    from comtypes import CLSCTX_ALL
    from pycaw.pycaw import AudioUtilities, IAudioEndpointVolume
    HAS_PYCAW = True
except Exception:
    HAS_PYCAW = False

BASE_DIR = Path(__file__).resolve().parent
MACROS_PATH = BASE_DIR / "macros.json"

keyboard = KeyController()

# Native Windows Virtual Keys for fallback media/volume control
_user32 = ctypes.windll.user32
KEYEVENTF_EXTENDEDKEY = 0x0001
KEYEVENTF_KEYUP = 0x0002
VK_MEDIA_MAP = {
    "mute": 0xAD,
    "vol_down": 0xAE,
    "vol_up": 0xAF,
    "next": 0xB0,
    "prev": 0xB1,
    "play_pause": 0xB3,
}

KEY_MAP = {
    "ctrl": Key.ctrl_l, "control": Key.ctrl_l,
    "shift": Key.shift_l, "alt": Key.alt_l, "win": Key.cmd,
    "enter": Key.enter, "esc": Key.esc, "tab": Key.tab, "space": Key.space,
    "up": Key.up, "down": Key.down, "left": Key.left, "right": Key.right,
    "f1": Key.f1, "f2": Key.f2, "f3": Key.f3, "f4": Key.f4,
    "f5": Key.f5, "f6": Key.f6, "f7": Key.f7, "f8": Key.f8,
    "f9": Key.f9, "f10": Key.f10, "f11": Key.f11, "f12": Key.f12,
}


def _send_vk_extended(vk_code: int):
    _user32.keybd_event(vk_code, 0, KEYEVENTF_EXTENDEDKEY, 0)
    time.sleep(0.015)
    _user32.keybd_event(vk_code, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0)


# ---------------------------------------------------------------------------
# Direct Windows Master Volume (pycaw WASAPI)
# ---------------------------------------------------------------------------

class WindowsVolumeController:
    def __init__(self):
        self._vol = None
        self._lock = threading.Lock()

    def _ensure_init(self):
        if not HAS_PYCAW:
            return None
        try:
            comtypes.CoInitialize()
        except Exception:
            pass
        if self._vol is not None:
            return self._vol
        try:
            devices = AudioUtilities.GetSpeakers()
            if hasattr(devices, "EndpointVolume"):
                self._vol = devices.EndpointVolume
            else:
                interface = devices.Activate(IAudioEndpointVolume._iid_, CLSCTX_ALL, None)
                self._vol = cast(interface, POINTER(IAudioEndpointVolume))
        except Exception:
            self._vol = None
        return self._vol

    def get_percent(self) -> int:
        with self._lock:
            vol = self._ensure_init()
            if not vol:
                return -1
            try:
                return int(round(vol.GetMasterVolumeLevelScalar() * 100.0))
            except Exception:
                self._vol = None
                return -1

    def set_percent(self, pct: int) -> bool:
        pct = max(0, min(100, int(pct)))
        with self._lock:
            vol = self._ensure_init()
            if not vol:
                return False
            try:
                if pct > 0 and vol.GetMute():
                    vol.SetMute(0, None)
                vol.SetMasterVolumeLevelScalar(pct / 100.0, None)
                return True
            except Exception:
                self._vol = None
                return False

    def step_percent(self, delta: int) -> int:
        cur = self.get_percent()
        if cur < 0:
            _send_vk_extended(VK_MEDIA_MAP["vol_up" if delta > 0 else "vol_down"])
            return -1
        nxt = max(0, min(100, cur + delta))
        self.set_percent(nxt)
        return nxt

    def toggle_mute(self) -> bool:
        with self._lock:
            vol = self._ensure_init()
            if not vol:
                _send_vk_extended(VK_MEDIA_MAP["mute"])
                return True
            try:
                vol.SetMute(0 if vol.GetMute() else 1, None)
                return True
            except Exception:
                _send_vk_extended(VK_MEDIA_MAP["mute"])
                return False


volume_ctrl = WindowsVolumeController()


# ---------------------------------------------------------------------------
# Hardware Sensor Readers: HWiNFO + AMD RX 6650 XT (atiadlxx.dll)
# ---------------------------------------------------------------------------

def read_hwinfo_registry():
    cpu_t, gpu_t, gpu_u = 0, 0, 0
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\HWiNFO64\VSB") as key:
            idx = 0
            entries = {}
            while True:
                try:
                    name, val, _ = winreg.EnumValue(key, idx)
                    entries[name] = val
                    idx += 1
                except OSError:
                    break
            i = 0
            while f"Label{i}" in entries:
                label = str(entries.get(f"Label{i}", "")).lower()
                raw = str(entries.get(f"ValueRaw{i}", "0")).replace(",", ".")
                try:
                    num = int(round(float(raw)))
                except ValueError:
                    num = 0
                if ("cpu (tctl" in label or "cpu package" in label or "cpu die" in label) and cpu_t == 0:
                    cpu_t = num
                elif ("gpu temperature" in label or "gpu edge" in label) and gpu_t == 0:
                    gpu_t = num
                elif ("gpu core load" in label or "gpu utilization" in label) and gpu_u == 0:
                    gpu_u = num
                i += 1
    except Exception:
        pass
    return cpu_t, gpu_t, gpu_u


def read_hwinfo_shared_mem():
    cpu_t, gpu_t, gpu_u = 0, 0, 0
    try:
        mm = mmap.mmap(-1, 44, tagname=r"Global\HWiNFO_SENS_SM2", access=mmap.ACCESS_READ)
        header = mm.read(44)
        mm.close()
        sig, ver, rev, poll_time, off_sens, sz_sens, num_sens, off_read, sz_read, num_read = struct.unpack(
            "<4sIIqIIIIII", header
        )
        if sig != b"HWiS":
            return 0, 0, 0
        total_size = off_read + sz_read * num_read
        mm = mmap.mmap(-1, total_size, tagname=r"Global\HWiNFO_SENS_SM2", access=mmap.ACCESS_READ)
        mm.seek(off_read)
        for _ in range(num_read):
            chunk = mm.read(sz_read)
            if len(chunk) < 296:
                break
            r_type, sens_idx, r_id = struct.unpack_from("<III", chunk, 0)
            label_orig = chunk[12:140].split(b"\x00", 1)[0].decode("latin1", errors="ignore").lower()
            value = struct.unpack_from("<d", chunk, 284)[0]
            if r_type == 1:
                if ("cpu (tctl" in label_orig or "cpu package" in label_orig or "cpu die" in label_orig) and cpu_t == 0:
                    cpu_t = int(round(value))
                elif ("gpu temperature" in label_orig or "gpu thermal" in label_orig) and gpu_t == 0:
                    gpu_t = int(round(value))
            elif r_type == 7:
                if ("gpu core load" in label_orig or "gpu utilization" in label_orig) and gpu_u == 0:
                    gpu_u = int(round(value))
        mm.close()
    except Exception:
        pass
    return cpu_t, gpu_t, gpu_u


class _ADLSingleSensorData(ctypes.Structure):
    _fields_ = [("supported", ctypes.c_int), ("value", ctypes.c_int)]


class _ADLPMLogDataOutput(ctypes.Structure):
    _fields_ = [("size", ctypes.c_int), ("sensors", _ADLSingleSensorData * 256)]


class AmdAdlReader:
    """Zero-admin AMD RX (RDNA2/RDNA3) GPU temp & usage reader via built-in atiadlxx.dll."""
    PMLOG_TEMP_EDGE = 8
    PMLOG_GFX_ACTIVITY = 19  # ADL_PMLOG_INFO_ACTIVITY_GFX (14 is ADL_PMLOG_FAN_RPM)

    def __init__(self):
        self.ok = False
        self.ctx = ctypes.c_void_p()
        self.adapter_idx = 0
        try:
            self.dll = ctypes.WinDLL("atiadlxx.dll")
            ALLOC_FUNC = ctypes.CFUNCTYPE(ctypes.c_void_p, ctypes.c_int)
            msvcrt = ctypes.CDLL("msvcrt")
            msvcrt.malloc.restype = ctypes.c_void_p
            msvcrt.malloc.argtypes = [ctypes.c_size_t]
            self._alloc = ALLOC_FUNC(lambda size: msvcrt.malloc(size))

            self.dll.ADL2_Main_Control_Create.argtypes = [ALLOC_FUNC, ctypes.c_int, ctypes.POINTER(ctypes.c_void_p)]
            self.dll.ADL2_Main_Control_Create.restype = ctypes.c_int
            if self.dll.ADL2_Main_Control_Create(self._alloc, 1, ctypes.byref(self.ctx)) == 0:
                self._fn_pm = self.dll.ADL2_New_QueryPMLogData_Get
                self._fn_pm.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.POINTER(_ADLPMLogDataOutput)]
                self._fn_pm.restype = ctypes.c_int
                self.ok = True
        except Exception:
            self.ok = False

    def read(self):
        if not self.ok:
            return 0, 0
        try:
            out = _ADLPMLogDataOutput()
            out.size = ctypes.sizeof(out)
            if self._fn_pm(self.ctx, self.adapter_idx, ctypes.byref(out)) == 0:
                t = out.sensors[self.PMLOG_TEMP_EDGE].value if out.sensors[self.PMLOG_TEMP_EDGE].supported else 0
                raw_u = out.sensors[self.PMLOG_GFX_ACTIVITY].value if out.sensors[self.PMLOG_GFX_ACTIVITY].supported else 0
                u = raw_u if 0 <= raw_u <= 100 else 0
                return int(t), int(u)
        except Exception:
            pass
        return 0, 0


# ---------------------------------------------------------------------------
# Windows Now Playing + Direct Background Media Transport (winsdk)
# ---------------------------------------------------------------------------

async def _get_media_async():
    if not HAS_WINSDK:
        return "No Media", "", False
    try:
        mgr = await MediaManager.request_async()
        session = mgr.get_current_session()
        if not session:
            return "Nothing Playing", "Spotify / YouTube", False
        props = await session.try_get_media_properties_async()
        info = session.get_playback_info()
        title = (props.title or "Unknown Track").strip()
        artist = (props.artist or "").strip()
        playing = (info.playback_status == PlaybackStatus.PLAYING)
        return title, artist, playing
    except Exception:
        return "Nothing Playing", "", False


async def _control_media_async(action: str) -> bool:
    if not HAS_WINSDK:
        return False
    try:
        mgr = await MediaManager.request_async()
        session = mgr.get_current_session()
        if not session:
            return False
        if action == "play_pause":
            return bool(await session.try_toggle_play_pause_async())
        if action == "next":
            return bool(await session.try_skip_next_async())
        if action == "prev":
            return bool(await session.try_skip_previous_async())
    except Exception:
        return False
    return False


def get_now_playing():
    try:
        return asyncio.run(_get_media_async())
    except Exception:
        return "Nothing Playing", "", False


# ---------------------------------------------------------------------------
# Action Execution (Media, Volume, Hotkeys, Apps, URLs)
# ---------------------------------------------------------------------------

def trigger_media(action: str, log_fn=print):
    act = action.lower().strip()
    if act == "vol_up":
        v = volume_ctrl.step_percent(+4)
        log_fn(f"[Action] Volume UP -> {v}%")
    elif act == "vol_down":
        v = volume_ctrl.step_percent(-4)
        log_fn(f"[Action] Volume DOWN -> {v}%")
    elif act == "mute":
        volume_ctrl.toggle_mute()
        log_fn("[Action] Volume MUTE toggled")
    elif act in ("play_pause", "next", "prev"):
        ok = False
        try:
            ok = asyncio.run(_control_media_async(act))
        except Exception:
            ok = False
        if not ok:
            _send_vk_extended(VK_MEDIA_MAP[act])
        log_fn(f"[Action] Media {act.upper()} ({'GSMTC' if ok else 'VK'})")


def trigger_hotkey(keys: list, log_fn=print):
    resolved = []
    for name in keys:
        low = str(name).strip().lower()
        if not low:
            continue
        resolved.append(KEY_MAP.get(low, low))
    for k in resolved:
        keyboard.press(k)
    time.sleep(0.03)
    for k in reversed(resolved):
        keyboard.release(k)
    log_fn(f"[Action] Hotkey -> {'+'.join(keys)}")


def trigger_app(command: str, log_fn=print):
    try:
        subprocess.Popen(command, shell=True)
        log_fn(f"[Action] Launch App -> {command}")
    except Exception as e:
        log_fn(f"[Action Error] {e}")


def trigger_url(url: str, log_fn=print):
    try:
        webbrowser.open(url)
        log_fn(f"[Action] Open URL -> {url}")
    except Exception as e:
        log_fn(f"[Action Error] {e}")


def load_config() -> dict:
    with open(MACROS_PATH, "r", encoding="utf-8") as f:
        return json.load(f)


def save_config(cfg: dict):
    with open(MACROS_PATH, "w", encoding="utf-8") as f:
        json.dump(cfg, f, indent=2)


def execute_macro(config: dict, slot: int, log_fn=print):
    for m in config.get("macros", []):
        if int(m.get("slot", -1)) == slot:
            mtype = m.get("type", "").lower()
            if mtype == "media":
                trigger_media(m.get("action", ""), log_fn)
            elif mtype == "hotkey":
                keys = m.get("keys", [])
                if isinstance(keys, str):
                    keys = [k.strip() for k in keys.split("+") if k.strip()]
                trigger_hotkey(keys, log_fn)
            elif mtype == "app":
                trigger_app(m.get("command", ""), log_fn)
            elif mtype == "url":
                trigger_url(m.get("url", m.get("command", "")), log_fn)
            return
    log_fn(f"[Macro] Slot {slot} not configured")


# ---------------------------------------------------------------------------
# Reusable Background Serial Engine (used by both CLI & FFTP Desktop GUI!)
# ---------------------------------------------------------------------------

class MarcoEngine:
    def __init__(self, on_log=None, on_state=None):
        self.on_log = on_log or (lambda msg: print(msg, flush=True))
        self.on_state = on_state or (lambda st: None)
        self.stop_event = threading.Event()
        self.reconnect_event = threading.Event()
        self.sync_event = threading.Event()
        self.adl = AmdAdlReader()
        self.config = load_config()
        self._thread = None
        self.state = {
            "connected": False,
            "port": self.config.get("port", "COM10"),
            "cpu": 0, "ctmp": 0, "gpu": 0, "gtmp": 0,
            "ram": 0, "up": 0.0, "dn": 0.0, "vol": 0,
            "song": "Nothing Playing", "art": "", "play": False,
        }

    def start(self):
        self.stop_event.clear()
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()

    def stop(self):
        self.stop_event.set()
        if self._thread and self._thread.is_alive():
            self._thread.join(timeout=2.0)

    def request_sync(self, new_config: dict = None):
        if new_config is not None:
            self.config = new_config
            save_config(new_config)
        self.sync_event.set()

    def request_reconnect(self, port_name: str = None):
        if port_name:
            self.config["port"] = port_name
            save_config(self.config)
        self.reconnect_event.set()

    def _send_macros(self, ser):
        labels = [m.get("label", f"{i+1}: ---") for i, m in enumerate(self.config.get("macros", [])[:8])]
        pkt = json.dumps({"macros": labels}, separators=(",", ":")) + "\n"
        ser.write(pkt.encode("utf-8"))
        self.on_log(f"[Sync] Sent {len(labels)} macro labels to Marco.")

    def _run(self):
        self.on_log(f"[Init] Media={'winsdk OK' if HAS_WINSDK else 'fallback'} | Volume={'pycaw OK' if HAS_PYCAW else 'VK'} | GPU={'AMD ADL OK' if self.adl.ok else 'fallback'}")
        last_mtime = MACROS_PATH.stat().st_mtime if MACROS_PATH.exists() else 0
        prev_net = psutil.net_io_counters()
        prev_net_t = time.time()
        media_cache = ("Nothing Playing", "", False)
        last_media_poll = 0.0

        while not self.stop_event.is_set():
            self.reconnect_event.clear()
            port_name = self.config.get("port", "COM10")
            baud = int(self.config.get("baud", 115200))
            self.state["port"] = port_name
            ser = None

            try:
                self.on_log(f"[Serial] Connecting to Marco on {port_name} @ {baud}...")
                ser = serial.Serial(port_name, baud, timeout=0.05)
                ser.dtr = False
                ser.rts = False
                time.sleep(0.35)

                self.state["connected"] = True
                self.on_state(dict(self.state))
                self.on_log(f"[Serial] Connected to Marco on {port_name}!")
                self._send_macros(ser)

                last_send = 0.0
                while not self.stop_event.is_set() and not self.reconnect_event.is_set():
                    # Hot-reload macros.json if edited externally or via GUI
                    if self.sync_event.is_set():
                        self.sync_event.clear()
                        self.config = load_config()
                        last_mtime = MACROS_PATH.stat().st_mtime
                        self._send_macros(ser)
                    else:
                        try:
                            mt = MACROS_PATH.stat().st_mtime
                            if mt != last_mtime:
                                last_mtime = mt
                                self.config = load_config()
                                self._send_macros(ser)
                        except Exception:
                            pass

                    # Read incoming JSON commands from Marco
                    while ser.in_waiting:
                        raw = ser.readline().decode("utf-8", errors="ignore").strip()
                        if not raw:
                            continue
                        try:
                            msg = json.loads(raw)
                            if msg.get("event") == "MARCO_READY":
                                self._send_macros(ser)
                            elif msg.get("cmd") == "MACRO":
                                execute_macro(self.config, int(msg.get("slot", 0)), self.on_log)
                            elif msg.get("cmd") == "MEDIA":
                                trigger_media(str(msg.get("action", "")), self.on_log)
                            elif msg.get("cmd") == "SET_VOL":
                                pct = int(msg.get("vol", 50))
                                volume_ctrl.set_percent(pct)
                                self.state["vol"] = pct
                                self.on_log(f"[Knob] Master Volume -> {pct}%")
                                self.on_state(dict(self.state))
                        except json.JSONDecodeError:
                            pass

                    # Stream live Telemetry + Now Playing every 1.0s
                    now = time.time()
                    if now - last_send >= 1.0:
                        last_send = now
                        cpu_pct = int(round(psutil.cpu_percent(interval=None)))
                        ram_pct = int(round(psutil.virtual_memory().percent))

                        cur_net = psutil.net_io_counters()
                        dt = max(now - prev_net_t, 0.1)
                        up_mbps = round(((cur_net.bytes_sent - prev_net.bytes_sent) * 8.0) / (dt * 1_000_000.0), 1)
                        dn_mbps = round(((cur_net.bytes_recv - prev_net.bytes_recv) * 8.0) / (dt * 1_000_000.0), 1)
                        prev_net, prev_net_t = cur_net, now

                        cpu_t, gpu_t, gpu_u = read_hwinfo_shared_mem()
                        if cpu_t == 0 and gpu_t == 0:
                            cpu_t, gpu_t, gpu_u = read_hwinfo_registry()
                        if gpu_t == 0 or gpu_u == 0:
                            adl_t, adl_u = self.adl.read()
                            if gpu_t == 0:
                                gpu_t = adl_t
                            if gpu_u == 0:
                                gpu_u = adl_u

                        if now - last_media_poll >= 2.0:
                            last_media_poll = now
                            media_cache = get_now_playing()

                        vol_now = volume_ctrl.get_percent()

                        payload = {
                            "cpu": cpu_pct,
                            "ctmp": cpu_t,
                            "gpu": gpu_u,
                            "gtmp": gpu_t,
                            "ram": ram_pct,
                            "up": up_mbps,
                            "dn": dn_mbps,
                            "hr": time.localtime().tm_hour,
                            "song": media_cache[0][:36],
                            "art": media_cache[1][:40],
                            "play": media_cache[2],
                        }
                        ser.write((json.dumps(payload, separators=(",", ":")) + "\n").encode("utf-8"))

                        self.state.update({
                            "connected": True,
                            "cpu": cpu_pct, "ctmp": cpu_t,
                            "gpu": gpu_u, "gtmp": gpu_t,
                            "ram": ram_pct, "up": up_mbps, "dn": dn_mbps,
                            "vol": vol_now if vol_now >= 0 else self.state["vol"],
                            "song": media_cache[0], "art": media_cache[1], "play": media_cache[2],
                        })
                        self.on_state(dict(self.state))

                    time.sleep(0.02)

            except serial.SerialException as e:
                self.state["connected"] = False
                self.on_state(dict(self.state))
                self.on_log(f"[Serial] Disconnected ({e}). Retrying in 2s...")
            finally:
                if ser and ser.is_open:
                    try:
                        ser.close()
                    except Exception:
                        pass
                self.state["connected"] = False
                self.on_state(dict(self.state))

            if not self.stop_event.is_set() and not self.reconnect_event.is_set():
                self.stop_event.wait(2.0)


def main():
    print("=========================================")
    print("  MARCO PC COMPANION (CLI Mode)")
    print("=========================================")
    engine = MarcoEngine()
    engine.start()
    try:
        while True:
            time.sleep(0.5)
    except KeyboardInterrupt:
        print("\n[Marco Companion] Stopping...")
        engine.stop()


if __name__ == "__main__":
    main()
