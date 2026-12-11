# Marco — Hardware & Wiring Log

> **Board:** 38-pin ESP32-WROOM-32 DevKit (`ESP32-D0WD-V3 rev 3.1`, USB-C, CP2102 on `COM10`) seated on **Purple `Goouuu 38P V4` Expansion Board** (yellow `JUMP` cap set to **`3.3V`**)  
> **Display:** Blue 3.5" MCUFRIEND 8-Bit Parallel TFT LCD Shield (`480×320`, `ILI9486_DRIVER`, rotation `1`)  
> **Build Style:** 100% Zero-Soldering (Female-to-Female DuPont ribbon bundles, labeled `T# R#`)  
> **Color-coded rows on Purple Expansion Board:** **YELLOW** = GPIO (`P##`), **RED** = `3.3V`, **BLACK** = `GND`  
> **Flashing quirk:** Plug USB-C into the **ESP32 itself** (purple board USB-C is power-only). Hold `BOOT` → tap `RST` → release `BOOT`, then flash with `esptool --before no-reset`.

---

## 1. Bundle `R1` — 3.5" TFT Power, Control & `D0` (`T1 / T2 R1`)

| Group | TFT Shield Pin | Purple Board Pin | Row Color | Wire Color | Notes |
|---|---|---|---|---|---|
| Power (`T1`) | `5V` | **`5V`** | YELLOW (`5V`) | Yellow | Dedicated `5V` pin near `CMD`/`JUMP` |
| Power (`T1`) | `GND` | **`GND`** | BLACK | Green | Any black `GND` pin |
| Read-Tie (`T1`) | `LCD_RD` | **`3.3V`** | RED | Blue | Holds Read HIGH permanently (`TFT_eSPI` write-only) |
| Control (`T2`) | `LCD_RST` | **`P25`** | YELLOW | Purple | Reset |
| Control (`T2`) | `LCD_CS` | **`P26`** | YELLOW | Gray | Chip Select *(dark white / gray)* |
| Control (`T2`) | `LCD_RS` *(DC)* | **`P27`** | YELLOW | White | Register Select / Data-Command |
| Control (`T2`) | `LCD_WR` | **`P14`** | YELLOW | Brown | Write Strobe |
| Data (`T3`, in `R1`) | `LCD_D0` | **`P13`** | YELLOW | Black | Bit 0 *(bundled in `R1`)* |

---

## 2. Bundle `R2` — 3.5" TFT 8-Bit Data Bus `D1–D7` (`T3 R2`)

| Group | TFT Shield Pin | Purple Board Pin | Row Color | Wire Color | Notes |
|---|---|---|---|---|---|
| Data (`T3`) | `LCD_D1` | **`P16`** | YELLOW | Red | Bit 1 |
| Data (`T3`) | `LCD_D2` | **`P17`** | YELLOW | White | Bit 2 |
| Data (`T3`) | `LCD_D3` | **`P18`** | YELLOW | Purple | Bit 3 |
| Data (`T3`) | `LCD_D4` | **`P19`** | YELLOW | Blue | Bit 4 |
| Data (`T3`) | `LCD_D5` | **`P21`** | YELLOW | Green | Bit 5 |
| Data (`T3`) | `LCD_D6` | **`P22`** | YELLOW | Yellow | Bit 6 |
| Data (`T3`) | `LCD_D7` | **`P23`** | YELLOW | Orange | Bit 7 |

---

## 3. Bundle `R3` — Analog Thumb Joystick (`T4 R3`)

| Joystick Pin | Purple Board Pin | Row Color | Wire Color | Notes |
|---|---|---|---|---|
| `GND` | **`GND`** | BLACK | Black | Ground |
| `+5V` / `VCC` | **`3.3V`** | RED | Gray | Powered at `3.3V` (ESP32 ADC max!) |
| `VRx` | **`P34`** | YELLOW | Purple | ADC1_CH6 (Left/Right, Wi-Fi safe) |
| `VRy` | **`P35`** | YELLOW | White | ADC1_CH7 (Up/Down, Wi-Fi safe) |
| `SW` | **`P32`** | YELLOW | Green | Click button (`INPUT_PULLUP`) |

---

## 4. Bundle `R4` — LAFVIN 3-Pin IR Receiver (`T5 R4`)

> **2026-12-11 re-wire:** Original Gray/Yellow wires were dead (continuity-tested) and the receiver was swapped to the LAFVIN `-` / `+` / blank module. Old `G R Y`-labelled receiver kept as a spare (G = GND, R = VCC, Y = Signal).

| IR Receiver Pin | Purple Board Pin | Row Color | Wire Color | Notes |
|---|---|---|---|---|
| *(blank / unlabeled pin)* = `DAT` / `OUT` / `S` | **`P33`** | YELLOW | Green | Signal input |
| `+` / `VCC` | **`3.3V`** | RED | White | Power |
| `-` / `GND` | **`GND`** | BLACK | Blue | Ground |

---

## 5. Bundle `R5` — Passive Buzzer Speaker (`T6 R5`)

| Buzzer Pin *(green PCB bottom)* | Purple Board Pin | Row Color | Wire Color | Notes |
|---|---|---|---|---|
| **`+`** *(marked `+` on top)* | **`P4`** | YELLOW | Blue | Direct PWM `tone()` UI clicks & chibi SFX (user prefers full volume; `P4` verified healthy!) |
| **`-`** | **`GND`** | BLACK | White | Ground *(replaced broken Brown wire)* |

---

## 6. Bundle `R6` — KY-040 Endless Rotary Volume Encoder (`T7 R6`, Replaced 270° Pot!)

| KY-040 Pin | Purple Board Pin | Row Color | Wire Color | Notes |
|---|---|---|---|---|
| **`GND`** | **`GND`** | BLACK | Brown | Ground |
| **`+`** | **`3.3V`** | RED | Black | `3.3V` for onboard 10kΩ pull-ups (ESP32 safe!) |
| **`CLK`** | **`SVP`** *(`GPIO 36`)* | YELLOW | Gray | Quadrature Channel A (interrupt-driven) |
| **`DT`** | **`SVN`** *(`GPIO 39`)* | YELLOW | Red | Quadrature Channel B (interrupt-driven) |
| **`SW`** | **`P5`** *(`GPIO 5`)* | YELLOW | Orange | Push-to-Mute Windows Audio (`INPUT_PULLUP`) |

> **Do NOT use:** `SD0`, `SD1`, `SD2`, `SD3`, `CLK`, `CMD` (internal SPI flash), `TX`/`RX` (USB serial), or boot/flash-voltage strapping pins `P0`, `P2`, `P12`.
