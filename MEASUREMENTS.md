# Marco — Verified Hardware Measurements & CAD Reference

> **Source Photo Archive:** Local caliper photo archive *(not included in repo)*  
> **Measured With:** Digital Caliper (IP54, `mm`)  
> **Target 3D Printer & Filament:** Bambu Lab A1 · PLA+ (`0.25–0.30 mm` clearance tolerances)  
> **Enclosure Theme:** Mini DeepCool CH160 ("Child of User's PC") — 3-part zero-support assembly (`Front Control Bezel` + `Main CH160 Body w/ 18650 PSU Basement` + `Removable Rear Mesh Hatch`)

---

## 1. 3.5" Blue MCUFRIEND Parallel TFT Shield (`480×320`)
- **Photo Folders:**
  - `...\3.5 Blue TFT Shield PCB\` (`lengthwise PCB.jpg`, `the_ other side of the pcb.jpg`)
  - `...\3.5 Blue TFT Shield GLASS\` (`longwise measure glass.jpg`, `the_ other side lentgth of the glass.jpg`, `thickness of glass.jpg`, `thickness from glass to end of prongs.jpg`)
- **Exact Measurements:**
  - Blue PCB outer dimensions: **`86.73 × 57.46 mm`**
  - LCD Glass module outer dimensions: **`82.88 × 55.21 mm`** *(verified `IMG20261210090859` / `090927`; active lit pixel area `73.44 × 48.96 mm` — verified dead-centered inside `74.8 × 49.8 mm` window in real fit-test! Rear PCB shifts **`-3.4 mm`** toward Viewer's Right to center active glass.)*
  - Total front glass to back of blue PCB thickness: **`4.85 mm`** *(verified `IMG20261210090950`; glass itself `3.30 mm`)*
  - Front glass to yellow header pin tips: **`13.67 mm`** *(reserve `~28 mm` total depth behind front glass for plugged-in DuPont connectors + wire bend)*
- **Mounting:** No PCB mounting holes → `1.2 mm` thin front bezel (`74.8 × 49.8 mm`) + `1.8 mm` stepped glass recess (`83.8 × 56.2 mm`) + `5.0 mm` rear PCB alignment ribs + 3 perimeter M3 retaining clamp tabs on pin-free edges.

---

## 2. Purple `Goouuu 38P V4` Expansion Board + 38-Pin ESP32
- **Photo Folder:** `...\Purple Goouuu 38P V4 Board with ESP32\` (`lenghtwise of_ purple board.jpg`, `other side of the purple board.jpg`, `thickness of the purple board with esp (didnt measure the soldered spike underneath).jpg`, and `Holes location from edge mesurement\IMG20261210011044.jpg`–`011344.jpg`)
- **Bolt Fit Photo:** `...\buts and nolts that fits and does not fit on the IOT parts\IMG20261209232023.jpg`
- **Exact Measurements:**
  - Purple PCB outer dimensions: **`77.93 × 53.34 mm`**
  - Stack height (purple PCB bottom to top of seated ESP32, excl. underside solder tips & DuPonts): **`17.37 mm`** *(reserve `~32–35 mm` total clearance with underside solder tips + plugged-in DuPonts)*
  - **Verified Asymmetric Mounting Hole Centers** *(oriented with power ports at bottom `Y=0`, `3V3`/`GND` at top `Y=77.93`, double-yellow `3V3` side at left `X=0`, `GND`/DC-jack side at right `X=53.34`)*:
    - Top-Left (`3V3`): **`X = 19.4 mm`** from left edge (`21.02 mm` to outer rim), `Y ≈ 75.1 mm` (`~2.8 mm` from top edge)
    - Top-Right (`GND`): **`X = 45.6 mm`** (`7.7 mm` from right edge; `9.28 mm` to outer rim), `Y ≈ 75.1 mm`
    - Bottom-Left (`PWR-LED`): **`X = 4.6 mm`** from left edge (`6.23 mm` to outer rim), `Y ≈ 15.5 mm` from bottom edge
    - Bottom-Right (`DC Barrel`): **`X = 50.8 mm`** (`2.5 mm` from right edge; `4.11 mm` to outer rim), `Y ≈ 16.5 mm` from bottom edge
  - **Port Layout Note:** Power-only `DC barrel jack` + `Micro-USB` + `USB-C` sit flush on the outer edge of the purple board; the **ESP32's own data/flash Micro-USB port** (between `BOOT` & `RST`) sits recessed **`~22 mm` inward** from that edge → rear hatch needs a recessed cable tunnel/slot + backup `BOOT`/`RST` pinholes.
  - **18650 Right-Angle Micro-USB Power Cable:** Plugs directly into the purple board's outer Micro-USB port inside the case!
- **Mounting:** **M3 bolts + hex nuts** via Prusa-style side-entry captive M3 nut slots on all 4 floor standoffs (zero bottom floor conflict with CH160 feet, full oval slot adjustability).

---

## 3. Analog Thumb Joystick Module (`KY-023`)
- **Photo Folder:** `...\Analog Thumb Joystick Module\` (`lenghtwise pcb only joystick.jpg`, `lenghtwise with prong joystick.jpg`, `the other side joystick.jpg`, `Measurehole joystick(iuseothersidecalipernoworry).jpg`, `Base of analog.jpg`, `the thing that you move with finger joystick.jpg`)
- **Bolt Fit Photo:** `...\buts and nolts that fits and does not fit on the IOT parts\IMG20261209231958.jpg`
- **Exact Measurements:**
  - Black PCB only: **`34.40 × 26.11 mm`**
  - Length including 5 bent header pins: **`39.96 mm`**
  - Corner mounting hole diameter: **`2.95 mm`** *(exact **`27.0 × 20.5 mm`** center-to-center spacing — physically verified dead-on in fit-test!)*
  - Caliper vertical profile (`31.54 mm` total): PCB top to bottom dome rim **`11.0 mm`**, metal gimbal top **`12.0 mm`**, dome equator **`15.0 mm`**, top of dome **`20.0 mm`**, top of thumb pad **`29.5 mm`**; front pin header block **`5.5 mm`** (`7.07 mm` w/ PCB).
  - Lower dome skirt diameter: **`25.82 mm`** · Removable thumb cap diameter: **`19.77 mm`**
- **Mounting:** **Console-style (PlayStation/Steam Deck) flush dome mount** — **`12.0 mm`** rear M3 standoffs (front face sits at `15.0 mm` dome equator, clears `5.5 mm` pin block for 100% flat PCB!) + beveled **`Ø 21.8 → 25.4 mm`** circular opening (zero exposed metal box, zero dome rubbing at full 360° tilt; `19.77 mm` thumb cap slips through from behind!).

---

## 4. KY-040 Endless Rotary Volume Encoder
- **Photo Folder:** `...\KY-040 Rotary Encoder Module\` (`IMG20261209221710.jpg`, `IMG20261209221731.jpg`, `IMG20261209221815.jpg`, `IMG20261209221856.jpg`)
- **Bolt Fit Photo:** `...\buts and nolts that fits and does not fit on the IOT parts\needs a bit of_ persuation to fit.jpg`
- **Exact Measurements:**
  - Black PCB only: **`26.26 × 18.77 mm`**
  - Length including 5 bent header pins: **`31.12 mm`**
  - Total height (back of PCB to tip of D-shaft): **`29.79 mm`**
  - Collar & shaft: Standard **`Ø 7.0 mm` (M7 × 0.75)** metal threaded bushing; caliper-verified **D-shaft OD `5.96 mm`**, **flat-to-round thickness `4.45 mm`** *(no metal M7 nut/washer on hand)*
- **Mounting:** Front `Ø 7.45 mm` shaft bushing hole + `1.2 mm` front nut counterbore + **`12.6 × 12.6 mm` rear anti-spin pocket** + beefy **`4.5 mm`-thick 3D-printed M7 self-threading hex nut** (threads directly onto metal M7 collar — eliminates rear PCB screw bosses!) + knurled D-shaft knob cap (`6.16/4.63 mm` worked snugly; `6.30/4.77 mm` for easier insertion).

---

## 5. 18650 Battery Shield V3
- **Photo Folder:** `...\18650 Battery Shield V3 (this was hard. microusb to switch)\` (`IMG20261209224237.jpg`, `IMG20261209224336.jpg`, `IMG20261209224446.jpg`, `IMG20261209224657.jpg`, `back (visible micro usb) to switch (the 3 prongs)(this is hard too).jpg`, `this was hard (sketchy capture).jpg`)
- **Bolt Fit Photo:** `...\buts and nolts that fits and does not fit on the IOT parts\IMG20261209231755.jpg`
- **Exact Measurements:**
  - Black PCB only: **`99.85 × 29.39 mm`** · Verified corner hole center-to-center spacing: **`25.34 × 94.5 mm`** *(short side `22.27 mm` inside-to-inside between two `3.07 mm` M3 bolts = `25.34 mm` c-to-c!)*
  - Micro-USB underside charge port (`4.07 mm` total w/ PCB → hangs `2.47 mm` below PCB) and ON/OFF slide switch (`84.10 mm` from `-` edge) BOTH face straight out the **`3V / GND` long side edge**!
  - Total length including protruding USB-A output port: **`106.33 mm`** *(reserve `~120 mm` internal width with right-angle USB-A plug attached!)*
  - Holder thickness (PCB bottom to top of empty battery tray): **`17.69 mm`** *(with `Ø 18.3 mm` 18650 cell installed: `~22.0 mm` → reserve **`25 mm`** PSU basement height)*
  - Micro-USB charge port (underside, `-` end) to ON/OFF slide switch (side edge near `+`/USB-A end): **`85.44 mm`** *(PCB end to switch: `~84.10 mm`)*
- **Mounting:** **M3 bolts fit cleanly** in corner holes! Sits horizontally across the bottom Mini CH160 "PSU basement" acting as built-in desk weight; right-angle Micro-USB cable stays 100% hidden inside.

---

## 6. Passive Buzzer & IR Receiver (`VS1838B`)
- **Photo Folder:** `...\Passive Buzzer & IR Receiver\` (`IMG20261209225627.jpg` through `IMG20261209230309.jpg`)
- **Bolt Fit Photo:** `...\buts and nolts that fits and does not fit on the IOT parts\hole too smal to fit.jpg`
- **Passive Buzzer Measurements:**
  - Cylinder diameter: **`11.92 mm`** *(use `Ø 12.3 mm` press-fit cup behind CH160 square-pixel side mesh)*
  - Cylinder height: **`8.40 mm`** (`13.76 mm` including 2 bottom pins)
- **IR Receiver (`VS1838B`) Measurements:**
  - Black PCB width: **`19.19 mm`** (`~15.5 mm` height PCB-only; **`24.21 mm`** including 3 header pins)
  - Total depth (PCB back to front of metal sensor cage): **`11.78 mm`**
  - Mounting holes: **`1.92–1.97 mm`** *(too small for M3 → mount via snug 3D-printed rear snap-in pocket behind front chin IR window!)*

---

## 7. Fasteners — User's M3 Bolts & Hex Nuts
- **Photo Folder:** `...\Your Thin Bolts & Nuts\` (`IMG20261209231819.jpg`, `IMG20261209231836.jpg`, `IMG20261209231853.jpg`, `IMG20261209231916.jpg`)
- **Exact Measurements:**
  - Bolt thread OD: **`3.07 mm`** (standard **M3**) → CAD clearance hole **`Ø 3.30 mm`**, self-tapping pilot **`Ø 2.85 mm`**
  - Bolt total length (incl. pan head): **`27.48 mm`** (~`25 mm` threaded shank — excess can be trimmed or sized into deep bosses)
  - Pan head diameter: **`5.41 mm`** → countersink/recess **`Ø 6.0 mm`**
  - Hex nut width (**FLAT-TO-FLAT**, physically verified in fit-test): **`5.94 mm`** → CAD hex nut trap **`6.32 mm` flat-to-flat** (`+0.38 mm` clean smooth press/slide fit; `M3_NUT_H = 3.10 mm` for side-entry slots!).
