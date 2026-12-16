import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowDown,
  ArrowUp,
  Check,
  Cloud,
  Cpu,
  Download,
  Eye,
  EyeOff,
  FolderOpen,
  Gamepad2,
  Info,
  Loader2,
  LogOut,
  Monitor,
  Moon,
  Palette,
  Power,
  Printer,
  Puzzle,
  RefreshCw,
  RotateCcw,
  Settings,
  SlidersHorizontal,
  Sparkles,
  Sun,
  Trash2,
  Type,
  Usb,
  Volume2,
  Wifi,
  X,
} from "lucide-react";
import type {
  BambuDevice,
  BambuLoginResult,
  BambuState,
  ConnectionMode,
  MarcoConfig,
  MarcoFonts,
  OtaProgressEvent,
  ThemeMode,
} from "../types";
import {
  ACCENT_PRESETS,
  BG_PRESETS,
  DEFAULT_ACCENT_COLOR,
  RGB_ACCENT_VALUE,
  UI_SCALE_PRESETS,
} from "../lib/theme";

interface SettingsModalProps {
  config: MarcoConfig;
  ports: string[];
  connected: boolean;
  appVersion: string;
  fwVer: string;
  otaProgress: OtaProgressEvent | null;
  otaStatusMsg: string | null;
  otaIsError: boolean;
  onStartOta: () => void;
  onCancelOta: () => void;
  autoStart: boolean;
  autoStartError: string | null;
  transport: "none" | "usb" | "wifi";
  wifiIp: string;
  wifiSsid: string;
  wifiRssi: number;
  wifiSsids: string[];
  wifiPaired: boolean;
  onPairWifi: (ssid: string, password: string) => Promise<string>;
  onRemoveWifi: (ssid: string) => Promise<void>;
  onUnpairWifi: () => Promise<void>;
  bambu: BambuState;
  pawnioInstalled: boolean;
  ytBridgeConnected: boolean;
  gpuTemp: number;
  installingPawnIo: boolean;
  onInstallPawnIo: () => void;
  initialTab?: "appearance" | "display" | "general" | "addons" | "about";
  onUpdateConfig: (next: MarcoConfig) => void;
  onToggleAutoStart: (enabled: boolean) => void;
  onRefreshPorts: () => void;
  onClose: () => void;
}

const TAB_META: Record<number, { name: string; desc: string }> = {
  0: { name: "Buddy", desc: "Animated chibi Desk Buddy & live face" },
  1: { name: "Macros", desc: "10 programmable shortcut tiles" },
  2: { name: "Telemetry", desc: "CPU, GPU, RAM & network speed" },
  3: { name: "Media", desc: "Now Playing & playback controls" },
  4: { name: "GIFs", desc: "Full-screen animated GIF gallery" },
};

const FONT_ZONES: { key: keyof MarcoFonts; label: string; desc: string; choices: string[] }[] = [
  { key: "tab",        label: "Top Tab Bar",       desc: "Buddy | Macros | Telemetry | Media", choices: ["Small", "Normal", "Bold"] },
  { key: "macro_tile", label: "Macro Deck Tiles",  desc: "10 programmable tile labels",        choices: ["Small", "Normal", "Bold"] },
  { key: "telemetry",  label: "Telemetry Numbers", desc: "CPU % / °C and GPU % / °C",          choices: ["Compact", "Normal", "Large Bold"] },
  { key: "media",      label: "Media Track Title", desc: "Now Playing 2-line video/song title",choices: ["Compact", "Normal", "Bold"] },
  { key: "status",     label: "Bottom Status Bar", desc: "Toast alerts & CPU/GPU quick glance",choices: ["Small", "Normal", "Bold"] },
];

