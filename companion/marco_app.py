"""
Marco — FFTP-Styled Desktop Companion App (Milestone 3.2)
Dark matte charcoal (#0E1114), elevated cards (#171A1F), FFTP teal accent (#14B8A6).
Features:
  - Live connection pill + Telemetry & Now Playing glance
  - Visual 8-Slot Macro Editor (Hotkey / Launch App / Open URL / Media) with instant Sync to Marco (zero re-flashing!)
  - Test any macro directly from the PC app + Live Event Log
"""

import ctypes
import tkinter as tk
from tkinter import ttk
import serial.tools.list_ports

import marco_companion as mc

# FFTP Dark Theme Palette
BG        = "#0E1114"
CARD      = "#171A1F"
INPUT_BG  = "#101317"
BORDER    = "#2A2E35"
ACCENT    = "#14B8A6"
ACCENT_HI = "#2DD4BF"
TEXT      = "#F1F5F9"
MUTED     = "#7D8590"
GREEN     = "#22C55E"
AMBER     = "#F59E0B"

TYPE_CHOICES = ["hotkey", "app", "url", "media"]


def enable_dark_titlebar(root):
    """Enable native Windows 11 dark titlebar to match FFTP."""
    try:
        root.update()
        hwnd = ctypes.windll.user32.GetParent(root.winfo_id())
        val = ctypes.c_int(1)
        ctypes.windll.dwmapi.DwmSetWindowAttribute(hwnd, 20, ctypes.byref(val), ctypes.sizeof(val))
    except Exception:
        pass


