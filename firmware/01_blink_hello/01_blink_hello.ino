// Marco — Milestone 1, Step 2: ESP32-WROOM-32 Health Check (Blink + Serial Hello)
// Board: 38-pin ESP32-WROOM-32 DevKit (CP2102 on COM10)

#include <Arduino.h>

// Most ESP32-WROOM-32 DevKit boards have the onboard blue LED on GPIO 2
constexpr int LED_PIN = 2;
uint32_t beatCount = 0;

void setup() {
  pinMode(LED_PIN, OUTPUT);
  Serial.begin(115200);
  delay(500);

  Serial.println();
  Serial.println("=========================================");
  Serial.println("  MARCO ESP32-WROOM-32 IS ALIVE! (^ ^)");
  Serial.println("=========================================");
  Serial.printf("Chip Model : %s (rev %d)\n", ESP.getChipModel(), ESP.getChipRevision());
  Serial.printf("CPU Freq   : %u MHz\n", ESP.getCpuFreqMHz());
  Serial.printf("Flash Size : %u MB\n", ESP.getFlashChipSize() / (1024 * 1024));
  Serial.printf("Free Heap  : %u bytes\n", ESP.getFreeHeap());
  Serial.println("Starting heartbeat blink on GPIO 2...");
}

void loop() {
  beatCount++;
  digitalWrite(LED_PIN, HIGH);
  Serial.printf("[Marco #%lu] LED ON  | uptime: %lu ms\n", (unsigned long)beatCount, millis());
  delay(500);

  digitalWrite(LED_PIN, LOW);
  delay(500);
}
