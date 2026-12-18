# P4 Etappe 4 – Bericht (Datenlebenszyklus und Schlüsselablage, OFF-003, EXT-001)

Auftrag: P4 Etappe 4 (2026-12-18). Etappenplan und Entscheide: [p4-uebersicht.md](p4-uebersicht.md).
Methode: [ADR-0032](adr/0032-datenlebenszyklus-dienste-schluessel.md) (**akzeptiert**, Freigabe 2026-12-18).

## Entscheide

Entscheide des Auftraggebers vom 2026-12-18 (Rückfrage zu Etappenbeginn):

| Frage | Entscheid |
|---|---|
| Schlüsselablage | **windows-sys direkt** (Windows-Anmeldeinformationsverwaltung), keine neue Bibliothek |
| Kontingente | **für alle Online-Dienste**: Zählung je Tag, Kontingent, Warnung, Freigabe, Ersatz |
| Datenübersicht | **Pakete und eingebaute Daten**, Aktualisierungsprotokoll, Grundkarte nach 12 Monaten «veraltet» |
| Schaltsekunden | **aktualisierbar** (IERS-Download nach Bestätigung); eingebaute Tabelle auf den aktuellen Stand |

Download zur Etappe (freigegeben): IERS `Leap_Second.dat` (1352 Byte, Bulletin C 72 vom Juli 2026, «File expires on
28 June 2027», Last-Modified 2026-07-06, SHA-256 `6cb6f5d4b819f2e568e25db4b0b26d89dedf031fdffb18bc94d40f4e94e268d7`),
als Referenz unter `tests/reference/golden/P4-06_iers/`. Keine neue Bibliothek: `windows-sys` 0.61 war schon über
Tauri im Projekt (zwei Merkmale zugeschaltet); neu ist nur der eigene Crate `pp-keystore`. Register:
`iers-leap-seconds` nachgeführt, `windows-sys` bei den Abhängigkeiten eingetragen. Neue Fehlercodes `E_PROVIDER`,
`E_PROVIDER_UNKNOWN`, `E_PROVIDER_DISABLED`, `E_QUOTA_EXHAUSTED`, `E_LEAP_TABLE`, `E_KEYSTORE`
([fehlercodes.md](fehlercodes.md)).

## Anforderungen und Nachweise

| Anforderung | Umsetzung | Nachweis |
|---|---|---|
| Versionen, Zeitstempel, Ablauf (OFF-003) | Datenübersicht mit Stand, Alter, Gültigkeit, Zustand und Ersatz (`pp_offline::lifecycle`) | `states_follow_the_rules` (veraltet, abgelaufen, läuft bald ab, unbegrenzt; Schaltsekunden am 2027-06-01 «läuft bald ab», ab 2027-06-28 «abgelaufen») |
| **abgelaufene Daten sichtbar und aktualisierbar** | Zustand je Datensatz, Hinweis oben in der App, «Aktualisieren» für Grundkarte und Schaltsekunden | `iers_file_updates_check_and_package` (echte IERS-Datei = eingebaute Tabelle → «kein neuerer Stand»; ältere und widersprüchliche Datei abgewiesen; neuere übernommen, gilt sofort, Paket mit Ablaufdatum, danach «abgelaufen»); Handtest |
| Aktualisierungsprotokoll | `packages/log.jsonl`: übernommen, ersetzt (alter → neuer Stand), gelöscht, importiert, gesperrt, geprüft | Tests oben; Handtest |
| Schaltsekunden aktuell | eingebaute Tabelle Bulletin C 72 (gültig bis 2027-06-28), IERS-Datei lesbar, zur Laufzeit ersetzbar | `parses_the_iers_file_and_rejects_contradictions`, `warns_beyond_table_validity` (Warnung ab 2027-06-28, nicht davor) |
| Kontingente, Freigabe, Kostenwarnung (EXT-001) | jeder Abruf im Kern läuft durch `providers::admit`; unbekannte Server abgewiesen | `hosts_map_to_register_ids` |
| **erschöpftes Kontingent → verständlicher Ersatz** | Sperre mit Meldung samt Ersatz, Eintrag im Protokoll, Zähler über Neustart, neuer Tag frei | `exhausted_quota_names_the_fallback`; Handtest |
| Schlüssel im Schlüsselspeicher, keine Secrets im Export | `pp-keystore`: Windows-Anmeldeinformationsverwaltung; Oberfläche sieht nur «hinterlegt» und den Verweis | `round_trip_in_windows_credential_manager` (echter Eintrag: speichern, lesen, ersetzen, löschen); Handtest |
| Brücke Oberfläche → Kern | Einstellungen eines Dienstes und Regeln, wie die App sie schickt | `provider_settings_and_rules_from_the_desktop` (Datei von Vitest geschrieben) |

