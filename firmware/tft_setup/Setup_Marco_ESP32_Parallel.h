// Marco — Custom TFT_eSPI Setup for 38-pin ESP32-WROOM-32 + 3.5" MCUFRIEND 8-Bit Parallel Shield
// Wiring reference: WIRING.md (Ribbon bundles R1 and R2)

#define USER_SETUP_ID 901

#define ESP32_PARALLEL

// Driver IC — start with ILI9486 (most common on blue 3.5" MCUFRIEND shields).
// If screen is blank or garbled, try swapping to ILI9488_DRIVER or ILI9481_DRIVER.
#define ILI9486_DRIVER

// Control pins (Ribbon R1)
#define TFT_RST  25  // LCD_RST -> G25 (Purple)
#define TFT_CS   26  // LCD_CS  -> G26 (Gray)
#define TFT_DC   27  // LCD_RS  -> G27 (White)
#define TFT_WR   14  // LCD_WR  -> G14 (Brown)
// LCD_RD is tied directly to 3V3 (Blue) -> TFT_RD omitted (defaults to -1)

// 8-bit Parallel Data Bus (D0 in R1, D1-D7 in R2) — all in GPIO 0..31 for fast single-register writes
#define TFT_D0   13  // LCD_D0 -> G13 (Black, in R1)
#define TFT_D1   16  // LCD_D1 -> G16 (Red)
#define TFT_D2   17  // LCD_D2 -> G17 (White)
#define TFT_D3   18  // LCD_D3 -> G18 (Purple)
#define TFT_D4   19  // LCD_D4 -> G19 (Blue)
#define TFT_D5   21  // LCD_D5 -> G21 (Green)
#define TFT_D6   22  // LCD_D6 -> G22 (Yellow)
#define TFT_D7   23  // LCD_D7 -> G23 (Orange)

// Fonts
#define LOAD_GLCD   // Font 1 (8px)
#define LOAD_FONT2  // Font 2 (16px)
#define LOAD_FONT4  // Font 4 (26px)
#define LOAD_FONT6  // Font 6 (48px digits)
#define LOAD_FONT7  // Font 7 (7-segment 48px)
#define LOAD_FONT8  // Font 8 (75px digits)
#define LOAD_GFXFF  // FreeFonts
#define SMOOTH_FONT
