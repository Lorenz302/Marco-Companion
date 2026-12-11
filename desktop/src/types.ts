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
