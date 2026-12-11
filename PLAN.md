# Marco — DIY PC Smart Deck & Desk Buddy (Project Blueprint)

> **Name:** **Marco** *(misspelled "Macro" + your mini desk buddy)*  
> **Concept:** A compact, 3D-printed **3.5" TFT companion console** that sits under your PC monitor — part **DIY Stream Deck**, part **Discord/Media controller**, part **live PC dashboard**, controlled wirelessly with a **LAFVIN IR Remote** and backed up by an onboard **Thumb Joystick** (100% **zero-soldering** build using DuPont jumper wires!).

---

## 1. Hardware Plan (Zero-Soldering Build)

| Component | Role | Wiring / Notes |
|---|---|---|
| **Brain:** **ESP32-WROOM-32** *(USB-C, CP2102 on `COM10` — verified alive!)* | Drives display at 240 MHz, reads IR + joystick, built-in Wi-Fi, talks to PC | Build & flash via **`arduino-cli`** (no heavy IDE needed) |
| **Display:** **3.5" MCUFRIEND TFT LCD Shield** *(8-bit parallel `D0–D7`, `RD/WR/RS/CS/RST`)* | Main multi-app screen (landscape under monitor) | Driven by **`TFT_eSPI`** in 8-bit parallel mode (15× `F-F` jumper wires) |
| **Primary Control:** LAFVIN IR Remote + 3-pin IR Receiver | Wireless control from desk or bed (`↑↓←→`, `OK`, `0–9`, `*`, `#`) | Only **1 data pin** + `VCC` + `GND` (3 jumper wires, zero soldering) |
| **Backup Physical Control:** Analog Thumb Joystick (`VRx`, `VRy`, `SW`) | Always-ready desk control even if remote battery dies | Only **3 signal pins** (2 analog + 1 click button) + `VCC` + `GND` |
| **Power:** `18650 Battery Shield V3` + 1× 18650 cell *(already owned!)* | Portable off-the-grid power + built-in ON/OFF switch + USB charging + natural counterweight | Outputs regulated **5V USB-A** (zero soldering!) |
| **Optional v2 Add-ons** *(already in your box!)* | RTC module (offline clock) · PIR/Ultrasonic sensor (auto-wake/sleep) · Buzzer/LEDs (hot-mic alert) | Add only after v1 is rock-solid |

---

## 2. Control Mapping (Remote + Joystick)

| Action | LAFVIN IR Remote | Onboard Thumb Joystick |
|---|---|---|
| **Switch App Page** | `←` / `→` | Tilt Left / Right |
| **Volume / Scroll / Select Item** | `↑` / `↓` | Tilt Up / Down |
| **Confirm / Play-Pause / Toggle** | `OK` | Press Joystick (`SW`) |
| **Instant Macros (12 slots)** | `1–9`, `0`, `*`, `#` | Select on-screen tile + Press `SW` |

---

## 3. Multi-Page "App" Modes (Keep v1 Simple — Expand After Working Demo)

### Phase 1 — Core v1 (Must-Have)
1. **Page 1: Animated "Desk Buddy" Face Mode (MUST-HAVE — UGREEN Uno Style)**
   - Minimal glowing vector/pixel eyes (`^ ^`, blinking, happy, sleeping, sweating) on a pure black background — renders silky-smooth at 60 FPS with zero lag.
   - **Reacts live to your PC:** normal happy/blinking eyes → sweating face when CPU/GPU runs hot → zipped-mouth when Discord is muted → sleeping eyes when idle.
2. **Page 2: Programmable Macro Deck (`macros.json` — Zero Reflash)**
   - Edit `macros.json` on your PC anytime to reassign remote keys `1–9`, `0`, `*`, `#` — Marco's on-screen labels update automatically with zero Arduino re-flashing.
   - Default macros: **Discord Mute / Deafen**, **Screenshot / OBS Record**, **Launch Apps** (VS Code, Steam, Minecraft server, **FFTP**), Media controls.
3. **Page 3: Live PC Telemetry & Network Speed**
   - CPU & GPU temps/usage, RAM %, live download/upload Mbps.
4. **Page 4: Now Playing & Volume**
   - Current **Spotify / YouTube** track + Play/Pause/Skip + volume bar.