class MarcoCompanionApp:
    def __init__(self, root: tk.Tk):
        self.root = root
        self.root.title("Marco — Smart Deck Companion")
        self.root.geometry("860x660")
        self.root.minsize(780, 600)
        self.root.configure(bg=BG)
        enable_dark_titlebar(self.root)

        self.config = mc.load_config()
        self.slot_widgets = []

        self._configure_styles()
        self._build_ui()

        self.engine = mc.MarcoEngine(
            on_log=lambda m: self.root.after(0, self._append_log, m),
            on_state=lambda s: self.root.after(0, self._update_live_bar, s),
        )
        self.engine.start()
        self.root.protocol("WM_DELETE_WINDOW", self._on_close)

    def _configure_styles(self):
        style = ttk.Style()
        style.theme_use("clam")
        style.configure(
            "Dark.TCombobox",
            fieldbackground=INPUT_BG,
            background=CARD,
            foreground=TEXT,
            bordercolor=BORDER,
            arrowcolor=ACCENT_HI,
            lightcolor=BORDER,
            darkcolor=BORDER,
        )
        style.map(
            "Dark.TCombobox",
            fieldbackground=[("readonly", INPUT_BG)],
            foreground=[("readonly", TEXT)],
            selectbackground=[("readonly", INPUT_BG)],
            selectforeground=[("readonly", TEXT)],
        )

    def _build_ui(self):
        # ---------------- Top Header Bar ----------------
        header = tk.Frame(self.root, bg=CARD, highlightbackground=BORDER, highlightthickness=1)
        header.pack(fill="x", padx=14, pady=(12, 8))

        left = tk.Frame(header, bg=CARD)
        left.pack(side="left", padx=14, pady=10)

        tk.Label(left, text="MARCO", bg=CARD, fg=ACCENT_HI, font=("Segoe UI", 14, "bold")).pack(side="left")
        tk.Label(left, text="  •  Companion", bg=CARD, fg=MUTED, font=("Segoe UI", 11)).pack(side="left")

        self.conn_pill = tk.Label(
            left, text="  WAITING  ", bg="#262015", fg=AMBER,
            font=("Segoe UI", 9, "bold"), padx=6, pady=2
        )
        self.conn_pill.pack(side="left", padx=(14, 0))

        # Right side: COM port selector + Reconnect
        right = tk.Frame(header, bg=CARD)
        right.pack(side="right", padx=14, pady=10)

        tk.Label(right, text="Port:", bg=CARD, fg=MUTED, font=("Segoe UI", 9)).pack(side="left", padx=(0, 6))
        ports = [p.device for p in serial.tools.list_ports.comports()] or ["COM10"]
        cur_port = self.config.get("port", "COM10")
        if cur_port not in ports:
            ports.insert(0, cur_port)
        self.port_var = tk.StringVar(value=cur_port)
        port_cb = ttk.Combobox(right, textvariable=self.port_var, values=ports, width=8, state="readonly", style="Dark.TCombobox")
        port_cb.pack(side="left", padx=(0, 8))

        tk.Button(
            right, text="Reconnect", bg=INPUT_BG, fg=TEXT, activebackground=BORDER, activeforeground=TEXT,
            relief="flat", bd=0, padx=10, pady=4, font=("Segoe UI", 9),
            highlightbackground=BORDER, highlightthickness=1, cursor="hand2",
            command=self._reconnect
        ).pack(side="left")

        # ---------------- Live Telemetry Strip ----------------
        stats_bar = tk.Frame(self.root, bg=CARD, highlightbackground=BORDER, highlightthickness=1)
        stats_bar.pack(fill="x", padx=14, pady=(0, 10))

        self.lbl_cpu = self._stat_chip(stats_bar, "CPU: --%")
        self.lbl_gpu = self._stat_chip(stats_bar, "RX 6650 XT: --% / --°C")
        self.lbl_ram = self._stat_chip(stats_bar, "RAM: --%")
        self.lbl_vol = self._stat_chip(stats_bar, "VOL: --%")
        self.lbl_media = tk.Label(
            stats_bar, text="Now Playing: ---", bg=CARD, fg=ACCENT_HI,
            font=("Segoe UI", 9), anchor="e"
        )
        self.lbl_media.pack(side="right", padx=14, pady=8)

        # ---------------- Visual 8-Slot Macro Editor ----------------
        editor_card = tk.Frame(self.root, bg=CARD, highlightbackground=BORDER, highlightthickness=1)
        editor_card.pack(fill="both", expand=True, padx=14, pady=(0, 10))

        top_row = tk.Frame(editor_card, bg=CARD)
        top_row.pack(fill="x", padx=14, pady=(12, 6))

        tk.Label(top_row, text="Programmable Macro Deck (8 Slots — Zero Re-Flashing)", bg=CARD, fg=TEXT, font=("Segoe UI", 11, "bold")).pack(side="left")

        tk.Button(
            top_row, text="Save & Sync to Marco", bg=ACCENT, fg="#081312",
            activebackground=ACCENT_HI, activeforeground="#081312",
            relief="flat", bd=0, padx=14, pady=6, font=("Segoe UI", 9, "bold"),
            cursor="hand2", command=self._save_and_sync
        ).pack(side="right")

        tk.Label(
            editor_card,
            text="Types: hotkey (e.g. ctrl+shift+m, win+shift+s)  •  app (e.g. calc.exe or full .exe path)  •  url (https://...)  •  media (play_pause, next, prev, mute)",
            bg=CARD, fg=MUTED, font=("Segoe UI", 8)
        ).pack(anchor="w", padx=14, pady=(0, 8))

        # Column headers
        hdr = tk.Frame(editor_card, bg=CARD)
        hdr.pack(fill="x", padx=14, pady=(0, 4))
        tk.Label(hdr, text="Key", bg=CARD, fg=MUTED, width=5, anchor="w", font=("Segoe UI", 8, "bold")).pack(side="left")
        tk.Label(hdr, text="On-Screen Label", bg=CARD, fg=MUTED, width=18, anchor="w", font=("Segoe UI", 8, "bold")).pack(side="left", padx=(4, 8))
        tk.Label(hdr, text="Action Type", bg=CARD, fg=MUTED, width=11, anchor="w", font=("Segoe UI", 8, "bold")).pack(side="left", padx=(0, 8))
        tk.Label(hdr, text="Command / Keys / URL", bg=CARD, fg=MUTED, anchor="w", font=("Segoe UI", 8, "bold")).pack(side="left", fill="x", expand=True)

        rows_frame = tk.Frame(editor_card, bg=CARD)
        rows_frame.pack(fill="both", expand=True, padx=14, pady=(0, 10))

        macros = self.config.get("macros", [])
        for idx in range(8):
            slot_num = idx + 1
            m = macros[idx] if idx < len(macros) else {"slot": slot_num, "label": f"{slot_num}: ---", "type": "hotkey", "keys": []}
            mtype = m.get("type", "hotkey").lower()
            if mtype == "hotkey":
                val_str = "+".join(m.get("keys", [])) if isinstance(m.get("keys"), list) else str(m.get("keys", ""))
            elif mtype == "media":
                val_str = str(m.get("action", "play_pause"))
            elif mtype == "url":
                val_str = str(m.get("url", m.get("command", "")))
            else:
                val_str = str(m.get("command", ""))

            row = tk.Frame(rows_frame, bg=CARD)
            row.pack(fill="x", pady=3)

            badge = tk.Label(row, text=f"#{slot_num}", bg=INPUT_BG, fg=ACCENT_HI, width=4, font=("Segoe UI", 9, "bold"), pady=4)
            badge.pack(side="left", padx=(0, 6))

            lbl_var = tk.StringVar(value=m.get("label", f"{slot_num}: Macro"))
            lbl_ent = tk.Entry(
                row, textvariable=lbl_var, bg=INPUT_BG, fg=TEXT, insertbackground=ACCENT_HI,
                relief="flat", highlightbackground=BORDER, highlightthickness=1, width=18, font=("Segoe UI", 9)
            )
            lbl_ent.pack(side="left", padx=(0, 8), ipady=4)

            type_var = tk.StringVar(value=mtype if mtype in TYPE_CHOICES else "hotkey")
            type_cb = ttk.Combobox(row, textvariable=type_var, values=TYPE_CHOICES, width=9, state="readonly", style="Dark.TCombobox")
            type_cb.pack(side="left", padx=(0, 8), ipady=1)

            val_var = tk.StringVar(value=val_str)
            val_ent = tk.Entry(
                row, textvariable=val_var, bg=INPUT_BG, fg=TEXT, insertbackground=ACCENT_HI,
                relief="flat", highlightbackground=BORDER, highlightthickness=1, font=("Segoe UI", 9)
            )
            val_ent.pack(side="left", fill="x", expand=True, padx=(0, 8), ipady=4)

            tk.Button(
                row, text="Test", bg=INPUT_BG, fg=MUTED, activebackground=BORDER, activeforeground=TEXT,
                relief="flat", bd=0, padx=10, pady=4, font=("Segoe UI", 8),
                highlightbackground=BORDER, highlightthickness=1, cursor="hand2",
                command=lambda s=slot_num: self._test_slot(s)
            ).pack(side="right")

            self.slot_widgets.append((slot_num, lbl_var, type_var, val_var))

        # ---------------- Live Event Log ----------------
        log_card = tk.Frame(self.root, bg=CARD, highlightbackground=BORDER, highlightthickness=1)
        log_card.pack(fill="x", padx=14, pady=(0, 12))

        tk.Label(log_card, text="Live Activity Log", bg=CARD, fg=MUTED, font=("Segoe UI", 8, "bold")).pack(anchor="w", padx=12, pady=(6, 2))
        self.log_text = tk.Text(
            log_card, height=5, bg=INPUT_BG, fg="#CBD5E1", relief="flat",
            font=("Consolas", 8), state="disabled", padx=8, pady=4
        )
        self.log_text.pack(fill="x", padx=10, pady=(0, 8))

    def _stat_chip(self, parent, text):
        lbl = tk.Label(parent, text=text, bg=INPUT_BG, fg=TEXT, font=("Segoe UI", 9), padx=10, pady=4)
        lbl.pack(side="left", padx=(10, 0), pady=6)
        return lbl

    def _collect_config(self) -> dict:
        macros = []
        for slot_num, lbl_var, type_var, val_var in self.slot_widgets:
            mtype = type_var.get().strip().lower()
            raw_val = val_var.get().strip()
            entry = {"slot": slot_num, "label": lbl_var.get().strip()[:14] or f"{slot_num}: ---", "type": mtype}
            if mtype == "hotkey":
                entry["keys"] = [k.strip() for k in raw_val.split("+") if k.strip()]
            elif mtype == "media":
                entry["action"] = raw_val or "play_pause"
            elif mtype == "url":
                entry["url"] = raw_val
            else:
                entry["command"] = raw_val
            macros.append(entry)
        return {
            "port": self.port_var.get().strip() or "COM10",
            "baud": int(self.config.get("baud", 115200)),
            "macros": macros,
        }

    def _save_and_sync(self):
        cfg = self._collect_config()
        self.config = cfg
        self.engine.request_sync(cfg)
        self._append_log("[GUI] Saved macros.json & synced live to Marco!")

    def _test_slot(self, slot_num: int):
        cfg = self._collect_config()
        mc.execute_macro(cfg, slot_num, self._append_log)

    def _reconnect(self):
        self.engine.request_reconnect(self.port_var.get().strip())

    def _update_live_bar(self, st: dict):
        if st.get("connected"):
            self.conn_pill.configure(text=f"  LIVE ({st['port']})  ", bg="#0F2E1E", fg=GREEN)
        else:
            self.conn_pill.configure(text="  WAITING  ", bg="#262015", fg=AMBER)

        ct = f" / {st['ctmp']}°C" if st.get("ctmp", 0) > 0 else ""
        self.lbl_cpu.configure(text=f"CPU: {st['cpu']}%{ct}")
        self.lbl_gpu.configure(text=f"RX 6650 XT: {st['gpu']}% / {st['gtmp']}°C")
        self.lbl_ram.configure(text=f"RAM: {st['ram']}%")
        self.lbl_vol.configure(text=f"VOL: {st['vol']}%")
        song = st.get("song", "---")
        if len(song) > 34:
            song = song[:33] + "…"
        icon = "▶" if st.get("play") else "⏸"
        self.lbl_media.configure(text=f"{icon} {song}")

    def _append_log(self, msg: str):
        self.log_text.configure(state="normal")
        self.log_text.insert("end", msg + "\n")
        self.log_text.see("end")
        self.log_text.configure(state="disabled")

    def _on_close(self):
        self.engine.stop()
        self.root.destroy()


def main():
    root = tk.Tk()
    MarcoCompanionApp(root)
    root.mainloop()


if __name__ == "__main__":
    main()