export function SettingsModal({
  config,
  ports,
  connected,
  appVersion,
  fwVer,
  otaProgress,
  otaStatusMsg,
  otaIsError,
  onStartOta,
  onCancelOta,
  autoStart,
  autoStartError,
  transport,
  wifiIp,
  wifiSsid,
  wifiRssi,
  wifiSsids,
  wifiPaired,
  onPairWifi,
  onRemoveWifi,
  onUnpairWifi,
  bambu,
  pawnioInstalled,
  ytBridgeConnected,
  gpuTemp,
  installingPawnIo,
  onInstallPawnIo,
  initialTab = "appearance",
  onUpdateConfig,
  onToggleAutoStart,
  onRefreshPorts,
  onClose,
}: SettingsModalProps) {
  const [tab, setTab] = useState<"appearance" | "display" | "general" | "addons" | "about">(initialTab);
  const [ssidInput, setSsidInput] = useState("");
  const [passInput, setPassInput] = useState("");
  const [showPass, setShowPass] = useState(false);
  const [showBambuCode, setShowBambuCode] = useState(false);
  const [bambuManualToken, setBambuManualToken] = useState("");
  const [showManualToken, setShowManualToken] = useState(false);
  const [bambuAuthBusy, setBambuAuthBusy] = useState(false);
  const [bambuAuthMsg, setBambuAuthMsg] = useState<string | null>(null);
  const [bambuAuthErr, setBambuAuthErr] = useState(false);
  const [bambuDevices, setBambuDevices] = useState<BambuDevice[]>([]);
  const [wifiMsg, setWifiMsg] = useState<string | null>(null);
  const [wifiErr, setWifiErr] = useState(false);
  const [pairingBusy, setPairingBusy] = useState(false);
  const isRgb = config.accent_color === RGB_ACCENT_VALUE;

  const setThemeMode = (mode: ThemeMode) =>
    onUpdateConfig({ ...config, theme_mode: mode, bg_color: mode === "light" ? "" : (config.bg_color || "#0a0a0c") });

  const setFontZone = (key: keyof MarcoFonts, val: number) =>
    onUpdateConfig({ ...config, fonts: { ...config.fonts, [key]: val } });

  const scaleFillPct = ((config.ui_scale - 90) / (130 - 90)) * 100;

  const bambuMode: "cloud" | "lan" = config.bambu.mode === "lan" ? "lan" : "cloud";
  const bambuSignedIn = Boolean(config.bambu.cloud_token && config.bambu.cloud_uid);

  const bambuTokenExpiry = (() => {
    if (!bambuSignedIn) return null;
    let expSecs = config.bambu.cloud_token_exp || 0;
    if (!expSecs) {
      const tok = config.bambu.cloud_token?.trim();
      if (tok && tok.split(".").length >= 2) {
        try {
          const b64 = tok.split(".")[1].replace(/-/g, "+").replace(/_/g, "/");
          const padded = b64 + "=".repeat((4 - (b64.length % 4)) % 4);
          const payload = JSON.parse(atob(padded)) as { exp?: number };
          if (typeof payload.exp === "number" && Number.isFinite(payload.exp)) {
            expSecs = payload.exp;
          }
        } catch {
          // ignore opaque tokens
        }
      }
    }
    if (!expSecs) {
      return {
        text: "Token encrypted · Sign out & back in once to track expiry date",
        tone: "muted" as const,
      };
    }
    const expMs = expSecs * 1000;
    const diffMs = expMs - Date.now();
    const dateStr = new Date(expMs).toLocaleDateString(undefined, {
      month: "short",
      day: "numeric",
      year: "numeric",
    });
    if (diffMs <= 0) {
      return { text: `Session expired (${dateStr}) — please sign in again`, tone: "rose" as const };
    }
    const totalMins = Math.floor(diffMs / 60000);
    const days = Math.floor(totalMins / (60 * 24));
    const hours = Math.floor((totalMins % (60 * 24)) / 60);
    const mins = totalMins % 60;
    const countdown = days > 0 ? `${days}d ${hours}h` : hours > 0 ? `${hours}h ${mins}m` : `${mins}m`;
    return {
      text: `Session expires in ${countdown} (${dateStr}) · Encrypted`,
      tone: days < 7 ? ("amber" as const) : ("muted" as const),
    };
  })();

  const handleBambuWebLogin = async () => {
    setBambuAuthBusy(true);
    setBambuAuthMsg("Sign in using the Bambu Lab window that just opened...");
    setBambuAuthErr(false);
    try {
      const res = await invoke<BambuLoginResult>("bambu_cloud_web_login", {
        region: config.bambu.region || "us",
      });
      if (res.status === "ok" && res.config) {
        onUpdateConfig(res.config);
        setBambuDevices(res.devices || []);
        setBambuAuthMsg(res.message);
      }
    } catch (e) {
      setBambuAuthErr(true);
      setBambuAuthMsg(String(e));
    } finally {
      setBambuAuthBusy(false);
    }
  };

  const handleBambuTokenLogin = async () => {
    setBambuAuthBusy(true);
    setBambuAuthMsg(null);
    setBambuAuthErr(false);
    try {
      const res = await invoke<BambuLoginResult>("bambu_cloud_token_login", {
        token: bambuManualToken.trim(),
        region: config.bambu.region || "us",
      });
      if (res.status === "ok" && res.config) {
        onUpdateConfig(res.config);
        setBambuDevices(res.devices || []);
        setBambuManualToken("");
        setShowManualToken(false);
        setBambuAuthMsg(res.message);
      }
    } catch (e) {
      setBambuAuthErr(true);
      setBambuAuthMsg(String(e));
    } finally {
      setBambuAuthBusy(false);
    }
  };

  const handleBambuLogout = async () => {
    setBambuAuthBusy(true);
    setBambuAuthMsg(null);
    setBambuAuthErr(false);
    try {
      const next = await invoke<MarcoConfig>("bambu_cloud_logout");
      onUpdateConfig(next);
      setBambuDevices([]);
      setBambuAuthMsg("Signed out of Bambu Cloud.");
    } catch (e) {
      setBambuAuthErr(true);
      setBambuAuthMsg(String(e));
    } finally {
      setBambuAuthBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-xs p-4">
      <div className="w-full max-w-xl rounded-2xl border border-zinc-800 bg-zinc-900 shadow-2xl overflow-hidden flex flex-col max-h-[90vh]">
        {/* Header */}
        <div className="flex items-center justify-between px-5 py-4 border-b border-zinc-800">
          <div className="flex items-center gap-2.5">
            <Settings className="w-5 h-5 text-sky-400" />
            <h2 className="text-base font-semibold text-zinc-100">Settings</h2>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-zinc-400 hover:text-zinc-100 hover:bg-zinc-800 transition-colors cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Sub-tabs */}
        <div className="flex items-center gap-1 px-5 border-b border-zinc-800">
          <button
            onClick={() => setTab("appearance")}
            className={`flex items-center gap-2 px-3 py-2.5 text-sm font-medium border-b-2 transition-colors cursor-pointer ${
              tab === "appearance"
                ? "border-sky-500 text-sky-400"
                : "border-transparent text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Palette className="w-4 h-4" />
            Appearance
          </button>
          <button
            onClick={() => setTab("display")}
            className={`flex items-center gap-2 px-3 py-2.5 text-sm font-medium border-b-2 transition-colors cursor-pointer ${
              tab === "display"
                ? "border-sky-500 text-sky-400"
                : "border-transparent text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Monitor className="w-4 h-4" />
            Marco Display
          </button>
          <button
            onClick={() => setTab("general")}
            className={`flex items-center gap-1.5 px-3 py-2.5 text-xs font-semibold border-b-2 transition-colors cursor-pointer ${
              tab === "general"
                ? "border-sky-500 text-sky-400"
                : "border-transparent text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <SlidersHorizontal className="w-3.5 h-3.5" />
            General
          </button>
          <button
            onClick={() => setTab("addons")}
            className={`flex items-center gap-1.5 px-3 py-2.5 text-xs font-semibold border-b-2 transition-colors cursor-pointer ${
              tab === "addons"
                ? "border-sky-500 text-sky-400"
                : "border-transparent text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Puzzle className="w-3.5 h-3.5" />
            Add-ons
          </button>
          <button
            onClick={() => setTab("about")}
            className={`flex items-center gap-1.5 px-3 py-2.5 text-xs font-semibold border-b-2 transition-colors cursor-pointer ${
              tab === "about"
                ? "border-sky-500 text-sky-400"
                : "border-transparent text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Info className="w-3.5 h-3.5" />
            About
          </button>
        </div>

        {/* Body */}
        <div className="p-5 space-y-5 overflow-y-auto">
          {tab === "appearance" && (
            <>
              <div>
                <div className="text-sm font-semibold text-zinc-100">Theme</div>
                <div className="text-xs text-zinc-400 mt-0.5">
                  Syncs both this companion app and Marco&apos;s 3.5&quot; screen live.
                </div>
                <div className="grid grid-cols-2 gap-3 mt-3">
                  <button
                    onClick={() => setThemeMode("dark")}
                    className={`flex items-center gap-3 p-3.5 rounded-xl border text-left transition-all cursor-pointer ${
                      config.theme_mode === "dark"
                        ? "border-sky-500 bg-sky-500/10"
                        : "border-zinc-800 bg-zinc-950/60 hover:border-zinc-700"
                    }`}
                  >
                    <Moon className={`w-5 h-5 ${config.theme_mode === "dark" ? "text-sky-400" : "text-zinc-400"}`} />
                    <div>
                      <div className="text-sm font-medium text-zinc-100">Dark Mode</div>
                      <div className="text-xs text-zinc-400">Easy on the eyes</div>
                    </div>
                  </button>
                  <button
                    onClick={() => setThemeMode("light")}
                    className={`flex items-center gap-3 p-3.5 rounded-xl border text-left transition-all cursor-pointer ${
                      config.theme_mode === "light"
                        ? "border-sky-500 bg-sky-500/10"
                        : "border-zinc-800 bg-zinc-950/60 hover:border-zinc-700"
                    }`}
                  >
                    <Sun className={`w-5 h-5 ${config.theme_mode === "light" ? "text-sky-400" : "text-zinc-400"}`} />
                    <div>
                      <div className="text-sm font-medium text-zinc-100">Light Mode</div>
                      <div className="text-xs text-zinc-400">Bright &amp; high-contrast</div>
                    </div>
                  </button>
                </div>
              </div>

              {config.theme_mode === "dark" && (
                <div>
                  <div className="text-sm font-semibold text-zinc-100">Background Color</div>
                  <div className="text-xs text-zinc-400 mt-0.5">
                    Distinct neutral &amp; tinted dark surfaces synced to both PC &amp; Marco.
                  </div>
                  <div className="flex flex-wrap items-center gap-2 mt-2.5">
                    {BG_PRESETS.map((p) => {
                      const cur = (config.bg_color || "#0a0a0c").toLowerCase();
                      const active = cur === p.hex.toLowerCase();
                      return (
                        <button
                          key={p.name}
                          onClick={() => onUpdateConfig({ ...config, bg_color: p.hex })}
                          className={`flex items-center gap-2 px-3 py-1.5 rounded-lg border text-xs font-medium transition-colors cursor-pointer ${
                            active
                              ? "border-sky-500 bg-sky-500/15 text-sky-300"
                              : "border-zinc-800 bg-zinc-950/60 text-zinc-300 hover:border-zinc-700"
                          }`}
                        >
                          <span
                            className="w-4 h-4 rounded-full border border-zinc-400/60 shrink-0"
                            style={{ backgroundColor: p.swatch }}
                          />
                          {p.name}
                        </button>
                      );
                    })}
                    <label className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-zinc-800 bg-zinc-950/60 text-xs text-zinc-300 hover:border-zinc-700 cursor-pointer">
                      <input
                        type="color"
                        value={config.bg_color || "#0a0a0c"}
                        onChange={(e) => onUpdateConfig({ ...config, bg_color: e.target.value })}
                        className="w-4 h-4 bg-transparent border-0 cursor-pointer"
                      />
                      Custom
                    </label>
                  </div>
                </div>
              )}

              <div>
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-sm font-semibold text-zinc-100">Accent color</div>
                    <div className="text-xs text-zinc-400 mt-0.5">
                      Colors tabs, volume HUD, progress bars, and Marco&apos;s glowing eyes!
                    </div>
                  </div>
                  <button
                    onClick={() => onUpdateConfig({ ...config, accent_color: DEFAULT_ACCENT_COLOR })}
                    className="flex items-center gap-1 text-xs text-zinc-400 hover:text-zinc-200 cursor-pointer"
                  >
                    <RotateCcw className="w-3.5 h-3.5" /> Reset
                  </button>
                </div>

                <div className="flex flex-wrap items-center gap-2.5 mt-3">
                  {ACCENT_PRESETS.map((preset) => {
                    const active = !isRgb && config.accent_color.toLowerCase() === preset.hex.toLowerCase();
                    return (
                      <button
                        key={preset.name}
                        title={preset.name}
                        onClick={() => onUpdateConfig({ ...config, accent_color: preset.hex })}
                        className={`w-8 h-8 rounded-full flex items-center justify-center transition-transform cursor-pointer ${
                          active ? "ring-2 ring-white ring-offset-2 ring-offset-zinc-900 scale-105" : "hover:scale-105"
                        }`}
                        style={{ backgroundColor: preset.hex }}
                      >
                        {active && <Check className="w-4 h-4 text-zinc-950 stroke-[3]" />}
                      </button>
                    );
                  })}

                  <button
                    onClick={() =>
                      onUpdateConfig({
                        ...config,
                        accent_color: isRgb ? DEFAULT_ACCENT_COLOR : RGB_ACCENT_VALUE,
                      })
                    }
                    className={`flex items-center gap-2 px-3.5 py-1.5 rounded-full border text-xs font-semibold transition-colors cursor-pointer ${
                      isRgb
                        ? "border-sky-500 bg-sky-500/15 text-sky-300"
                        : "border-zinc-700 bg-zinc-950 text-zinc-300 hover:border-zinc-600"
                    }`}
                  >
                    <span className="w-3.5 h-2.5 rounded-xs bg-linear-to-r from-rose-500 via-emerald-400 to-sky-500" />
                    RGB
                  </button>
                </div>

                <button
                  onClick={() =>
                    onUpdateConfig({
                      ...config,
                      accent_color: isRgb ? DEFAULT_ACCENT_COLOR : RGB_ACCENT_VALUE,
                    })
                  }
                  className={`w-full mt-3 flex items-center justify-between p-3.5 rounded-xl border text-left transition-colors cursor-pointer ${
                    isRgb
                      ? "border-sky-500/60 bg-sky-500/10"
                      : "border-zinc-800 bg-zinc-950/60 hover:border-zinc-700"
                  }`}
                >
                  <div className="flex items-center gap-3">
                    <Sparkles className={`w-4 h-4 ${isRgb ? "text-sky-400" : "text-zinc-400"}`} />
                    <div>
                      <div className="text-sm font-medium text-zinc-100">RGB Rainbow Cycle</div>
                      <div className="text-xs text-zinc-400">
                        Vibrant full-saturation rainbow across both PC &amp; Marco!
                      </div>
                    </div>
                  </div>
                  <div
                    className={`w-5 h-5 rounded-md flex items-center justify-center border ${
                      isRgb ? "bg-sky-500 border-sky-500 text-zinc-950" : "border-zinc-600 bg-zinc-900"
                    }`}
                  >
                    {isRgb && <Check className="w-3.5 h-3.5 stroke-[3]" />}
                  </div>
                </button>
              </div>

              <div>
                <div className="flex items-center gap-2">
                  <Type className="w-4 h-4 text-sky-400" />
                  <span className="text-sm font-semibold text-zinc-100">Companion UI scale (PC App only)</span>
                  <span className="px-2 py-0.5 rounded-md bg-zinc-800 text-sky-400 text-xs font-semibold">
                    {config.ui_scale}%
                  </span>
                </div>
                <div className="mt-2.5 flex items-center gap-3">
                  <span className="text-xs text-zinc-500">90%</span>
                  <input
                    type="range"
                    min={90}
                    max={130}
                    value={config.ui_scale}
                    onChange={(e) => onUpdateConfig({ ...config, ui_scale: Number(e.target.value) })}
                    className="flex-1 marco-slider cursor-pointer"
                    style={{
                      background: `linear-gradient(to right, var(--color-sky-500) 0%, var(--color-sky-500) ${scaleFillPct}%, rgb(63 63 70) ${scaleFillPct}%, rgb(63 63 70) 100%)`,
                    }}
                  />
                  <span className="text-xs text-zinc-500">130%</span>
                </div>
                <div className="grid grid-cols-4 gap-2 mt-2.5">
                  {UI_SCALE_PRESETS.map((p) => {
                    const active = config.ui_scale === p.percent;
                    return (
                      <button
                        key={p.label}
                        onClick={() => onUpdateConfig({ ...config, ui_scale: p.percent })}
                        className={`p-2 rounded-xl border text-center transition-colors cursor-pointer ${
                          active
                            ? "border-sky-500 bg-sky-500/15 text-sky-300"
                            : "border-zinc-800 bg-zinc-950/60 text-zinc-300 hover:border-zinc-700"
                        }`}
                      >
                        <div className="text-xs font-medium">{p.label}</div>
                        <div className="text-[11px] text-zinc-500">{p.percent}%</div>
                      </button>
                    );
                  })}
                </div>
              </div>
            </>
          )}

          {/* FB-24 + v1.23: Marco 3.5" Screen Tab Order & Typography Customizer! */}
          {tab === "display" && (
            <div className="space-y-5">
              {/* Rearrangeable Tab Order */}
              <div className="space-y-2.5">
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-sm font-semibold text-zinc-100">Marco Tab Order</div>
                    <div className="text-xs text-zinc-400 mt-0.5">
                      Rearrange Marco&apos;s 5 tabs live (saved on ESP32). Dynamic <strong className="text-zinc-200">Print</strong> tab appears 2nd-to-last while printing.
                    </div>
                  </div>
                  <button
                    onClick={() => onUpdateConfig({ ...config, tab_order: [0, 1, 2, 3, 4] })}
                    className="flex items-center gap-1 text-xs text-zinc-400 hover:text-zinc-200 cursor-pointer shrink-0"
                  >
                    <RotateCcw className="w-3.5 h-3.5" /> Reset
                  </button>
                </div>

                <div className="space-y-1.5">
                  {(config.tab_order?.length === 5 ? config.tab_order : [0, 1, 2, 3, 4]).map((pageId, idx, arr) => {
                    const info = TAB_META[pageId] || { name: `Tab ${pageId}`, desc: "" };
                    const move = (dir: -1 | 1) => {
                      const target = idx + dir;
                      if (target < 0 || target >= arr.length) return;
                      const next = [...arr];
                      [next[idx], next[target]] = [next[target], next[idx]];
                      onUpdateConfig({ ...config, tab_order: next });
                    };
                    return (
                      <div
                        key={pageId}
                        className="px-3.5 py-2.5 rounded-xl border border-zinc-800 bg-zinc-950/60 flex items-center justify-between gap-3"
                      >
                        <div className="flex items-center gap-3 min-w-0">
                          <span className="w-5 h-5 rounded-md bg-sky-500/15 text-sky-400 text-[11px] font-bold flex items-center justify-center shrink-0">
                            {idx + 1}
                          </span>
                          <div className="min-w-0">
                            <div className="text-xs font-semibold text-zinc-100">{info.name}</div>
                            <div className="text-[11px] text-zinc-500 truncate">{info.desc}</div>
                          </div>
                        </div>
                        <div className="flex items-center gap-1 shrink-0">
                          <button
                            disabled={idx === 0}
                            onClick={() => move(-1)}
                            title="Move left / earlier"
                            className="p-1.5 rounded-lg border border-zinc-800 bg-zinc-900 hover:border-sky-500/50 hover:text-sky-300 disabled:opacity-30 text-zinc-400 transition-colors cursor-pointer"
                          >
                            <ArrowUp className="w-3.5 h-3.5" />
                          </button>
                          <button
                            disabled={idx === arr.length - 1}
                            onClick={() => move(1)}
                            title="Move right / later"
                            className="p-1.5 rounded-lg border border-zinc-800 bg-zinc-900 hover:border-sky-500/50 hover:text-sky-300 disabled:opacity-30 text-zinc-400 transition-colors cursor-pointer"
                          >
                            <ArrowDown className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>

              <div className="space-y-3 pt-2 border-t border-zinc-800/80">
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-sm font-semibold text-zinc-100">Marco 3.5&quot; Screen Typography</div>
                    <div className="text-xs text-zinc-400 mt-0.5">
                      Independently adjust font size &amp; boldness for each section on Marco&apos;s screen (live sync, zero re-flash!).
                    </div>
                  </div>
                  <button
                    onClick={() =>
                      onUpdateConfig({
                        ...config,
                        fonts: { tab: 1, macro_tile: 1, telemetry: 1, media: 1, status: 1 },
                      })
                    }
                    className="flex items-center gap-1 text-xs text-zinc-400 hover:text-zinc-200 cursor-pointer shrink-0"
                  >
                    <RotateCcw className="w-3.5 h-3.5" /> Reset
                  </button>
                </div>

                {FONT_ZONES.map((z) => {
                  const curVal = config.fonts?.[z.key] ?? 1;
                  return (
                    <div
                      key={z.key}
                      className="p-3.5 rounded-xl border border-zinc-800 bg-zinc-950/60 flex items-center justify-between gap-3"
                    >
                      <div>
                        <div className="text-xs font-semibold text-zinc-100">{z.label}</div>
                        <div className="text-[11px] text-zinc-500">{z.desc}</div>
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        {z.choices.map((label, idx) => {
                          const active = curVal === idx;
                          return (
                            <button
                              key={label}
                              onClick={() => setFontZone(z.key, idx)}
                              className={`px-2.5 py-1 rounded-lg border text-xs font-medium transition-colors cursor-pointer ${
                                active
                                  ? "border-sky-500 bg-sky-500/15 text-sky-300"
                                  : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                              }`}
                            >
                              {label}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {tab === "general" && (
            <>
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 space-y-2">
                <div className="flex items-center justify-between gap-4">
                  <div className="flex items-start gap-3">
                    <Power className="w-5 h-5 text-sky-400 mt-0.5" />
                    <div>
                      <div className="text-sm font-semibold text-zinc-100">Launch on Windows Startup</div>
                      <div className="text-xs text-zinc-400 mt-0.5">
                        Uses Windows Task Scheduler to start silently as Administrator in your System Tray (zero UAC popup on boot). Note: elevated tasks live in Task Scheduler rather than Task Manager&apos;s Startup tab.
                      </div>
                    </div>
                  </div>
                  <button
                    onClick={() => onToggleAutoStart(!autoStart)}
                    className={`w-11 h-6 rounded-full transition-colors p-0.5 cursor-pointer shrink-0 ${
                      autoStart ? "bg-sky-500" : "bg-zinc-700"
                    }`}
                  >
                    <div
                      className={`w-5 h-5 rounded-full bg-white transition-transform ${
                        autoStart ? "translate-x-5" : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>
                {autoStartError && (
                  <div className="text-xs text-rose-400 pl-8">{autoStartError}</div>
                )}
              </div>

              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 flex items-center justify-between gap-4">
                <div>
                  <div className="text-sm font-semibold text-zinc-100">Keep Running in System Tray on Close</div>
                  <div className="text-xs text-zinc-400 mt-0.5">
                    Closing this window keeps Marco <span className="text-emerald-400 font-medium">PC LIVE</span>. Right-click Tray → <strong>Quit</strong> to disconnect &amp; put Marco to sleep.
                  </div>
                </div>
                <button
                  onClick={() => onUpdateConfig({ ...config, minimize_to_tray: !config.minimize_to_tray })}
                  className={`w-11 h-6 rounded-full transition-colors p-0.5 cursor-pointer shrink-0 ${
                    config.minimize_to_tray ? "bg-sky-500" : "bg-zinc-700"
                  }`}
                >
                  <div
                    className={`w-5 h-5 rounded-full bg-white transition-transform ${
                      config.minimize_to_tray ? "translate-x-5" : "translate-x-0"
                    }`}
                  />
                </button>
              </div>

              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 flex items-center justify-between gap-4">
                <div className="flex items-start gap-3">
                  <Volume2 className="w-5 h-5 text-sky-400 mt-0.5" />
                  <div>
                    <div className="text-sm font-semibold text-zinc-100">Marco Buzzer Sound Effects</div>
                    <div className="text-xs text-zinc-400 mt-0.5">
                      Toggle Marco&apos;s tactile UI clicks &amp; chibi boop chirps on pin P4.
                    </div>
                  </div>
                </div>
                <button
                  onClick={() => onUpdateConfig({ ...config, buzzer_enabled: !config.buzzer_enabled })}
                  className={`w-11 h-6 rounded-full transition-colors p-0.5 cursor-pointer shrink-0 ${
                    config.buzzer_enabled ? "bg-sky-500" : "bg-zinc-700"
                  }`}
                >
                  <div
                    className={`w-5 h-5 rounded-full bg-white transition-transform ${
                      config.buzzer_enabled ? "translate-x-5" : "translate-x-0"
                    }`}
                  />
                </button>
              </div>

              {/* v1.3.0: Joystick orientation (synced to Marco firmware v1.16+, saved on the ESP32) */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 space-y-3">
                <div className="flex items-start gap-3">
                  <Gamepad2 className="w-5 h-5 text-sky-400 mt-0.5" />
                  <div>
                    <div className="text-sm font-semibold text-zinc-100">Joystick Direction</div>
                    <div className="text-xs text-zinc-400 mt-0.5">
                      Fix a rotated joystick. Changes apply on Marco instantly. Push the stick to test, and they stay saved even off-grid.
                    </div>
                  </div>
                </div>
                {(
                  [
                    { key: "swap_xy", label: "Swap Up/Down with Left/Right", hint: "Use if pushing LEFT moves up/down." },
                    { key: "invert_x", label: "Flip Left / Right", hint: "Use if LEFT goes to the next page." },
                    { key: "invert_y", label: "Flip Up / Down", hint: "Use if UP moves the macro highlight down." },
                  ] as const
                ).map(({ key, label, hint }) => {
                  const on = config.joystick[key];
                  return (
                    <div key={key} className="flex items-center justify-between gap-4 pl-8">
                      <div>
                        <div className="text-sm text-zinc-200">{label}</div>
                        <div className="text-xs text-zinc-500">{hint}</div>
                      </div>
                      <button
                        onClick={() =>
                          onUpdateConfig({ ...config, joystick: { ...config.joystick, [key]: !on } })
                        }
                        className={`w-11 h-6 rounded-full transition-colors p-0.5 cursor-pointer shrink-0 ${
                          on ? "bg-sky-500" : "bg-zinc-700"
                        }`}
                      >
                        <div
                          className={`w-5 h-5 rounded-full bg-white transition-transform ${
                            on ? "translate-x-5" : "translate-x-0"
                          }`}
                        />
                      </button>
                    </div>
                  );
                })}
              </div>

              {/* Silent YouTube Bridge Extension (Free Local Bundle) */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 space-y-3">
                <div className="flex items-center justify-between gap-3">
                  <div className="text-sm font-semibold text-zinc-100">
                    Silent Background YouTube Next / Prev (Free Extension)
                  </div>
                  <button
                    onClick={() => invoke("open_extension_folder").catch(console.error)}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-sky-500/40 bg-sky-500/15 hover:bg-sky-500/25 text-sky-300 text-xs font-semibold transition-colors cursor-pointer shrink-0"
                  >
                    <FolderOpen className="w-3.5 h-3.5" /> Open Extension Folder
                  </button>
                </div>
                <ol className="list-decimal list-inside space-y-1 text-xs text-zinc-400">
                  <li>Open <span className="font-mono text-zinc-200">vivaldi://extensions</span> (or <span className="font-mono text-zinc-200">chrome://extensions</span>).</li>
                  <li>Turn on <strong className="text-zinc-200">Developer mode</strong> (top right).</li>
                  <li>Click <strong className="text-zinc-200">Open Extension Folder</strong> above — Windows will highlight the <span className="font-mono text-zinc-200">youtube-bridge</span> folder.</li>
                  <li>Drag that <strong className="text-zinc-200">entire folder</strong> onto the Extensions page, then refresh YouTube once!</li>
                </ol>
              </div>

              {/* BUG-11: Optional browser-focus fallback */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 flex items-center justify-between gap-4">
                <div>
                  <div className="text-sm font-semibold text-zinc-100">Fallback: Brief Browser Focus for Standalone YouTube Next</div>
                  <div className="text-xs text-zinc-400 mt-0.5">
                    Leave OFF if using the Marco YouTube Bridge extension above (recommended for zero flashbang).
                  </div>
                </div>
                <button
                  onClick={() => onUpdateConfig({ ...config, youtube_focus_fallback: !config.youtube_focus_fallback })}
                  className={`w-11 h-6 rounded-full transition-colors p-0.5 cursor-pointer shrink-0 ${
                    config.youtube_focus_fallback ? "bg-sky-500" : "bg-zinc-700"
                  }`}
                >
                  <div
                    className={`w-5 h-5 rounded-full bg-white transition-transform ${
                      config.youtube_focus_fallback ? "translate-x-5" : "translate-x-0"
                    }`}
                  />
                </button>
              </div>

              {/* v1.4.0: Wireless Mode (Wi-Fi) & "Pair to This PC" (up to 8 saved 2.4 GHz networks) */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Wifi className="w-4 h-4 text-sky-400" />
                    <span className="text-sm font-semibold text-zinc-100">Wireless Mode &amp; Pair to This PC</span>
                    <span
                      className={`px-2 py-0.5 rounded-full text-[11px] font-bold ${
                        wifiPaired || config.wifi.paired
                          ? "bg-emerald-500/15 text-emerald-400"
                          : "bg-zinc-800 text-zinc-400"
                      }`}
                    >
                      {wifiPaired || config.wifi.paired ? "Paired" : "Not Paired"}
                    </span>
                  </div>
                  {(wifiPaired || config.wifi.paired) && (
                    <button
                      onClick={async () => {
                        setWifiMsg(null);
                        setWifiErr(false);
                        try {
                          await onUnpairWifi();
                          setWifiMsg("Unpaired Marco & cleared saved Wi-Fi networks.");
                        } catch (e) {
                          setWifiErr(true);
                          setWifiMsg(String(e));
                        }
                      }}
                      className="text-[11px] text-rose-400 hover:text-rose-300 font-medium cursor-pointer"
                    >
                      Unpair / Forget All
                    </button>
                  )}
                </div>

                <div className="text-xs text-zinc-400">
                  Run Marco completely cable-free over 2.4 GHz Wi-Fi (telemetry, macros, media, GIFs &amp; Wi-Fi OTA). Only this paired PC can connect.
                </div>

                {/* Connection Mode selector */}
                <div className="flex items-center justify-between gap-3">
                  <span className="text-xs font-medium text-zinc-300">Connection Mode</span>
                  <div className="flex items-center gap-1">
                    {(
                      [
                        { id: "auto", label: "Auto (USB → Wi-Fi)" },
                        { id: "usb", label: "USB Only" },
                        { id: "wifi", label: "Wi-Fi Only" },
                      ] as { id: ConnectionMode; label: string }[]
                    ).map((m) => {
                      const active = (config.wifi?.connection_mode || "auto") === m.id;
                      return (
                        <button
                          key={m.id}
                          onClick={() =>
                            onUpdateConfig({
                              ...config,
                              wifi: { ...config.wifi, connection_mode: m.id },
                            })
                          }
                          className={`px-2.5 py-1 rounded-lg border text-[11px] font-medium transition-colors cursor-pointer ${
                            active
                              ? "border-sky-500 bg-sky-500/15 text-sky-300"
                              : "border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                          }`}
                        >
                          {m.label}
                        </button>
                      );
                    })}
                  </div>
                </div>

                {/* Live Wi-Fi status strip */}
                {(wifiIp || config.wifi.device_ip || wifiSsid) && (
                  <div className="flex flex-wrap items-center gap-x-4 gap-y-1 px-3 py-2 rounded-lg bg-zinc-900/90 border border-zinc-800/80 text-[11px] text-zinc-300 font-mono">
                    <span>Link: <strong className={transport === "wifi" ? "text-emerald-400" : "text-sky-400"}>{transport.toUpperCase()}</strong></span>
                    {wifiSsid && <span>SSID: <strong>{wifiSsid}</strong></span>}
                    {(wifiIp || config.wifi.device_ip) && <span>IP: <strong>{wifiIp || config.wifi.device_ip}</strong></span>}
                    {wifiRssi !== 0 && <span>Signal: <strong>{wifiRssi} dBm</strong></span>}
                  </div>
                )}

                {/* Add / Pair 2.4 GHz Wi-Fi Form */}
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                  <input
                    value={ssidInput}
                    onChange={(e) => setSsidInput(e.target.value)}
                    placeholder="2.4 GHz Wi-Fi Name (SSID)"
                    className="px-3 py-1.5 rounded-lg border border-zinc-800 bg-zinc-900 text-xs text-zinc-100 focus:outline-none focus:border-sky-500"
                  />
                  <div className="relative flex items-center">
                    <input
                      type={showPass ? "text" : "password"}
                      value={passInput}
                      onChange={(e) => setPassInput(e.target.value)}
                      placeholder="Wi-Fi Password"
                      className="w-full pl-3 pr-8 py-1.5 rounded-lg border border-zinc-800 bg-zinc-900 text-xs text-zinc-100 focus:outline-none focus:border-sky-500"
                    />
                    <button
                      type="button"
                      onClick={() => setShowPass((v) => !v)}
                      className="absolute right-2 text-zinc-400 hover:text-zinc-200 cursor-pointer"
                    >
                      {showPass ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                    </button>
                  </div>
                </div>

                <div className="flex items-center justify-between gap-2">
                  <span className="text-[11px] text-zinc-500">
                    Saves up to 8 networks on Marco (plug USB once for brand-new Wi-Fi).
                  </span>
                  <button
                    disabled={!connected || pairingBusy || !ssidInput.trim()}
                    onClick={async () => {
                      setPairingBusy(true);
                      setWifiMsg(null);
                      setWifiErr(false);
                      try {
                        const msg = await onPairWifi(ssidInput.trim(), passInput);
                        setWifiMsg(msg);
                        setSsidInput("");
                        setPassInput("");
                      } catch (e) {
                        setWifiErr(true);
                        setWifiMsg(String(e));
                      } finally {
                        setPairingBusy(false);
                      }
                    }}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 disabled:opacity-50 text-zinc-950 text-xs font-bold transition-colors cursor-pointer shrink-0"
                  >
                    {pairingBusy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Wifi className="w-3.5 h-3.5" />}
                    {wifiPaired || config.wifi.paired ? "Add Wi-Fi Network" : "Pair to This PC"}
                  </button>
                </div>

                {wifiMsg && (
                  <div className={`text-xs ${wifiErr ? "text-rose-400" : "text-sky-400"}`}>{wifiMsg}</div>
                )}

                {/* Saved Wi-Fi Networks on Marco */}
                {wifiSsids.length > 0 && (
                  <div className="space-y-1.5 pt-1 border-t border-zinc-800/80">
                    <div className="text-[11px] font-medium text-zinc-400">
                      Saved Networks on Marco ({wifiSsids.length}/8)
                    </div>
                    <div className="flex flex-wrap gap-1.5">
                      {wifiSsids.map((s) => (
                        <span
                          key={s}
                          className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg border border-zinc-800 bg-zinc-900 text-xs text-zinc-200"
                        >
                          <Wifi className={`w-3 h-3 ${s === wifiSsid ? "text-emerald-400" : "text-zinc-500"}`} />
                          {s}
                          <button
                            onClick={() => onRemoveWifi(s)}
                            title={`Remove ${s}`}
                            className="text-zinc-500 hover:text-rose-400 cursor-pointer"
                          >
                            <Trash2 className="w-3 h-3" />
                          </button>
                        </span>
                      ))}
                    </div>
                  </div>
                )}
              </div>

              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 space-y-2.5">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <Usb className="w-4 h-4 text-sky-400" />
                    <span className="text-sm font-semibold text-zinc-100">Marco USB Serial Port</span>
                  </div>
                  <button
                    onClick={onRefreshPorts}
                    className="flex items-center gap-1.5 text-xs text-zinc-400 hover:text-zinc-200 cursor-pointer"
                  >
                    <RefreshCw className="w-3.5 h-3.5" /> Refresh Ports
                  </button>
                </div>
                <select
                  value={config.port}
                  onChange={(e) => onUpdateConfig({ ...config, port: e.target.value })}
                  className="w-full px-3 py-2 rounded-lg border border-zinc-700 bg-zinc-900 text-sm text-zinc-100 focus:outline-none focus:border-sky-500"
                >
                  {Array.from(new Set([config.port, ...ports])).map((p) => (
                    <option key={p} value={p}>
                      {p}
                    </option>
                  ))}
                </select>
              </div>

              {/* Hands-Free USB Serial OTA Firmware Updater (Zero BOOT+RST!) */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 space-y-3">
                <div className="flex items-center justify-between gap-3">
                  <div className="flex items-start gap-3">
                    <Cpu className="w-5 h-5 text-sky-400 mt-0.5 shrink-0" />
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-sm font-semibold text-zinc-100">Marco Firmware Update (USB / Wi-Fi OTA)</span>
                        {fwVer && (
                          <span className="px-2 py-0.5 rounded-full text-[11px] font-mono font-bold bg-sky-500/15 text-sky-300">
                            {fwVer}
                          </span>
                        )}
                      </div>
                      <div className="text-xs text-zinc-400 mt-0.5">
                        Flash a new <span className="font-mono text-zinc-300">marco_v1.ino.bin</span> directly over USB with zero BOOT/RST button presses!
                      </div>
                    </div>
                  </div>
                  <button
                    onClick={onStartOta}
                    disabled={!connected || Boolean(otaProgress && !otaProgress.done)}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 disabled:opacity-50 text-zinc-950 text-xs font-bold transition-colors cursor-pointer shrink-0"
                  >
                    {otaProgress && !otaProgress.done ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" /> {otaProgress.pct}%
                      </>
                    ) : (
                      <>
                        <Download className="w-3.5 h-3.5" /> Flash .bin
                      </>
                    )}
                  </button>
                </div>

                {otaProgress && (
                  <div className="p-3 rounded-lg border border-sky-500/40 bg-sky-500/10 space-y-2">
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <span className="font-medium text-sky-200 truncate">
                        {otaProgress.status || `Flashing ${otaProgress.name}...`}
                      </span>
                      <div className="flex items-center gap-2 shrink-0">
                        <span className="font-mono font-bold text-sky-300">{otaProgress.pct}%</span>
                        {!otaProgress.done && (
                          <button
                            onClick={onCancelOta}
                            className="px-2 py-0.5 rounded bg-red-500/20 hover:bg-red-500/35 text-red-300 font-semibold cursor-pointer"
                          >
                            Cancel
                          </button>
                        )}
                      </div>
                    </div>
                    <div className="h-2 rounded-full bg-zinc-950 overflow-hidden">
                      <div
                        className="h-full bg-sky-500 transition-all"
                        style={{ width: `${otaProgress.pct}%` }}
                      />
                    </div>
                  </div>
                )}

                {otaStatusMsg && (
                  <div
                    className={`text-xs px-3 py-2 rounded-lg border ${
                      otaIsError
                        ? "border-red-500/35 bg-red-500/10 text-red-300"
                        : "border-emerald-500/35 bg-emerald-500/10 text-emerald-300"
                    }`}
                  >
                    {otaStatusMsg}
                  </div>
                )}
              </div>
            </>
          )}

          {tab === "addons" && (
            <div className="space-y-3">
              <div>
                <div className="text-sm font-semibold text-zinc-100">Installed Drivers &amp; Extensions</div>
                <div className="text-xs text-zinc-400 mt-0.5">
                  Optional helpers that power standalone CPU temperature &amp; silent background YouTube controls.
                </div>
              </div>

              {/* Bambu Lab A1 Local LAN Print Monitor (Dynamic Print Tab on Marco) */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 space-y-3">
                <div className="flex items-center justify-between gap-3">
                  <div className="flex items-start gap-3">
                    <Printer className="w-5 h-5 text-sky-400 mt-0.5 shrink-0" />
                    <div>
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-sm font-semibold text-zinc-100">Bambu Lab A1 Print Monitor</span>
                        <span
                          className={`px-2 py-0.5 rounded-full text-[11px] font-bold ${
                            bambu.active
                              ? "bg-emerald-500/15 text-emerald-400"
                              : bambu.connected
                                ? "bg-emerald-500/15 text-emerald-400"
                                : config.bambu.enabled
                                  ? "bg-amber-500/15 text-amber-400"
                                  : "bg-zinc-800 text-zinc-400"
                          }`}
                        >
                          {bambu.active
                            ? `${bambu.state} · ${bambu.pct}%`
                            : bambu.connected
                              ? "Connected (Idle)"
                              : config.bambu.enabled
                                ? "Connecting..."
                                : "Disabled"}
                        </span>
                      </div>
                      <div className="text-xs text-zinc-400 mt-0.5">
                        Shows a dynamic <strong className="text-zinc-200">Print</strong> tab on Marco only while a print is running (works even when Bambu Studio is closed).
                      </div>
                    </div>
                  </div>
                  <button
                    onClick={() =>
                      onUpdateConfig({
                        ...config,
                        bambu: { ...config.bambu, enabled: !config.bambu.enabled },
                      })
                    }
                    className={`w-11 h-6 rounded-full transition-colors p-0.5 cursor-pointer shrink-0 ${
                      config.bambu.enabled ? "bg-sky-500" : "bg-zinc-700"
                    }`}
                  >
                    <div
                      className={`w-5 h-5 rounded-full bg-white transition-transform ${
                        config.bambu.enabled ? "translate-x-5" : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>

                {/* Mode Switcher: Cloud (keeps Bambu Handy working) vs Local LAN */}
                <div className="flex items-center justify-between gap-2">
                  <div className="inline-flex rounded-lg border border-zinc-800 bg-zinc-900 p-0.5 text-[11px] font-medium">
                    <button
                      type="button"
                      onClick={() =>
                        onUpdateConfig({ ...config, bambu: { ...config.bambu, mode: "cloud" } })
                      }
                      className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md transition-colors cursor-pointer ${
                        bambuMode === "cloud"
                          ? "bg-sky-500/20 text-sky-300"
                          : "text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      <Cloud className="w-3 h-3" />
                      Bambu Cloud
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        onUpdateConfig({ ...config, bambu: { ...config.bambu, mode: "lan" } })
                      }
                      className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md transition-colors cursor-pointer ${
                        bambuMode === "lan"
                          ? "bg-sky-500/20 text-sky-300"
                          : "text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      <Wifi className="w-3 h-3" />
                      Local LAN
                    </button>
                  </div>

                  {bambuMode === "cloud" && !bambuSignedIn && (
                    <select
                      value={config.bambu.region || "us"}
                      onChange={(e) =>
                        onUpdateConfig({
                          ...config,
                          bambu: { ...config.bambu, region: e.target.value === "cn" ? "cn" : "us" },
                        })
                      }
                      className="px-2 py-1 rounded-lg border border-zinc-800 bg-zinc-900 text-[11px] text-zinc-300 focus:outline-none focus:border-sky-500"
                    >
                      <option value="us">Global / US</option>
                      <option value="cn">China (CN)</option>
                    </select>
                  )}
                </div>

                {bambuMode === "cloud" ? (
                  bambuSignedIn ? (
                    <div className="space-y-2">
                      <div className="flex items-center justify-between gap-2 px-3 py-2 rounded-lg border border-zinc-800 bg-zinc-900/70">
                        <div className="min-w-0">
                          <div className="text-xs font-medium text-zinc-100 truncate">
                            {config.bambu.device_name || "Bambu Lab Printer"}{" "}
                            <span className="font-mono text-[11px] text-zinc-400">
                              ({config.bambu.serial || "No printer"})
                            </span>
                          </div>
                          <div className="text-[11px] text-zinc-400 truncate">
                            Signed in as {config.bambu.cloud_email || `u_${config.bambu.cloud_uid}`}
                          </div>
                          {bambuTokenExpiry && (
                            <div
                              className={`text-[11px] mt-0.5 ${
                                bambuTokenExpiry.tone === "rose"
                                  ? "text-rose-400"
                                  : bambuTokenExpiry.tone === "amber"
                                    ? "text-amber-400"
                                    : "text-zinc-500"
                              }`}
                            >
                              {bambuTokenExpiry.text}
                            </div>
                          )}
                        </div>
                        <button
                          type="button"
                          disabled={bambuAuthBusy}
                          onClick={handleBambuLogout}
                          className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-zinc-700 bg-zinc-800 hover:bg-zinc-700 text-xs text-zinc-200 cursor-pointer shrink-0 disabled:opacity-50"
                        >
                          <LogOut className="w-3.5 h-3.5" />
                          Sign Out
                        </button>
                      </div>

                      {bambuDevices.length > 1 && (
                        <select
                          value={config.bambu.serial}
                          onChange={(e) => {
                            const dev = bambuDevices.find((d) => d.dev_id === e.target.value);
                            onUpdateConfig({
                              ...config,
                              bambu: {
                                ...config.bambu,
                                serial: e.target.value,
                                device_name: dev?.name || config.bambu.device_name,
                              },
                            });
                          }}
                          className="w-full px-3 py-1.5 rounded-lg border border-zinc-800 bg-zinc-900 text-xs text-zinc-100 focus:outline-none focus:border-sky-500"
                        >
                          {bambuDevices.map((d) => (
                            <option key={d.dev_id} value={d.dev_id}>
                              {d.name} ({d.dev_id}){d.online ? " · Online" : ""}
                            </option>
                          ))}
                        </select>
                      )}

                      <div className="text-[11px] text-zinc-500">
                        Uses Bambu Cloud read-only telemetry — Bambu Handy &amp; Bambu Studio keep working normally.
                      </div>
                    </div>
                  ) : (
                    <div className="space-y-2">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <button
                          type="button"
                          disabled={bambuAuthBusy}
                          onClick={handleBambuWebLogin}
                          className="inline-flex items-center gap-2 px-3.5 py-2 rounded-lg bg-sky-500 hover:bg-sky-400 text-xs font-semibold text-zinc-950 cursor-pointer disabled:opacity-50"
                        >
                          {bambuAuthBusy ? (
                            <Loader2 className="w-3.5 h-3.5 animate-spin" />
                          ) : (
                            <Cloud className="w-3.5 h-3.5" />
                          )}
                          {bambuAuthBusy ? "Waiting for Bambu Lab sign-in..." : "Sign in with Bambu Lab"}
                        </button>
                        <button
                          type="button"
                          onClick={() => setShowManualToken((v) => !v)}
                          className="text-[11px] text-zinc-400 hover:text-zinc-200 underline cursor-pointer"
                        >
                          {showManualToken ? "Hide manual token" : "Or paste token"}
                        </button>
                      </div>

                      <div className="text-[11px] text-zinc-500">
                        Opens the official Bambu Lab sign-in page (supports Google, Apple, Email &amp; Captcha). Keeps Bambu Handy working normally.
                      </div>

                      {showManualToken && (
                        <div className="flex items-center gap-2 pt-1">
                          <input
                            type="password"
                            value={bambuManualToken}
                            onChange={(e) => setBambuManualToken(e.target.value)}
                            placeholder="Paste `token` cookie from bambulab.com"
                            className="flex-1 px-3 py-1.5 rounded-lg border border-zinc-800 bg-zinc-900 text-xs font-mono text-zinc-100 focus:outline-none focus:border-sky-500"
                          />
                          <button
                            type="button"
                            disabled={bambuAuthBusy || bambuManualToken.trim().length < 20}
                            onClick={handleBambuTokenLogin}
                            className="px-3 py-1.5 rounded-lg bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 text-xs text-zinc-100 cursor-pointer disabled:opacity-50"
                          >
                            Connect
                          </button>
                        </div>
                      )}
                    </div>
                  )
                ) : (
                  <>
                    <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                      <input
                        value={config.bambu.ip}
                        onChange={(e) =>
                          onUpdateConfig({ ...config, bambu: { ...config.bambu, ip: e.target.value } })
                        }
                        placeholder="Printer IP (e.g. 192.168.1.50)"
                        className="px-3 py-1.5 rounded-lg border border-zinc-800 bg-zinc-900 text-xs font-mono text-zinc-100 focus:outline-none focus:border-sky-500"
                      />
                      <input
                        value={config.bambu.serial}
                        onChange={(e) =>
                          onUpdateConfig({ ...config, bambu: { ...config.bambu, serial: e.target.value } })
                        }
                        placeholder="Serial Number"
                        className="px-3 py-1.5 rounded-lg border border-zinc-800 bg-zinc-900 text-xs font-mono text-zinc-100 focus:outline-none focus:border-sky-500"
                      />
                      <div className="relative flex items-center">
                        <input
                          type={showBambuCode ? "text" : "password"}
                          value={config.bambu.access_code}
                          onChange={(e) =>
                            onUpdateConfig({
                              ...config,
                              bambu: { ...config.bambu, access_code: e.target.value },
                            })
                          }
                          placeholder="LAN Access Code"
                          className="w-full pl-3 pr-8 py-1.5 rounded-lg border border-zinc-800 bg-zinc-900 text-xs font-mono text-zinc-100 focus:outline-none focus:border-sky-500"
                        />
                        <button
                          type="button"
                          onClick={() => setShowBambuCode((v) => !v)}
                          className="absolute right-2 text-zinc-400 hover:text-zinc-200 cursor-pointer"
                        >
                          {showBambuCode ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                        </button>
                      </div>
                    </div>

                    <div className="text-[11px] text-zinc-500">
                      Requires LAN Only Mode on A1 screen (note: LAN Only Mode disables Bambu Handy).
                    </div>
                  </>
                )}

                {bambuAuthMsg && (
                  <div
                    className={`text-xs ${
                      bambuAuthMsg === "Sign-in cancelled."
                        ? "text-zinc-400"
                        : bambuAuthErr
                          ? "text-rose-400"
                          : "text-emerald-400"
                    }`}
                  >
                    {bambuAuthMsg}
                  </div>
                )}

                {bambu.error && config.bambu.enabled && (
                  <div className="text-xs text-rose-400 font-mono truncate">{bambu.error}</div>
                )}
              </div>

              {/* PawnIO Sensor Driver */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 flex items-center justify-between gap-4">
                <div className="flex items-start gap-3">
                  <Cpu className="w-5 h-5 text-sky-400 mt-0.5 shrink-0" />
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-semibold text-zinc-100">PawnIO CPU Sensor Driver</span>
                      <span
                        className={`px-2 py-0.5 rounded-full text-[11px] font-bold ${
                          pawnioInstalled
                            ? "bg-emerald-500/15 text-emerald-400"
                            : "bg-amber-500/15 text-amber-400"
                        }`}
                      >
                        {pawnioInstalled ? "Installed" : "Not Installed"}
                      </span>
                    </div>
                    <div className="text-xs text-zinc-400 mt-0.5">
                      Official Microsoft-signed driver powering standalone Ryzen/Intel CPU °C.
                    </div>
                  </div>
                </div>
                {!pawnioInstalled && (
                  <button
                    onClick={onInstallPawnIo}
                    disabled={installingPawnIo}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-sky-500/40 bg-sky-500/15 hover:bg-sky-500/25 text-sky-300 text-xs font-semibold cursor-pointer shrink-0"
                  >
                    {installingPawnIo ? (
                      <><Loader2 className="w-3.5 h-3.5 animate-spin" /> Installing...</>
                    ) : (
                      <><Download className="w-3.5 h-3.5" /> Install</>
                    )}
                  </button>
                )}
              </div>

              {/* Marco YouTube Bridge Extension */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 space-y-3">
                <div className="flex items-center justify-between gap-3">
                  <div className="flex items-start gap-3">
                    <Puzzle className="w-5 h-5 text-sky-400 mt-0.5 shrink-0" />
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="text-sm font-semibold text-zinc-100">Marco YouTube Bridge Extension</span>
                        <span
                          className={`px-2 py-0.5 rounded-full text-[11px] font-bold ${
                            ytBridgeConnected
                              ? "bg-emerald-500/15 text-emerald-400"
                              : "bg-amber-500/15 text-amber-400"
                          }`}
                        >
                          {ytBridgeConnected ? "Connected" : "Not Connected"}
                        </span>
                      </div>
                      <div className="text-xs text-zinc-400 mt-0.5">
                        Direct localhost bridge (<span className="font-mono text-zinc-300">127.0.0.1:47291</span>) for 100% silent background YouTube Next/Prev on unfocused tabs!
                      </div>
                    </div>
                  </div>
                  <button
                    onClick={() => invoke("open_extension_folder").catch(console.error)}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-sky-500/40 bg-sky-500/15 hover:bg-sky-500/25 text-sky-300 text-xs font-semibold cursor-pointer shrink-0"
                  >
                    <FolderOpen className="w-3.5 h-3.5" /> Open Folder
                  </button>
                </div>
                {!ytBridgeConnected && (
                  <ol className="list-decimal list-inside space-y-1 text-xs text-zinc-400 pl-8">
                    <li>Open <span className="font-mono text-zinc-200">vivaldi://extensions</span> (or <span className="font-mono text-zinc-200">chrome://extensions</span>).</li>
                    <li>Turn on <strong className="text-zinc-200">Developer mode</strong> (top right).</li>
                    <li>Click <strong className="text-zinc-200">Open Folder</strong> above — Windows highlights <span className="font-mono text-zinc-200">youtube-bridge</span>.</li>
                    <li>Drag that entire folder onto the Extensions page (or click <em>Reload ↻</em> if already loaded to upgrade to v1.2.0!).</li>
                  </ol>
                )}
              </div>

              {/* AMD GPU Driver */}
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 flex items-center justify-between gap-4">
                <div className="flex items-start gap-3">
                  <Monitor className="w-5 h-5 text-sky-400 mt-0.5 shrink-0" />
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-semibold text-zinc-100">AMD Adrenalin GPU Telemetry</span>
                      <span
                        className={`px-2 py-0.5 rounded-full text-[11px] font-bold ${
                          gpuTemp > 0
                            ? "bg-emerald-500/15 text-emerald-400"
                            : "bg-zinc-800 text-zinc-400"
                        }`}
                      >
                        {gpuTemp > 0 ? "Active" : "Standby"}
                      </span>
                    </div>
                    <div className="text-xs text-zinc-400 mt-0.5">
                      Native zero-overhead AMD RX 6650 XT temperature (`atiadlxx.dll`) + Windows PDH utilization.
                    </div>
                  </div>
                </div>
              </div>
            </div>
          )}

          {tab === "about" && (
            <div className="space-y-4">
              <div className="p-4 rounded-xl border border-zinc-800 bg-zinc-950/60 flex items-center gap-4">
                <img
                  src="/avatar.png"
                  alt="Marco Companion"
                  className="w-14 h-14 rounded-2xl border border-zinc-700 object-cover bg-zinc-800 shrink-0"
                />
                <div>
                  <div className="text-base font-bold text-zinc-100">Marco Companion</div>
                  <div className="text-xs text-zinc-400 mt-0.5">
                    Desktop companion for Marco — DIY ESP32 3.5&quot; Smart Deck &amp; Desk Buddy
                  </div>
                </div>
              </div>

              <div className="rounded-xl border border-zinc-800 bg-zinc-950/60 divide-y divide-zinc-800/80 text-xs">
                <div className="flex items-center justify-between px-4 py-3">
                  <span className="text-zinc-400">Companion App Version</span>
                  <span className="font-mono font-semibold text-sky-400">
                    {appVersion ? `v${appVersion}` : "—"}
                  </span>
                </div>
                <div className="flex items-center justify-between px-4 py-3">
                  <span className="text-zinc-400">Marco Firmware Version</span>
                  <span className="font-mono font-semibold text-zinc-200">
                    {fwVer || "Not connected"}
                  </span>
                </div>
                <div className="flex items-center justify-between px-4 py-3">
                  <span className="text-zinc-400">Active Connection</span>
                  <span className="font-mono text-zinc-200">
                    {connected
                      ? transport === "wifi"
                        ? `Wi-Fi (${wifiIp || "Connected"})`
                        : `USB (${config.port})`
                      : "Offline"}
                  </span>
                </div>
                <div className="flex items-center justify-between px-4 py-3">
                  <span className="text-zinc-400">Author</span>
                  <span className="text-zinc-200 font-medium">Lorenz302</span>
                </div>
                <div className="flex items-center justify-between px-4 py-3">
                  <span className="text-zinc-400">Repository</span>
                  <span className="font-mono text-zinc-300">github.com/Lorenz302/Marco-Companion</span>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between px-5 py-3.5 border-t border-zinc-800 bg-zinc-950/40">
          <span className="text-xs text-zinc-500">Changes save &amp; sync automatically to Marco.</span>
          <button
            onClick={onClose}
            className="px-4 py-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 text-zinc-950 text-sm font-semibold transition-colors cursor-pointer"
          >
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
