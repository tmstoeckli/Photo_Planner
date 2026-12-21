# P6 – Übersicht: Mobile AR (VIS-006, Android)

Stand: 2026-12-21 (Etappe 1 abgenommen; Etappe 2 abgenommen; Etappe 3 abgenommen; Etappe 4 abgenommen; Etappe 5 abgenommen). **P6 abgenommen (2026-12-21).** Quelle der Anforderung: Pflichtenheft VIS-006 «Mobile AR»: *Kamera-Livebild mit Himmels- und Geländeoverlay, GPS/IMU/Kompass, manuelle Nachkalibrierung, Qualitätsindikator und Geräte-Fallback.*
Konzept: «GPS/IMU/Kompass nur als Startschätzung; manuelle Landmarken-Kalibrierung und sichtbarer Vertrauensindikator.» Konzept-ADR-07 «Mobile AR-Bridge und Geräte-Mindestanforderungen» wird als [ADR-0043](adr/0043-mobile-ar-android.md) entschieden.
P5 ist abgenommen ([Abschlussbericht](p5-abschlussbericht.md)); VIS-006 war dort der Restumfang.

## 1. Entscheide des Auftraggebers (2026-12-20)

| Frage | Entscheid |
|---|---|
| Bauweise | **Eigene native Android-App (Kotlin)**; der Rust-Kern läuft als Bibliothek darunter (nicht Tauri Mobile) |
| Kamera und Sensoren | **Natives Android-Modul**: Kamera, Standort, Rotationsvektor-Sensor mit Genauigkeitsangaben für den Vertrauensindikator |
| Testgerät | **Echtes Android-Telefon**; den Handtest macht der Auftraggeber |
| Toolchain | **NDK und Rust-Android-Ziele freigegeben**. Weitere Bibliotheken (Rust und Android) nur nach Rückfrage |
| iOS | zurückgestellt, bis ein Mac zur Verfügung steht (Entscheid aus P5) |

## 2. Stand der Werkzeuge (geprüft 2026-12-20)

| Teil | Stand |
|---|---|
| Android-SDK (`%LOCALAPPDATA%\Android\Sdk`) | vorhanden: Plattformen 23 bis 26, 35, 36; Build-Tools 34.0.0 bis 36.1.0-rc1; Emulator; Systemabbilder; AVDs `Medium_Phone`, `Medium_Tablet`, `Pixel_9` |
| `cmdline-tools` (`sdkmanager`) | **fehlt**; Installationen laufen über Android Studio oder von Hand |
| Android Studio mit JDK 21 | vorhanden (`C:\Program Files\Android\Android Studio\jbr`); das JDK im Pfad ist Java 8 und taugt nicht für Gradle |
| NDK | **installiert** (2026-12-20): r27d (LTS, 27.3.13750724) in `Sdk\ndk`, SHA-1 gegen das Google-Verzeichnis geprüft (`56607cbc…`) |
| Probe-Übersetzung | `pp-core` und `pp-astro` (mit der C-Bibliothek SOFA) bauen für `aarch64-linux-android` mit dem NDK-Linker ohne Fehler (24,7 s); Zielverzeichnis `target/android` |
| Rust-Ziele | `aarch64-linux-android` (Telefone) und `x86_64-linux-android` (Emulator) installiert |
| Telefon per USB | nicht geprüft (kein Gerät angeschlossen beim Test des Debug-Dienstes); Lauf im Emulator `Medium_Phone` (Android 13, x86_64) |

## 3. Etappenplan (Vorschlag)

| Etappe | Inhalt | Vorab nötig |
|---|---|---|
| 1 | Gerüst: Gradle-Projekt `apps/mobile`, Rust-Brücke `crates/mobile` und `crates/mobile-jni` (JNI), Sonne/Mond-Stand aus dem Kern; ADR-0043 | **abgenommen (2026-12-21)**, Emulator und Handtest ([Bericht](p6-etappe1-bericht.md)); Bibliotheken am 2026-12-20 freigegeben |
| 2 | Sensoren: Standort, Rotationsvektor, Genauigkeit; Kamerapose als Startschätzung (Deklination, Geräte-Ausrichtung) | **abgenommen (2026-12-21)**, Emulator und Handtest ([Bericht](p6-etappe2-bericht.md)) |
| 3 | Kamera-Livebild mit Overlay: Sonne, Mond, Planeten, Milchstrasse; Kamerasicht und Bildwinkel. **Abgenommen (2026-12-21)**, Emulator und Handtest auf Fairphone 4, Android 15 ([Bericht](p6-etappe3-bericht.md)) | keine (Camera2 eingebaut) |
| 4 | Gelände im Overlay: Höhenmodell auf das Telefon (Offline-Paket übertragen oder lokal laden) | **Abgenommen (2026-12-21):** die App lädt die Kacheln selbst ([Bericht](p6-etappe4-bericht.md)) |
| 5 | Manuelle Nachkalibrierung (Landmarken, Drehen/Kippen), Vertrauensindikator, Geräte-Fallback, Abnahme. **Abgenommen (2026-12-21)** ([Bericht](p6-etappe5-bericht.md), [Abschlussbericht](p6-abschlussbericht.md)) | – |

