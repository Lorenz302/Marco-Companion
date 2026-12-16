export type ThemeMode = "dark" | "light";
export type MacroKind = "hotkey" | "app" | "url" | "media";

export interface MacroSlot {
  slot: number;
  label: string;
  kind: MacroKind;
  value: string;
}

export interface MarcoFonts {
  tab: number;        // 0=Small, 1=Normal, 2=Bold
  macro_tile: number; // 0=Small, 1=Normal, 2=Bold
  telemetry: number;  // 0=Small, 1=Normal, 2=Large Bold
  media: number;      // 0=Small, 1=Normal, 2=Bold
  status: number;     // 0=Small, 1=Normal, 2=Bold
}

export interface InstalledApp {
  name: string;
  path: string;
}

export interface JoystickCfg {
  swap_xy: boolean;  // swap X/Y axes first
  invert_x: boolean; // then flip left/right
  invert_y: boolean; // then flip up/down
}

export type ConnectionMode = "auto" | "usb" | "wifi";

export interface WifiCfg {
  connection_mode: ConnectionMode;
  paired: boolean;
  pair_token: string;
  device_ip: string;
  device_id: string;
}

export interface BambuCfg {
  enabled: boolean;
  mode: "cloud" | "lan";
  region: "us" | "cn";
  cloud_email: string;
  cloud_uid: string;
  cloud_token: string;
  cloud_token_exp: number;
  device_name: string;
  ip: string;
  serial: string;
  access_code: string;
}

export interface BambuDevice {
  dev_id: string;
  name: string;
  model: string;
  online: boolean;
}

export interface BambuLoginResult {
  status: "ok" | "verify_code" | "tfa";
  message: string;
  devices: BambuDevice[];
  config?: MarcoConfig;
}

export interface BambuState {
  connected: boolean;
  active: boolean;
  state: string;
  pct: number;
  eta_min: number;
  layer: number;
  total_layers: number;
  job: string;
  nozzle: number;
  nozzle_tgt: number;
  bed: number;
  bed_tgt: number;
  error: string;
}

export interface MarcoConfig {
  port: string;
  baud: number;
  theme_mode: ThemeMode;
  bg_color: string;
  accent_color: string;
  ui_scale: number;
  minimize_to_tray: boolean;
  buzzer_enabled: boolean;
  youtube_focus_fallback: boolean;
  fonts: MarcoFonts;
  joystick: JoystickCfg;
  wifi: WifiCfg;
  bambu: BambuCfg;
  tab_order: number[];
  knob_action: MacroSlot;
  macros: MacroSlot[];
}

export interface LiveState {
  connected: boolean;
  port: string;
  cpu: number;
  ctmp: number;
  gpu: number;
  gtmp: number;
  ram: number;
  ram_used_gb: number;
  ram_total_gb: number;
  disk_used_gb: number;
  disk_total_gb: number;
  disk_pct: number;
  uptime_secs: number;
  cpu_cores: number;
  up: number;
  dn: number;
  vol: number;
  song: string;
  art: string;
  play: boolean;
  pawnio_installed: boolean;
  face_pose: number;
  face_boop: number;
  time_str: string;
  date_str: string;
  gif_list: string[];
  gif_active: string;
  fs_used: number;
  fs_total: number;
  yt_bridge_connected: boolean;
  fw_ver: string;
  transport: "none" | "usb" | "wifi";
  wifi_ip: string;
  wifi_ssid: string;
  wifi_rssi: number;
  wifi_ssids: string[];
  wifi_paired: boolean;
  bambu: BambuState;
}

export interface GifProgressEvent {
  name: string;
  pct: number;
  done: boolean;
  error: string | null;
}

export interface OtaProgressEvent {
  name: string;
  pct: number;
  status: string;
  done: boolean;
  error: string | null;
}
