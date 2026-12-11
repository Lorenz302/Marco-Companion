// Marco — Milestone 2 Wrap-Up: Zero-Flicker Controls + Full LAFVIN IR Map + FFTP-Style Tab Bar
// Fixes:
//   - FB-01: Zero-flicker rendering using TFT_eSprite off-screen RAM buffers + dirty-flag redraws
//   - FB-02: Joystick hysteresis (deadzone 1450..2450) + 300ms cooldown (no double-skips)
//   - FB-03: Hard page walls (stops at Page 1 and Page 4 — no wrap-around)
//   - IR Noise Filter + Full 17-key LAFVIN NEC remote mapping (<- / -> switch pages, 1-8 highlight macros)

#include <Arduino.h>
#include <TFT_eSPI.h>
#include <IRremote.hpp>

TFT_eSPI tft = TFT_eSPI();
TFT_eSprite statusSpr = TFT_eSprite(&tft); // 480x42 off-screen buffer (zero flicker!)
TFT_eSprite eyeSpr    = TFT_eSprite(&tft); // 240x116 off-screen buffer for Desk Buddy eyes

// Milestone 2 Pins (see WIRING.md — Purple Expansion Board)
constexpr int PIN_JOY_X  = 34; // ADC1_CH6 (Wi-Fi safe)
constexpr int PIN_JOY_Y  = 35; // ADC1_CH7 (Wi-Fi safe)
constexpr int PIN_JOY_SW = 32; // Click button (INPUT_PULLUP)
constexpr int PIN_IR_RX  = 33; // 3-pin IR receiver DATA

// FFTP-Inspired Dark Theme Palette (RGB565)
constexpr uint16_t COL_BG       = 0x0882; // #0E1114 Deep matte charcoal
constexpr uint16_t COL_CARD     = 0x10C3; // #171A1F Elevated dark card
constexpr uint16_t COL_BORDER   = 0x2966; // #2A2E35 Crisp hairline border
constexpr uint16_t COL_ACCENT   = 0x15D4; // #14B8A6 FFTP Teal accent
constexpr uint16_t COL_ACCENT_LT= 0x57FA; // #5EEAD4 Bright cyan-teal highlight
constexpr uint16_t COL_TEXT     = 0xF7BE; // #F1F5F9 Crisp off-white
constexpr uint16_t COL_MUTED    = 0x7BEF; // #7D8590 Muted slate gray
constexpr uint16_t COL_GREEN    = 0x266B; // #22C55E Live/OK green
constexpr uint16_t COL_AMBER    = 0xF502; // #F59E0B Warm amber highlight

// Pages
constexpr int NUM_PAGES = 4;
const char* TAB_NAMES[NUM_PAGES] = { "Buddy", "Macros", "Telemetry", "Media" };
int currentPage = 0;

// Macro Deck selection (Page 1)
constexpr int NUM_MACROS = 8;
const char* MACRO_LABELS[NUM_MACROS] = {
  "1: MUTE", "2: DEAFEN", "3: SNAP", "4: OBS REC",
  "5: APP 1", "6: APP 2", "7: APP 3", "8: BOSS KEY"
};
int selectedMacro = 0;

// FB-02: Joystick Hysteresis & Cooldown
constexpr int JOY_TRIG_LOW   = 1000;
constexpr int JOY_TRIG_HIGH  = 3100;
constexpr int JOY_CENTER_MIN = 1450;
constexpr int JOY_CENTER_MAX = 2450;
constexpr unsigned long PAGE_COOLDOWN_MS = 300;

bool joyXArmed = true;
bool joyYArmed = true;
unsigned long lastPageSwitchMs = 0;

bool lastSwState = HIGH;
unsigned long lastSwMs = 0;

// Status bar dirty-tracking (FB-01: only redraw when something actually changes!)
String lastDirStr = "CENTER";
bool   lastSwDraw = false;
String lastIrName = "---";
uint8_t lastIrCmd = 0;
bool   hasIrSignal = false;
bool   statusDirty = true;

// Desk Buddy blink state
unsigned long lastBlinkMs = 0;
bool isBlinking = false;

// Decode standard 17-key LAFVIN NEC remote command byte
const char* decodeLafvinKey(uint8_t cmd) {
  switch (cmd) {
    case 0x45: return "1";
    case 0x46: return "2";
    case 0x47: return "3";
    case 0x44: return "4";
    case 0x40: return "5";
    case 0x43: return "6";
    case 0x07: return "7";
    case 0x15: return "8";
    case 0x09: return "9";
    case 0x16: return "*";
    case 0x19: return "0";
    case 0x0D: return "#";
    case 0x18: return "UP";
    case 0x52: return "DOWN";
    case 0x08: return "LEFT";
    case 0x5A: return "RIGHT";
    case 0x1C: return "OK";
    default:   return "OTHER";
  }
}