### Phase 2 — v2 Upgrades (Only After Working Demo!)
5. **Bambu Lab A1 Print Monitor**
   - Simple display showing **print %**, thumbnail/icon, and **ETA** via Bambu Lab A1's local Wi-Fi MQTT stream.
6. **Standalone Wi-Fi Mode**
   - Desk clock / Pomodoro / weather when PC is off (powered by USB phone charger or PC USB power-in-sleep).
7. **Discord Voice Status** & optional PIR/Ultrasonic auto-wake sensor.

---

## 4. Power, Off-the-Grid Mode & System Architecture
- **Power (`18650 Battery Shield V3`):**
  - Runs off a single **18650 cell** via the V3 shield's 5V USB-A output + built-in **ON/OFF switch** (recharges via USB when plugged in, ~6–10 hours off-the-grid, and doubles as the anti-slide counterweight for the joystick!).
- **Auto Off-the-Grid Buddy Mode:**
  - **PC online (USB Serial or local Wi-Fi):** Full Smart Deck mode (Telemetry, Media, Programmable Macros + reactive face).
  - **PC off / unplugged:** Automatically switches to **Off-the-Grid Buddy Mode** — animated UGREEN-style `^ ^` eyes looking around & blinking + **Clock** (Wi-Fi NTP or RTC module) + Pomodoro timer.
- **PC Companion Agent** *(lightweight Python script running silently in Windows system tray)*:
  - Reads `macros.json` (editable anytime without re-flashing Marco).
  - Reads CPU/GPU/RAM/Network stats (`psutil` + LibreHardwareMonitor/WMI), Windows Media Session (Now Playing), and executes macros/hotkeys (`keyboard` / `pycaw`).
  - Streams compact JSON packets to Marco over **USB Serial** or **Local Wi-Fi** — e.g., `{"cpu":42,"gpu":55,"ram":61,"song":"...","muted":true}`.
  - Listens for button/IR/joystick events sent back from Marco — e.g., `{"cmd":"BTN_1"}` or `{"cmd":"VOL_UP"}`.
- **Marco Firmware (Arduino IDE / PlatformIO C++)**:
  - Renders flicker-free UI pages + 60 FPS UGREEN-style animated eyes on the 3.5" TFT.
  - Reads LAFVIN IR remote codes + debounced Thumb Joystick tilt/click and sends events to PC.

---

## 5. Compact 3D-Printed Housing Plan (Zero Wasted Filament)
- **Rule #1: Electronics working on breadboard FIRST** — never print the case until wiring is final.
- **Compact footprint:** Angled mini-console barely wider than the 3.5" screen + a slim side bezel for the Thumb Joystick and a tiny 5 mm window for the IR receiver.
- **Anti-slide stability (so pushing the joystick never moves Marco):**
  - Built-in **hidden coin/washer weight pocket** in the base (drop in ₱5/₱10 coins or metal washers for solid desk weight).
  - Flat recessed spots on the bottom for **rubber feet or double-sided nano-tape**.
- **The 5-Gram Thin Fit-Test Trick:**
  - Design parametrically in **OpenSCAD** → export a **1.5 mm flat faceplate slice** (~4–5g filament, ~8 min print) first.
  - Test-fit the 3.5" screen, joystick cutout, and IR window on that thin slice. Only print the full housing **once** after the fit is 100% verified!

---

## 6. Step-by-Step Build Milestones
1. **Milestone 1 — Hardware ID & Screen "Hello World":** Check the back of the 3.5" TFT (SPI vs. parallel), pick ESP32 vs. Arduino Mega, wire it up, and draw our first test UI.
2. **Milestone 2 — Controls Working:** Wire the 3-pin IR receiver + 5-pin Thumb Joystick (zero soldering), print IR codes in Serial Monitor, and test switching pages with both remote & joystick.
3. **Milestone 3 — PC Companion Script:** Build the lightweight Windows Python tray agent to stream live CPU/GPU/Media/Volume data and execute macros (Mute, Play/Pause, Boss Key).
4. **Milestone 4 — Polish UI Pages:** Build the clean dark-mode Dashboard, Media, Macro Grid, and Clock pages on the 3.5" TFT.
5. **Milestone 5 — 3D-Printed Enclosure:** Measure final PCB dimensions → 5g OpenSCAD fit-test plate → final weighted compact housing!
