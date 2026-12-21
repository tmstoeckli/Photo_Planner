# ADR-0043: Mobile AR auf Android: native Kotlin-App mit Rust-Kern (VIS-006, Konzept-ADR-07; P6)

Status: **Angenommen** (Freigabe des Auftraggebers am 2026-12-21)

Bezug: VIS-006 «Mobile AR», Konzept-ADR-07 «Mobile AR-Bridge und Geräte-Mindestanforderungen», ADR-0001 (Kern in Rust, Renderer erhält fertige Ergebnisse), ADR-0008 (Mobile offen), ADR-0037 (Foto-Kalibrierung), SEC-001 (Datenschutz).

## Entscheidung (Auftraggeber, 2026-12-20)

1. **Bauweise: eigene native Android-App in Kotlin** (`apps/mobile`). Der Rust-Kern wird als Bibliothek (`cdylib`, Android-Ziele `aarch64-linux-android`, `x86_64-linux-android`) eingebunden. Tauri Mobile wird **nicht** verwendet.
2. **Kamera und Sensoren nativ**: Kamerabild, Standort und Rotationsvektor-Sensor samt Genauigkeitsangaben kommen aus Android-Schnittstellen, nicht aus der WebView.
3. **Plattform: Android zuerst, iOS zurückgestellt** bis zur Verfügbarkeit eines Macs.
4. **Testgerät: ein echtes Telefon** (den Handtest macht der Auftraggeber); der Emulator dient dem Aufbau.
5. **GPS/IMU/Kompass sind nur eine Startschätzung** (Konzept): manuelle Landmarken-Kalibrierung und ein sichtbarer Vertrauensindikator gehören zum Umfang.

## Folgen und noch zu entscheiden (in Etappe 1)

- **Brücke Kotlin ↔ Rust (Etappe 1, umgesetzt)**: JNI mit dem Crate `jni` 0.22.5 (MIT oder Apache-2.0, vom Auftraggeber am 2026-12-20 freigegeben). Zwei Crates: `pp-mobile` (JSON hinein, JSON heraus, ohne `unsafe`, mit Referenzprüfung gegen JPL Horizons) und `pp-mobile-jni` (nur die Aufruf-Hülle, eine native Methode). **Ausnahme vom `unsafe`-Verbot:** `pp-mobile-jni` setzt `unsafe_code = "deny"` (wie `pp-keystore`, ADR-0032), weil eine native Methode ein ungemangeltes Symbol exportiert; genau ein `allow(unsafe_code)`, geprüft in `security_surface`.
- **Android-Abhängigkeiten**: Gradle 9.9.4 (Wrapper mit Prüfsumme), Android-Gradle-Plugin 9.5.3 (bringt Kotlin 2.2.10 mit), Laufzeit-Abhängigkeiten der App nur `kotlin-stdlib` und `annotations` (Apache-2.0). AndroidX und CameraX (Etappe 3) brauchen jeweils vorab die Freigabe; Lizenzen stehen in `THIRD_PARTY_NOTICES.md`.
- **Geräte-Mindestanforderungen**: Android 8.0 (API 26) oder neuer, Prozessor arm64-v8a (Emulator x86_64); 32-Bit-Geräte nicht. Anforderungen an Sensoren und Kamera sowie der Fallback ohne Rotationsvektor-Sensor folgen mit den Etappen 2 und 3.
- **Zwei Oberflächen**: Desktop (React) und Mobile (Kotlin). Fachlogik bleibt einmalig im Rust-Kern; Verträge (`packages/contracts`) sind die gemeinsame Sprache.
- Nicht Teil: iOS, ein eigener Kartendienst auf dem Telefon, Sync des Projekts mit dem Telefon (später, eigene Entscheidung), Aufnahme- oder Speicherfunktionen für Fotos.