void drawTabBar() {
  tft.fillRect(0, 0, 480, 44, COL_CARD);
  tft.drawFastHLine(0, 43, 480, COL_BORDER);

  int tabW = 480 / NUM_PAGES; // 120px each
  tft.setTextDatum(MC_DATUM);

  for (int i = 0; i < NUM_PAGES; i++) {
    int x = i * tabW;
    bool active = (i == currentPage);

    tft.setTextColor(active ? COL_ACCENT_LT : COL_MUTED, COL_CARD);
    tft.drawString(TAB_NAMES[i], x + tabW / 2, 21, 2);

    if (active) {
      // FFTP signature 2px glowing accent underline
      tft.fillRect(x + 14, 41, tabW - 28, 3, COL_ACCENT);
    }
  }
}

void drawDeskBuddyEyes(bool closed) {
  // Draw completely into off-screen sprite -> push in 1 burst (ZERO flicker!)
  eyeSpr.fillSprite(COL_BG);
  int lx = 65, rx = 175, cy = 48, w = 64, h = 74, r = 18;

  if (!closed) {
    eyeSpr.fillRoundRect(lx - w / 2, cy - h / 2, w, h, r, COL_ACCENT_LT);
    eyeSpr.fillRoundRect(rx - w / 2, cy - h / 2, w, h, r, COL_ACCENT_LT);
    eyeSpr.fillCircle(lx - 12, cy - 15, 7, TFT_WHITE);
    eyeSpr.fillCircle(rx - 12, cy - 15, 7, TFT_WHITE);
  } else {
    eyeSpr.fillRoundRect(lx - w / 2, cy - 6, w, 12, 6, COL_ACCENT_LT);
    eyeSpr.fillRoundRect(rx - w / 2, cy - 6, w, 12, 6, COL_ACCENT_LT);
  }

  // Subtle cute mouth
  eyeSpr.fillRoundRect(102, 100, 36, 6, 3, COL_ACCENT);
  eyeSpr.pushSprite(120, 82);
}

void drawMacroTile(int idx, bool highlight) {
  int cols = 4;
  int bw = 104, bh = 74, gap = 10, sx = 17, sy = 64;
  int c = idx % cols;
  int r = idx / cols;
  int x = sx + c * (bw + gap);
  int y = sy + r * (bh + gap);

  uint16_t bg = highlight ? 0x0A46 : COL_CARD; // subtle teal tint when selected
  uint16_t bd = highlight ? COL_ACCENT_LT : COL_BORDER;

  tft.fillRoundRect(x, y, bw, bh, 8, bg);
  tft.drawRoundRect(x, y, bw, bh, 8, bd);
  if (highlight) {
    tft.drawRoundRect(x + 1, y + 1, bw - 2, bh - 2, 7, COL_ACCENT);
  }

  tft.setTextDatum(MC_DATUM);
  tft.setTextColor(highlight ? TFT_WHITE : COL_TEXT, bg);
  tft.drawString(MACRO_LABELS[idx], x + bw / 2, y + bh / 2, 2);
}

