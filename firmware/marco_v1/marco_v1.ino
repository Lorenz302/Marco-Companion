// Marco — v1.18: Wireless Mode (Wi-Fi TCP + UDP Discovery + Multi-SSID NVS + Pair-to-PC + Wi-Fi OTA!)
// v1.18:
//   - Full Wireless Mode over 2.4 GHz Wi-Fi (TCP port 38420 + UDP LAN discovery port 38421)
//   - "Pair to This PC" token auth (rejects unauthorized LAN clients) + up to 8 saved Wi-Fi networks in NVS
//   - Seamless USB <-> Wi-Fi transport switching & Wi-Fi OTA firmware updates (identical protocol to USB!)
// v1.17:
//   - KY-040 push-button (SW on P5) emits {"cmd":"KNOB_SW"} so Marco Companion runs any bound macro (default: Play/Pause!)
//   - Generic {"toast":"..."} command from Companion for clean, readable status toasts
// v1.16:
//   - Joystick Swap X/Y + Invert X + Invert Y (set from Marco Companion, saved in ESP32 NVS so it survives reboots & off-grid use)
//   - {"mute_state":bool} from Companion -> "Audio: MUTED / ON" toast (no more fake volume popup after knob press)
// v1.15 Fixes & Features:
//   - KY-040 Endless Rotary Encoder (CLK=SVP/36, DT=SVN/39, SW=P5/5): Interrupt-driven Gray-code quadrature volume control (+4%/-4% per click, push SW to Mute/Unmute!) — replaces old 270-deg potentiometer completely!
//   - USB Serial OTA (<Update.h>): Hands-free dual-partition app0/app1 firmware flashing from Marco Companion with CRC32 verification & live TFT progress bar!
//   - Keeps: PC-Rendered Unicode/JP Media Bitmap, RAM 80% RGB Threshold, Smooth Synced RGB, P4 Buzzer, 4KB UART RX Buffer, Full-Screen GIFs, Live Face Mirror, 10 Macros, 28 Chibi Faces

#include <Arduino.h>
#include <stdarg.h>
#include <time.h>
#include <sys/time.h>
#include <lwip/sockets.h>
#include <errno.h>
#include <WiFi.h>
#include <WiFiUdp.h>
#include <TFT_eSPI.h>
// v1.23: Lock IRremote to NEC-only + MARK_EXCESS_MICROS=200 (matches VS1838B +350us mark stretch) + 35% tolerance
#define DECODE_NEC
#define MARK_EXCESS_MICROS 200
#define TOLERANCE_FOR_DECODERS_MARK_OR_SPACE_MATCHING 35
#include <IRremote.hpp>
#include <ArduinoJson.h>
#include <LittleFS.h>
#include <AnimatedGIF.h>
#include <Update.h>
#include <Preferences.h>
using fs::File;

constexpr const char* MARCO_FW_VER = "v1.27";

enum FacePose {
  POSE_SLEEP = 0, POSE_SWEAT, POSE_VIBING, POSE_RAGE, POSE_SLEEPY_STIR,
  POSE_NEUTRAL, POSE_BLINK,
  POSE_HAPPY, POSE_UWU, POSE_OWO, POSE_STARRY, POSE_HEARTS,
  POSE_WINK_L, POSE_WINK_R, POSE_LOOK_L, POSE_LOOK_R, POSE_DAYDREAM,
  POSE_THINKING, POSE_YAWN, POSE_SMUG, POSE_SUS, POSE_DIZZY,
  POSE_SHOCKED, POSE_BLEP, POSE_SHADES, POSE_CAT, POSE_POUTY,
  POSE_GLITCH
};

struct SfxNote {
  uint16_t freq;
  uint16_t durMs;
};

// FB-24: Per-element typography presets (0=Small, 1=Normal, 2=Large/Bold)
struct FontPrefs {
  uint8_t tab       = 1; // 0=Font1, 1=Font2, 2=FreeSansBold9pt
  uint8_t macro     = 1; // 0=Font1, 1=Font2, 2=FreeSansBold9pt
  uint8_t telemetry = 1; // 0=Font2, 1=Font4, 2=FreeSansBold18pt
  uint8_t media     = 1; // 0=Font2, 1=Font4, 2=FreeSansBold12pt
  uint8_t status    = 1; // 0=Font1, 1=Font2, 2=FreeSansBold9pt
};

TFT_eSPI tft = TFT_eSPI();
TFT_eSprite statusSpr = TFT_eSprite(&tft); // 480x38 bottom bar
TFT_eSprite faceSpr   = TFT_eSprite(&tft); // 312x150 Desk Buddy canvas & Volume HUD inner sprite
TFT_eSprite cardSpr   = TFT_eSprite(&tft); // 140x168 reusable Telemetry card

// Hardware Pins (WIRING.md)
constexpr int PIN_JOY_X   = 34;
constexpr int PIN_JOY_Y   = 35;
constexpr int PIN_JOY_SW  = 32;
constexpr int PIN_IR_RX   = 33;
constexpr int PIN_BUZZER  = 4;
constexpr int PIN_ENC_CLK = 36; // SVP (Gray)
constexpr int PIN_ENC_DT  = 39; // SVN (Red)
constexpr int PIN_ENC_SW  = 5;  // P5  (Orange)

// Semantic Colors
constexpr uint16_t COL_GREEN   = 0x266B;
constexpr uint16_t COL_AMBER   = 0xF502;
constexpr uint16_t COL_GOLD    = 0xFEA0;
constexpr uint16_t COL_RED     = 0xF1E8;
constexpr uint16_t COL_PINK    = 0xFB56;
constexpr uint16_t COL_BLUSH   = 0xD2D1;
constexpr uint16_t COL_BLUE    = 0x3C9F;
constexpr uint16_t COL_MAGENTA = 0xF81F;

// Dynamic FFTP Theme Palette (default True Neutral Obsidian)
uint16_t colBg       = 0x0841;
uint16_t colCard     = 0x18C3;
uint16_t colCardHi   = 0x0A46;
uint16_t colBorder   = 0x3186;
uint16_t colAccent   = 0x0D3D;
uint16_t colAccentLt = 0x3E3F;
uint16_t colText     = 0xF7BE;
uint16_t colMuted    = 0x8410;
bool themeLightMode  = false;
bool rgbModeEnabled  = false;
float rgbHue         = 195.0f;
unsigned long lastRgbTickMs = 0;

FontPrefs fonts;

constexpr int MAX_PAGES = 6;
const char* TAB_NAMES[MAX_PAGES] = { "Buddy", "Macros", "Telemetry", "Media", "GIFs", "Print" };
int currentPage = 0;

// v1.21: Dynamic Bambu Lab A1 Print Monitor Tab (only visible while actively printing!)
bool bambuActive = false;
String bambuStateStr = "IDLE";
String bambuJob = "";
int bambuPct = 0;
int bambuEtaMin = 0;
int bambuLayer = 0;
int bambuTotalLayers = 0;
int bambuNozzle = 0;
int bambuNozzleTgt = 0;
int bambuBed = 0;
int bambuBedTgt = 0;
bool printDirty = false;

// v1.23: Rearrangeable base tab order (0=Buddy, 1=Macros, 2=Telemetry, 3=Media, 4=GIFs), persisted in NVS
uint8_t tabOrder[5] = { 0, 1, 2, 3, 4 };
uint8_t lastIrCmd = 0;
unsigned long lastIrRxMs = 0;
unsigned long lastIrRepeatMs = 0;

int visiblePageCount() {
  return bambuActive ? 6 : 5;
}

// Keep the user's last tab (default: GIFs) ALWAYS last; Print appears 2nd-to-last when active!
int pageIdAtSlot(int slot) {
  if (!bambuActive) return tabOrder[constrain(slot, 0, 4)];
  int s = constrain(slot, 0, 5);
  if (s < 4) return tabOrder[s];
  if (s == 4) return 5; // Print tab
  return tabOrder[4];   // Always keep user's last tab last
}

int slotOfPage(int pageId) {
  int n = visiblePageCount();
  for (int i = 0; i < n; i++) {
    if (pageIdAtSlot(i) == pageId) return i;
  }
  return 0;
}

// ============================================================================
// Milestone 4.6: Full-Screen Animated GIF Player (Dynamic RAM + True-Color BE!)
// ============================================================================
AnimatedGIF* gif = nullptr;
File gifPlayFile;
File gifUploadFile;
bool fsReady = false;
bool gifOpen = false;
bool gifPaused = false;
bool gifUploading = false;
String gifUploadName = "";
unsigned long nextGifFrameMs = 0;
int gifOffX = 0;
int gifOffY = 0;
int gifCanvasW = 0;
int gifCanvasH = 0;
int gifScale = 1;
uint16_t gifLineBuf[960]; // 480x2 for batched 2x scanline pushes (halves TFT setAddrWindow calls!)

constexpr int MAX_GIFS = 16;
String gifFiles[MAX_GIFS];
int gifCount = 0;
int currentGifIdx = 0;

// 10 Programmable Macro Labels (remote keys 1-9 and 0)
constexpr int NUM_MACROS = 10;
String macroLabels[NUM_MACROS] = {
  "1: Mute", "2: Deafen", "3: Snip", "4: Play/P", "5: Next",
  "6: Prev", "7: Calc",   "8: Desk", "9: Task",   "0: Lock"
};
int selectedMacro = 0;
int flashMacroIdx = -1;
unsigned long flashMacroUntil = 0;

// Live Telemetry State
bool pcConnected = false;
unsigned long lastPacketMs = 0;
int   cpuPct  = 0;
int   cpuTemp = 0;
int   gpuPct  = 0;
int   gpuTemp = 0;
int   ramPct  = 0;
float netUp   = 0.0f;
float netDown = 0.0f;
int   pcHour  = -1;
String pcTimeStr   = "";
String pcDateStr   = "";
long   tzOffsetSec = 8L * 3600L; // Default UTC+8; auto-synced from PC & persisted in NVS
bool   ntpConfigured = false;
bool   timeSynced = false;
int    lastClockMinute = -1;
unsigned long lastClockCheckMs = 0;
String localTimeStr = "";
String localDateStr = "";
String lastThemeKey = "";
String mediaTitle  = "";
String mediaArtist = "";
bool   mediaPlaying = false;
int    lastEmittedPose = -1;
int    lastEmittedBoop = -1;

// PC-Rendered 2-Bit RLE Unicode Media Bitmap (408x104 -> Japanese, CJK, Symbols, Monochrome Emoji!)
constexpr int MEDIA_BMP_W = 408;
constexpr int MEDIA_BMP_H = 104;
constexpr int MEDIA_BMP_ROW_BYTES = MEDIA_BMP_W / 4; // 102 bytes/row (4 px/byte, 2 bits/px)
constexpr int MEDIA_BMP_BYTES = MEDIA_BMP_ROW_BYTES * MEDIA_BMP_H; // 10,608 bytes
constexpr int MEDIA_BMP_SPLIT_Y = 70; // rows 0..69 = Title (colText), 70..103 = Artist (colMuted)
uint8_t mediaBmp[MEDIA_BMP_BYTES];
bool mediaBmpReady = false;
int mbOutPos = 0;
int mbRleState = 0; // 0=header, 1=literal run, 2=repeat value
int mbRleCount = 0;

void feedMediaRleByte(uint8_t v) {
  if (mbRleState == 0) {
    if (v < 128) {
      mbRleCount = (int)v + 1;
      mbRleState = 1;
    } else {
      mbRleCount = (int)(v - 128) + 2;
      mbRleState = 2;
    }
  } else if (mbRleState == 1) {
    if (mbOutPos < MEDIA_BMP_BYTES) mediaBmp[mbOutPos++] = v;
    mbRleCount--;
    if (mbRleCount <= 0) mbRleState = 0;
  } else if (mbRleState == 2) {
    for (int k = 0; k < mbRleCount && mbOutPos < MEDIA_BMP_BYTES; k++) {
      mediaBmp[mbOutPos++] = v;
    }
    mbRleState = 0;
  }
}

uint16_t bswap16(uint16_t c) {
  return (uint16_t)((c >> 8) | (c << 8));
}

uint16_t blend565Be(uint16_t bg, uint16_t fg, uint8_t level) {
  if (level == 0) return bswap16(bg);
  if (level >= 3) return bswap16(fg);
  int r0 = (bg >> 11) & 0x1F, g0 = (bg >> 5) & 0x3F, b0 = bg & 0x1F;
  int r1 = (fg >> 11) & 0x1F, g1 = (fg >> 5) & 0x3F, b1 = fg & 0x1F;
  int r = (r0 * (3 - level) + r1 * level + 1) / 3;
  int g = (g0 * (3 - level) + g1 * level + 1) / 3;
  int b = (b0 * (3 - level) + b1 * level + 1) / 3;
  uint16_t c = (uint16_t)((r << 11) | (g << 5) | b);
  return bswap16(c);
}

// FB-27: Clean Full-Area Volume HUD State (Style A)
bool volOverlayActive = false;
bool volOverlayCleared = false;
int  volOverlayPct    = 50;
unsigned long volOverlayUntil = 0;

// USB Serial OTA State (<Update.h> dual-partition app0/app1)
bool     otaActive = false;
uint32_t otaTotalSize = 0;
uint32_t otaWritten = 0;
uint32_t otaExpectedCrc = 0;
uint32_t otaRunningCrc = 0xFFFFFFFFUL;
int      otaExpectedChunk = 0;
int      otaLastDrawnPct = -1;

uint32_t crc32Update(uint32_t crc, const uint8_t* data, size_t len) {
  for (size_t i = 0; i < len; i++) {
    crc ^= data[i];
    for (int b = 0; b < 8; b++) {
      crc = (crc >> 1) ^ (0xEDB88320UL & (uint32_t)-(int32_t)(crc & 1));
    }
  }
  return crc;
}

// Toast & dirty flags
String toastText = "Ready";
unsigned long toastUntil = 0;
bool statusDirty = true;
bool statsDirty  = false;
bool mediaDirty  = false;
bool buddyFooterDirty = false;
bool heavyRedrawFlag = false;

// ============================================================================
// FB-24: Per-Element Typography Drawing Helpers
// ============================================================================
void drawStyledText(TFT_eSPI& dst, const String& s, int x, int y, uint8_t level, bool isLargeSlot) {
  if (!isLargeSlot) {
    // Tab / Macro / Status: 0=Small(Font1), 1=Normal(Font2), 2=Bold(FreeSansBold9pt)
    if (level == 0) {
      dst.setFreeFont(nullptr);
      dst.drawString(s, x, y, 1);
    } else if (level >= 2) {
      dst.setFreeFont(&FreeSansBold9pt7b);
      dst.drawString(s, x, y);
      dst.setFreeFont(nullptr);
    } else {
      dst.setFreeFont(nullptr);
      dst.drawString(s, x, y, 2);
    }
  } else {
    // Media Title: 0=Small(Font2), 1=Normal(Font4), 2=Bold(FreeSansBold12pt)
    if (level == 0) {
      dst.setFreeFont(nullptr);
      dst.drawString(s, x, y, 2);
    } else if (level >= 2) {
      dst.setFreeFont(&FreeSansBold12pt7b);
      dst.drawString(s, x, y);
      dst.setFreeFont(nullptr);
    } else {
      dst.setFreeFont(nullptr);
      dst.drawString(s, x, y, 4);
    }
  }
}

void drawStyledSpriteText(TFT_eSprite& dst, const String& s, int x, int y, uint8_t level, bool isBigStat) {
  if (!isBigStat) {
    if (level == 0) {
      dst.setFreeFont(nullptr);
      dst.drawString(s, x, y, 1);
    } else if (level >= 2) {
      dst.setFreeFont(&FreeSansBold9pt7b);
      dst.drawString(s, x, y);
      dst.setFreeFont(nullptr);
    } else {
      dst.setFreeFont(nullptr);
      dst.drawString(s, x, y, 2);
    }
  } else {
    // Telemetry big values: 0=Small(Font2), 1=Normal(Font4), 2=Large Bold(FreeSansBold18pt)
    if (level == 0) {
      dst.setFreeFont(nullptr);
      dst.drawString(s, x, y, 2);
    } else if (level >= 2) {
      dst.setFreeFont(&FreeSansBold18pt7b);
      dst.drawString(s, x, y);
      dst.setFreeFont(nullptr);
    } else {
      dst.setFreeFont(nullptr);
      dst.drawString(s, x, y, 4);
    }
  }
}

// ============================================================================
// Color / Theme Helpers
// ============================================================================
uint16_t rgb888To565(uint8_t r, uint8_t g, uint8_t b) {
  return ((r & 0xF8) << 8) | ((g & 0xFC) << 3) | (b >> 3);
}

bool parseHexColor(const String& hex, uint8_t& r, uint8_t& g, uint8_t& b) {
  String s = hex;
  s.trim();
  if (s.startsWith("#")) s = s.substring(1);
  if (s.length() != 6) return false;
  long val = strtol(s.c_str(), nullptr, 16);
  r = (val >> 16) & 0xFF;
  g = (val >> 8) & 0xFF;
  b = val & 0xFF;
  return true;
}

uint16_t mix565(uint8_t r1, uint8_t g1, uint8_t b1, uint8_t r2, uint8_t g2, uint8_t b2, float t) {
  uint8_t r = (uint8_t)(r1 + (r2 - r1) * t);
  uint8_t g = (uint8_t)(g1 + (g2 - g1) * t);
  uint8_t b = (uint8_t)(b1 + (b2 - b1) * t);
  return rgb888To565(r, g, b);
}

void hsvToRgb888(float hDeg, float s, float v, uint8_t& r, uint8_t& g, uint8_t& b) {
  float h = fmodf(hDeg, 360.0f);
  if (h < 0) h += 360.0f;
  float c = v * s;
  float x = c * (1.0f - fabsf(fmodf(h / 60.0f, 2.0f) - 1.0f));
  float m = v - c;
  float rf = 0, gf = 0, bf = 0;
  if (h < 60)       { rf = c; gf = x; bf = 0; }
  else if (h < 120) { rf = x; gf = c; bf = 0; }
  else if (h < 180) { rf = 0; gf = c; bf = x; }
  else if (h < 240) { rf = 0; gf = x; bf = c; }
  else if (h < 300) { rf = x; gf = 0; bf = c; }
  else              { rf = c; gf = 0; bf = x; }
  r = (uint8_t)((rf + m) * 255.0f);
  g = (uint8_t)((gf + m) * 255.0f);
  b = (uint8_t)((bf + m) * 255.0f);
}

void setAccentFromRgb(uint8_t r, uint8_t g, uint8_t b) {
  colAccent = rgb888To565(r, g, b);
  if (themeLightMode) {
    colAccentLt = mix565(r, g, b, 10, 14, 20, 0.14f);
    colCardHi   = mix565(r, g, b, 255, 255, 255, 0.80f);
  } else {
    colAccentLt = mix565(r, g, b, 255, 255, 255, 0.10f);
    colCardHi   = mix565(r, g, b, 12, 12, 14, 0.76f);
  }
}

void applySurfaceTheme(bool lightMode, const String& customBgHex) {
  themeLightMode = lightMode;
  uint8_t br = 10, bg = 10, bb = 10;
  if (lightMode) {
    br = 244; bg = 244; bb = 246;
  }
  if (customBgHex.length() >= 6) {
    parseHexColor(customBgHex, br, bg, bb);
  }
  colBg = rgb888To565(br, bg, bb);
  if (lightMode) {
    colCard   = mix565(br, bg, bb, 255, 255, 255, 0.78f);
    colBorder = mix565(br, bg, bb, 155, 160, 170, 0.65f);
    colText   = rgb888To565(18, 22, 28);
    colMuted  = rgb888To565(96, 104, 116);
  } else {
    colCard   = mix565(br, bg, bb, 255, 255, 255, 0.08f);
    colBorder = mix565(br, bg, bb, 255, 255, 255, 0.18f);
    colText   = 0xF7BE;
    colMuted  = 0x8410;
  }
}