## Was neu ist

- **Einstellungen › Daten:** alle Datensätze (Pakete, importierte Höhenkacheln, eingebaut) mit Stand, Alter, Zustand,
  Begründung und Ersatz; «Aktualisieren» bei Grundkarten (füllt den Download-Manager mit Gebiet und Zoom) und bei den
  Schaltsekunden (online nach Bestätigung, oder «Datei …»); Regel «Grundkarte gilt nach … Tagen als veraltet».
- **Einstellungen › Online-Dienste:** sieben Dienste mit Server, Zweck, Kosten, Standortbezug, Zählung heute,
  Freigabe, Tageskontingent, Warnschwelle und Schlüssel (Feld «API-Schlüssel», «Speichern»/«Löschen»).
- **Einstellungen › Aktualisierungsprotokoll.**
- **Hinweis oben** in den übrigen Arbeitsbereichen, z. B. «Daten: 1 veraltet – Einstellungen › Daten».
- Zeitwarnung bei abgelaufener Schaltsekundentabelle nennt den verwendeten Stand und den Weg zur Aktualisierung.

## Prüfungen

Prüfstand 2026-12-18: `cargo fmt --all`, `npm run verify` grün (alle 6 Prüfungen; Rust 373 Tests, Vitest 94 + 171),
darunter der Test gegen die echte Windows-Anmeldeinformationsverwaltung. App gebaut
(`target\p2\debug\photoplanner-desktop.exe`); die Oberfläche selbst ist erst mit dem Handtest geprüft.

## Handtest

Vorher eine laufende App schliessen und `C:\Projekte\Photo_Planner\target\p2\debug\photoplanner-desktop.exe` starten.
Alter und Meldungen mit dem Code gerechnet (Stand 2026-12-18, 14:48 UTC, installierte Pakete des Auftraggebers); an
einem späteren Tag sind die Alter entsprechend grösser.

1. **Einstellungen › Daten.** **Soll:** «Schaltsekunden TAI−UTC (IERS Bulletin C)» mit «IERS Bulletin C 72 (2026-07)
   (eingebaut)», gültig bis 28.06.2027, **aktuell**; «Zeitzonen» und «Sonne, Mond und Planeten» **unbegrenzt**; die
   Pakete mit Alter: Grundkarte vom 15.12.2026 **3 Tage**, Grundkarte vom 18.12.2026 **heute** (beide **aktuell**,
   «jünger als 365 Tage»), Schriften 2 Tage, Sternkatalog 1 Tag, Lichtverschmutzung 10 Jahre, Vegetationshöhe 4 Jahre
   (alle **unbegrenzt**); die zwei importierten Höhenkacheln N46 E007/E008 als «Import», **unbegrenzt**.
2. **Schaltsekunden aktualisieren:** «Aktualisieren online …» → Rückfrage mit Server `hpiers.obspm.fr` → «Laden».
   **Soll:** «Kein neuerer Stand: IERS Bulletin C 72 (2026-07) ist gültig bis 2027-06-28.»; im Protokoll «geprüft».
   Unter «Online-Dienste» bei «IERS – Schaltsekunden» **1 Abruf heute (ohne Grenze)**.
3. **Veraltete Grundkarte (Abnahme OFF-003):** Regel «Grundkarte gilt nach **2** Tagen als veraltet» → «Übernehmen».
   **Soll:** Grundkarte vom 15.12.2026 **veraltet** («älter als 2 Tage …»), die vom 18.12.2026 bleibt aktuell; Titel
   «Daten · 1 veraltet». Wechsel zu «Planen»: oben «Daten: 1 veraltet – Einstellungen › Daten»; der Link führt zurück.