void drawPageContent() {
  tft.fillRect(0, 44, 480, 234, COL_BG);

  if (currentPage == 0) {
    drawDeskBuddyEyes(false);
    tft.setTextDatum(TC_DATUM);
    tft.setTextColor(COL_MUTED, COL_BG);
    tft.drawString("Use Joystick or Remote  <  >  to switch tabs", 240, 224, 2);
  } else if (currentPage == 1) {
    for (int i = 0; i < NUM_MACROS; i++) {
      drawMacroTile(i, i == selectedMacro);
    }
    tft.setTextDatum(TC_DATUM);
    tft.setTextColor(COL_MUTED, COL_BG);
    tft.drawString("Press 1-8 on Remote or click SW to trigger (customizable in Milestone 3)", 240, 236, 2);
  } else if (currentPage == 2) {
    // FFTP-style elevated telemetry cards
    const char* titles[3] = { "CPU", "GPU", "RAM" };
    const char* vals[3]   = { "34%", "41%", "58%" };
    int pcts[3]           = { 34, 41, 58 };
    int cw = 138, ch = 126, gap = 14, sx = 19, sy = 76;

    for (int i = 0; i < 3; i++) {
      int x = sx + i * (cw + gap);
      tft.fillRoundRect(x, sy, cw, ch, 8, COL_CARD);
      tft.drawRoundRect(x, sy, cw, ch, 8, COL_BORDER);

      tft.setTextDatum(TL_DATUM);
      tft.setTextColor(COL_MUTED, COL_CARD);
      tft.drawString(titles[i], x + 14, sy + 14, 2);

      tft.setTextColor(COL_TEXT, COL_CARD);
      tft.drawString(vals[i], x + 14, sy + 44, 4);

      // Thin FFTP-style progress bar
      int bx = x + 14, by = sy + 94, bw = cw - 28, bh = 8;
      tft.fillRoundRect(bx, by, bw, bh, 4, COL_BG);
      tft.fillRoundRect(bx, by, (bw * pcts[i]) / 100, bh, 4, COL_ACCENT);
    }

    tft.setTextDatum(TC_DATUM);
    tft.setTextColor(COL_MUTED, COL_BG);
    tft.drawString("Live PC stats stream coming in Milestone 3", 240, 226, 2);
  } else if (currentPage == 3) {
    tft.fillRoundRect(24, 72, 432, 134, 10, COL_CARD);
    tft.drawRoundRect(24, 72, 432, 134, 10, COL_BORDER);

    tft.setTextDatum(MC_DATUM);
    tft.setTextColor(COL_ACCENT_LT, COL_CARD);
    tft.drawString("NOW PLAYING", 240, 102, 2);
    tft.setTextColor(COL_TEXT, COL_CARD);
    tft.drawString("Spotify / YouTube Track", 240, 136, 4);
    tft.setTextColor(COL_MUTED, COL_CARD);
    tft.drawString("<<     PLAY / PAUSE     >>", 240, 176, 2);
  }
}

void drawStatusBar() {
  // Render into off-screen sprite first -> zero flicker!
  statusSpr.fillSprite(COL_CARD);
  statusSpr.drawFastHLine(0, 0, 480, COL_BORDER);

  // Left: Joystick state
  statusSpr.setTextDatum(ML_DATUM);
  statusSpr.setTextColor(COL_TEXT, COL_CARD);
  char leftBuf[48];
  snprintf(leftBuf, sizeof(leftBuf), "JOY: %-6s", lastDirStr.c_str());
  statusSpr.drawString(leftBuf, 14, 22, 2);

  // SW pill badge
  uint16_t pillBg = lastSwDraw ? COL_GREEN : COL_BG;
  uint16_t pillFg = lastSwDraw ? TFT_BLACK : COL_MUTED;
  statusSpr.fillRoundRect(120, 10, 82, 24, 6, pillBg);
  statusSpr.drawRoundRect(120, 10, 82, 24, 6, lastSwDraw ? COL_GREEN : COL_BORDER);
  statusSpr.setTextDatum(MC_DATUM);
  statusSpr.setTextColor(pillFg, pillBg);
  statusSpr.drawString(lastSwDraw ? "CLICKED" : "SW: OK", 161, 22, 2);

  // Right: IR Remote last key
  statusSpr.setTextDatum(MR_DATUM);
  if (hasIrSignal) {
    statusSpr.setTextColor(COL_AMBER, COL_CARD);
    char irBuf[48];
    snprintf(irBuf, sizeof(irBuf), "IR: %s (0x%02X)", lastIrName.c_str(), lastIrCmd);
    statusSpr.drawString(irBuf, 466, 22, 2);
  } else {
    statusSpr.setTextColor(COL_MUTED, COL_CARD);
    statusSpr.drawString("IR: Ready", 466, 22, 2);
  }

  statusSpr.pushSprite(0, 278);
  statusDirty = false;
}

void tryChangePage(int delta) {
  unsigned long now = millis();
  if (now - lastPageSwitchMs < PAGE_COOLDOWN_MS) return;

  // FB-03: Hard wall at first and last page (no wrap-around!)
  int nextPage = currentPage + delta;
  if (nextPage < 0) nextPage = 0;
  if (nextPage >= NUM_PAGES) nextPage = NUM_PAGES - 1;

  if (nextPage != currentPage) {
    currentPage = nextPage;
    lastPageSwitchMs = now;
    Serial.printf("[Marco] Page -> %d (%s)\n", currentPage + 1, TAB_NAMES[currentPage]);
    drawTabBar();
    drawPageContent();
  }
}