// ============================================================================
// Non-Blocking Passive Buzzer SFX Engine (P4)
// ============================================================================
constexpr int SFX_MAX = 6;
SfxNote sfxQueue[SFX_MAX];
int sfxLen = 0;
int sfxIdx = 0;
unsigned long sfxNextMs = 0;
bool buzzerMuted = false;

void queueSfx(const SfxNote* notes, int count) {
  if (buzzerMuted || count <= 0) return;
  sfxLen = min(count, SFX_MAX);
  for (int i = 0; i < sfxLen; i++) sfxQueue[i] = notes[i];
  sfxIdx = 0;
  sfxNextMs = 0;
}

void sfxClick()        { const SfxNote n[] = {{1750, 18}}; queueSfx(n, 1); }
void sfxWall()         { const SfxNote n[] = {{280, 26}}; queueSfx(n, 1); }
void sfxMacro()        { const SfxNote n[] = {{1250, 24}, {1850, 34}}; queueSfx(n, 2); }
void sfxBoopHappy()    { const SfxNote n[] = {{1100, 35}, {1560, 45}}; queueSfx(n, 2); }
void sfxBoopConfused() { const SfxNote n[] = {{880, 40}, {740, 55}}; queueSfx(n, 2); }
void sfxBoopAnnoyed()  { const SfxNote n[] = {{420, 55}, {310, 80}}; queueSfx(n, 2); }
void sfxBoopSleepy()   { const SfxNote n[] = {{520, 60}, {390, 90}}; queueSfx(n, 2); }
void sfxBoopRage()     { const SfxNote n[] = {{360, 45}, {260, 45}, {360, 45}, {210, 95}}; queueSfx(n, 4); }
void sfxStartup()      { const SfxNote n[] = {{1046, 55}, {1318, 55}, {1568, 85}}; queueSfx(n, 3); }

void updateSfx(unsigned long now) {
  if (sfxIdx >= sfxLen) return;
  if (now >= sfxNextMs) {
    if (sfxQueue[sfxIdx].freq > 0) {
      tone(PIN_BUZZER, sfxQueue[sfxIdx].freq, sfxQueue[sfxIdx].durMs);
    } else {
      noTone(PIN_BUZZER);
    }
    sfxNextMs = now + sfxQueue[sfxIdx].durMs + 8;
    sfxIdx++;
  }
}

// ============================================================================
// v1.18: Wireless Mode (Multi-SSID NVS + Token Auth TCP + UDP LAN Discovery)
// ============================================================================
constexpr int MAX_WIFI_NETS = 8;
constexpr uint16_t MARCO_TCP_PORT = 38420;
constexpr uint16_t MARCO_UDP_PORT = 38421;

struct WifiCred {
  String ssid;
  String pass;
};

WifiCred wifiNets[MAX_WIFI_NETS];
int wifiNetCount = 0;
int wifiLastIdx = 0;
int wifiTryIdx = 0;
String pairToken = "";
String pairedPcName = "";
String marcoDeviceId = "";

WiFiServer wifiServer(MARCO_TCP_PORT);
WiFiClient wifiClient;
WiFiUDP wifiUdp;
bool wifiServerStarted = false;
bool wifiClientAuthed = false;
unsigned long wifiClientAuthDeadline = 0;
bool activeLinkIsWifi = false;
bool wifiWasConnected = false;
unsigned long wifiAttemptStartMs = 0;
unsigned long lastUdpBeaconMs = 0;
String wifiBuf;

void resetWifiClient(const char* reason = nullptr) {
  if (reason != nullptr) {
    Serial.printf("[WIFI] resetWifiClient (%s) authed=%d connected=%d heap=%u\n",
                  reason, (int)wifiClientAuthed, (int)wifiClient.connected(), (unsigned)ESP.getFreeHeap());
  }
  wifiClient.stop();
  wifiClientAuthed = false;
  activeLinkIsWifi = false;
  wifiBuf = "";
  lastUdpBeaconMs = 0; // Resume UDP LAN discovery beacons immediately
}

void handleDisconnect();

// Non-blocking TCP send: avoids ESP32 NetworkClient::write()'s 10-second select() hang when peer stalls
bool wifiWriteSafe(const uint8_t* data, size_t len, bool* fatalErr = nullptr) {
  if (fatalErr) *fatalErr = false;
  if (!wifiClient || !wifiClient.connected()) {
    if (fatalErr) *fatalErr = true;
    return false;
  }
  int sock = wifiClient.fd();
  if (sock < 0) {
    if (fatalErr) *fatalErr = true;
    return false;
  }
  size_t sentTotal = 0;
  unsigned long startMs = millis();
  while (sentTotal < len) {
    fd_set wfds;
    FD_ZERO(&wfds);
    FD_SET(sock, &wfds);
    struct timeval tv;
    tv.tv_sec = 0;
    tv.tv_usec = 20000; // 20ms max wait per chunk so loop()/joystick never freezes
    int ready = select(sock + 1, nullptr, &wfds, nullptr, &tv);
    if (ready < 0) {
      if (fatalErr) *fatalErr = true;
      return false;
    }
    if (ready == 0) {
      if (millis() - startMs >= 35) return false;
      continue;
    }
    int n = send(sock, data + sentTotal, len - sentTotal, MSG_DONTWAIT);
    if (n > 0) {
      sentTotal += (size_t)n;
    } else if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) {
      if (millis() - startMs >= 35) return false;
    } else {
      if (fatalErr) *fatalErr = true;
      return false;
    }
  }
  return true;
}

void sendJsonLine(const String& line) {
  if (activeLinkIsWifi && wifiClient && wifiClient.connected() && wifiClientAuthed) {
    String pkt = line + "\n";
    bool fatal = false;
    if (!wifiWriteSafe((const uint8_t*)pkt.c_str(), pkt.length(), &fatal) && fatal) {
      bool wasActive = pcConnected;
      resetWifiClient("tx_fatal");
      if (wasActive) handleDisconnect();
    }
  } else {
    Serial.println(line);
  }
}

void sendJsonf(const char* fmt, ...) {
  char buf[384];
  va_list ap;
  va_start(ap, fmt);
  int n = vsnprintf(buf, sizeof(buf), fmt, ap);
  va_end(ap);
  if (n <= 0) return;
  size_t len = min((size_t)n, sizeof(buf) - 1);
  if (activeLinkIsWifi && wifiClient && wifiClient.connected() && wifiClientAuthed) {
    bool fatal = false;
    if (!wifiWriteSafe((const uint8_t*)buf, len, &fatal) && fatal) {
      bool wasActive = pcConnected;
      resetWifiClient("tx_fatal");
      if (wasActive) handleDisconnect();
    }
  } else {
    Serial.print(buf);
  }
}

void flushActiveTransport() {
  if (!activeLinkIsWifi) {
    Serial.flush();
  }
}

void drawPageContent();
void showVolumeOverlay(int pct);
void showToast(const String& msg, unsigned long durationMs = 1800);

// ============================================================================
// KY-040 Endless Rotary Volume Encoder (CLK=SVP/36, DT=SVN/39, SW=P5/5)
// ============================================================================
volatile int32_t encQuarterSteps = 0;
volatile uint8_t encPrevAB = 0;
constexpr int ENC_COUNTS_PER_DETENT = 4; // 4 quadrature edges per full detent
static const int8_t ENC_LUT[16] = {
   0, -1,  1,  0,
   1,  0,  0, -1,
  -1,  0,  0,  1,
   0,  1, -1,  0
};

bool lastEncSwState = HIGH;
unsigned long lastEncSwMs = 0;
unsigned long lastEncTxMs = 0;

void IRAM_ATTR onEncoderEdge() {
  uint32_t in1 = GPIO.in1.val;
  uint8_t curAB = (uint8_t)((((in1 >> 4) & 1U) << 1) | ((in1 >> 7) & 1U)); // GPIO36=bit4, GPIO39=bit7
  encQuarterSteps += ENC_LUT[(encPrevAB << 2) | curAB];
  encPrevAB = curAB;
}

void updateVolumeEncoder(unsigned long now) {
  if (otaActive) {
    encQuarterSteps = 0;
    return;
  }

  // Drain accumulated quadrature detents smoothly without dropping fast spins
  if (now - lastEncTxMs >= 28) {
    noInterrupts();
    int32_t steps = encQuarterSteps;
    int detent = 0;
    if (steps >= ENC_COUNTS_PER_DETENT) {
      detent = 1;
      encQuarterSteps = steps - ENC_COUNTS_PER_DETENT;
    } else if (steps <= -ENC_COUNTS_PER_DETENT) {
      detent = -1;
      encQuarterSteps = steps + ENC_COUNTS_PER_DETENT;
    }
    interrupts();

    if (detent != 0) {
      lastEncTxMs = now;
      sendJsonf("{\"cmd\":\"MEDIA\",\"action\":\"%s\"}\n", (detent < 0) ? "VOL_UP" : "VOL_DOWN");
    }
  }

  // Push-button (SW on P5) -> Programmable Knob Macro (default: Play/Pause in Companion!)
  bool swDown = (digitalRead(PIN_ENC_SW) == LOW);
  if (swDown != (lastEncSwState == LOW) && (now - lastEncSwMs > 50)) {
    lastEncSwMs = now;
    lastEncSwState = swDown ? LOW : HIGH;
    if (swDown) {
      sfxClick();
      if (pcConnected) {
        sendJsonLine("{\"cmd\":\"KNOB_SW\"}");
      } else {
        showToast("PC Offline", 1400);
      }
    }
  }
}

constexpr int JOY_TRIG_LOW   = 1000;
constexpr int JOY_TRIG_HIGH  = 3100;
constexpr int JOY_CENTER_MIN = 1450;
constexpr int JOY_CENTER_MAX = 2450;
constexpr unsigned long JOY_COOLDOWN_MS = 150;

bool joyXArmed = true;
bool joyYArmed = true;
unsigned long lastJoyMoveMs = 0;
bool lastSwState = HIGH;
unsigned long lastSwMs = 0;

// v1.16: Joystick orientation (any mounting rotation = swap + invert combo). Persisted in NVS.
Preferences prefs;
bool joySwapXY = false;
bool joyInvX   = false;
bool joyInvY   = false;

void loadJoystickPrefs() {
  if (prefs.begin("marco", true)) {
    joySwapXY = prefs.getBool("jswap", false);
    joyInvX   = prefs.getBool("jinvx", false);
    joyInvY   = prefs.getBool("jinvy", false);
    String ord = prefs.getString("tabord", "");
    if (ord.length() == 5) {
      uint8_t cand[5];
      bool seen[5] = { false, false, false, false, false };
      bool valid = true;
      for (int i = 0; i < 5; i++) {
        int v = ord.charAt(i) - '0';
        if (v < 0 || v > 4 || seen[v]) { valid = false; break; }
        seen[v] = true;
        cand[i] = (uint8_t)v;
      }
      if (valid) {
        for (int i = 0; i < 5; i++) tabOrder[i] = cand[i];
      }
    }
    prefs.end();
  }
}

bool applyTabOrderPrefs(const uint8_t cand[5]) {
  bool seen[5] = { false, false, false, false, false };
  for (int i = 0; i < 5; i++) {
    if (cand[i] > 4 || seen[cand[i]]) return false;
    seen[cand[i]] = true;
  }
  bool changed = false;
  for (int i = 0; i < 5; i++) {
    if (tabOrder[i] != cand[i]) changed = true;
    tabOrder[i] = cand[i];
  }
  if (!changed) return false;
  char buf[6];
  for (int i = 0; i < 5; i++) buf[i] = (char)('0' + tabOrder[i]);
  buf[5] = '\0';
  if (prefs.begin("marco", false)) {
    prefs.putString("tabord", buf);
    prefs.end();
  }
  return true;
}

// Returns true if anything changed (only writes flash when it actually changed)
bool applyJoystickPrefs(bool swapXY, bool invX, bool invY) {
  if (swapXY == joySwapXY && invX == joyInvX && invY == joyInvY) return false;
  joySwapXY = swapXY;
  joyInvX   = invX;
  joyInvY   = invY;
  if (prefs.begin("marco", false)) {
    prefs.putBool("jswap", joySwapXY);
    prefs.putBool("jinvx", joyInvX);
    prefs.putBool("jinvy", joyInvY);
    prefs.end();
  }
  joyXArmed = false; // wait for stick to return to center before the next move
  joyYArmed = false;
  return true;
}

void loadWifiPrefs() {
  wifiNetCount = 0;
  wifiLastIdx = 0;
  pairToken = "";
  pairedPcName = "";
  if (prefs.begin("marco", true)) {
    pairToken = prefs.getString("ptok", "");
    pairedPcName = prefs.getString("ppc", "");
    tzOffsetSec = prefs.getLong("tzoff", 8L * 3600L);
    int cnt = constrain((int)prefs.getUChar("wcnt", 0), 0, MAX_WIFI_NETS);
    wifiLastIdx = constrain((int)prefs.getUChar("wlast", 0), 0, max(0, cnt - 1));
    for (int i = 0; i < cnt; i++) {
      String ks = "w" + String(i) + "s";
      String kp = "w" + String(i) + "p";
      String s = prefs.getString(ks.c_str(), "");
      String p = prefs.getString(kp.c_str(), "");
      if (s.length() > 0 && wifiNetCount < MAX_WIFI_NETS) {
        wifiNets[wifiNetCount].ssid = s;
        wifiNets[wifiNetCount].pass = p;
        wifiNetCount++;
      }
    }
    prefs.end();
  }
  if (wifiLastIdx >= wifiNetCount) wifiLastIdx = 0;
}

void saveTzOffsetPref(long newTzSec) {
  if (newTzSec == tzOffsetSec) return;
  tzOffsetSec = newTzSec;
  if (prefs.begin("marco", false)) {
    prefs.putLong("tzoff", tzOffsetSec);
    prefs.end();
  }
  lastClockMinute = -1;
}

void startNtpSync() {
  // Non-blocking SNTP sync in UTC; tzOffsetSec is applied in updateLocalClock()
  configTime(0, 0, "pool.ntp.org", "time.google.com", "time.nist.gov");
  ntpConfigured = true;
}

void updateLocalClock(unsigned long now) {
  if (now - lastClockCheckMs < 500) return;
  lastClockCheckMs = now;

  time_t t = time(nullptr);
  if (t < 1704067200L) return; // Not yet synced (< 2024-01-01)

  timeSynced = true;
  time_t localT = t + tzOffsetSec;
  struct tm tmLocal;
  gmtime_r(&localT, &tmLocal);

  if (tmLocal.tm_min != lastClockMinute || localTimeStr.length() == 0) {
    lastClockMinute = tmLocal.tm_min;
    int hr12 = tmLocal.tm_hour % 12;
    if (hr12 == 0) hr12 = 12;
    const char* ampm = (tmLocal.tm_hour >= 12) ? "PM" : "AM";
    char tBuf[16];
    snprintf(tBuf, sizeof(tBuf), "%d:%02d %s", hr12, tmLocal.tm_min, ampm);
    localTimeStr = String(tBuf);

    static const char* WDAYS[7] = { "Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat" };
    static const char* MONTHS[12] = { "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec" };
    char dBuf[20];
    snprintf(dBuf, sizeof(dBuf), "%s, %s %d",
             WDAYS[constrain(tmLocal.tm_wday, 0, 6)],
             MONTHS[constrain(tmLocal.tm_mon, 0, 11)],
             tmLocal.tm_mday);
    localDateStr = String(dBuf);

    if (!pcConnected) {
      pcHour = tmLocal.tm_hour;
      statusDirty = true;
      buddyFooterDirty = true;
    }
  }
}

void saveWifiPrefs() {
  if (prefs.begin("marco", false)) {
    prefs.putString("ptok", pairToken);
    prefs.putString("ppc", pairedPcName);
    prefs.putUChar("wcnt", (uint8_t)wifiNetCount);
    prefs.putUChar("wlast", (uint8_t)wifiLastIdx);
    for (int i = 0; i < MAX_WIFI_NETS; i++) {
      String ks = "w" + String(i) + "s";
      String kp = "w" + String(i) + "p";
      if (i < wifiNetCount) {
        prefs.putString(ks.c_str(), wifiNets[i].ssid);
        prefs.putString(kp.c_str(), wifiNets[i].pass);
      } else {
        prefs.remove(ks.c_str());
        prefs.remove(kp.c_str());
      }
    }
    prefs.end();
  }
}

void startWifiAttempt(int idx) {
  if (wifiNetCount <= 0 || pairToken.length() == 0) return;
  wifiTryIdx = idx % wifiNetCount;
  wifiAttemptStartMs = millis();
  if (WiFi.getMode() != WIFI_STA) {
    WiFi.mode(WIFI_STA);
  }
  WiFi.setSleep(false);
  WiFi.setAutoReconnect(true);
  WiFi.begin(wifiNets[wifiTryIdx].ssid.c_str(), wifiNets[wifiTryIdx].pass.c_str());
}

void emitWifiInfo() {
  JsonDocument doc;
  JsonObject wi = doc["wifi_info"].to<JsonObject>();
  bool isWifiUp = (WiFi.status() == WL_CONNECTED);
  wi["paired"] = (pairToken.length() > 0 && wifiNetCount > 0);
  wi["connected"] = isWifiUp;
  wi["ssid"] = isWifiUp ? WiFi.SSID() : "";
  wi["ip"] = isWifiUp ? WiFi.localIP().toString() : "";
  wi["rssi"] = isWifiUp ? WiFi.RSSI() : 0;
  wi["id"] = marcoDeviceId;
  wi["pc"] = pairedPcName;
  JsonArray arr = wi["ssids"].to<JsonArray>();
  for (int i = 0; i < wifiNetCount; i++) arr.add(wifiNets[i].ssid);
  String out;
  serializeJson(doc, out);
  sendJsonLine(out);
}

// ============================================================================
// 25+ Expressive Animated Chibi Faces + Stare Pacing + Boop Annoyance
// ============================================================================
constexpr int IDLE_POOL_SIZE = 21;
const FacePose IDLE_POOL[IDLE_POOL_SIZE] = {
  POSE_HAPPY, POSE_UWU, POSE_OWO, POSE_STARRY, POSE_HEARTS,
  POSE_WINK_L, POSE_WINK_R, POSE_LOOK_L, POSE_LOOK_R, POSE_DAYDREAM,
  POSE_THINKING, POSE_YAWN, POSE_SMUG, POSE_SUS, POSE_DIZZY,
  POSE_SHOCKED, POSE_BLEP, POSE_SHADES, POSE_CAT, POSE_POUTY,
  POSE_GLITCH
};

int shuffleBag[IDLE_POOL_SIZE];
int shuffleIdx = IDLE_POOL_SIZE;

FacePose currentPose = POSE_SLEEP;
unsigned long poseEndMs = 0;
unsigned long sleepStirUntil = 0;
unsigned long stareStartMs = 0;
unsigned long nextStareCheckMs = 0;
unsigned long nextBlinkMs = 0;
unsigned long lastAnimFrameMs = 0;
int animTick = 0;
String lastPeriodStr = "";

int boopCount = 0;
unsigned long lastBoopMs = 0;
constexpr unsigned long BOOP_COOLDOWN_RESET_MS = 10000;

String serialBuf;

void refillShuffleBag() {
  for (int i = 0; i < IDLE_POOL_SIZE; i++) shuffleBag[i] = i;
  for (int i = IDLE_POOL_SIZE - 1; i > 0; i--) {
    int j = random(0, i + 1);
    int tmp = shuffleBag[i];
    shuffleBag[i] = shuffleBag[j];
    shuffleBag[j] = tmp;
  }
  shuffleIdx = 0;
}

