// Marco — Milestone 1, Step 4: 3.5" 8-Bit Parallel TFT "Hello World" + Desk Buddy Preview
// Display: 480x320 Landscape (Rotation 1 or 3)

#include <Arduino.h>
#include <TFT_eSPI.h>

TFT_eSPI tft = TFT_eSPI();

// UGREEN-style glowing cyan-white eyes palette
constexpr uint16_t BG_COLOR   = TFT_BLACK;
constexpr uint16_t EYE_COLOR  = 0x7FFF; // Soft bright cyan
constexpr uint16_t TEXT_MUTED = 0x7BEF; // Cool gray

int eyeCenterY = 152;
int leftEyeX   = 175;
int rightEyeX  = 305;
int eyeW       = 70;
int eyeH       = 84;
int eyeR       = 22;

unsigned long lastBlink = 0;
bool isBlinking = false;
uint32_t blinkCount = 0;

void drawEyes(bool closed) {
  // Clear eye band only (flicker-free!)
  tft.fillRect(100, 95, 280, 120, BG_COLOR);

  if (!closed) {
    // Open glowing rounded eyes
    tft.fillRoundRect(leftEyeX - eyeW / 2,  eyeCenterY - eyeH / 2, eyeW, eyeH, eyeR, EYE_COLOR);
    tft.fillRoundRect(rightEyeX - eyeW / 2, eyeCenterY - eyeH / 2, eyeW, eyeH, eyeR, EYE_COLOR);

    // Subtle dark cute inner shine cutouts
    tft.fillCircle(leftEyeX - 14,  eyeCenterY - 18, 8, TFT_WHITE);
    tft.fillCircle(rightEyeX - 14, eyeCenterY - 18, 8, TFT_WHITE);
  } else {
    // Happy blink (^ ^) arcs / thick horizontal bars
    tft.fillRoundRect(leftEyeX - eyeW / 2,  eyeCenterY - 7, eyeW, 14, 7, EYE_COLOR);
    tft.fillRoundRect(rightEyeX - eyeW / 2, eyeCenterY - 7, eyeW, 14, 7, EYE_COLOR);
  }
}

void drawStaticChrome() {
  tft.fillScreen(BG_COLOR);

  // Subtle top header
  tft.setTextDatum(TC_DATUM);
  tft.setTextColor(EYE_COLOR, BG_COLOR);
  tft.drawString("MARCO  //  HELLO WORLD", 240, 16, 4);

  tft.setTextColor(TEXT_MUTED, BG_COLOR);
  tft.drawString("3.5\" 8-Bit Parallel TFT (480x320)", 240, 48, 2);

  // Subtle cute smile under eyes
  tft.fillRoundRect(222, 224, 36, 7, 3, EYE_COLOR);

  // Bottom RGB color verification bar (checks RGB vs BGR and color inversion!)
  int barY = 278;
  int barH = 26;
  int barW = 104;
  int gap  = 8;
  int startX = 20;

  tft.fillRoundRect(startX + (barW + gap) * 0, barY, barW, barH, 6, TFT_RED);
  tft.fillRoundRect(startX + (barW + gap) * 1, barY, barW, barH, 6, TFT_GREEN);
  tft.fillRoundRect(startX + (barW + gap) * 2, barY, barW, barH, 6, TFT_BLUE);
  tft.fillRoundRect(startX + (barW + gap) * 3, barY, barW, barH, 6, TFT_WHITE);

  tft.setTextDatum(MC_DATUM);
  tft.setTextColor(TFT_WHITE, TFT_RED);
  tft.drawString("RED",   startX + (barW + gap) * 0 + barW / 2, barY + barH / 2, 2);
  tft.setTextColor(TFT_BLACK, TFT_GREEN);
  tft.drawString("GREEN", startX + (barW + gap) * 1 + barW / 2, barY + barH / 2, 2);
  tft.setTextColor(TFT_WHITE, TFT_BLUE);
  tft.drawString("BLUE",  startX + (barW + gap) * 2 + barW / 2, barY + barH / 2, 2);
  tft.setTextColor(TFT_BLACK, TFT_WHITE);
  tft.drawString("WHITE", startX + (barW + gap) * 3 + barW / 2, barY + barH / 2, 2);
}

void setup() {
  Serial.begin(115200);
  delay(300);
  Serial.println("\n[Marco] Initializing 3.5\" 8-bit parallel TFT...");

  tft.init();
  tft.setRotation(1); // Landscape 480x320 (flip to 3 if upside down)

  Serial.printf("[Marco] TFT ready! Width=%d, Height=%d\n", tft.width(), tft.height());

  drawStaticChrome();
  drawEyes(false);
  lastBlink = millis();
}

void loop() {
  unsigned long now = millis();

  if (!isBlinking && (now - lastBlink > 3200)) {
    isBlinking = true;
    drawEyes(true);
    lastBlink = now;
  } else if (isBlinking && (now - lastBlink > 160)) {
    isBlinking = false;
    drawEyes(false);
    lastBlink = now;
    blinkCount++;
    Serial.printf("[Marco] Blink #%lu (^ ^)\n", (unsigned long)blinkCount);
  }
}