4. **Grundkarte aktualisieren:** bei der veralteten Grundkarte «Aktualisieren …». **Soll:** Meldung «Gebiet und Zoom sind
   im Abschnitt «Offline-Pakete» eingetragen …»; der Abschnitt «Offline-Pakete» springt in Sicht, Gebiet und Zoom des
   Pakets eingetragen, nur «Grundkarte» angehakt. «Prognose abrufen» und «Herunterladen» (Grösse laut Prognose; das bisherige Paket hat 8,7 MB).
   **Soll:** danach Grundkarte wieder **aktuell** mit dem Datum des neuesten Builds; im Protokoll «ersetzt –
   Datenstand 2026-12-15 → …». Danach die Regel wieder auf **365** setzen. (Schritt 4 kann entfallen, wenn kein
   Download gewünscht ist.)
5. **Erschöpftes Kontingent (Abnahme EXT-001):** «Online-Dienste» › Copernicus DEM: Kontingent/Tag **1** → «Übernehmen».
   Im Abschnitt «Offline-Pakete» Gebiet **47.00–47.20 N / 8.00–8.20 O**, nur «Höhenmodell» angehakt → «Prognose
   abrufen» (1 Abruf: Kachel N47 E008) → «Herunterladen». **Soll:** Abbruch mit der Meldung (vorangestellt die Kachel) «Tageskontingent für
   Copernicus DEM GLO-30 (AWS Open Data) erschöpft (1 von 1 Abrufen heute, UTC). Ersatz: Bereits geladene Höhenkacheln
   bleiben nutzbar; weitere Kacheln als Datei importieren (Einstellungen › Höhenmodell) oder später erneut laden. Das
   Kontingent lässt sich unter Einstellungen › Online-Dienste ändern.»; bei Copernicus «1 von 1 Abrufen heute» und
   «Kontingent erschöpft» mit Ersatz; im Protokoll «gesperrt». Sucher und Sichtlinie am Männlichen funktionieren
   weiter. Danach Kontingent leeren (ohne Grenze) → «Übernehmen».
6. **Dienst ausschalten:** bei «IERS – Schaltsekunden» «freigegeben» abhaken → «Übernehmen», dann unter «Daten»
   «Aktualisieren online …». **Soll:** «IERS – Schaltsekunden (Bulletin C) ist ausgeschaltet (Einstellungen ›
   Online-Dienste). Ersatz: Die eingebaute Tabelle gilt weiter; nach ihrem Ablauf tragen Zeitrechnungen eine Warnung.
   Leap_Second.dat kann auch als Datei importiert werden.» Danach wieder freigeben.
7. **Schaltsekunden aus Datei:** «Datei …» und `C:\Projekte\Photo_Planner\tests\reference\golden\P4-06_iers\Leap_Second.dat`
   wählen. **Soll:** «Kein neuerer Stand …» wie in Schritt 2, ohne Abruf.
8. **Schlüssel (EXT-001):** bei «IERS – Schaltsekunden» im Feld «nicht nötig» einen Testwert eingeben, z. B.
   `test-123`, → «Speichern». **Soll:** «hinterlegt (keychain:photoplannerpro/iers-leap-seconds)», Hinweis, dass der Dienst
   keinen Schlüssel braucht. In Windows: Systemsteuerung › Anmeldeinformationsverwaltung › Windows-Anmeldeinformationen
   › Generische Anmeldeinformationen: Eintrag **PhotoPlannerPro/iers-leap-seconds**. Projekt speichern und im Bereich
   «Projekt» unter «Import und Export» mit «Projekt exportieren …» ausgeben: Die Datei enthält `test-123` nicht. Dann «Löschen». **Soll:** Feld wieder
   leer; der Eintrag in Windows ist weg (Ansicht neu laden).
9. **Protokoll:** «Aktualisierungsprotokoll». **Soll:** neueste zuerst, mit Zeit in UTC: geprüft (Schaltsekunden),
   gesperrt (Copernicus und IERS), ggf. ersetzt (Grundkarte).

## Offene Punkte

- Schlüsselablage nur unter Windows; derzeit braucht kein Dienst einen Schlüssel (vorbereitet für Etappen 5–7).
- Die Online-Karte (OpenFreeMap) wird nicht gezählt (Abruf im Kartenteil der Oberfläche); Ersatz ist der Modus
  «Offline aus Paketen».
- Warnungen für TLE, Kometen und Wetter folgen mit den Etappen 5–7 über dieselbe Datenübersicht.

## Abnahme

- Handtest durch den Auftraggeber: **bestanden** (Schritte 1–9, 2026-12-18).
- Freigabe ADR-0032: **erteilt** 2026-12-18.
- **Abgenommen 2026-12-18.**
