import type { ThemeMode } from "../types";

export const DEFAULT_ACCENT_COLOR = "#0ea5e9";
export const RGB_ACCENT_VALUE = "rgb";

export const ACCENT_PRESETS: { name: string; hex: string }[] = [
  { name: "Sky Blue", hex: "#0ea5e9" },
  { name: "Emerald", hex: "#10b981" },
  { name: "Violet", hex: "#8b5cf6" },
  { name: "Rose", hex: "#f43f5e" },
  { name: "Amber", hex: "#f59e0b" },
  { name: "Cyan", hex: "#06b6d4" },
  { name: "Indigo", hex: "#6366f1" },
  { name: "Orange", hex: "#f97316" },
];

// BUG-08 & BUG-09 FIX: Distinct neutral & tinted backgrounds with clearly visible swatch dots!
export const BG_PRESETS: { name: string; hex: string; swatch: string }[] = [
  { name: "Obsidian",   hex: "#0a0a0c", swatch: "#27272a" },
  { name: "Pure Black", hex: "#000000", swatch: "#050505" },
  { name: "Charcoal",   hex: "#1a1a1d", swatch: "#4a4a52" },
  { name: "Midnight",   hex: "#0d1629", swatch: "#254e82" },
  { name: "Forest",     hex: "#0c1d17", swatch: "#1f6b4e" },
  { name: "Plum",       hex: "#1b1026", swatch: "#6b389c" },
];

export const UI_SCALE_PRESETS: { label: string; percent: number }[] = [
  { label: "Compact", percent: 90 },
  { label: "Default", percent: 100 },
  { label: "Large", percent: 112 },
  { label: "Extra Large", percent: 125 },
];

function parseHexRgb(hex: string): [number, number, number] | null {
  const clean = hex.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return null;
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
  ];
}

function mixRgb(a: [number, number, number], b: [number, number, number], t: number): string {
  const r = Math.round(a[0] + (b[0] - a[0]) * t);
  const g = Math.round(a[1] + (b[1] - a[1]) * t);
  const bl = Math.round(a[2] + (b[2] - a[2]) * t);
  return `rgb(${r} ${g} ${bl})`;
}

function hslToRgb(hDeg: number, s: number, l: number): [number, number, number] {
  const h = ((hDeg % 360) + 360) % 360;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = l - c / 2;
  let r = 0, g = 0, b = 0;
  if (h < 60) { r = c; g = x; }
  else if (h < 120) { r = x; g = c; }
  else if (h < 180) { g = c; b = x; }
  else if (h < 240) { g = x; b = c; }
  else if (h < 300) { r = x; b = c; }
  else { r = c; b = x; }
  return [Math.round((r + m) * 255), Math.round((g + m) * 255), Math.round((b + m) * 255)];
}

function setAccentCssFromRgb(rgb: [number, number, number], themeMode: ThemeMode): void {
  const root = document.documentElement;
  const white: [number, number, number] = [255, 255, 255];
  const black: [number, number, number] = [15, 23, 42];
  if (themeMode === "light") {
    root.style.setProperty("--color-sky-300", mixRgb(rgb, black, 0.22));
    root.style.setProperty("--color-sky-400", mixRgb(rgb, black, 0.1));
    root.style.setProperty("--color-sky-500", mixRgb(rgb, black, 0.04));
  } else {
    root.style.setProperty("--color-sky-300", mixRgb(rgb, white, 0.28));
    root.style.setProperty("--color-sky-400", mixRgb(rgb, white, 0.12));
    root.style.setProperty("--color-sky-500", `rgb(${rgb[0]} ${rgb[1]} ${rgb[2]})`);
  }
}

let rgbTimerId: number | null = null;
let rgbHue = 200;

export function stopRgbAccentCycle(): void {
  if (rgbTimerId !== null) {
    window.clearInterval(rgbTimerId);
    rgbTimerId = null;
  }
}

export function startRgbAccentCycle(themeMode: ThemeMode): void {
  stopRgbAccentCycle();
  const step = () => {
    rgbHue = (rgbHue + 2.4) % 360;
    const rgb = hslToRgb(rgbHue, 0.95, themeMode === "light" ? 0.44 : 0.56);
    setAccentCssFromRgb(rgb, themeMode);
  };
  step();
  rgbTimerId = window.setInterval(step, 33);
}

export function applyThemeToDocument(
  themeMode: ThemeMode,
  bgColor: string,
  accentColor: string,
  uiScale: number,
): void {
  const root = document.documentElement;
  const resolved: ThemeMode = themeMode === "light" ? "light" : "dark";
  root.dataset.theme = resolved;

  const clampedScale = Math.max(90, Math.min(130, Math.round(uiScale || 100)));
  root.style.fontSize = `${(16 * (clampedScale / 100)).toFixed(2)}px`;

  const bgRgb = resolved === "dark" && bgColor ? parseHexRgb(bgColor) : null;
  if (bgRgb) {
    root.style.setProperty("--color-zinc-950", `rgb(${bgRgb[0]} ${bgRgb[1]} ${bgRgb[2]})`);
    root.style.setProperty("--color-zinc-900", mixRgb(bgRgb, [255, 255, 255], 0.06));
    root.style.setProperty("--color-zinc-800", mixRgb(bgRgb, [255, 255, 255], 0.15));
  } else {
    root.style.removeProperty("--color-zinc-950");
    root.style.removeProperty("--color-zinc-900");
    root.style.removeProperty("--color-zinc-800");
  }

  if (accentColor === RGB_ACCENT_VALUE) {
    startRgbAccentCycle(resolved);
  } else {
    stopRgbAccentCycle();
    const rgb = parseHexRgb(accentColor) ?? parseHexRgb(DEFAULT_ACCENT_COLOR)!;
    setAccentCssFromRgb(rgb, resolved);
  }
}