void handleIrCommand(uint8_t cmd) {
  const char* key = decodeLafvinKey(cmd);
  lastIrName = key;
  lastIrCmd  = cmd;
  hasIrSignal = true;
  statusDirty = true;

  Serial.printf("[IR] Key=%s  CMD=0x%02X\n", key, cmd);

  if (strcmp(key, "LEFT") == 0) {
    tryChangePage(-1);
  } else if (strcmp(key, "RIGHT") == 0) {
    tryChangePage(+1);
  } else if (key[0] >= '1' && key[0] <= '8' && key[1] == '\0') {
    int idx = key[0] - '1';
    int prev = selectedMacro;
    selectedMacro = idx;
    if (currentPage == 1) {
      if (prev != selectedMacro) drawMacroTile(prev, false);
      drawMacroTile(selectedMacro, true);
    }
    Serial.printf("[MACRO] Triggered slot %d (%s)\n", idx + 1, MACRO_LABELS[idx]);
  }
}

void setup() {
  Serial.begin(115200);
  delay(300);
  Serial.println("\n=========================================");
  Serial.println("  MARCO — MILESTONE 2 POLISHED CONTROLS");
  Serial.println("=========================================");

  pinMode(PIN_JOY_SW, INPUT_PULLUP);
  analogReadResolution(12);

  IrReceiver.begin(PIN_IR_RX, DISABLE_LED_FEEDBACK);

  tft.init();
  tft.setRotation(1);
  tft.fillScreen(COL_BG);

  // Allocate zero-flicker off-screen sprites
  statusSpr.setColorDepth(16);
  statusSpr.createSprite(480, 42);
  eyeSpr.setColorDepth(16);
  eyeSpr.createSprite(240, 116);

  drawTabBar();
  drawPageContent();
  drawStatusBar();
  lastBlinkMs = millis();
}

void loop() {
  unsigned long now = millis();

  // 1. Read Joystick with hysteresis (FB-02)
  int xVal = analogRead(PIN_JOY_X);
  int yVal = analogRead(PIN_JOY_Y);
  bool swPressed = (digitalRead(PIN_JOY_SW) == LOW);

  String dir = "CENTER";

  if (xVal < JOY_TRIG_LOW) {
    dir = "LEFT";
    if (joyXArmed) {
      joyXArmed = false;
      tryChangePage(-1);
    }
  } else if (xVal > JOY_TRIG_HIGH) {
    dir = "RIGHT";
    if (joyXArmed) {
      joyXArmed = false;
      tryChangePage(+1);
    }
  } else if (xVal >= JOY_CENTER_MIN && xVal <= JOY_CENTER_MAX) {
    joyXArmed = true;
  }

  if (yVal < JOY_TRIG_LOW) {
    dir = "UP";
    if (joyYArmed) {
      joyYArmed = false;
      Serial.println("[JOY] UP");
    }
  } else if (yVal > JOY_TRIG_HIGH) {
    dir = "DOWN";
    if (joyYArmed) {
      joyYArmed = false;
      Serial.println("[JOY] DOWN");
    }
  } else if (yVal >= JOY_CENTER_MIN && yVal <= JOY_CENTER_MAX) {
    joyYArmed = true;
  }

  if (dir != lastDirStr) {
    lastDirStr = dir;
    statusDirty = true;
  }

  // Debounced SW click
  if (swPressed != (lastSwState == LOW) && (now - lastSwMs > 40)) {
    lastSwMs = now;
    lastSwState = swPressed ? LOW : HIGH;
    lastSwDraw = swPressed;
    statusDirty = true;
    if (swPressed) {
      Serial.printf("[JOY] SW CLICK on %s\n", TAB_NAMES[currentPage]);
    }
  }

  // 2. Read IR Remote (filter out UNKNOWN noise frames!)
  if (IrReceiver.decode()) {
    bool isRepeat = (IrReceiver.decodedIRData.flags & IRDATA_FLAGS_IS_REPEAT) != 0;
    bool isValid  = (IrReceiver.decodedIRData.protocol != UNKNOWN);

    if (isValid && !isRepeat) {
      handleIrCommand((uint8_t)IrReceiver.decodedIRData.command);
    }
    IrReceiver.resume();
  }

  // 3. Only redraw status bar when something actually changed (ZERO flicker!)
  if (statusDirty) {
    drawStatusBar();
  }

  // 4. Desk Buddy smooth sprite blink on Page 0
  if (currentPage == 0) {
    if (!isBlinking && (now - lastBlinkMs > 3200)) {
      isBlinking = true;
      drawDeskBuddyEyes(true);
      lastBlinkMs = now;
    } else if (isBlinking && (now - lastBlinkMs > 160)) {
      isBlinking = false;
      drawDeskBuddyEyes(false);
      lastBlinkMs = now;
    }
  }
}
