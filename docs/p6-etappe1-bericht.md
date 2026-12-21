# P6 Etappe 1 – Gerüst der Android-App und Brücke zum Rechenkern (VIS-006, ADR-0043)

Stand: 2026-12-21. Umgesetzt, ADR-0043 freigegeben und committet; **Handtest vom Auftraggeber bestanden** (2026-12-21).

## Was jetzt da ist

| Teil | Inhalt |
|---|---|
| `crates/mobile` (`pp-mobile`) | Schnittstelle des Rechenkerns für die App: `sky_now(JSON) -> JSON` (Stand von Sonne und Mond: Azimut, Elevation ohne Refraktion, Winkeldurchmesser, Hinweise des Kerns). Ohne `unsafe`, mit Fehlercodes `E_MOBILE_REQUEST` und `E_MOBILE_CORE`. Eingaben werden streng geprüft (fremde Felder, Breite/Länge ausserhalb des Bereichs werden abgewiesen). |
| `crates/mobile-jni` (`pp-mobile-jni`) | Dünne JNI-Hülle (`cdylib`), eine native Methode `CoreBridge.skyNow`. **Einzige Stelle mit `unsafe` für Mobile** (ein ungemangeltes Exportsymbol), Fehler und Panics werden als Java-`RuntimeException` gemeldet. |
| `apps/mobile` | Native Kotlin-App (Gradle-Wrapper 9.9.4 mit festgeschriebener Prüfsumme, Android-Gradle-Plugin 9.5.3), ein Bildschirm: Sonne und Mond für Bern zur Zeit des Telefons, Knopf «Jetzt neu rechnen». Keine Berechtigungen, kein Netz. |
| `apps/mobile/build-rust.ps1` | Baut den Kern für `arm64-v8a` (Telefone) und `x86_64` (Emulator) mit dem NDK und legt die Bibliotheken in `app/src/main/jniLibs` ab (git-ignoriert). |
| Toolchain | NDK r27d, Rust-Ziele `aarch64-linux-android`, `x86_64-linux-android` (installiert 2026-12-20). |

## Geräte-Mindestanforderungen (festgelegt in dieser Etappe)

- Android **8.0 (API 26)** oder neuer (`minSdk 26`, entspricht der NDK-Zielversion der Rust-Bibliothek); gebaut gegen API 36 (`compileSdk`/`targetSdk 36`).
- Prozessor **arm64-v8a** (Telefone) oder x86_64 (Emulator). 32-Bit-Geräte (armeabi-v7a, x86) werden nicht unterstützt.
- Etappe 1 braucht keine Sensoren; die Anforderungen an Rotationsvektor-Sensor und Kamera folgen in den Etappen 2 und 3.

## Geprüft

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p pp-mobile`: **103 Referenzfälle T-03** (JPL Horizons, DE441) durch die JSON-Schnittstelle | bestanden, grösste Abweichung **5,44″** (Grenze je Fall: Richtungsgrenze des Kerns plus UT1-Unsicherheit); ausserdem Antwortform und fünf ungültige Anfragen |
| `security_surface` (9 Prüfungen) | bestanden, um die zweite Ausnahme vom `unsafe`-Verbot ergänzt (genau ein `allow(unsafe_code)` und ein `unsafe(no_mangle)`, nur in `crates/mobile-jni/src/lib.rs`, eine native Methode, kein Netz/Prozess/Datei/Umgebung in der Hülle) |
| Clippy (`-D warnings`) und `cargo fmt` für die neuen Crates | sauber |
| Android-Bau: `pp-core`/`pp-astro` und die Hülle für `aarch64-linux-android` und `x86_64-linux-android` | bauen fehlerfrei; Release-Bibliotheken je rund 1,1 MB |
| Gradle `assembleDebug` | erfolgreich; APK 35,3 MB (Debug-Signatur) |
| **Lauf im Emulator** (`Medium_Phone`, Android 13, x86_64) | App startet, die native Bibliothek lädt, `skyNow` liefert; Anzeige und Logeintrag stimmen. Beispiel 2026-12-20 11:56 UTC, Bern: Sonne Azimut 187,08°, Höhe 19,31° (Wintersonnenwende nahe, Mittag um 11:25 UTC: plausibel), Mond Azimut 55,71°, Höhe −5,23° |

**Von der Umsetzung nicht geprüft:** der Lauf auf einem echten Telefon (kein Gerät angeschlossen); das deckt der Handtest des Auftraggebers ab. Modell und Android-Version des Telefons sowie gemessene Abweichungen zum Desktop sind nicht festgehalten.

## Entscheide und Abweichungen

- **Kotlin:** Das Android-Gradle-Plugin 9.5.3 bringt Kotlin selbst mit (Standardbibliothek 2.2.10, Laufzeit-Abhängigkeit der App neben `org.jetbrains:annotations:13.0`). Das separate Kotlin-Gradle-Plugin 2.5.0 aus der Liste wurde **nicht** gebraucht und nicht verwendet.
- **AndroidX** (`core-ktx`, `appcompat`) wurde **nicht** verwendet; die Oberfläche der Etappe besteht aus einfachen Android-Bausteinen. Die Freigabe wurde damit nur teilweise genutzt.
- **Ausnahme vom `unsafe`-Verbot:** `pp-mobile-jni` setzt `unsafe_code = "deny"` (wie `pp-keystore`), weil eine native Methode ein ungemangeltes Symbol exportieren muss. Der ADR-0043 hält das fest.
- **Neue Rust-Pakete über `jni`:** `jni` 0.22.5 (MIT oder Apache-2.0) mit `jni-sys`, `jni-sys-macros`, `jni-macros`, `simd_cesu8`, `simdutf8`, `windows-link`, `semver`, `rustc_version` (Lizenzen im Lizenzregister und in `THIRD_PARTY_NOTICES.md`).
- Der AVD `Pixel_9` ist unvollständig (keine `.ini`) und startet nicht; verwendet wurde `Medium_Phone`. Es wurde kein AVD angelegt oder geändert.

## Handtest (durch den Auftraggeber, auf dem Telefon)

1. Telefon per USB anschliessen, Entwickleroptionen und USB-Debugging einschalten (oder die APK-Datei auf das Telefon kopieren und installieren).
2. APK bauen und installieren (im Ordner `apps/mobile`, mit dem Android-Studio-JDK):
   ```powershell
   pwsh apps/mobile/build-rust.ps1
   $env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"
   apps/mobile/gradlew.bat -p apps/mobile assembleDebug
   & "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" install -r apps/mobile/app/build/outputs/apk/debug/app-debug.apk
   ```
   Die Datei liegt danach unter `apps/mobile/app/build/outputs/apk/debug/app-debug.apk` (35 MB).
3. App «PhotoPlanner Pro» öffnen: Es erscheinen Sonne und Mond für Bern mit Azimut und Höhe, «Schnittstelle v1, 3 Hinweis(e) des Kerns» und der Knopf «Jetzt neu rechnen». Kein Absturz, kein «Fehler:».
4. Dieselbe Minute am Desktop prüfen: Himmel-Ansicht mit Standort Bern (46,948 N, 7,447 O): Sonne und Mond sollen auf **unter 0,1°** übereinstimmen (die App zeigt Höhen ohne Refraktion; am Desktop die Elevation «ohne Refraktion» vergleichen).
5. Die App fragt **keine** Berechtigung an (Kamera, Standort, Netz) und braucht kein Netz (Flugmodus: gleiches Ergebnis).

**Ergebnis:** Der Auftraggeber meldete den Handtest am 2026-12-21 als in Ordnung. ADR-0043 war am selben Tag bereits freigegeben.