const char* timePeriodLabel() {
  if (!pcConnected) return "Off-the-Grid";
  if (pcHour < 0)   return "PC Live";
  if (pcHour >= 22 || pcHour < 5)  return "Late Night";
  if (pcHour >= 5  && pcHour < 12) return "Morning";
  if (pcHour >= 12 && pcHour < 17) return "Afternoon";
  return "Evening";
}

FacePose pickNextPersonalityPose() {
  if (mediaPlaying && random(0, 100) < 22) return POSE_VIBING;

  if (pcHour >= 22 || (pcHour >= 0 && pcHour < 5)) {
    int r = random(0, 100);
    if (r < 30) return POSE_YAWN;
    if (r < 44) return POSE_DAYDREAM;
    if (r < 56) return POSE_UWU;
  } else if (pcHour >= 5 && pcHour < 12) {
    int r = random(0, 100);
    if (r < 18) return POSE_HAPPY;
    if (r < 32) return POSE_STARRY;
    if (r < 44) return POSE_CAT;
  } else if (pcHour >= 12 && pcHour < 17) {
    int r = random(0, 100);
    if (r < 22) return POSE_SWEAT;
    if (r < 38) return POSE_SHADES;
  }

  if (shuffleIdx >= IDLE_POOL_SIZE) refillShuffleBag();
  FacePose p = IDLE_POOL[shuffleBag[shuffleIdx++]];
  if (pcHour >= 5 && pcHour < 12 && p == POSE_YAWN) p = POSE_HAPPY;
  return p;
}

unsigned long poseDurationMs(FacePose p) {
  switch (p) {
    case POSE_BLINK:       return 140;
    case POSE_GLITCH:      return 650;
    case POSE_SHOCKED:     return 1150;
    case POSE_WINK_L:
    case POSE_WINK_R:      return 1000;
    case POSE_SLEEPY_STIR: return 1600;
    case POSE_YAWN:        return 2400;
    case POSE_VIBING:      return 2800;
    case POSE_SHADES:      return 2600;
    case POSE_THINKING:    return 2400;
    case POSE_DAYDREAM:    return 2400;
    case POSE_RAGE:        return 2400;
    case POSE_DIZZY:       return 2000;
    case POSE_SUS:         return 2100;
    default:               return random(1800, 2800);
  }
}

uint16_t tempColor(int tempC) {
  if (tempC >= 80) return COL_RED;
  if (tempC >= 68) return COL_AMBER;
  return colText;
}

uint16_t pctColor(int pct) {
  if (pct >= 85) return COL_RED;
  if (pct >= 65) return COL_AMBER;
  return colAccent;
}

uint16_t ramPctColor(int pct) {
  if (pct >= 92) return COL_RED;
  if (pct >= 80) return COL_AMBER;
  return colAccent;
}

void showToast(const String& msg, unsigned long durationMs) {
  toastText = msg;
  toastUntil = millis() + durationMs;
  statusDirty = true;
}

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

// ============================================================================
// Page-Scoped Sprite RAM Helpers (prevents heap starvation across Buddy/Telemetry/GIFs!)
// ============================================================================
void closeActiveGif();

void freeFaceSprite() {
  if (faceSpr.created()) faceSpr.deleteSprite();
}

void freeCardSprite() {
  if (cardSpr.created()) cardSpr.deleteSprite();
}

bool ensureFaceSprite() {
  if (faceSpr.created()) return true;
  freeCardSprite();
  faceSpr.setColorDepth(16);
  if (faceSpr.createSprite(312, 150) != nullptr) return true;
  faceSpr.setColorDepth(8);
  return faceSpr.createSprite(312, 150) != nullptr;
}

// Returns the exact background color rendered by faceSpr (matches 16-bit colBg or quantized 8-bit fallback so zero box border!)
uint16_t faceBgColor() {
  if (faceSpr.created() && faceSpr.getColorDepth() == 8) {
    return tft.color8to16(tft.color16to8(colBg));
  }
  return colBg;
}

bool ensureCardSprite() {
  if (cardSpr.created()) return true;
  freeFaceSprite();
  cardSpr.setColorDepth(16);
  if (cardSpr.createSprite(140, 168) != nullptr) return true;
  cardSpr.setColorDepth(8);
  return cardSpr.createSprite(140, 168) != nullptr;
}

// ============================================================================
// FB-27: Style A — Clean Full-Area Android Volume HUD (ZERO ugly rectangular cutout!)
// ============================================================================
void drawVolumeOverlay(int pct) {
  pct = constrain(pct, 0, 100);
  closeActiveGif();
  if (!ensureFaceSprite()) return;

  // Clear the entire content area ONCE cleanly on activation -> seamless full-screen HUD!
  if (!volOverlayCleared) {
    tft.fillRect(0, 42, 480, 240, faceBgColor());
    volOverlayCleared = true;
  }

  faceSpr.fillSprite(colBg);

  // Sleek centered HUD card inside 312x150 (matches colBg seamlessly — zero harsh cutout box!)
  int cx = 4, cy = 10, cw = 304, ch = 130;
  faceSpr.fillRoundRect(cx, cy, cw, ch, 18, colCard);
  faceSpr.drawRoundRect(cx, cy, cw, ch, 18, colAccent);

  // Speaker icon + MASTER VOLUME label + GIANT easy-to-read %
  int ix = cx + 24, iy = cy + 38;
  uint16_t iconCol = (pct == 0) ? COL_RED : colAccentLt;
  faceSpr.fillRect(ix, iy - 6, 8, 12, iconCol);
  faceSpr.fillTriangle(ix + 7, iy - 6, ix + 7, iy + 6, ix + 18, iy - 13, iconCol);
  faceSpr.fillTriangle(ix + 7, iy - 6, ix + 7, iy + 6, ix + 18, iy + 13, iconCol);
  faceSpr.fillTriangle(ix + 18, iy - 13, ix + 18, iy + 13, ix + 7, iy, iconCol);

  if (pct == 0) {
    faceSpr.drawLine(ix + 22, iy - 7, ix + 32, iy + 7, COL_RED);
    faceSpr.drawLine(ix + 32, iy - 7, ix + 22, iy + 7, COL_RED);
  } else {
    faceSpr.drawArc(ix + 19, iy, 10, 8, 45, 135, iconCol, colCard, true);
    if (pct >= 45) faceSpr.drawArc(ix + 19, iy, 17, 15, 40, 140, iconCol, colCard, true);
  }

  faceSpr.setTextDatum(ML_DATUM);
  faceSpr.setTextColor(colMuted, colCard);
  faceSpr.drawString("VOLUME", ix + 40, iy, 2);

  // Giant bold percentage readable from across the desk!
  faceSpr.setTextDatum(MR_DATUM);
  faceSpr.setTextColor(colText, colCard);
  faceSpr.setFreeFont(&FreeSansBold18pt7b);
  faceSpr.drawString(String(pct) + "%", cx + cw - 20, iy + 2);
  faceSpr.setFreeFont(nullptr);

  // Thick Android 14 fillable/depletable pill bar
  int bx = cx + 22, by = cy + 78, bw = cw - 44, bh = 30;
  faceSpr.fillRoundRect(bx, by, bw, bh, 15, colBg);
  faceSpr.drawRoundRect(bx, by, bw, bh, 15, colBorder);

  int fillW = (bw * pct) / 100;
  if (fillW > 0) {
    int drawW = constrain(max(fillW, 20), 0, bw);
    faceSpr.fillRoundRect(bx, by, drawW, bh, 15, colAccent);
    if (drawW > 24) {
      faceSpr.fillRoundRect(bx + 7, by + 5, drawW - 14, 5, 2, colAccentLt);
    }
  }

  faceSpr.pushSprite(84, 86);
}

void showVolumeOverlay(int pct) {
  volOverlayPct = constrain(pct, 0, 100);
  if (!volOverlayActive) {
    volOverlayCleared = false;
  }
  volOverlayActive = true;
  volOverlayUntil = millis() + 1400;
  drawVolumeOverlay(volOverlayPct);
  showToast("Volume: " + String(volOverlayPct) + "%", 1400);
}

void drawOtaProgressScreen(int pct, const char* subtitle, uint16_t accentCol) {
  pct = constrain(pct, 0, 100);
  if (otaLastDrawnPct < 0) {
    tft.fillScreen(colBg);
    tft.fillRoundRect(44, 56, 392, 208, 16, colCard);
    tft.drawRoundRect(44, 56, 392, 208, 16, accentCol);
    tft.setTextDatum(MC_DATUM);
    tft.setTextColor(colText, colCard);
    tft.setFreeFont(&FreeSansBold12pt7b);
    tft.drawString("Updating Marco Firmware", 240, 102);
    tft.setFreeFont(nullptr);
    tft.setTextColor(colMuted, colCard);
    tft.drawString("Do not power off — auto-reboots when done", 240, 232, 2);
  }

  // Percentage + status line
  tft.fillRect(64, 124, 352, 42, colCard);
  tft.setTextDatum(MC_DATUM);
  tft.setTextColor(accentCol, colCard);
  tft.setFreeFont(&FreeSansBold18pt7b);
  tft.drawString(String(pct) + "%", 240, 146);
  tft.setFreeFont(nullptr);

  // Progress bar
  int bx = 76, by = 180, bw = 328, bh = 22;
  tft.fillRoundRect(bx, by, bw, bh, 11, colBg);
  tft.drawRoundRect(bx, by, bw, bh, 11, colBorder);
  int fw = (bw * pct) / 100;
  if (fw > 0) {
    tft.fillRoundRect(bx, by, constrain(max(fw, 16), 0, bw), bh, 11, accentCol);
  }

  if (subtitle && subtitle[0] != '\0') {
    tft.fillRect(64, 214, 352, 34, colCard);
    tft.setTextDatum(MC_DATUM);
    tft.setTextColor(colMuted, colCard);
    tft.drawString(subtitle, 240, 232, 2);
  }
  otaLastDrawnPct = pct;
}

// ----------------------------------------------------------------------------
// Chibi Vector Drawing Helpers (into faceSpr 312x150)
// ----------------------------------------------------------------------------
void drawBlush(int lx, int rx, int y) {
  faceSpr.fillRoundRect(lx - 44, y, 22, 9, 4, COL_BLUSH);
  faceSpr.fillRoundRect(rx + 22, y, 22, 9, 4, COL_BLUSH);
}

void drawSparkle(int cx, int cy, int r, uint16_t col) {
  faceSpr.fillTriangle(cx, cy - r, cx - r / 3, cy, cx + r / 3, cy, col);
  faceSpr.fillTriangle(cx, cy + r, cx - r / 3, cy, cx + r / 3, cy, col);
  faceSpr.fillTriangle(cx - r, cy, cx, cy - r / 3, cx, cy + r / 3, col);
  faceSpr.fillTriangle(cx + r, cy, cx, cy - r / 3, cx, cy + r / 3, col);
}

void drawHeart(int cx, int cy, int s, uint16_t col) {
  faceSpr.fillCircle(cx - s / 2, cy - s / 4, s / 2 + 1, col);
  faceSpr.fillCircle(cx + s / 2, cy - s / 4, s / 2 + 1, col);
  faceSpr.fillTriangle(cx - s, cy - s / 8, cx + s, cy - s / 8, cx, cy + s, col);
}

void drawCatMouth(int cx, int cy, uint16_t col) {
  faceSpr.drawCircle(cx - 9, cy, 9, col);
  faceSpr.drawCircle(cx - 9, cy + 1, 9, col);
  faceSpr.drawCircle(cx + 9, cy, 9, col);
  faceSpr.drawCircle(cx + 9, cy + 1, 9, col);
  faceSpr.fillRect(cx - 22, cy - 12, 44, 13, colBg);
}

void drawMusicNote(int x, int y, uint16_t col) {
  faceSpr.fillCircle(x, y, 5, col);
  faceSpr.fillRect(x + 3, y - 18, 3, 18, col);
  faceSpr.fillRect(x + 3, y - 18, 10, 4, col);
}

void drawAngerPop(int ax, int ay, int pulse, uint16_t col) {
  faceSpr.drawFastVLine(ax - 5, ay - 10 - pulse, 20 + pulse * 2, col);
  faceSpr.drawFastVLine(ax + 5, ay - 10 - pulse, 20 + pulse * 2, col);
  faceSpr.drawFastHLine(ax - 10 - pulse, ay - 5, 20 + pulse * 2, col);
  faceSpr.drawFastHLine(ax - 10 - pulse, ay + 5, 20 + pulse * 2, col);
}

