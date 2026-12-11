# Marco — DIY ESP32 PC Smart Deck & Desk Buddy

> **Made with AI (Vibecoded Project):** This entire project — ESP32 firmware, Tauri/Rust/React desktop companion app, C# sensor helper, YouTube bridge extension, and parametric 3D-printable enclosure scripts — was built collaboratively with AI assistance as a fun DIY hardware side project. Expect rough edges, personal-setup defaults (like `COM10`), and hackable code!

**Marco** *(misspelled "Macro" + mini desk buddy)* is a **100% zero-soldering** DIY desktop companion built around an **ESP32-WROOM-32** and a **3.5" parallel TFT display**, housed inside a 3D-printed **Mini DeepCool CH160** enclosure.

---

## Features

- **Expressive Animated Desk Buddy:** 28 chibi faces that react live to your PC (idle, vibing to music, sweating under load, sleeping, boop reactions) with custom themes & synced RGB mode.
- **10 Programmable Macros:** Trigger hotkeys, launch apps, open URLs, or run media actions from the onboard joystick or IR remote — editable live from the Companion app with zero re-flashing.
- **Live PC Telemetry:** CPU/GPU usage & temps (via bundled `LibreHardwareMonitorLib` helper), RAM usage, and live network up/down speeds.
- **Now Playing & Endless Volume Control:** Shows current Windows media track (including Unicode/JP bitmap rendering), plus a **KY-040 rotary encoder** for smooth Windows volume (+4% / -4%) and press-to-mute.
- **Full-Screen Animated GIF Player:** Upload and store GIFs directly on the ESP32's LittleFS flash.
- **Hands-Free USB Serial OTA:** Flash new firmware directly from the Marco Companion app with CRC32 verification and a live TFT progress bar — no `BOOT+RST` button presses required.
- **Configurable Joystick Orientation:** Swap X/Y or invert axes live from Companion Settings (saved in ESP32 NVS so it persists off-grid).
- **Off-Grid Battery Mode:** Runs unplugged on a single **18650 cell** via an 18650 Battery Shield V3.

---

## Hardware (100% Zero-Soldering)

All modules connect via Female-to-Female DuPont jumper bundles on a purple `Goouuu 38P V4` expansion board (`JUMP` cap set to **`3.3V`**).

- **MCU:** 38-pin `ESP32-WROOM-32` DevKit (USB-C, CP2102) + Purple `Goouuu 38P V4` Expansion Board
- **Display:** 3.5" Blue MCUFRIEND 8-Bit Parallel TFT LCD Shield (`480×320`, `ILI9486`)
- **Controls:**
  - `KY-023` Analog Thumb Joystick
  - `KY-040` Endless Rotary Encoder (volume + press-to-mute)
  - `VS1838B` 3-Pin IR Receiver + LAFVIN IR Remote
- **Audio:** Passive Buzzer on `P4` (tactile UI clicks & chibi chirps)
- **Power:** `18650 Battery Shield V3` + 1× 18650 cell *(keep shield switch **OFF** when plugged into PC USB-C to prevent back-feeding)*

See **[WIRING.md](WIRING.md)** for the complete pin-by-pin wiring table and **[MEASUREMENTS.md](MEASUREMENTS.md)** for caliper-verified hardware dimensions.

---

## Repository Structure

```text
Marco/
├── firmware/
│   ├── marco_v1/marco_v1.ino       # Main ESP32 firmware (v1.16)
│   ├── tft_setup/                  # TFT_eSPI 8-bit parallel setup header
│   └── 02_tft_hello/, 03_controls_test/  # Hardware bring-up test sketches
├── desktop/                        # Marco Companion v1.3.0 (Tauri v2 + Rust + React/TS)
│   ├── src/                        # React + Tailwind UI
│   ├── src-tauri/                  # Rust backend, serial worker, Windows actions, OTA
│   ├── src-tauri/resources/youtube-bridge/  # Silent background YouTube Next/Prev extension
│   └── sensor-helper/              # .NET helper wrapping LibreHardwareMonitorLib
├── enclosure_smaller/              # Sub-100mm Mini CH160 CAD script + ready-to-print STLs
├── enclosure/                      # Earlier larger Mini CH160 CAD + STLs
├── companion/                      # Legacy Python prototype companion
├── WIRING.md                       # Full DuPont pinout & color log
├── MEASUREMENTS.md                 # Digital caliper specs for 3D printing
├── PLAN.md                         # Original project blueprint
└── NOTES.md                        # Dev log & bug/feature history
```

---

## Building From Source

### 1. ESP32 Firmware (`firmware/marco_v1/`)
Requires [`arduino-cli`](https://arduino.github.io/arduino-cli/) with `esp32:esp32` core and libraries (`TFT_eSPI`, `IRremote`, `ArduinoJson`, `AnimatedGIF`). Copy `firmware/tft_setup/Setup_Marco_ESP32_Parallel.h` into your `TFT_eSPI` user setups before compiling:

```bash
arduino-cli compile --fqbn esp32:esp32:esp32 --output-dir firmware/marco_v1/build firmware/marco_v1
```

Once flashed initially over USB, future updates can be flashed hands-free using the `.bin` file inside **Marco Companion → Settings → Firmware OTA**.

### 2. Marco Companion Desktop App (`desktop/`)
Requires **Node.js**, **Rust**, and Windows (uses Windows Core Audio / GSMTC APIs):

```bash
cd desktop
npm install
npm run tauri dev      # Run in dev mode
npm run tauri build    # Build Windows NSIS / MSI installers
```

---

## Status

Active personal DIY project! Built for fun — feel free to fork, remix the 3D enclosure, or adapt the wiring/code for your own desk buddy.