Jede Etappe: Handtest durch den Auftraggeber, dann Commit und Push auf Anweisung (Ablauf wie in P1 bis P5). Die Reihenfolge kann der Auftraggeber ändern.

## 4. Offene Punkte und Risiken

- **Sensorgenauigkeit** hängt vom Gerät ab (Magnetfeld-Störungen, Kalibrierzustand); deshalb Startschätzung plus manuelle Kalibrierung, nie «blind vertrauen» (Konzept).
- **Gelände auf dem Telefon**: Offline-Pakete sind gross; Entschieden (2026-12-21): Die App lädt die Kacheln auf Wunsch selbst; Sichtweite 20 bis 60 km.
- **Gerätevielfalt**: Geräte-Mindestanforderungen (Android-Version, Sensoren) legt ADR-0043 fest; ohne Rotationsvektor-Sensor greift der Fallback (nur manuelle Ausrichtung).
- **Datenschutz**: Kamerabild und Standort bleiben auf dem Gerät; kein Netz ausser den bereits freigegebenen Diensten. Rechte (Kamera, Standort) erst bei Nutzung anfragen.
- **Zwei Oberflächen**: die native App dupliziert keine Fachlogik; alles Astronomische und Geometrische kommt aus dem Rust-Kern (ADR-0001).

## 5. Bibliotheken zur Freigabe (Stand 2026-12-20, Versionen und Lizenzen am selben Tag in den Paketverzeichnissen geprüft)

| Bibliothek | Version | Lizenz | Zweck | Wann |
|---|---|---|---|---|
| Rust-Crate `jni` | 0.22.5 | MIT oder Apache-2.0 | Brücke Kotlin ↔ Rust (JNI) | Etappe 1 |
| Gradle (Bauwerkzeug, Wrapper-Download von `services.gradle.org`, Prüfsumme wird festgeschrieben) | 9.9.4 | Apache-2.0 | baut die Android-App | Etappe 1 |
| Android-Gradle-Plugin (Google Maven) | 9.5.3 | Apache-2.0 | Android-Bau | Etappe 1 |
| Kotlin-Gradle-Plugin und Kotlin-Standardbibliothek (Maven Central) | 2.5.0 | Apache-2.0 | Sprache der App | Etappe 1 |
| AndroidX `core-ktx`, `appcompat` (Google Maven) | 1.20.0, 1.8.0 | Apache-2.0 | Grundbausteine der App | Etappe 1 |
| AndroidX CameraX `camera-core`, `-camera2`, `-lifecycle`, `-view` (Google Maven) | 1.7.0 | Apache-2.0 (`camera-core` zusätzlich BSD-3-Clause) | Kamera-Livebild | Etappe 3 |

Hinweise: Gezählt sind die direkten Abhängigkeiten; Gradle und AndroidX ziehen **weitere Pakete** nach (z. B. `kotlin-stdlib`, `androidx.*`-Teile, `annotation`). Sie werden beim ersten Bau aufgelöst, in einer Sperrdatei festgehalten und mit ihren Lizenzen im Register der Softwareabhängigkeiten geführt, bevor etwas committet wird.
Quellen: nur `dl.google.com` (Google Maven, NDK), `repo.maven.apache.org` (Maven Central), `services.gradle.org` und `crates.io`. **Nicht geprüft:** ob diese Versionen untereinander (Gradle 9.9.4, AGP 9.5.3, Kotlin 2.5.0, JDK 21) zusammenpassen; das zeigt der erste Bau, notfalls wird eine Version angepasst und hier nachgeführt.
Neuere Vorabversionen (AGP 9.7.0-alpha01, CameraX 1.8.0-alpha01) werden nicht verwendet.
**Freigabe vom 2026-12-20:** Etappe-1-Liste (CameraX bleibt bis Etappe 3 gesperrt). Genutzt wurden davon: `jni`, Gradle, Android-Gradle-Plugin; Kotlin kommt eingebaut mit dem Plugin (Standardbibliothek 2.2.10), das Kotlin-Plugin 2.5.0 und AndroidX wurden nicht gebraucht.
**Etappe 3 (2026-12-21):** CameraX 1.7.0 war freigegeben, wurde aber nicht übernommen (rund 60 nachgezogene Pakete); das Kamerabild nutzt die eingebaute Camera2-Schnittstelle.