void drawFace(FacePose pose, int tick) {
  if (volOverlayActive) return;
  if (!ensureFaceSprite()) return;
  faceSpr.fillSprite(colBg);
  const int lx = 100, rx = 212, cy = 68;
  const int ew = 58, eh = 68, er = 18;
  const int mx = 156, my = 116;

  switch (pose) {
    case POSE_SLEEP: {
      int breath = (tick % 2 == 0) ? 0 : 2;
      faceSpr.fillRoundRect(lx - 28, cy + 6 + breath, 56, 9, 4, colMuted);
      faceSpr.fillRoundRect(rx - 28, cy + 6 + breath, 56, 9, 4, colMuted);
      faceSpr.fillCircle(mx, my + breath, 5 + (tick % 2), colMuted);
      int zOff = (tick % 4) * 5;
      faceSpr.setTextDatum(MC_DATUM);
      faceSpr.setTextColor(colAccent, colBg);
      faceSpr.drawString("z", 264, 52 - zOff / 2, 2);
      faceSpr.setTextColor(colAccentLt, colBg);
      faceSpr.drawString("Z", 284, 30 - zOff, 4);
      break;
    }

    case POSE_SLEEPY_STIR: {
      faceSpr.fillRoundRect(lx - 28, cy + 2, 56, 14, 6, colAccent);
      faceSpr.fillRoundRect(rx - 28, cy - 2, 56, 18, 7, colAccentLt);
      faceSpr.fillCircle(rx - 8, cy + 4, 4, TFT_WHITE);
      faceSpr.fillCircle(mx, my, 9, COL_PINK);
      faceSpr.fillCircle(mx, my, 5, colBg);
      faceSpr.setTextDatum(MC_DATUM);
      faceSpr.setTextColor(colMuted, colBg);
      faceSpr.drawString("z..", 274, 34, 2);
      break;
    }

    case POSE_SWEAT: {
      faceSpr.fillRoundRect(lx - ew / 2, cy - eh / 2 + 8, ew, eh - 12, er, COL_AMBER);
      faceSpr.fillRoundRect(rx - ew / 2, cy - eh / 2 + 8, ew, eh - 12, er, COL_AMBER);
      faceSpr.fillTriangle(lx - 34, cy - 32, lx + 34, cy - 32, lx - 34, cy - 8, colBg);
      faceSpr.fillTriangle(rx - 34, cy - 32, rx + 34, cy - 32, rx + 34, cy - 8, colBg);
      drawBlush(lx, rx, cy + 28);
      faceSpr.fillRoundRect(mx - 20, my, 40, 6, 3, COL_RED);
      int dy = (tick % 5) * 7;
      faceSpr.fillCircle(274, 34 + dy, 9, COL_BLUE);
      faceSpr.fillTriangle(265, 32 + dy, 283, 32 + dy, 274, 14 + dy, COL_BLUE);
      faceSpr.fillCircle(271, 32 + dy, 2, TFT_WHITE);
      break;
    }

    case POSE_VIBING: {
      int b = (tick % 2 == 0) ? 0 : -5;
      for (int i = 0; i < 2; i++) {
        int cx = (i == 0) ? lx : rx;
        faceSpr.fillCircle(cx, cy + 8 + b, 28, colAccentLt);
        faceSpr.fillCircle(cx, cy + 20 + b, 25, colBg);
        faceSpr.fillRect(cx - 32, cy + 12 + b, 64, 34, colBg);
      }
      drawBlush(lx, rx, cy + 18 + b);
      drawCatMouth(mx, my - 4 + b, colAccentLt);
      int nOff = (tick % 4) * 5;
      drawMusicNote(34, 54 - nOff, COL_AMBER);
      drawMusicNote(274, 42 + (nOff / 2), COL_PINK);
      break;
    }

    case POSE_RAGE: {
      int sx = (tick % 2 == 0) ? -4 : +4;
      int sy = ((tick / 2) % 2 == 0) ? -2 : +2;
      faceSpr.fillRoundRect(lx - ew / 2 + sx, cy - eh / 2 + 8 + sy, ew, eh - 10, er, COL_RED);
      faceSpr.fillRoundRect(rx - ew / 2 + sx, cy - eh / 2 + 8 + sy, ew, eh - 10, er, COL_RED);
      faceSpr.fillTriangle(lx - 34 + sx, cy - 32 + sy, lx + 34 + sx, cy - 32 + sy, lx + 34 + sx, cy + 2 + sy, colBg);
      faceSpr.fillTriangle(rx - 34 + sx, cy - 32 + sy, rx + 34 + sx, cy - 32 + sy, rx - 34 + sx, cy + 2 + sy, colBg);
      faceSpr.fillCircle(lx + 6 + sx, cy + 8 + sy, 5, COL_GOLD);
      faceSpr.fillCircle(rx - 6 + sx, cy + 8 + sy, 5, COL_GOLD);
      faceSpr.fillRoundRect(mx - 24 + sx, my - 4 + sy, 48, 18, 6, COL_RED);
      faceSpr.fillRoundRect(mx - 18 + sx, my + sy, 36, 10, 4, colBg);
      int p = (tick % 2 == 0) ? 3 : 0;
      drawAngerPop(274, 30, p, COL_RED);
      drawAngerPop(36, 34, 3 - p, COL_AMBER);
      int puff = (tick % 3) * 6;
      faceSpr.fillCircle(30, 86 - puff, 7, colText);
      faceSpr.fillCircle(282, 86 - puff, 7, colText);
      break;
    }

    case POSE_BLINK: {
      faceSpr.fillRoundRect(lx - 29, cy - 5, 58, 10, 5, colAccentLt);
      faceSpr.fillRoundRect(rx - 29, cy - 5, 58, 10, 5, colAccentLt);
      faceSpr.fillRoundRect(mx - 16, my, 32, 6, 3, colAccent);
      break;
    }

    case POSE_HAPPY: {
      int b = (tick % 2 == 0) ? 0 : -3;
      for (int i = 0; i < 2; i++) {
        int cx = (i == 0) ? lx : rx;
        faceSpr.fillCircle(cx, cy + 10 + b, 28, colAccentLt);
        faceSpr.fillCircle(cx, cy + 22 + b, 26, colBg);
        faceSpr.fillRect(cx - 32, cy + 14 + b, 64, 34, colBg);
      }
      drawBlush(lx, rx, cy + 20 + b);
      faceSpr.fillCircle(mx, my - 2 + b, 15, colAccentLt);
      faceSpr.fillRect(mx - 18, my - 20 + b, 36, 18, colBg);
      drawSparkle(272, 34 + b, 9, COL_GOLD);
      break;
    }

    case POSE_UWU: {
      for (int i = 0; i < 2; i++) {
        int cx = (i == 0) ? lx : rx;
        faceSpr.fillCircle(cx, cy - 4, 24, colAccentLt);
        faceSpr.fillCircle(cx, cy - 14, 22, colBg);
        faceSpr.fillRect(cx - 28, cy - 36, 56, 32, colBg);
      }
      drawBlush(lx, rx, cy + 22);
      drawCatMouth(mx, my - 2, COL_PINK);
      if (tick % 2 == 0) drawSparkle(40, 40, 7, COL_PINK);
      else               drawSparkle(274, 40, 7, COL_PINK);
      break;
    }

    case POSE_OWO: {
      faceSpr.fillCircle(lx, cy, 31, colAccentLt);
      faceSpr.fillCircle(rx, cy, 31, colAccentLt);
      faceSpr.fillCircle(lx, cy, 20, colBg);
      faceSpr.fillCircle(rx, cy, 20, colBg);
      faceSpr.fillCircle(lx - 8, cy - 8, 7, TFT_WHITE);
      faceSpr.fillCircle(rx - 8, cy - 8, 7, TFT_WHITE);
      faceSpr.fillCircle(lx + 7, cy + 7, 3, TFT_WHITE);
      faceSpr.fillCircle(rx + 7, cy + 7, 3, TFT_WHITE);
      drawCatMouth(mx, my, colAccentLt);
      break;
    }

    case POSE_STARRY: {
      int pulse = (tick % 2 == 0) ? 28 : 24;
      drawSparkle(lx, cy, pulse, COL_GOLD);
      drawSparkle(rx, cy, pulse, COL_GOLD);
      drawSparkle(lx, cy, pulse / 2, TFT_WHITE);
      drawSparkle(rx, cy, pulse / 2, TFT_WHITE);
      drawBlush(lx, rx, cy + 26);
      faceSpr.fillRoundRect(mx - 18, my, 36, 7, 3, COL_GOLD);
      int sp = (tick % 2 == 0) ? 10 : 6;
      drawSparkle(36, 36, sp, colAccentLt);
      drawSparkle(278, 32, 14 - sp, COL_GOLD);
      drawSparkle(272, 114, sp - 2, COL_PINK);
      break;
    }

    case POSE_HEARTS: {
      int s = (tick % 2 == 0) ? 24 : 21;
      drawHeart(lx, cy, s, COL_PINK);
      drawHeart(rx, cy, s, COL_PINK);
      drawBlush(lx, rx, cy + 28);
      drawCatMouth(mx, my, COL_PINK);
      int hOff = (tick % 4) * 5;
      drawHeart(38, 46 - hOff, 8, COL_PINK);
      drawHeart(276, 38 - (hOff / 2), 10, COL_RED);
      break;
    }

    case POSE_WINK_L: {
      faceSpr.fillRoundRect(lx - 28, cy - 5, 56, 11, 5, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillCircle(rx - 10, cy - 14, 7, TFT_WHITE);
      drawBlush(lx, rx, cy + 28);
      faceSpr.fillRoundRect(mx - 16, my, 34, 6, 3, colAccentLt);
      drawSparkle(40, 40, (tick % 2 == 0) ? 10 : 6, COL_GOLD);
      break;
    }

    case POSE_WINK_R: {
      faceSpr.fillRoundRect(lx - ew / 2, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillCircle(lx - 10, cy - 14, 7, TFT_WHITE);
      faceSpr.fillRoundRect(rx - 28, cy - 5, 56, 11, 5, colAccentLt);
      drawBlush(lx, rx, cy + 28);
      faceSpr.fillRoundRect(mx - 18, my - 2, 36, 5, 2, colAccent);
      faceSpr.fillRoundRect(mx - 9, my + 1, 18, 16, 8, COL_PINK);
      break;
    }

    case POSE_LOOK_L: {
      int gx = -16;
      faceSpr.fillRoundRect(lx - ew / 2 + gx, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2 + gx, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillCircle(lx - 14 + gx, cy - 12, 7, TFT_WHITE);
      faceSpr.fillCircle(rx - 14 + gx, cy - 12, 7, TFT_WHITE);
      faceSpr.fillRoundRect(mx - 20, my, 28, 6, 3, colAccent);
      break;
    }

    case POSE_LOOK_R: {
      int gx = +16;
      faceSpr.fillRoundRect(lx - ew / 2 + gx, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2 + gx, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillCircle(lx + 10 + gx, cy - 12, 7, TFT_WHITE);
      faceSpr.fillCircle(rx + 10 + gx, cy - 12, 7, TFT_WHITE);
      faceSpr.fillRoundRect(mx - 8, my, 28, 6, 3, colAccent);
      break;
    }

    case POSE_DAYDREAM: {
      int gy = -12;
      faceSpr.fillRoundRect(lx - ew / 2, cy - eh / 2 + gy, ew, eh - 6, er, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2, cy - eh / 2 + gy, ew, eh - 6, er, colAccentLt);
      faceSpr.fillCircle(lx - 10, cy - 22 + gy, 7, TFT_WHITE);
      faceSpr.fillCircle(rx - 10, cy - 22 + gy, 7, TFT_WHITE);
      faceSpr.fillCircle(mx, my, 6, colAccent);
      int b = (tick % 3) * 3;
      faceSpr.fillCircle(258, 52 - b, 4, colMuted);
      faceSpr.fillCircle(270, 38 - b, 7, colAccent);
      faceSpr.fillCircle(286, 22 - b, 11, colAccentLt);
      break;
    }

    case POSE_THINKING: {
      faceSpr.fillRoundRect(lx - ew / 2, cy - eh / 2 + 6, ew, eh - 12, er, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2, cy - eh / 2 - 4, ew, eh - 4, er, colAccentLt);
      faceSpr.fillTriangle(lx - 32, cy - 30, lx + 32, cy - 30, lx + 32, cy - 12, colBg);
      faceSpr.fillCircle(lx - 12, cy - 8, 6, TFT_WHITE);
      faceSpr.fillCircle(rx - 12, cy - 16, 6, TFT_WHITE);
      faceSpr.fillRoundRect(mx - 12, my + 2, 24, 6, 3, COL_AMBER);
      int qy = (tick % 2 == 0) ? 32 : 26;
      faceSpr.setTextDatum(MC_DATUM);
      faceSpr.setTextColor(COL_AMBER, colBg);
      faceSpr.drawString("?", 274, qy, 4);
      break;
    }

    case POSE_YAWN: {
      int phase = tick % 6;
      int mouthR = (phase < 3) ? (8 + phase * 7) : (29 - (phase - 3) * 7);
      faceSpr.fillRoundRect(lx - 28, cy - 4, 56, 12, 6, colAccent);
      faceSpr.fillRoundRect(rx - 28, cy - 4, 56, 12, 6, colAccent);
      faceSpr.fillCircle(rx + 26, cy + 12, 5, COL_BLUE);
      faceSpr.fillCircle(rx + 25, cy + 10, 2, TFT_WHITE);
      faceSpr.fillCircle(mx, my - 4, mouthR, COL_PINK);
      faceSpr.fillCircle(mx, my - 4, max(2, mouthR - 5), colBg);
      break;
    }

    case POSE_SMUG: {
      faceSpr.fillRoundRect(lx - ew / 2, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillRect(lx - 32, cy - 38, 64, 34, colBg);
      faceSpr.fillRect(rx - 32, cy - 38, 64, 34, colBg);
      faceSpr.drawFastHLine(lx - 30, cy - 4, 60, colAccent);
      faceSpr.drawFastHLine(rx - 30, cy - 4, 60, colAccent);
      faceSpr.drawLine(mx - 18, my + 4, mx + 18, my - 6, colAccentLt);
      faceSpr.drawLine(mx - 18, my + 5, mx + 18, my - 5, colAccentLt);
      faceSpr.drawLine(mx - 18, my + 6, mx + 18, my - 4, colAccentLt);
      break;
    }

    case POSE_SUS: {
      int scan = ((tick % 4) < 2) ? -14 : +14;
      faceSpr.fillRoundRect(lx - 30, cy - 8, 60, 18, 6, COL_AMBER);
      faceSpr.fillRoundRect(rx - 30, cy - 8, 60, 18, 6, COL_AMBER);
      faceSpr.fillCircle(lx + scan, cy + 1, 7, colBg);
      faceSpr.fillCircle(rx + scan, cy + 1, 7, colBg);
      faceSpr.fillRoundRect(mx - 18, my + 2, 36, 5, 2, colMuted);
      break;
    }

    case POSE_DIZZY: {
      int off = (tick % 4) * 3;
      for (int i = 0; i < 2; i++) {
        int cx = (i == 0) ? lx : rx;
        faceSpr.drawCircle(cx, cy, 28, colAccentLt);
        faceSpr.drawCircle(cx, cy, 27, colAccentLt);
        faceSpr.drawCircle(cx + (off - 4) / 2, cy, 18, COL_GOLD);
        faceSpr.drawCircle(cx - (off - 4) / 2, cy, 9, COL_PINK);
        faceSpr.fillCircle(cx, cy, 3, TFT_WHITE);
      }
      faceSpr.fillRoundRect(mx - 14, my, 28, 6, 3, colMuted);
      int sx1 = 114 + (tick % 4) * 24;
      drawSparkle(sx1, 20, 8, COL_GOLD);
      drawSparkle(310 - sx1, 26, 6, colAccentLt);
      break;
    }

    case POSE_SHOCKED: {
      faceSpr.fillCircle(lx, cy, 32, colText);
      faceSpr.fillCircle(rx, cy, 32, colText);
      faceSpr.fillCircle(lx, cy, 8, colBg);
      faceSpr.fillCircle(rx, cy, 8, colBg);
      faceSpr.drawCircle(mx, my + 2, 11, COL_RED);
      faceSpr.drawCircle(mx, my + 2, 10, COL_RED);
      faceSpr.setTextDatum(MC_DATUM);
      faceSpr.setTextColor(COL_RED, colBg);
      faceSpr.drawString("!", 274, 32, 4);
      faceSpr.drawString("!", 288, 32, 4);
      break;
    }

    case POSE_BLEP: {
      faceSpr.drawLine(lx - 22, cy - 20, lx + 18, cy, colAccentLt);
      faceSpr.drawLine(lx - 22, cy - 18, lx + 18, cy + 2, colAccentLt);
      faceSpr.drawLine(lx - 22, cy + 20, lx + 18, cy, colAccentLt);
      faceSpr.drawLine(lx - 22, cy + 18, lx + 18, cy - 2, colAccentLt);
      faceSpr.drawLine(rx + 22, cy - 20, rx - 18, cy, colAccentLt);
      faceSpr.drawLine(rx + 22, cy - 18, rx - 18, cy + 2, colAccentLt);
      faceSpr.drawLine(rx + 22, cy + 20, rx - 18, cy, colAccentLt);
      faceSpr.drawLine(rx + 22, cy + 18, rx - 18, cy - 2, colAccentLt);
      drawBlush(lx, rx, cy + 24);
      faceSpr.fillRoundRect(mx - 20, my - 4, 40, 6, 3, colText);
      faceSpr.fillRoundRect(mx - 11, my, 22, 20, 9, COL_PINK);
      faceSpr.drawFastVLine(mx, my + 4, 12, COL_BLUSH);
      break;
    }

    case POSE_SHADES: {
      faceSpr.fillRoundRect(lx - 38, cy - 22, 76, 42, 8, colCard);
      faceSpr.fillRoundRect(rx - 38, cy - 22, 76, 42, 8, colCard);
      faceSpr.drawRoundRect(lx - 38, cy - 22, 76, 42, 8, colAccentLt);
      faceSpr.drawRoundRect(rx - 38, cy - 22, 76, 42, 8, colAccentLt);
      faceSpr.fillRect(lx + 38, cy - 12, (rx - 38) - (lx + 38), 10, colAccentLt);
      int glint = (tick % 5) * 14 - 22;
      faceSpr.drawLine(lx + glint, cy - 18, lx + glint - 12, cy + 16, TFT_WHITE);
      faceSpr.drawLine(lx + glint + 4, cy - 18, lx + glint - 8, cy + 16, TFT_WHITE);
      faceSpr.drawLine(rx + glint, cy - 18, rx + glint - 12, cy + 16, TFT_WHITE);
      faceSpr.drawLine(rx + glint + 4, cy - 18, rx + glint - 8, cy + 16, TFT_WHITE);
      faceSpr.fillRoundRect(mx - 16, my, 36, 6, 3, colAccentLt);
      break;
    }

    case POSE_CAT: {
      int earWig = (tick % 2 == 0) ? 0 : 3;
      faceSpr.fillTriangle(lx - 32, 30, lx + 4, 20, lx - 18, 2 + earWig, colAccent);
      faceSpr.fillTriangle(lx - 24, 26, lx - 4, 21, lx - 16, 10 + earWig, COL_PINK);
      faceSpr.fillTriangle(rx + 32, 30, rx - 4, 20, rx + 18, 2 + earWig, colAccent);
      faceSpr.fillTriangle(rx + 24, 26, rx + 4, 21, rx + 16, 10 + earWig, COL_PINK);
      faceSpr.fillRoundRect(lx - ew / 2, cy - eh / 2 + 8, ew, eh - 8, er, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2, cy - eh / 2 + 8, ew, eh - 8, er, colAccentLt);
      faceSpr.fillCircle(lx - 10, cy - 6, 8, TFT_WHITE);
      faceSpr.fillCircle(rx - 10, cy - 6, 8, TFT_WHITE);
      drawBlush(lx, rx, cy + 30);
      drawCatMouth(mx, my + 2, colAccentLt);
      break;
    }

    case POSE_POUTY: {
      faceSpr.fillRoundRect(lx - ew / 2, cy - eh / 2 + 8, ew, eh - 12, er, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2, cy - eh / 2 + 8, ew, eh - 12, er, colAccentLt);
      faceSpr.fillTriangle(lx - 34, cy - 32, lx + 34, cy - 32, lx + 34, cy - 6, colBg);
      faceSpr.fillTriangle(rx - 34, cy - 32, rx + 34, cy - 32, rx - 34, cy - 6, colBg);
      faceSpr.fillCircle(mx, my + 12, 13, COL_PINK);
      faceSpr.fillCircle(mx, my + 16, 11, colBg);
      faceSpr.fillRect(mx - 16, my + 10, 32, 18, colBg);
      int a = (tick % 2 == 0) ? 2 : 0;
      drawAngerPop(274, 32, a, COL_RED);
      break;
    }

    case POSE_GLITCH: {
      int jx = (tick % 2 == 0) ? -6 : +6;
      faceSpr.fillRoundRect(lx - ew / 2 + jx, cy - eh / 2, ew, eh, er, COL_MAGENTA);
      faceSpr.fillRoundRect(rx - ew / 2 - jx, cy - eh / 2, ew, eh, er, COL_MAGENTA);
      faceSpr.fillRoundRect(lx - ew / 2, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillRect(46, cy - 14 + (tick % 3) * 12, 220, 7, colBg);
      faceSpr.fillRect(56, cy + 14 - (tick % 2) * 8,  200, 5, colBg);
      faceSpr.fillRoundRect(mx - 18 + jx, my, 36, 6, 3, colAccentLt);
      break;
    }

    case POSE_NEUTRAL:
    default: {
      faceSpr.fillRoundRect(lx - ew / 2, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillRoundRect(rx - ew / 2, cy - eh / 2, ew, eh, er, colAccentLt);
      faceSpr.fillCircle(lx - 12, cy - 14, 7, TFT_WHITE);
      faceSpr.fillCircle(rx - 12, cy - 14, 7, TFT_WHITE);
      faceSpr.fillRoundRect(mx - 16, my, 32, 6, 3, colAccent);
      break;
    }
  }

  faceSpr.pushSprite(84, 68);
  if (pcConnected && ((int)pose != lastEmittedPose || boopCount != lastEmittedBoop)) {
    lastEmittedPose = (int)pose;
    lastEmittedBoop = boopCount;
    sendJsonf("{\"face\":%d,\"boop\":%d}\n", (int)pose, boopCount);
  }
}

void drawTabBar() {
  tft.fillRect(0, 0, 480, 42, colCard);
  tft.drawFastHLine(0, 41, 480, colBorder);

  int nPages = visiblePageCount();
  int tabW = 480 / nPages;
  tft.setTextDatum(MC_DATUM);

  for (int i = 0; i < nPages; i++) {
    int pg = pageIdAtSlot(i);
    int x = i * tabW;
    bool active = (pg == currentPage);
    tft.setTextColor(active ? colAccentLt : colMuted, colCard);
    drawStyledText(tft, TAB_NAMES[pg], x + tabW / 2, 20, fonts.tab, false);
    if (active) {
      tft.fillRect(x + 12, 39, tabW - 24, 3, colAccent);
    }
  }
}

void drawBuddyFooter() {
  if (volOverlayActive) return;
  uint16_t bg = faceBgColor();
  tft.fillRect(0, 232, 480, 46, bg);
  tft.setTextDatum(TC_DATUM);
  tft.setTextColor(colMuted, bg);
  String leftPart = (pcConnected && pcDateStr.length() > 0)
                      ? pcDateStr
                      : ((timeSynced && localDateStr.length() > 0) ? localDateStr : String(timePeriodLabel()));
  String sfxHint = buzzerMuted ? "  |  [OK] Boop (Muted)" : "  |  [OK] Boop Marco!";
  String footer = leftPart + (pcConnected ? sfxHint : "  |  Waiting for PC...");
  tft.drawString(footer, 240, 246, 2);
  buddyFooterDirty = false;
}

void drawMacroTile(int idx, bool selected, bool flashed) {
  if (volOverlayActive) return;
  int cols = 5;
  int bw = 86, bh = 78, gap = 7, sx = 11, sy = 62;
  int c = idx % cols;
  int r = idx / cols;
  int x = sx + c * (bw + gap);
  int y = sy + r * (bh + gap);

  uint16_t bg = flashed ? COL_GREEN : (selected ? colCardHi : colCard);
  uint16_t bd = flashed ? COL_GREEN : (selected ? colAccentLt : colBorder);
  uint16_t fg = flashed ? TFT_BLACK : colText;

  tft.fillRoundRect(x, y, bw, bh, 8, bg);
  tft.drawRoundRect(x, y, bw, bh, 8, bd);
  if (selected && !flashed) {
    tft.drawRoundRect(x + 1, y + 1, bw - 2, bh - 2, 7, colAccent);
  }

  String lbl = macroLabels[idx];
  int maxCh = (fonts.macro >= 2) ? 8 : 10;
  if ((int)lbl.length() > maxCh) lbl = lbl.substring(0, maxCh);

  tft.setTextDatum(MC_DATUM);
  tft.setTextColor(fg, bg);
  drawStyledText(tft, lbl, x + bw / 2, y + bh / 2, fonts.macro, false);
}

void drawTelemetryCards() {
  if (volOverlayActive) return;
  if (!ensureCardSprite()) return;
  int cw = 140, ch = 168, gap = 12, sx = 18, sy = 68;

  // Card 1: CPU
  cardSpr.fillSprite(colCard);
  cardSpr.drawRoundRect(0, 0, cw, ch, 8, colBorder);
  cardSpr.setTextDatum(TL_DATUM);
  cardSpr.setTextColor(colMuted, colCard);
  cardSpr.drawString("CPU", 14, 14, 2);
  cardSpr.setTextColor(colText, colCard);
  drawStyledSpriteText(cardSpr, String(cpuPct) + "%", 14, 42, fonts.telemetry, true);
  cardSpr.setTextColor(tempColor(cpuTemp), colCard);
  drawStyledSpriteText(cardSpr, cpuTemp > 0 ? (String(cpuTemp) + " C") : "-- C", 14, 86, fonts.telemetry, true);
  cardSpr.fillRoundRect(14, 136, cw - 28, 10, 5, colBg);
  int cpuBar = constrain((cw - 28) * cpuPct / 100, 0, cw - 28);
  if (cpuBar > 0) cardSpr.fillRoundRect(14, 136, cpuBar, 10, 5, pctColor(cpuPct));
  cardSpr.pushSprite(sx, sy);

  // Card 2: GPU (RX 6650 XT)
  cardSpr.fillSprite(colCard);
  cardSpr.drawRoundRect(0, 0, cw, ch, 8, colBorder);
  cardSpr.setTextDatum(TL_DATUM);
  cardSpr.setTextColor(colMuted, colCard);
  cardSpr.drawString("GPU (RX 6650 XT)", 10, 14, 2);
  cardSpr.setTextColor(colText, colCard);
  drawStyledSpriteText(cardSpr, String(gpuPct) + "%", 14, 42, fonts.telemetry, true);
  cardSpr.setTextColor(tempColor(gpuTemp), colCard);
  drawStyledSpriteText(cardSpr, gpuTemp > 0 ? (String(gpuTemp) + " C") : "-- C", 14, 86, fonts.telemetry, true);
  cardSpr.fillRoundRect(14, 136, cw - 28, 10, 5, colBg);
  int gpuBar = constrain((cw - 28) * gpuPct / 100, 0, cw - 28);
  if (gpuBar > 0) cardSpr.fillRoundRect(14, 136, gpuBar, 10, 5, pctColor(gpuPct));
  cardSpr.pushSprite(sx + cw + gap, sy);

  // Card 3: NET & RAM
  cardSpr.fillSprite(colCard);
  cardSpr.drawRoundRect(0, 0, cw, ch, 8, colBorder);
  cardSpr.setTextDatum(TL_DATUM);
  cardSpr.setTextColor(colMuted, colCard);
  cardSpr.drawString("NET & RAM", 14, 14, 2);

  char netBuf[28];
  cardSpr.setTextColor(COL_BLUE, colCard);
  snprintf(netBuf, sizeof(netBuf), "UP: %.1f Mb/s", netUp);
  cardSpr.drawString(netBuf, 14, 42, 2);

  cardSpr.setTextColor(COL_GREEN, colCard);
  snprintf(netBuf, sizeof(netBuf), "DN: %.1f Mb/s", netDown);
  cardSpr.drawString(netBuf, 14, 68, 2);

  cardSpr.setTextColor(colText, colCard);
  cardSpr.drawString("RAM: " + String(ramPct) + "%", 14, 102, 2);
  cardSpr.fillRoundRect(14, 136, cw - 28, 10, 5, colBg);
  int ramBar = constrain((cw - 28) * ramPct / 100, 0, cw - 28);
  if (ramBar > 0) cardSpr.fillRoundRect(14, 136, ramBar, 10, 5, ramPctColor(ramPct));
  cardSpr.pushSprite(sx + (cw + gap) * 2, sy);

  statsDirty = false;
}

void splitTwoLines(const String& src, int maxChars, String& line1, String& line2) {
  if ((int)src.length() <= maxChars) {
    line1 = src;
    line2 = "";
    return;
  }
  int cut = src.lastIndexOf(' ', maxChars);
  if (cut < maxChars / 2) cut = maxChars;
  line1 = src.substring(0, cut);
  line1.trim();
  line2 = src.substring(cut);
  line2.trim();
  if ((int)line2.length() > maxChars) {
    line2 = line2.substring(0, maxChars - 2) + "..";
  }
}

void drawMediaPlayPill() {
  if (volOverlayActive || currentPage != 3) return;
  uint16_t pillBg = mediaPlaying ? COL_GREEN : colBg;
  uint16_t pillFg = mediaPlaying ? TFT_BLACK : colMuted;
  tft.fillRoundRect(36, 70, 92, 24, 6, pillBg);
  tft.drawRoundRect(36, 70, 92, 24, 6, mediaPlaying ? COL_GREEN : colBorder);
  tft.setTextDatum(MC_DATUM);
  tft.setTextColor(pillFg, pillBg);
  tft.drawString(mediaPlaying ? "PLAYING" : "PAUSED", 82, 82, 2);
}

void drawMediaPage() {
  if (volOverlayActive) return;
  tft.fillRect(0, 42, 480, 240, colBg);

  tft.fillRoundRect(20, 56, 440, 170, 10, colCard);
  tft.drawRoundRect(20, 56, 440, 170, 10, colBorder);

  if (!pcConnected || mediaTitle.length() == 0) {
    tft.setTextDatum(MC_DATUM);
    tft.setTextColor(colMuted, colCard);
    tft.drawString(pcConnected ? "Nothing Playing" : "PC Disconnected", 240, 128, 4);
    tft.drawString(pcConnected ? "Start Spotify or YouTube on PC" : "Connect Marco Companion", 240, 166, 2);
  } else {
    drawMediaPlayPill();

    if (mediaBmpReady) {
      uint16_t titleLut[4], artLut[4];
      for (uint8_t lv = 0; lv < 4; lv++) {
        titleLut[lv] = blend565Be(colCard, colText, lv);
        artLut[lv]   = blend565Be(colCard, colMuted, lv);
      }
      for (int y = 0; y < MEDIA_BMP_H; y++) {
        const uint16_t* lut = (y < MEDIA_BMP_SPLIT_Y) ? titleLut : artLut;
        const uint8_t* row = &mediaBmp[y * MEDIA_BMP_ROW_BYTES];
        int x = 0;
        for (int bx = 0; bx < MEDIA_BMP_ROW_BYTES; bx++) {
          uint8_t p = row[bx];
          gifLineBuf[x++] = lut[(p >> 6) & 0x03];
          gifLineBuf[x++] = lut[(p >> 4) & 0x03];
          gifLineBuf[x++] = lut[(p >> 2) & 0x03];
          gifLineBuf[x++] = lut[p & 0x03];
        }
        tft.pushImage(36, 104 + y, MEDIA_BMP_W, 1, gifLineBuf);
      }
    } else {
      int maxChars = (fonts.media == 0) ? 42 : ((fonts.media >= 2) ? 26 : 28);
      String l1, l2;
      splitTwoLines(mediaTitle, maxChars, l1, l2);

      tft.setTextDatum(TL_DATUM);
      tft.setTextColor(colText, colCard);
      drawStyledText(tft, l1, 36, 108, fonts.media, true);
      if (l2.length() > 0) {
        drawStyledText(tft, l2, 36, (fonts.media == 0) ? 132 : 138, fonts.media, true);
      }

      String a = mediaArtist.length() > 44 ? mediaArtist.substring(0, 42) + ".." : mediaArtist;
      tft.setTextColor(colMuted, colCard);
      tft.drawString(a, 36, (l2.length() > 0) ? 182 : 154, 2);
    }
  }

  tft.setTextDatum(MC_DATUM);
  tft.setTextColor(colMuted, colBg);
  tft.drawString("[*] Prev   [OK/SW] Play/Pause   [#] Next   [Knob] Vol", 240, 252, 2);

  mediaDirty = false;
}

// ============================================================================
// Milestone 4.5: Animated GIF LittleFS Callbacks & Renderer
// ============================================================================
void* gifOpenCb(const char* fname, int32_t* pSize) {
  gifPlayFile = LittleFS.open(fname, "r");
  if (!gifPlayFile) return nullptr;
  *pSize = (int32_t)gifPlayFile.size();
  return (void*)&gifPlayFile;
}

void gifCloseCb(void* pHandle) {
  File* f = static_cast<File*>(pHandle);
  if (f && *f) f->close();
}

int32_t gifReadCb(GIFFILE* pFile, uint8_t* pBuf, int32_t iLen) {
  File* f = static_cast<File*>(pFile->fHandle);
  if (!f || !(*f)) return 0;
  int32_t n = (int32_t)f->read(pBuf, iLen);
  pFile->iPos = (int32_t)f->position();
  return n;
}

int32_t gifSeekCb(GIFFILE* pFile, int32_t iPosition) {
  File* f = static_cast<File*>(pFile->fHandle);
  if (!f || !(*f)) return 0;
  f->seek(iPosition);
  pFile->iPos = (int32_t)f->position();
  return pFile->iPos;
}

void gifDrawCb(GIFDRAW* pDraw) {
  if (volOverlayActive || currentPage != 4) return;
  int sc = gifScale;
  int yBase = gifOffY + (pDraw->iY + pDraw->y) * sc;
  if (yBase >= 320 || yBase + sc <= 0) return;

  int iWidth = pDraw->iWidth;
  int xBase = gifOffX + pDraw->iX * sc;
  if (xBase >= 480 || xBase + iWidth * sc <= 0) return;

  uint8_t* s = pDraw->pPixels;
  uint16_t* pal = pDraw->pPalette;

  if (pDraw->ucDisposalMethod == 2) {
    for (int x = 0; x < iWidth; x++) {
      if (s[x] == pDraw->ucTransparent) s[x] = pDraw->ucBackground;
    }
    pDraw->ucHasTransparency = 0;
  }

  tft.startWrite();
  if (pDraw->ucHasTransparency) {
    uint8_t ucTrans = pDraw->ucTransparent;
    int x = 0;
    while (x < iWidth) {
      while (x < iWidth && s[x] == ucTrans) x++;
      int runStart = x;
      int outLen = 0;
      while (x < iWidth && s[x] != ucTrans && outLen + sc <= 480) {
        uint16_t c = pal[s[x++]];
        gifLineBuf[outLen++] = c;
        if (sc == 2) gifLineBuf[outLen++] = c;
      }
      if (outLen > 0) {
        int drawX = xBase + runStart * sc;
        int skip = 0;
        if (drawX < 0) { skip = -drawX; drawX = 0; }
        int maxW = min(outLen - skip, 480 - drawX);
        if (maxW > 0) {
          if (sc == 2 && yBase >= 0 && yBase + 1 < 320) {
            if (skip > 0) memmove(&gifLineBuf[0], &gifLineBuf[skip], maxW * sizeof(uint16_t));
            memcpy(&gifLineBuf[maxW], &gifLineBuf[0], maxW * sizeof(uint16_t));
            tft.pushImage(drawX, yBase, maxW, 2, gifLineBuf);
          } else {
            for (int dy = 0; dy < sc; dy++) {
              int yy = yBase + dy;
              if (yy >= 0 && yy < 320) tft.pushImage(drawX, yy, maxW, 1, &gifLineBuf[skip]);
            }
          }
        }
      }
    }
  } else {
    int outLen = 0;
    for (int i = 0; i < iWidth && outLen + sc <= 480; i++) {
      uint16_t c = pal[s[i]];
      gifLineBuf[outLen++] = c;
      if (sc == 2) gifLineBuf[outLen++] = c;
    }
    int skip = (xBase < 0) ? -xBase : 0;
    int drawX = max(0, xBase);
    int maxW = min(outLen - skip, 480 - drawX);
    if (maxW > 0) {
      if (sc == 2 && yBase >= 0 && yBase + 1 < 320) {
        if (skip > 0) memmove(&gifLineBuf[0], &gifLineBuf[skip], maxW * sizeof(uint16_t));
        memcpy(&gifLineBuf[maxW], &gifLineBuf[0], maxW * sizeof(uint16_t));
        tft.pushImage(drawX, yBase, maxW, 2, gifLineBuf);
      } else {
        for (int dy = 0; dy < sc; dy++) {
          int yy = yBase + dy;
          if (yy >= 0 && yy < 320) tft.pushImage(drawX, yy, maxW, 1, &gifLineBuf[skip]);
        }
      }
    }
  }
  tft.endWrite();
}

void closeActiveGif() {
  if (gifOpen && gif != nullptr) {
    gif->close();
    gifOpen = false;
  }
  if (gifPlayFile) gifPlayFile.close();
  if (gif != nullptr) {
    delete gif;
    gif = nullptr;
  }
}

void scanGifFiles() {
  gifCount = 0;
  if (!fsReady) return;
  if (!LittleFS.exists("/gifs")) LittleFS.mkdir("/gifs");
  File root = LittleFS.open("/gifs");
  if (!root || !root.isDirectory()) return;
  File f = root.openNextFile();
  while (f && gifCount < MAX_GIFS) {
    if (!f.isDirectory()) {
      String name = String(f.name());
      int slash = name.lastIndexOf('/');
      if (slash >= 0) name = name.substring(slash + 1);
      if (name.endsWith(".gif") || name.endsWith(".GIF")) {
        gifFiles[gifCount++] = name;
      }
    }
    f = root.openNextFile();
  }
  if (currentGifIdx >= gifCount) currentGifIdx = 0;
}

void emitGifList() {
  JsonDocument doc;
  JsonArray arr = doc["gif_list"].to<JsonArray>();
  for (int i = 0; i < gifCount; i++) arr.add(gifFiles[i]);
  doc["gif_active"] = (gifCount > 0 && currentGifIdx < gifCount) ? gifFiles[currentGifIdx] : "";
  doc["fs_used"] = fsReady ? (uint32_t)LittleFS.usedBytes() : 0;
  doc["fs_total"] = fsReady ? (uint32_t)LittleFS.totalBytes() : 0;
  String out;
  serializeJson(doc, out);
  sendJsonLine(out);
}

void drawGifPage() {
  if (volOverlayActive) return;
  closeActiveGif();

  if (!fsReady || gifCount == 0) {
    // Keep normal Tab Bar & Status Bar when no GIFs are uploaded yet so user can navigate clearly!
    drawTabBar();
    tft.fillRect(0, 42, 480, 240, colBg);
    tft.fillRoundRect(34, 72, 412, 162, 12, colCard);
    tft.drawRoundRect(34, 72, 412, 162, 12, colBorder);
    tft.setTextDatum(MC_DATUM);
    tft.setTextColor(colAccentLt, colCard);
    tft.drawString("Full-Screen GIFs", 240, 118, 4);
    tft.setTextColor(colMuted, colCard);
    tft.drawString("No GIFs uploaded to Marco yet!", 240, 158, 2);
    tft.drawString("Open Companion App -> GIFs tab to upload", 240, 184, 2);
    drawStatusBar();
    return;
  }

  // Full-Screen Cinema Mode (480x320 — free Buddy & Telemetry sprites first for +140KB heap!)
  freeFaceSprite();
  freeCardSprite();
  tft.fillScreen(TFT_BLACK);
  gif = new AnimatedGIF();
  if (!gif) {
    Serial.printf("{\"log\":\"[ESP32 ERROR] GIF OOM (freeHeap=%u B, maxBlock=%u B)\"}\n",
                  (unsigned)ESP.getFreeHeap(), (unsigned)ESP.getMaxAllocHeap());
    tft.setTextDatum(MC_DATUM);
    tft.setTextColor(COL_AMBER, TFT_BLACK);
    tft.drawString("Out of memory", 240, 160, 4);
    return;
  }

  String path = "/gifs/" + gifFiles[currentGifIdx];
  // TRUE COLOR FIX: TFT_eSPI::pushImage() expects Big-Endian RGB565!
  gif->begin(GIF_PALETTE_RGB565_BE);
  if (gif->open(path.c_str(), gifOpenCb, gifCloseCb, gifReadCb, gifSeekCb, gifDrawCb)) {
    gifOpen = true;
    gifCanvasW = gif->getCanvasWidth();
    gifCanvasH = gif->getCanvasHeight();
    gifScale = (gifCanvasW <= 240 && gifCanvasH <= 160) ? 2 : 1;
    gifOffX = (480 - gifCanvasW * gifScale) / 2;
    gifOffY = (320 - gifCanvasH * gifScale) / 2;
    nextGifFrameMs = 0;
    Serial.printf("{\"log\":\"[ESP32] Playing '%s' (%dx%d -> %dx%d, freeHeap=%u B)\"}\n",
                  gifFiles[currentGifIdx].c_str(),
                  gifCanvasW, gifCanvasH,
                  gifCanvasW * gifScale, gifCanvasH * gifScale,
                  (unsigned)ESP.getFreeHeap());
  } else {
    Serial.printf("{\"log\":\"[ESP32 ERROR] Could not decode '%s' (freeHeap=%u B)\"}\n",
                  gifFiles[currentGifIdx].c_str(), (unsigned)ESP.getFreeHeap());
    closeActiveGif();
    drawTabBar();
    tft.fillRect(0, 42, 480, 240, colBg);
    tft.setTextDatum(MC_DATUM);
    tft.setTextColor(COL_AMBER, colBg);
    tft.drawString("Could not decode GIF", 240, 150, 4);
    drawStatusBar();
  }
}

int decodeBase64(const char* in, uint8_t* out, int maxOut) {
  static const int8_t T[256] = {
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,62,-1,-1,-1,63,
    52,53,54,55,56,57,58,59,60,61,-1,-1,-1,-1,-1,-1,
    -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9,10,11,12,13,14,
    15,16,17,18,19,20,21,22,23,24,25,-1,-1,-1,-1,-1,
    -1,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,
    41,42,43,44,45,46,47,48,49,50,51,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,
    -1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1,-1
  };
  int outLen = 0;
  uint32_t val = 0;
  int valb = -8;
  for (const uint8_t* p = (const uint8_t*)in; *p; p++) {
    int8_t d = T[*p];
    if (d == -1) continue;
    val = (val << 6) + d;
    valb += 6;
    if (valb >= 0) {
      if (outLen < maxOut) out[outLen++] = (uint8_t)((val >> valb) & 0xFF);
      valb -= 8;
    }
  }
  return outLen;
}

void drawPrintPage() {
  if (volOverlayActive) return;
  tft.fillRect(0, 42, 480, 240, colBg);

  // Main print monitor card
  int cx = 18, cy = 54, cw = 444, ch = 216;
  tft.fillRoundRect(cx, cy, cw, ch, 12, colCard);
  tft.drawRoundRect(cx, cy, cw, ch, 12, colBorder);

  // Status badge pill (top-left)
  uint16_t pillBg = COL_GREEN;
  uint16_t pillFg = TFT_BLACK;
  const char* stLbl = "PRINTING";
  if (bambuStateStr == "PAUSE") {
    pillBg = COL_AMBER;
    stLbl = "PAUSED";
  } else if (bambuStateStr == "PREPARE") {
    pillBg = colAccent;
    stLbl = "PREPARING";
  }
  tft.fillRoundRect(cx + 16, cy + 14, 96, 24, 6, pillBg);
  tft.setTextDatum(MC_DATUM);
  tft.setTextColor(pillFg, pillBg);
  tft.drawString(stLbl, cx + 64, cy + 26, 2);

  // Job name (top-right of pill)
  String jobDisp = bambuJob.length() > 0 ? bambuJob : "Bambu Lab A1 Print";
  if ((int)jobDisp.length() > 28) jobDisp = jobDisp.substring(0, 26) + "..";
  tft.setTextDatum(ML_DATUM);
  tft.setTextColor(colText, colCard);
  tft.drawString(jobDisp, cx + 124, cy + 26, 2);

  // Giant Progress % (middle-left)
  int pct = constrain(bambuPct, 0, 100);
  tft.setTextDatum(TL_DATUM);
  tft.setTextColor(colAccentLt, colCard);
  tft.setFreeFont(&FreeSansBold18pt7b);
  tft.drawString(String(pct) + "%", cx + 18, cy + 58);
  tft.setFreeFont(nullptr);

  // ETA + Layer count (middle-right)
  char etaBuf[28];
  if (bambuEtaMin >= 60) {
    snprintf(etaBuf, sizeof(etaBuf), "ETA: %dh %02dm", bambuEtaMin / 60, bambuEtaMin % 60);
  } else if (bambuEtaMin > 0) {
    snprintf(etaBuf, sizeof(etaBuf), "ETA: %dm left", bambuEtaMin);
  } else {
    snprintf(etaBuf, sizeof(etaBuf), "ETA: --");
  }
  tft.setTextDatum(TR_DATUM);
  tft.setTextColor(colText, colCard);
  tft.drawString(etaBuf, cx + cw - 18, cy + 56, 4);

  char layerBuf[28];
  if (bambuTotalLayers > 0) {
    snprintf(layerBuf, sizeof(layerBuf), "Layer %d / %d", bambuLayer, bambuTotalLayers);
  } else {
    snprintf(layerBuf, sizeof(layerBuf), "Bambu Lab A1");
  }
  tft.setTextColor(colMuted, colCard);
  tft.drawString(layerBuf, cx + cw - 18, cy + 90, 2);

  // Thick Progress Bar
  int bx = cx + 16, by = cy + 122, bw = cw - 32, bh = 24;
  tft.fillRoundRect(bx, by, bw, bh, 12, colBg);
  tft.drawRoundRect(bx, by, bw, bh, 12, colBorder);
  int fw = (bw * pct) / 100;
  if (fw > 0) {
    int drawW = constrain(max(fw, 20), 0, bw);
    tft.fillRoundRect(bx, by, drawW, bh, 12, colAccent);
    if (drawW > 26) {
      tft.fillRoundRect(bx + 7, by + 5, drawW - 14, 4, 2, colAccentLt);
    }
  }

  // Bottom Row: Nozzle & Bed Temps
  int pillW = (cw - 44) / 2;
  int py = cy + 162;
  tft.fillRoundRect(cx + 16, py, pillW, 38, 8, colBg);
  tft.drawRoundRect(cx + 16, py, pillW, 38, 8, colBorder);
  tft.fillRoundRect(cx + 28 + pillW, py, pillW, 38, 8, colBg);
  tft.drawRoundRect(cx + 28 + pillW, py, pillW, 38, 8, colBorder);

  char nozBuf[32], bedBuf[32];
  snprintf(nozBuf, sizeof(nozBuf), "Nozzle: %d / %d C", bambuNozzle, bambuNozzleTgt);
  snprintf(bedBuf, sizeof(bedBuf), "Bed: %d / %d C", bambuBed, bambuBedTgt);

  tft.setTextDatum(MC_DATUM);
  tft.setTextColor(bambuNozzle >= 150 ? COL_AMBER : colText, colBg);
  tft.drawString(nozBuf, cx + 16 + pillW / 2, py + 19, 2);
  tft.setTextColor(bambuBed >= 50 ? COL_AMBER : colText, colBg);
  tft.drawString(bedBuf, cx + 28 + pillW + pillW / 2, py + 19, 2);

  printDirty = false;
}

void drawPageContent() {
  if (currentPage == 4) {
    drawGifPage();
    return;
  }
  closeActiveGif();
  if (currentPage == 0) {
    ensureFaceSprite();
    tft.fillRect(0, 42, 480, 240, faceBgColor());
    drawFace(currentPose, animTick);
    drawBuddyFooter();
    return;
  }
  tft.fillRect(0, 42, 480, 240, colBg);
  if (currentPage == 1) {
    for (int i = 0; i < NUM_MACROS; i++) {
      drawMacroTile(i, i == selectedMacro, i == flashMacroIdx);
    }
    tft.setTextDatum(TC_DATUM);
    tft.setTextColor(colMuted, colBg);
    tft.drawString("Keys 1-9 & 0  |  Edit live in Marco Companion App", 240, 246, 2);
  } else if (currentPage == 2) {
    drawTelemetryCards();
  } else if (currentPage == 3) {
    drawMediaPage();
  } else if (currentPage == 5) {
    drawPrintPage();
  }
}

void drawStatusBar() {
  statusSpr.fillSprite(colCard);
  statusSpr.drawFastHLine(0, 0, 480, colBorder);

  uint16_t pBg = pcConnected ? COL_GREEN : colBg;
  uint16_t pFg = pcConnected ? TFT_BLACK : COL_AMBER;
  statusSpr.fillRoundRect(10, 7, 78, 24, 6, pBg);
  statusSpr.drawRoundRect(10, 7, 78, 24, 6, pcConnected ? COL_GREEN : COL_AMBER);
  statusSpr.setTextDatum(MC_DATUM);
  statusSpr.setTextColor(pFg, pBg);
  const char* liveLbl = !pcConnected ? "OFFLINE" : (activeLinkIsWifi ? "WIFI LIVE" : "USB LIVE");
  statusSpr.drawString(liveLbl, 49, 19, 2);

  String activeClock = (pcConnected && pcTimeStr.length() > 0)
                         ? pcTimeStr
                         : (timeSynced ? localTimeStr : String(""));
  if (toastUntil > 0) {
    statusSpr.setTextDatum(ML_DATUM);
    statusSpr.setTextColor(colText, colCard);
    drawStyledSpriteText(statusSpr, toastText, 100, 19, fonts.status, false);
  } else if (activeClock.length() > 0) {
    int clockX = (pcConnected && fonts.status >= 2) ? 162 : 240;
    statusSpr.setTextDatum(MC_DATUM);
    statusSpr.setTextColor(colAccentLt, colCard);
    drawStyledSpriteText(statusSpr, activeClock, clockX, 19, fonts.status, false);
  } else {
    statusSpr.setTextDatum(MC_DATUM);
    statusSpr.setTextColor(colText, colCard);
    drawStyledSpriteText(statusSpr, toastText, 240, 19, fonts.status, false);
  }

  statusSpr.setTextDatum(MR_DATUM);
  statusSpr.setTextColor(colMuted, colCard);
  char glance[40];
  if (pcConnected) {
    snprintf(glance, sizeof(glance), "CPU %d%% | GPU %d%% %dC", cpuPct, gpuPct, gpuTemp);
  } else {
    snprintf(glance, sizeof(glance), "Marco %s", MARCO_FW_VER);
  }
  drawStyledSpriteText(statusSpr, glance, 470, 19, fonts.status, false);

  statusSpr.pushSprite(0, 282);
  statusDirty = false;
}

void redrawAll() {
  heavyRedrawFlag = true;
  volOverlayActive = false;
  volOverlayCleared = false;
  if (currentPage == 4 && gifCount > 0) {
    drawGifPage();
    return;
  }
  tft.fillScreen(colBg);
  drawTabBar();
  drawPageContent();
  drawStatusBar();
}

void handleDisconnect() {
  Serial.printf("[WIFI] handleDisconnect pcConnected=%d activeWifi=%d authed=%d\n",
                (int)pcConnected, (int)activeLinkIsWifi, (int)wifiClientAuthed);
  if (activeLinkIsWifi || wifiClientAuthed) {
    resetWifiClient("handleDisconnect");
  }
  pcConnected  = false;
  cpuPct       = 0;
  cpuTemp      = 0;
  gpuPct       = 0;
  gpuTemp      = 0;
  ramPct       = 0;
  netUp        = 0.0f;
  netDown      = 0.0f;
  pcHour       = -1;
  pcTimeStr    = "";
  pcDateStr    = "";
  if (timeSynced) {
    time_t localT = time(nullptr) + tzOffsetSec;
    struct tm tmLocal;
    gmtime_r(&localT, &tmLocal);
    pcHour = tmLocal.tm_hour;
  }
  mediaTitle   = "";
  mediaArtist  = "";
  mediaPlaying = false;
  mediaBmpReady = false;
  if (bambuActive) {
    bambuActive = false;
    if (currentPage == 5) {
      currentPage = 0;
      redrawAll();
    } else if (currentPage != 4 || gifCount == 0) {
      drawTabBar();
    }
  }
  currentPose  = POSE_SLEEP;
  lastEmittedPose = -1;
  sleepStirUntil = 0;

  toastText = "Waiting for PC...";
  toastUntil = 0;
  statusDirty = true;
  statsDirty  = true;
  mediaDirty  = true;
  buddyFooterDirty = true;

  if (currentPage == 0 && !volOverlayActive) {
    drawFace(POSE_SLEEP, animTick);
    drawBuddyFooter();
  }
}

void changePage(int delta, bool fromJoystick) {
  unsigned long now = millis();
  if (fromJoystick && (now - lastJoyMoveMs < JOY_COOLDOWN_MS)) return;

  int curSlot = slotOfPage(currentPage);
  int nextSlot = constrain(curSlot + delta, 0, visiblePageCount() - 1);
  int next = pageIdAtSlot(nextSlot);
  if (next != currentPage) {
    bool leavingFullGif = (currentPage == 4);
    volOverlayActive = false;
    volOverlayCleared = false;
    currentPage = next;
    if (fromJoystick) lastJoyMoveMs = now;
    sfxClick();
    if (currentPage == 4 && gifCount > 0) {
      drawGifPage();
    } else {
      drawTabBar();
      drawPageContent();
      if (leavingFullGif) drawStatusBar();
    }
  } else {
    if (fromJoystick) lastJoyMoveMs = now;
    sfxWall();
  }
}

void fireMacro(int slotIdx) {
  if (slotIdx < 0 || slotIdx >= NUM_MACROS) return;
  if (volOverlayActive) {
    volOverlayActive = false;
    volOverlayCleared = false;
    drawPageContent();
  }
  int prev = selectedMacro;
  selectedMacro = slotIdx;
  flashMacroIdx = slotIdx;
  flashMacroUntil = millis() + 260;

  if (currentPage == 1) {
    if (prev != selectedMacro) drawMacroTile(prev, false, false);
    drawMacroTile(selectedMacro, true, true);
  }

  sfxMacro();
  sendJsonf("{\"cmd\":\"MACRO\",\"slot\":%d}\n", slotIdx + 1);
  showToast("Macro: " + macroLabels[slotIdx]);
}

void sendMediaCmd(const char* action) {
  sfxClick();
  sendJsonf("{\"cmd\":\"MEDIA\",\"action\":\"%s\"}\n", action);
  // BUG-14 FIX: Instant optimistic PLAYING/PAUSED pill flip (0ms perceived delay!)
  if (strcmp(action, "PLAY_PAUSE") == 0 && pcConnected && mediaTitle.length() > 0) {
    mediaPlaying = !mediaPlaying;
    drawMediaPlayPill();
    showToast(mediaPlaying ? "Playing" : "Paused", 1200);
    return;
  }
  if (strcmp(action, "VOL_UP") != 0 && strcmp(action, "VOL_DOWN") != 0) {
    showToast(String("Media: ") + action);
  }
}

void boopMarco() {
  unsigned long now = millis();
  if (volOverlayActive) {
    volOverlayActive = false;
    volOverlayCleared = false;
    drawPageContent();
  }

  if (!pcConnected) {
    currentPose = POSE_SLEEPY_STIR;
    sleepStirUntil = now + 1600;
    poseEndMs = sleepStirUntil;
    sfxBoopSleepy();
    showToast("5 more mins... zZz", 1600);
    if (currentPage == 0) drawFace(POSE_SLEEPY_STIR, animTick);
    return;
  }

  if (now - lastBoopMs > BOOP_COOLDOWN_RESET_MS) {
    boopCount = 0;
  }
  boopCount++;
  lastBoopMs = now;
  animTick++;

  if (boopCount <= 2) {
    const FacePose happyPool[] = { POSE_HAPPY, POSE_UWU, POSE_HEARTS, POSE_WINK_L, POSE_CAT, POSE_STARRY };
    currentPose = happyPool[random(0, 6)];
    sfxBoopHappy();
    showToast(boopCount == 1 ? "Hehe! (^ ^)" : "UwU~");
  } else if (boopCount <= 4) {
    const FacePose confusedPool[] = { POSE_THINKING, POSE_SUS, POSE_SHOCKED, POSE_OWO };
    currentPose = confusedPool[random(0, 4)];
    sfxBoopConfused();
    showToast(boopCount == 3 ? "Hey...?" : "Why u poking me?");
  } else if (boopCount <= 6) {
    currentPose = (boopCount == 5) ? POSE_SMUG : POSE_POUTY;
    sfxBoopAnnoyed();
    showToast(boopCount == 5 ? "Chill bro..." : "Stop poking me!");
  } else {
    currentPose = POSE_RAGE;
    sfxBoopRage();
    showToast("STOP BOOPING ME!!", 2400);
  }

  poseEndMs = now + poseDurationMs(currentPose);
  lastAnimFrameMs = now;
  if (currentPage == 0) {
    drawFace(currentPose, animTick);
  } else if (pcConnected) {
    lastEmittedPose = (int)currentPose;
    lastEmittedBoop = boopCount;
    sendJsonf("{\"face\":%d,\"boop\":%d}\n", (int)currentPose, boopCount);
  }
}

void handleIrCommand(uint8_t cmd) {
  const char* key = decodeLafvinKey(cmd);

  if (strcmp(key, "LEFT") == 0) {
    changePage(-1, false);
  } else if (strcmp(key, "RIGHT") == 0) {
    changePage(+1, false);
  } else if (strcmp(key, "UP") == 0) {
    if (currentPage == 1) {
      sfxClick();
      int prev = selectedMacro;
      selectedMacro = (selectedMacro - 1 + NUM_MACROS) % NUM_MACROS;
      drawMacroTile(prev, false, false);
      drawMacroTile(selectedMacro, true, false);
    } else if (currentPage == 4 && gifCount > 1) {
      sfxClick();
      currentGifIdx = (currentGifIdx - 1 + gifCount) % gifCount;
      drawGifPage();
      emitGifList();
    } else {
      sendMediaCmd("VOL_UP");
    }
  } else if (strcmp(key, "DOWN") == 0) {
    if (currentPage == 1) {
      sfxClick();
      int prev = selectedMacro;
      selectedMacro = (selectedMacro + 1) % NUM_MACROS;
      drawMacroTile(prev, false, false);
      drawMacroTile(selectedMacro, true, false);
    } else if (currentPage == 4 && gifCount > 1) {
      sfxClick();
      currentGifIdx = (currentGifIdx + 1) % gifCount;
      drawGifPage();
      emitGifList();
    } else {
      sendMediaCmd("VOL_DOWN");
    }
  } else if (strcmp(key, "OK") == 0) {
    if (currentPage == 1) {
      fireMacro(selectedMacro);
    } else if (currentPage == 3) {
      sendMediaCmd("PLAY_PAUSE");
    } else if (currentPage == 4) {
      sfxClick();
      gifPaused = !gifPaused;
      showToast(gifPaused ? "GIF Paused" : "GIF Playing", 1200);
    } else {
      boopMarco();
    }
  } else if (strcmp(key, "*") == 0) {
    sendMediaCmd("PREV");
  } else if (strcmp(key, "#") == 0) {
    sendMediaCmd("NEXT");
  } else if (key[0] >= '1' && key[0] <= '9' && key[1] == '\0') {
    fireMacro(key[0] - '1');
  } else if (strcmp(key, "0") == 0) {
    fireMacro(9);
  }
}

void processSerialJson(const String& line, bool fromWifi = false) {
  JsonDocument doc;
  if (deserializeJson(doc, line)) return;

  // v1.18: Strict app-only pairing auth gate for Wi-Fi TCP clients
  if (fromWifi && !wifiClientAuthed) {
    if (doc["auth"].is<const char*>()) {
      String tok = String(doc["auth"].as<const char*>());
      if (pairToken.length() > 0 && tok == pairToken) {
        wifiClientAuthed = true;
        activeLinkIsWifi = true;
        pcConnected = true;
        lastPacketMs = millis();
        Serial.printf("[WIFI] auth OK from %s (heap=%u)\n",
                      wifiClient.remoteIP().toString().c_str(), (unsigned)ESP.getFreeHeap());
        sendJsonf("{\"auth_ok\":true,\"fw\":\"%s\",\"id\":\"%s\",\"ip\":\"%s\",\"rssi\":%d}\n",
                  MARCO_FW_VER, marcoDeviceId.c_str(), WiFi.localIP().toString().c_str(), (int)WiFi.RSSI());
        emitWifiInfo();
        statusDirty = true;
      } else {
        Serial.println("[WIFI] auth FAILED (token mismatch)");
        if (wifiClient && wifiClient.connected()) {
          const char* msg = "{\"auth_ok\":false,\"err\":\"Unauthorized PC\"}\n";
          wifiWriteSafe((const uint8_t*)msg, strlen(msg));
          wifiClient.stop();
        }
      }
    } else if (wifiClient && wifiClient.connected()) {
      Serial.println("[WIFI] auth FAILED (missing auth key)");
      const char* msg = "{\"auth_ok\":false,\"err\":\"Auth required\"}\n";
      wifiWriteSafe((const uint8_t*)msg, strlen(msg));
      wifiClient.stop();
    }
    return;
  }

  activeLinkIsWifi = fromWifi;

  if (doc["event"].is<const char*>() && strcmp(doc["event"].as<const char*>(), "PC_BYE") == 0) {
    handleDisconnect();
    if (fromWifi) {
      resetWifiClient("PC_BYE");
    }
    return;
  }

  bool wasConnected = pcConnected;
  pcConnected = true;
  lastPacketMs = millis();

  // v1.18: Wireless Pairing & Multi-SSID NVS Management
  if (!doc["wifi_info"].isNull()) {
    emitWifiInfo();
    return;
  }
  if (doc["wifi_pair"].is<JsonObject>()) {
    JsonObject wp = doc["wifi_pair"].as<JsonObject>();
    String ssid = wp["ssid"].is<const char*>() ? String(wp["ssid"].as<const char*>()) : "";
    String pass = wp["pass"].is<const char*>() ? String(wp["pass"].as<const char*>()) : "";
    String tok  = wp["token"].is<const char*>() ? String(wp["token"].as<const char*>()) : "";
    String pc   = wp["pc"].is<const char*>() ? String(wp["pc"].as<const char*>()) : "";
    ssid.trim();
    if (tok.length() > 0) pairToken = tok;
    if (pc.length() > 0) pairedPcName = pc;
    int targetIdx = -1;
    if (ssid.length() > 0) {
      for (int i = 0; i < wifiNetCount; i++) {
        if (wifiNets[i].ssid == ssid) {
          wifiNets[i].pass = pass;
          targetIdx = i;
          break;
        }
      }
      if (targetIdx < 0) {
        if (wifiNetCount < MAX_WIFI_NETS) {
          targetIdx = wifiNetCount++;
        } else {
          // Shift oldest out to make room for the new network
          for (int i = 0; i < MAX_WIFI_NETS - 1; i++) wifiNets[i] = wifiNets[i + 1];
          targetIdx = MAX_WIFI_NETS - 1;
        }
        wifiNets[targetIdx].ssid = ssid;
        wifiNets[targetIdx].pass = pass;
      }
      wifiLastIdx = targetIdx;
    }
    saveWifiPrefs();
    if (targetIdx >= 0 && pairToken.length() > 0) {
      wifiWasConnected = false;
      startWifiAttempt(targetIdx);
      showToast("Wi-Fi Pairing...", 2400);
    }
    emitWifiInfo();
    return;
  }
  if (doc["wifi_del"].is<const char*>()) {
    String delSsid = String(doc["wifi_del"].as<const char*>());
    int out = 0;
    for (int i = 0; i < wifiNetCount; i++) {
      if (wifiNets[i].ssid != delSsid) {
        wifiNets[out++] = wifiNets[i];
      }
    }
    wifiNetCount = out;
    if (wifiLastIdx >= wifiNetCount) wifiLastIdx = 0;
    saveWifiPrefs();
    if (wifiNetCount == 0) {
      if (wifiClient && wifiClient.connected()) wifiClient.stop();
      wifiClientAuthed = false;
      WiFi.disconnect(true);
      WiFi.mode(WIFI_OFF);
    }
    showToast("Wi-Fi Removed", 1400);
    emitWifiInfo();
    return;
  }
  if (!doc["wifi_unpair"].isNull()) {
    wifiNetCount = 0;
    wifiLastIdx = 0;
    pairToken = "";
    pairedPcName = "";
    saveWifiPrefs();
    if (wifiClient && wifiClient.connected()) wifiClient.stop();
    wifiClientAuthed = false;
    wifiServerStarted = false;
    wifiWasConnected = false;
    WiFi.disconnect(true);
    WiFi.mode(WIFI_OFF);
    showToast("Wi-Fi Unpaired", 1600);
    emitWifiInfo();
    return;
  }

  if (doc["cmd"].is<const char*>() && strcmp(doc["cmd"].as<const char*>(), "BOOP") == 0) {
    boopMarco();
    return;
  }

  // Milestone 4.5: Animated GIF LittleFS Commands (ls / start / chunk / end / sel / del)
  if (!doc["gif_ls"].isNull()) {
    scanGifFiles();
    emitGifList();
    return;
  }
  if (doc["gif_start"].is<const char*>()) {
    closeActiveGif();
    if (gifUploadFile) gifUploadFile.close();
    String rawName = String(doc["gif_start"].as<const char*>());
    rawName.replace("/", "");
    rawName.replace("\\", "");
    rawName.replace("..", "");
    if (!rawName.endsWith(".gif") && !rawName.endsWith(".GIF")) rawName += ".gif";
    if (rawName.length() > 26) rawName = rawName.substring(0, 22) + ".gif";
    gifUploadName = rawName;
    uint32_t reqSize = doc["size"] | 0;
    bool canFit = false;
    if (fsReady) {
      if (!LittleFS.exists("/gifs")) LittleFS.mkdir("/gifs");
      String fullPath = "/gifs/" + gifUploadName;
      uint32_t existingSize = 0;
      if (LittleFS.exists(fullPath)) {
        File ef = LittleFS.open(fullPath, "r");
        if (ef) { existingSize = (uint32_t)ef.size(); ef.close(); }
      }
      uint32_t freeBytes = (uint32_t)(LittleFS.totalBytes() - LittleFS.usedBytes()) + existingSize;
      canFit = (reqSize == 0) || (reqSize + 32768 <= freeBytes);
      if (canFit) {
        gifUploadFile = LittleFS.open(fullPath, "w");
        gifUploading = (bool)gifUploadFile;
      } else {
        gifUploading = false;
      }
    }
    if (gifUploading) showToast("Uploading GIF...", 3000);
    sendJsonf("{\"gif_ack\":0,\"ok\":%s}\n", gifUploading ? "true" : "false");
    return;
  }
  if (!doc["gif_abort"].isNull()) {
    if (gifUploadFile) gifUploadFile.close();
    if (gifUploading && fsReady && gifUploadName.length() > 0) {
      LittleFS.remove("/gifs/" + gifUploadName);
    }
    gifUploading = false;
    gifUploadName = "";
    scanGifFiles();
    showToast("Upload Cancelled", 1400);
    emitGifList();
    return;
  }
  if (!doc["gif_chunk"].isNull() && doc["b64"].is<const char*>()) {
    int idx = doc["gif_chunk"].as<int>();
    if (gifUploading && gifUploadFile) {
      uint8_t decBuf[520];
      int n = decodeBase64(doc["b64"].as<const char*>(), decBuf, sizeof(decBuf));
      if (n > 0) gifUploadFile.write(decBuf, n);
    }
    sendJsonf("{\"gif_ack\":%d}\n", idx + 1);
    return;
  }
  if (!doc["gif_end"].isNull()) {
    if (gifUploadFile) gifUploadFile.close();
    gifUploading = false;
    scanGifFiles();
    for (int i = 0; i < gifCount; i++) {
      if (gifFiles[i] == gifUploadName) { currentGifIdx = i; break; }
    }
    currentPage = 4;
    gifPaused = false;
    drawGifPage();
    emitGifList();
    return;
  }
  if (doc["gif_sel"].is<const char*>()) {
    String target = String(doc["gif_sel"].as<const char*>());
    scanGifFiles();
    for (int i = 0; i < gifCount; i++) {
      if (gifFiles[i] == target) { currentGifIdx = i; break; }
    }
    currentPage = 4;
    gifPaused = false;
    drawGifPage();
    emitGifList();
    return;
  }
  if (doc["gif_del"].is<const char*>()) {
    String target = String(doc["gif_del"].as<const char*>());
    closeActiveGif();
    if (fsReady) LittleFS.remove("/gifs/" + target);
    scanGifFiles();
    if (currentPage == 4) drawGifPage();
    showToast("GIF Deleted", 1400);
    emitGifList();
    return;
  }
  if (!doc["gif_clear"].isNull()) {
    closeActiveGif();
    if (gifUploadFile) gifUploadFile.close();
    gifUploading = false;
    gifUploadName = "";
    if (fsReady) {
      LittleFS.format();
      fsReady = LittleFS.begin(true);
      if (fsReady && !LittleFS.exists("/gifs")) LittleFS.mkdir("/gifs");
    }
    scanGifFiles();
    if (currentPage == 4) drawGifPage();
    showToast("GIF Storage Reset!", 1600);
    sendJsonLine("{\"log\":\"[ESP32] GIF LittleFS storage formatted (0 KB used).\"}");
    emitGifList();
    return;
  }

  if (!doc["vol_toast"].isNull()) {
    int v = doc["vol_toast"].as<int>();
    showVolumeOverlay(v);
    return;
  }

  // v1.26: Lightweight Wi-Fi keepalive ping/pong (lets Companion detect half-open TCP drops fast)
  if (!doc["ping"].isNull()) {
    sendJsonLine("{\"pong\":1}");
    return;
  }

  // Firmware version query
  if (!doc["fw_ver"].isNull()) {
    sendJsonf("{\"fw\":\"%s\"}\n", MARCO_FW_VER);
    return;
  }

  // USB & Wi-Fi OTA (<Update.h> dual-partition app0/app1 hands-free flashing!)
  if (!doc["ota_start"].isNull()) {
    uint32_t sz = doc["ota_start"].as<uint32_t>();
    uint32_t crc = doc["crc"] | 0UL;
    if (otaActive) Update.abort();
    closeActiveGif();
    freeFaceSprite();
    freeCardSprite();
    volOverlayActive = false;
    otaTotalSize = sz;
    otaWritten = 0;
    otaExpectedCrc = crc;
    otaRunningCrc = 0xFFFFFFFFUL;
    otaExpectedChunk = 0;
    otaLastDrawnPct = -1;
    if (sz >= 65536 && Update.begin(sz, U_FLASH)) {
      otaActive = true;
      drawOtaProgressScreen(0, activeLinkIsWifi ? "Receiving firmware over Wi-Fi..." : "Receiving firmware over USB...", colAccent);
      sendJsonLine("{\"ota_ack\":0,\"ok\":true}");
    } else {
      otaActive = false;
      sendJsonf("{\"ota_ack\":0,\"ok\":false,\"err\":\"Update.begin failed (err=%u)\"}\n", (unsigned)Update.getError());
    }
    return;
  }
  if (!doc["ota_abort"].isNull()) {
    if (otaActive) {
      Update.abort();
      otaActive = false;
    }
    otaLastDrawnPct = -1;
    redrawAll();
    showToast("OTA Cancelled", 1600);
    sendJsonLine("{\"ota_done\":true,\"ok\":false,\"err\":\"Aborted\"}");
    return;
  }
  if (!doc["ota_chunk"].isNull() && doc["b64"].is<const char*>()) {
    int idx = doc["ota_chunk"].as<int>();
    if (!otaActive) {
      sendJsonLine("{\"ota_ack\":0,\"ok\":false,\"err\":\"OTA not active\"}");
      return;
    }
    if (idx < otaExpectedChunk) {
      // Idempotent ACK on timeout retry — never double-write!
      sendJsonf("{\"ota_ack\":%d,\"ok\":true}\n", otaExpectedChunk);
      return;
    }
    if (idx != otaExpectedChunk) {
      sendJsonf("{\"ota_ack\":%d,\"ok\":false,\"err\":\"Chunk out of order\"}\n", otaExpectedChunk);
      return;
    }
    uint8_t decBuf[520];
    int n = decodeBase64(doc["b64"].as<const char*>(), decBuf, sizeof(decBuf));
    if (n <= 0) {
      sendJsonf("{\"ota_ack\":%d,\"ok\":false,\"err\":\"Empty base64 chunk\"}\n", idx);
      return;
    }
    size_t w = Update.write(decBuf, (size_t)n);
    if ((int)w != n) {
      Update.abort();
      otaActive = false;
      otaLastDrawnPct = -1;
      redrawAll();
      sendJsonf("{\"ota_ack\":%d,\"ok\":false,\"err\":\"Flash write error (%u)\"}\n", idx, (unsigned)Update.getError());
      return;
    }
    otaRunningCrc = crc32Update(otaRunningCrc, decBuf, (size_t)n);
    otaWritten += (uint32_t)n;
    otaExpectedChunk = idx + 1;
    int pct = (otaTotalSize > 0) ? (int)((uint64_t)otaWritten * 100ULL / otaTotalSize) : 0;
    if (pct >= otaLastDrawnPct + 2 || pct == 100) {
      drawOtaProgressScreen(pct, nullptr, colAccent);
    }
    sendJsonf("{\"ota_ack\":%d,\"ok\":true}\n", otaExpectedChunk);
    return;
  }
  if (!doc["ota_end"].isNull()) {
    if (!otaActive) {
      sendJsonLine("{\"ota_done\":true,\"ok\":false,\"err\":\"OTA not active\"}");
      return;
    }
    uint32_t finalCrc = ~otaRunningCrc;
    if (otaWritten != otaTotalSize || (otaExpectedCrc != 0 && finalCrc != otaExpectedCrc)) {
      Update.abort();
      otaActive = false;
      otaLastDrawnPct = -1;
      redrawAll();
      sendJsonf("{\"ota_done\":true,\"ok\":false,\"err\":\"Verify failed (size %u/%u, crc %08X/%08X)\"}\n",
                (unsigned)otaWritten, (unsigned)otaTotalSize, (unsigned)finalCrc, (unsigned)otaExpectedCrc);
      return;
    }
    if (Update.end(true)) {
      otaActive = false;
      drawOtaProgressScreen(100, "Verified! Rebooting into new firmware...", COL_GREEN);
      sfxMacro();
      sendJsonLine("{\"ota_done\":true,\"ok\":true}");
      flushActiveTransport();
      delay(450);
      ESP.restart();
    } else {
      uint8_t err = Update.getError();
      Update.abort();
      otaActive = false;
      otaLastDrawnPct = -1;
      redrawAll();
      sendJsonf("{\"ota_done\":true,\"ok\":false,\"err\":\"Update.end failed (%u)\"}\n", (unsigned)err);
    }
    return;
  }

  // PC-Rendered Unicode / Japanese Media Bitmap stream (mb_clr / mb_s / mb_c / mb_e)
  if (!doc["mb_clr"].isNull()) {
    mediaBmpReady = false;
    mediaDirty = true;
    return;
  }
  if (!doc["mb_s"].isNull()) {
    mbOutPos = 0;
    mbRleState = 0;
    mbRleCount = 0;
    mediaBmpReady = false;
    return;
  }
  if (doc["mb_c"].is<const char*>()) {
    uint8_t decBuf[520];
    int n = decodeBase64(doc["mb_c"].as<const char*>(), decBuf, sizeof(decBuf));
    for (int i = 0; i < n; i++) feedMediaRleByte(decBuf[i]);
    return;
  }
  if (!doc["mb_e"].isNull()) {
    if (mbOutPos > 0) {
      while (mbOutPos < MEDIA_BMP_BYTES) mediaBmp[mbOutPos++] = 0;
      mediaBmpReady = true;
      mediaDirty = true;
    }
    return;
  }

  // v1.23: Rearrangeable tab order from Companion {"tabs":[0,1,2,3,4]}
  if (doc["tabs"].is<JsonArray>()) {
    JsonArray arr = doc["tabs"].as<JsonArray>();
    if (arr.size() == 5) {
      uint8_t cand[5];
      for (int i = 0; i < 5; i++) cand[i] = (uint8_t)(arr[i].as<int>());
      if (applyTabOrderPrefs(cand)) {
        if (!volOverlayActive && (currentPage != 4 || gifCount == 0)) drawTabBar();
        showToast("Tab order saved!", 1400);
      }
    }
    return;
  }

  // v1.16: Joystick orientation from Companion {"joy":{"swap":b,"invx":b,"invy":b}}
  if (doc["joy"].is<JsonObject>()) {
    JsonObject j = doc["joy"].as<JsonObject>();
    bool changed = applyJoystickPrefs(j["swap"] | false, j["invx"] | false, j["invy"] | false);
    if (changed) showToast("Joystick settings saved!", 1400);
    return;
  }

  // v1.16: Real Windows mute state after knob press (replaces fake volume popup)
  if (!doc["mute_state"].isNull()) {
    showToast(doc["mute_state"].as<bool>() ? "Audio: MUTED" : "Audio: ON", 1400);
    return;
  }

  // v1.21: Bambu Lab A1 Print Monitor dynamic tab state {"bambu":{...}}
  if (doc["bambu"].is<JsonObject>()) {
    JsonObject b = doc["bambu"].as<JsonObject>();
    bool wasActive = bambuActive;
    bambuActive = b["act"] | false;
    if (b["st"].is<const char*>())  bambuStateStr = String(b["st"].as<const char*>());
    if (b["job"].is<const char*>()) bambuJob      = String(b["job"].as<const char*>());
    if (!b["pct"].isNull())  bambuPct         = b["pct"].as<int>();
    if (!b["eta"].isNull())  bambuEtaMin      = b["eta"].as<int>();
    if (!b["ly"].isNull())   bambuLayer       = b["ly"].as<int>();
    if (!b["tly"].isNull())  bambuTotalLayers = b["tly"].as<int>();
    if (!b["noz"].isNull())  bambuNozzle      = b["noz"].as<int>();
    if (!b["ntgt"].isNull()) bambuNozzleTgt   = b["ntgt"].as<int>();
    if (!b["bed"].isNull())  bambuBed         = b["bed"].as<int>();
    if (!b["btgt"].isNull()) bambuBedTgt      = b["btgt"].as<int>();

    if (!wasActive && bambuActive) {
      sfxMacro();
      showToast("Print Started!", 2000);
      if (!volOverlayActive && (currentPage != 4 || gifCount == 0)) drawTabBar();
    } else if (wasActive && !bambuActive) {
      bool finished = (bambuStateStr == "FINISH");
      if (finished) sfxStartup();
      else sfxBoopConfused();
      showToast(finished ? "Print Complete!" : "Print Stopped", 2600);
      if (currentPage == 5) {
        currentPage = 0;
        redrawAll();
      } else if (!volOverlayActive && (currentPage != 4 || gifCount == 0)) {
        drawTabBar();
      }
    } else if (currentPage == 5 && bambuActive) {
      printDirty = true;
    }
    return;
  }

  // v1.17: Clean toast message from Companion (e.g. programmable knob press)
  if (doc["toast"].is<const char*>()) {
    showToast(String(doc["toast"].as<const char*>()), 1500);
    return;
  }

  if (!doc["buzzer"].isNull()) {
    buzzerMuted = !doc["buzzer"].as<bool>();
    if (buzzerMuted) noTone(PIN_BUZZER);
    buddyFooterDirty = true;
    showToast(buzzerMuted ? "Buzzer: MUTED" : "Buzzer: ON");
    return;
  }

  // FB-24: Per-Element Screen Font Customizer sync!
  if (doc["fonts"].is<JsonObject>()) {
    JsonObject f = doc["fonts"].as<JsonObject>();
    uint8_t nTab       = !f["tab"].isNull()       ? (uint8_t)constrain(f["tab"].as<int>(), 0, 2)       : fonts.tab;
    uint8_t nMacro     = !f["macro"].isNull()     ? (uint8_t)constrain(f["macro"].as<int>(), 0, 2)     : fonts.macro;
    uint8_t nTelemetry = !f["telemetry"].isNull() ? (uint8_t)constrain(f["telemetry"].as<int>(), 0, 2) : fonts.telemetry;
    uint8_t nMedia     = !f["media"].isNull()     ? (uint8_t)constrain(f["media"].as<int>(), 0, 2)     : fonts.media;
    uint8_t nStatus    = !f["status"].isNull()    ? (uint8_t)constrain(f["status"].as<int>(), 0, 2)    : fonts.status;
    bool changed = (nTab != fonts.tab || nMacro != fonts.macro || nTelemetry != fonts.telemetry ||
                    nMedia != fonts.media || nStatus != fonts.status);
    fonts.tab = nTab;
    fonts.macro = nMacro;
    fonts.telemetry = nTelemetry;
    fonts.media = nMedia;
    fonts.status = nStatus;
    if (changed) {
      redrawAll();
      showToast("Fonts synced!");
    }
    return;
  }

  if (doc["theme"].is<JsonObject>()) {
    JsonObject th = doc["theme"].as<JsonObject>();
    bool light = (th["mode"].is<const char*>() && strcmp(th["mode"].as<const char*>(), "light") == 0);
    String bgHex = th["bg"].is<const char*>() ? String(th["bg"].as<const char*>()) : "";
    bool rgbEn = th["rgb"] | false;
    String accHex = th["accent"].is<const char*>() ? String(th["accent"].as<const char*>()) : "";
    String themeKey = String(light ? "L" : "D") + "|" + bgHex + "|" + (rgbEn ? "RGB" : accHex);
    if (themeKey == lastThemeKey) {
      return;
    }
    lastThemeKey = themeKey;

    applySurfaceTheme(light, bgHex);
    rgbModeEnabled = rgbEn;
    if (!rgbModeEnabled && accHex.length() > 0) {
      uint8_t r, g, b;
      if (parseHexColor(accHex, r, g, b)) {
        setAccentFromRgb(r, g, b);
      }
    }
    redrawAll();
    showToast(rgbModeEnabled ? "Theme: RGB Rainbow!" : "Theme synced!");
    return;
  }

  if (doc["macros"].is<JsonArray>()) {
    JsonArray arr = doc["macros"].as<JsonArray>();
    bool changed = false;
    for (int i = 0; i < NUM_MACROS && i < (int)arr.size(); i++) {
      String lbl = arr[i].as<String>();
      if (macroLabels[i] != lbl) {
        macroLabels[i] = lbl;
        changed = true;
      }
    }
    if (changed) {
      if (currentPage == 1) drawPageContent();
      showToast("Macros synced!");
    }
    return;
  }

  if (!doc["cpu"].isNull())  cpuPct  = doc["cpu"].as<int>();
  if (!doc["ctmp"].isNull()) cpuTemp = doc["ctmp"].as<int>();
  if (!doc["gpu"].isNull())  gpuPct  = doc["gpu"].as<int>();
  if (!doc["gtmp"].isNull()) gpuTemp = doc["gtmp"].as<int>();
  if (!doc["ram"].isNull())  ramPct  = doc["ram"].as<int>();
  if (!doc["up"].isNull())   netUp   = doc["up"].as<float>();
  if (!doc["dn"].isNull())   netDown = doc["dn"].as<float>();
  if (!doc["hr"].isNull())   pcHour  = doc["hr"].as<int>();
  if (!doc["tz_off"].isNull()) {
    saveTzOffsetPref(doc["tz_off"].as<long>());
  }
  if (!doc["epoch"].isNull()) {
    long ep = doc["epoch"].as<long>();
    if (ep >= 1704067200L) {
      time_t curT = time(nullptr);
      if (curT < 1704067200L || labs((long)curT - ep) > 3L) {
        struct timeval tv;
        tv.tv_sec = (time_t)ep;
        tv.tv_usec = 0;
        settimeofday(&tv, nullptr);
      }
      timeSynced = true;
    }
  }
  if (doc["tm"].is<const char*>()) {
    String t = doc["tm"].as<String>();
    if (t != pcTimeStr) { pcTimeStr = t; buddyFooterDirty = true; }
  }
  if (doc["dt"].is<const char*>()) {
    String d = doc["dt"].as<String>();
    if (d != pcDateStr) { pcDateStr = d; buddyFooterDirty = true; }
  }

  bool titleChanged = false;
  bool playChanged = false;
  if (!doc["song"].isNull()) {
    String s = doc["song"].as<String>();
    if (s != mediaTitle) { mediaTitle = s; titleChanged = true; }
  }
  if (!doc["art"].isNull()) {
    String a = doc["art"].as<String>();
    if (a != mediaArtist) { mediaArtist = a; titleChanged = true; }
  }
  if (!doc["play"].isNull()) {
    bool p = doc["play"].as<bool>();
    if (p != mediaPlaying) { mediaPlaying = p; playChanged = true; }
  }

  statsDirty = true;
  if (titleChanged) mediaDirty = true;
  else if (playChanged && currentPage == 3) drawMediaPlayPill();
  statusDirty = true;

  String periodNow = timePeriodLabel();
  if (!wasConnected || periodNow != lastPeriodStr) {
    lastPeriodStr = periodNow;
    buddyFooterDirty = true;
    if (!wasConnected) {
      sleepStirUntil = 0;
      currentPose = POSE_HAPPY;
      poseEndMs = millis() + 1800;
      if (currentPage == 0 && !volOverlayActive) drawFace(currentPose, animTick);
      if (currentPage == 3 && !volOverlayActive) drawMediaPage();
    }
  }
}

void enterCalmStare(unsigned long now) {
  currentPose = POSE_NEUTRAL;
  stareStartMs = now;
  nextStareCheckMs = now + 2000;
  nextBlinkMs = now + random(3200, 5800);
  drawFace(POSE_NEUTRAL, animTick);
}

void updateRgbRainbow(unsigned long now) {
  if (!rgbModeEnabled) return;
  if (now - lastRgbTickMs < 110) return;
  lastRgbTickMs = now;

  rgbHue = fmodf(rgbHue + 5.0f, 360.0f);
  uint8_t r, g, b;
  hsvToRgb888(rgbHue, 1.0f, themeLightMode ? 0.78f : 1.0f, r, g, b);
  setAccentFromRgb(r, g, b);

  if (currentPage != 4 || gifCount == 0 || volOverlayActive) {
    int tabW = 480 / visiblePageCount();
    int x = slotOfPage(currentPage) * tabW;
    tft.setTextDatum(MC_DATUM);
    tft.setTextColor(colAccentLt, colCard);
    drawStyledText(tft, TAB_NAMES[currentPage], x + tabW / 2, 20, fonts.tab, false);
    tft.fillRect(x + 12, 39, tabW - 24, 3, colAccent);
    statusDirty = true;
  }

  if (volOverlayActive) {
    drawVolumeOverlay(volOverlayPct);
  } else if (currentPage == 0) {
    drawFace(currentPose, animTick);
  } else if (currentPage == 1) {
    drawMacroTile(selectedMacro, true, selectedMacro == flashMacroIdx);
  } else if (currentPage == 2) {
    statsDirty = true;
  }
}

void updateDeskBuddyAnimation(unsigned long now) {
  if (currentPage != 0 || volOverlayActive) return;

  if (buddyFooterDirty) drawBuddyFooter();

  if (boopCount > 0 && (now - lastBoopMs > BOOP_COOLDOWN_RESET_MS)) {
    boopCount = 0;
  }

  if (!pcConnected) {
    if (sleepStirUntil > 0 && now < sleepStirUntil) return;
    sleepStirUntil = 0;
    if (currentPose != POSE_SLEEP || (now - lastAnimFrameMs >= 650)) {
      currentPose = POSE_SLEEP;
      lastAnimFrameMs = now;
      animTick++;
      drawFace(POSE_SLEEP, animTick);
    }
    return;
  }

  if ((cpuTemp >= 75 || gpuTemp >= 75) && currentPose != POSE_RAGE) {
    if (currentPose != POSE_SWEAT || (now - lastAnimFrameMs >= 240)) {
      currentPose = POSE_SWEAT;
      lastAnimFrameMs = now;
      animTick++;
      drawFace(POSE_SWEAT, animTick);
    }
    return;
  }

  if (currentPose == POSE_NEUTRAL) {
    if (now >= nextBlinkMs) {
      currentPose = POSE_BLINK;
      poseEndMs = now + 140;
      nextBlinkMs = now + random(3200, 6200);
      drawFace(POSE_BLINK, animTick);
      return;
    }

    if (now >= nextStareCheckMs) {
      nextStareCheckMs = now + 2000;
      unsigned long stareSec = (now - stareStartMs) / 1000;
      if (stareSec >= 5) {
        int chance = constrain((int)((stareSec - 4) * (stareSec - 3) * 2), 6, 100);
        if (random(0, 100) < chance) {
          currentPose = pickNextPersonalityPose();
          animTick++;
          lastAnimFrameMs = now;
          poseEndMs = now + poseDurationMs(currentPose);
          drawFace(currentPose, animTick);
        }
      }
    }
    return;
  }

  if (now >= poseEndMs) {
    if (currentPose == POSE_BLINK) {
      currentPose = POSE_NEUTRAL;
      drawFace(POSE_NEUTRAL, animTick);
    } else {
      enterCalmStare(now);
    }
    return;
  }

  unsigned long frameInterval = 0;
  switch (currentPose) {
    case POSE_RAGE:     frameInterval = 95;  break;
    case POSE_GLITCH:   frameInterval = 110; break;
    case POSE_DIZZY:    frameInterval = 180; break;
    case POSE_SWEAT:    frameInterval = 220; break;
    case POSE_SHADES:   frameInterval = 220; break;
    case POSE_VIBING:   frameInterval = 260; break;
    case POSE_YAWN:     frameInterval = 320; break;
    case POSE_STARRY:
    case POSE_HEARTS:
    case POSE_POUTY:
    case POSE_CAT:
    case POSE_SUS:
    case POSE_THINKING:
    case POSE_DAYDREAM:
    case POSE_HAPPY:
    case POSE_UWU:
    case POSE_WINK_L:   frameInterval = 340; break;
    default:            frameInterval = 0;   break;
  }
  if (frameInterval > 0 && (now - lastAnimFrameMs >= frameInterval)) {
    lastAnimFrameMs = now;
    animTick++;
    drawFace(currentPose, animTick);
  }
}

void updateWifi(unsigned long now) {
  if (wifiNetCount <= 0 || pairToken.length() == 0) return;

  if (WiFi.status() == WL_CONNECTED) {
    if (!wifiWasConnected) {
      wifiWasConnected = true;
      if (wifiTryIdx != wifiLastIdx) {
        wifiLastIdx = wifiTryIdx;
        saveWifiPrefs();
      }
      if (!wifiServerStarted) {
        wifiServer.begin();
        wifiServer.setNoDelay(true);
        wifiServerStarted = true;
      }
      if (!ntpConfigured || !timeSynced) {
        startNtpSync();
      }
      Serial.printf("[WIFI] STA connected: %s ip=%s rssi=%d heap=%u\n",
                    WiFi.SSID().c_str(), WiFi.localIP().toString().c_str(), (int)WiFi.RSSI(), (unsigned)ESP.getFreeHeap());
      if (!otaActive) {
        showToast("Wi-Fi: " + WiFi.localIP().toString(), 2200);
      }
      if (pcConnected && !activeLinkIsWifi) {
        emitWifiInfo();
      }
    }

    // Accept incoming TCP connection from Companion
    if (wifiServerStarted && wifiServer.hasClient()) {
      WiFiClient incoming = wifiServer.available();
      if (incoming) {
        bool currentHealthy = wifiClient && wifiClient.connected() && wifiClientAuthed &&
                              pcConnected && (now >= lastPacketMs) && ((now - lastPacketMs) < 6000);
        if (currentHealthy) {
          Serial.printf("[WIFI] ignoring extra TCP client from %s (active session healthy)\n",
                        incoming.remoteIP().toString().c_str());
          incoming.stop();
        } else {
          wifiClient.stop();
          wifiClient = incoming;
          wifiClient.setNoDelay(true);
          wifiClient.setTimeout(1);
          wifiClientAuthed = false;
          wifiClientAuthDeadline = now + 3500;
          wifiBuf = "";
          Serial.printf("[WIFI] TCP client accepted from %s (heap=%u)\n",
                        wifiClient.remoteIP().toString().c_str(), (unsigned)ESP.getFreeHeap());
        }
      }
    }

    // Pump incoming TCP lines (bounded per loop tick so joystick/IR/encoder never lag during bursts)
    if (wifiClient && wifiClient.connected()) {
      if (!wifiClientAuthed && now > wifiClientAuthDeadline) {
        Serial.println("[WIFI] TCP client auth deadline expired -> stop");
        wifiClient.stop();
      } else {
        int linesDone = 0;
        int maxLines = (otaActive || gifUploading) ? 8 : 4;
        heavyRedrawFlag = false;
        while (wifiClient.available() && linesDone < maxLines) {
          char c = (char)wifiClient.read();
          if (c == '\n') {
            wifiBuf.trim();
            if (wifiBuf.length() > 0) {
              processSerialJson(wifiBuf, true);
              linesDone++;
            }
            wifiBuf = "";
            if (heavyRedrawFlag) break;
          } else if (wifiBuf.length() < 1024) {
            wifiBuf += c;
          }
        }
      }
    } else if (wifiClientAuthed) {
      bool wasActiveWifi = (activeLinkIsWifi && pcConnected);
      resetWifiClient("socket_closed");
      if (wasActiveWifi) {
        handleDisconnect();
      }
    }

    // Broadcast lightweight UDP LAN discovery beacon while no Wi-Fi client is connected
    if (!otaActive && !wifiClientAuthed && (now - lastUdpBeaconMs >= 2500)) {
      lastUdpBeaconMs = now;
      char beacon[192];
      snprintf(beacon, sizeof(beacon),
               "{\"marco_id\":\"%s\",\"fw\":\"%s\",\"ip\":\"%s\",\"rssi\":%d,\"paired\":true}",
               marcoDeviceId.c_str(), MARCO_FW_VER, WiFi.localIP().toString().c_str(), (int)WiFi.RSSI());
      wifiUdp.beginPacket(IPAddress(255, 255, 255, 255), MARCO_UDP_PORT);
      wifiUdp.print(beacon);
      wifiUdp.endPacket();
    }
  } else {
    if (wifiWasConnected) {
      wifiWasConnected = false;
      wifiAttemptStartMs = now;
      Serial.printf("[WIFI] STA disconnected (status=%d)\n", (int)WiFi.status());
      bool wasActiveWifi = (activeLinkIsWifi && pcConnected);
      resetWifiClient("wifi_lost");
      if (wifiServerStarted) {
        wifiServer.end();
        wifiServerStarted = false;
      }
      if (wasActiveWifi) {
        handleDisconnect();
      }
    }
    wl_status_t st = WiFi.status();
    unsigned long retryWait = (st == WL_IDLE_STATUS) ? 18000UL : 12000UL;
    if (!otaActive && (now - wifiAttemptStartMs >= retryWait)) {
      startWifiAttempt((wifiTryIdx + 1) % wifiNetCount);
    }
  }
}

void setup() {
  Serial.setRxBufferSize(4096);
  Serial.begin(460800);
  serialBuf.reserve(1024);
  wifiBuf.reserve(1024);
  delay(250);
  randomSeed(esp_random());
  refillShuffleBag();

  uint64_t mac = ESP.getEfuseMac();
  char idBuf[16];
  snprintf(idBuf, sizeof(idBuf), "%04X%08X", (uint16_t)(mac >> 32), (uint32_t)mac);
  marcoDeviceId = String(idBuf);

  tft.init();
  tft.setRotation(1);
  tft.fillScreen(colBg);

  // Reserve statusSpr (36KB) + 16-bit faceSpr (93.6KB) BEFORE Wi-Fi starts so Wi-Fi never
  // fragments the main contiguous DRAM block — gives 100% true 16-bit colors even in Wireless Mode!
  statusSpr.setColorDepth(16);
  statusSpr.createSprite(480, 38);
  ensureFaceSprite();

  loadJoystickPrefs();
  loadWifiPrefs();
  if (wifiNetCount > 0 && pairToken.length() > 0) {
    startWifiAttempt(wifiLastIdx);
  }

  Serial.printf("{\"event\":\"MARCO_READY\",\"fw\":\"%s\",\"id\":\"%s\"}\n", MARCO_FW_VER, marcoDeviceId.c_str());

  pinMode(PIN_JOY_SW, INPUT_PULLUP);
  pinMode(PIN_BUZZER, OUTPUT);
  pinMode(PIN_ENC_CLK, INPUT);
  pinMode(PIN_ENC_DT, INPUT);
  pinMode(PIN_ENC_SW, INPUT_PULLUP);
  encPrevAB = (uint8_t)((digitalRead(PIN_ENC_CLK) << 1) | digitalRead(PIN_ENC_DT));
  attachInterrupt(digitalPinToInterrupt(PIN_ENC_CLK), onEncoderEdge, CHANGE);
  attachInterrupt(digitalPinToInterrupt(PIN_ENC_DT), onEncoderEdge, CHANGE);
  analogReadResolution(12);
  IrReceiver.begin(PIN_IR_RX, DISABLE_LED_FEEDBACK);

  fsReady = LittleFS.begin(true);
  if (fsReady) scanGifFiles();

  redrawAll();
  sfxStartup();
  stareStartMs = millis();
  nextStareCheckMs = millis() + 2000;
  nextBlinkMs = millis() + 3500;
}

void loop() {
  while (Serial.available()) {
    char c = (char)Serial.read();
    if (c == '\n') {
      serialBuf.trim();
      if (serialBuf.length() > 0) processSerialJson(serialBuf, false);
      serialBuf = "";
    } else if (serialBuf.length() < 1024) {
      serialBuf += c;
    }
  }

  unsigned long now = millis();
  updateWifi(now);

  if (otaActive) {
    updateSfx(now);
    return;
  }

  updateLocalClock(now);

  if (pcConnected && now >= lastPacketMs && (now - lastPacketMs > 10000)) {
    handleDisconnect();
  }

  if (volOverlayActive && now >= volOverlayUntil) {
    volOverlayActive = false;
    volOverlayCleared = false;
    drawPageContent();
  }

  updateSfx(now);
  updateVolumeEncoder(now);
  updateRgbRainbow(now);

  // Joystick
  int rawX = analogRead(PIN_JOY_X);
  int rawY = analogRead(PIN_JOY_Y);
  // v1.16: swap first, then invert the resulting logical axes
  int xVal = joySwapXY ? rawY : rawX;
  int yVal = joySwapXY ? rawX : rawY;
  if (joyInvX) xVal = 4095 - xVal;
  if (joyInvY) yVal = 4095 - yVal;
  bool swPressed = (digitalRead(PIN_JOY_SW) == LOW);

  if (xVal < JOY_TRIG_LOW && joyXArmed) {
    joyXArmed = false;
    changePage(-1, true);
  } else if (xVal > JOY_TRIG_HIGH && joyXArmed) {
    joyXArmed = false;
    changePage(+1, true);
  } else if (xVal >= JOY_CENTER_MIN && xVal <= JOY_CENTER_MAX) {
    joyXArmed = true;
  }

  if (yVal < JOY_TRIG_LOW && joyYArmed) {
    joyYArmed = false;
    if (currentPage == 1) {
      sfxClick();
      int prev = selectedMacro;
      selectedMacro = (selectedMacro - 1 + NUM_MACROS) % NUM_MACROS;
      drawMacroTile(prev, false, false);
      drawMacroTile(selectedMacro, true, false);
    } else if (currentPage == 3) {
      sendMediaCmd("VOL_UP");
    } else if (currentPage == 4 && gifCount > 1) {
      sfxClick();
      currentGifIdx = (currentGifIdx - 1 + gifCount) % gifCount;
      drawGifPage();
      emitGifList();
    }
  } else if (yVal > JOY_TRIG_HIGH && joyYArmed) {
    joyYArmed = false;
    if (currentPage == 1) {
      sfxClick();
      int prev = selectedMacro;
      selectedMacro = (selectedMacro + 1) % NUM_MACROS;
      drawMacroTile(prev, false, false);
      drawMacroTile(selectedMacro, true, false);
    } else if (currentPage == 3) {
      sendMediaCmd("VOL_DOWN");
    } else if (currentPage == 4 && gifCount > 1) {
      sfxClick();
      currentGifIdx = (currentGifIdx + 1) % gifCount;
      drawGifPage();
      emitGifList();
    }
  } else if (yVal >= JOY_CENTER_MIN && yVal <= JOY_CENTER_MAX) {
    joyYArmed = true;
  }

  if (swPressed != (lastSwState == LOW) && (now - lastSwMs > 40)) {
    lastSwMs = now;
    lastSwState = swPressed ? LOW : HIGH;
    if (swPressed) {
      if (currentPage == 1) {
        fireMacro(selectedMacro);
      } else if (currentPage == 3) {
        sendMediaCmd("PLAY_PAUSE");
      } else if (currentPage == 4) {
        sfxClick();
        gifPaused = !gifPaused;
        showToast(gifPaused ? "GIF Paused" : "GIF Playing", 1200);
      } else if (currentPage == 0) {
        boopMarco();
      }
    }
  }

  // IR Remote (v1.24: clear stale lastIrCmd on >450ms gap or UNKNOWN non-repeat so holding a new key never repeats the old key!)
  if (lastIrCmd != 0 && (now - lastIrRxMs > 450)) {
    lastIrCmd = 0;
  }
  if (IrReceiver.decode()) {
    bool isRepeat = (IrReceiver.decodedIRData.flags & IRDATA_FLAGS_IS_REPEAT) != 0;
    if (!isRepeat) {
      if (IrReceiver.decodedIRData.protocol != UNKNOWN) {
        lastIrCmd = (uint8_t)IrReceiver.decodedIRData.command;
        lastIrRxMs = now;
        lastIrRepeatMs = now;
        handleIrCommand(lastIrCmd);
      } else {
        // New button press failed to decode -> clear previous key so repeats never fire the old direction
        lastIrCmd = 0;
      }
    } else if (lastIrCmd != 0 && (now - lastIrRxMs <= 450)) {
      lastIrRxMs = now;
      if (now - lastIrRepeatMs >= 130) {
        const char* rk = decodeLafvinKey(lastIrCmd);
        if (strcmp(rk, "UP") == 0 || strcmp(rk, "DOWN") == 0 ||
            strcmp(rk, "LEFT") == 0 || strcmp(rk, "RIGHT") == 0) {
          lastIrRepeatMs = now;
          handleIrCommand(lastIrCmd);
        }
      }
    }
    IrReceiver.resume();
  }

  if (flashMacroIdx >= 0 && now >= flashMacroUntil) {
    int idx = flashMacroIdx;
    flashMacroIdx = -1;
    if (currentPage == 1) drawMacroTile(idx, idx == selectedMacro, false);
  }

  if (toastUntil > 0 && now >= toastUntil) {
    toastUntil = 0;
    toastText = pcConnected ? "Ready" : "Waiting for PC...";
    statusDirty = true;
  }

  if (currentPage == 2 && statsDirty) drawTelemetryCards();
  if (currentPage == 3 && mediaDirty) drawMediaPage();
  if (currentPage == 5 && printDirty) drawPrintPage();
  if (statusDirty && (currentPage != 4 || gifCount == 0 || volOverlayActive)) drawStatusBar();
  updateDeskBuddyAnimation(now);

  // Milestone 4.6: Non-blocking Full-Screen AnimatedGIF frame stepper
  if (currentPage == 4 && !volOverlayActive && !gifPaused && !gifUploading && gifOpen && gif != nullptr) {
    if (now >= nextGifFrameMs) {
      int delayMs = 0;
      int rc = gif->playFrame(false, &delayMs);
      if (rc == 0) {
        gif->reset();
        gif->playFrame(false, &delayMs);
      }
      nextGifFrameMs = now + constrain(delayMs, 25, 500);
    }
  }
}
