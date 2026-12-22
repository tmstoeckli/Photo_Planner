# Fehlercodes des Domain Core

Stabile Codes aus `CoreError::code()` (`crates/core/src/error.rs`). Die UI soll auf Codes reagieren,
nicht auf Meldungstexte.

| Code | Bedeutung |
|---|---|
| `E_NON_FINITE` | Zahl ist NaN oder unendlich |
| `E_OUT_OF_RANGE` | Zahl liegt ausserhalb des zulässigen Bereichs |
| `E_INVALID_LATITUDE` / `E_INVALID_LONGITUDE` | ungültige Koordinate |
| `E_INVALID_DMS` | ungültige Grad/Minuten/Sekunden-Angabe |
| `E_OUTSIDE_LV95_DOMAIN` | ausserhalb des LV95-Anwendungsbereichs |
| `E_HEIGHT_REFERENCE_MISMATCH` | Höhenbezug passt nicht zum Lagebezug |
| `E_GEOID_UNAVAILABLE` | Höhenumrechnung braucht ein Geoidmodell (reserviert ab P1) |
| `E_NO_CONVERGENCE` | iteratives Verfahren nicht konvergiert |
| `E_INVALID_TIMESTAMP` | kein gültiger UTC-Zeitstempel mit `Z` |
| `E_UNKNOWN_TIMEZONE` | unbekannte IANA-Zeitzone |
| `E_LOCAL_TIME_NONEXISTENT` | lokale Zeit fällt in die Zeitumstellungslücke |
| `E_LOCAL_TIME_AMBIGUOUS` | lokale Zeit ist doppelt (Herbstumstellung) |
| `E_UTC_BEFORE_1972` | Zeitskalen vor 1972 nicht unterstützt |
| `E_EPHEMERIS_UNAVAILABLE` | keine Ephemeride für Körper/Zeitpunkt (SOFA-Adapter: ausserhalb 1900–2100) |
| `E_DEM_NO_DATA` | Höhenmodell ohne Daten an dieser Stelle; kein erfundenes Gelände (GEO-005) |
| `E_INVALID_CONTRACT` | Datenvertrag ungültig (Syntax, unbekanntes Feld, Wert) |
| `E_UNSUPPORTED_SCHEMA_VERSION` | Schemaversion nicht unterstützt |
| `E_CANCELLED` | lange Rechnung (Rückwärtssuche) auf Wunsch abgebrochen |
| `E_SEARCH_BUSY` | es läuft bereits eine Rückwärtssuche (höchstens eine gleichzeitig) – seit P4 Etappe 3 nicht mehr vergeben: Suchen laufen als Aufträge in der Warteschlange (ADR-0031) |
| `E_SEARCH_JOB` | Suchauftrag oder Erinnerung (SRCH-004): nicht gefunden, unzulässiger Zustandswechsel (z. B. Fortsetzen eines fertigen Auftrags, Löschen eines rechnenden), gespeicherter Stand unlesbar, Erinnerung nach dem Termin |
| `E_DOWNLOAD` | Download fehlgeschlagen oder unterbrochen (Netz, Server); ein neuer Versuch setzt fort |
| `E_PROVIDER_UNKNOWN` | Abruf an einen Server, der keinem Online-Dienst der App (Daten- und Lizenzregister) zugeordnet ist, wird abgewiesen (EXT-001/EXT-002) |
| `E_PROVIDER_DISABLED` | Online-Dienst ist unter Einstellungen › Online-Dienste ausgeschaltet; die Meldung nennt den Ersatz |
| `E_QUOTA_EXHAUSTED` | Tageskontingent eines Online-Dienstes erschöpft (Abrufe je UTC-Tag); die Meldung nennt den Ersatz |
| `E_PROVIDER` | Einstellungen der Online-Dienste oder Regeln der Datenübersicht unlesbar oder ungültig |
| `E_LEAP_TABLE` | Schaltsekundendatei (IERS `Leap_Second.dat`) unlesbar, widerspricht der eingebauten Tabelle oder ist älter als die verwendete |
| `E_KEYSTORE` | Windows-Anmeldeinformationsverwaltung: Schlüssel nicht speicher-, les- oder löschbar, ungültige Dienst-ID oder leerer Schlüssel |
| `E_ORBITS` | Bahnelemente (TLE von CelesTrak oder aus Datei, `CometEls.txt` des MPC oder aus Datei) unlesbar, zu gross oder ohne einen lesbaren Datensatz |
| `E_ORBITS_MISSING` | Keine Bahnelemente geladen bzw. gewählter Satellit nicht im Bestand; die Meldung nennt Laden und Import |
| `E_WEATHER` | Wetterantwort (Open-Meteo oder Datei) unlesbar, mit Fehler des Dienstes, zu gross oder ohne Modellwerte für den Ort; die Meldung nennt den Grund |
| `E_DOWNLOAD_NOT_FOUND` | Datei beim Anbieter nicht vorhanden |
| `E_DOWNLOAD_BUSY` | es läuft bereits ein Download, oder die Aktion ist während eines Downloads gesperrt |
| `E_CHECKSUM` | Grösse oder Prüfsumme der geladenen Datei stimmt nicht; die Datei wird verworfen |
| `E_PMTILES` | Grundkarten-Datei (PMTiles) ungültig oder unvollständig |
| `E_PACKAGE` | Offline-Paket fehlt, ist unlesbar oder hat eine ungültige ID |
| `E_QUOTA` | Download würde die Speicherquote überschreiten |
| `E_RELIEF` | Schummerungs- oder Höhenlinienkachel konnte nicht erzeugt werden |

Speicherschicht (`StorageError::code()`, `crates/storage`):

| Code | Bedeutung |
|---|---|
| `E_STORAGE_NEWER_DATABASE` | Datenbank stammt aus einer neueren Programmversion; wird nicht geöffnet |
| `E_STORAGE_DATABASE` | Fehler von SQLite (Datei, Sperre, Integrität) |
| `E_SAFETY` | Sicherung, Version, Papierkorb oder Sync-Ordner (PRJ-003): Sicherungsdatei fremd oder beschädigt, Version/Papierkorbeintrag nicht gefunden, ID existiert schon, Sync-Ordner nicht erreichbar oder nicht beschreibbar, kein offener Konflikt, unzulässiger Entscheid |
| `E_SYNC_LOCKED` | Der Sync-Ordner ist verschlüsselt (PRJ-003, ADR-0057), und die Passphrase fehlt auf diesem Gerät oder passt nicht; der Abgleich ändert nichts |
| `E_PLACE` | gemerkter Ort, Verlauf, Linie oder Fläche (GEO-002): Name, Koordinate, Höhe, Notiz oder Punktzahl unzulässig |
| `E_STORAGE_BUILTIN_PROFILE` | mitgeliefertes Kamera-/Objektivprofil kann nicht geändert, gelöscht oder importiert werden (CAM-001) |

Desktop-Shell (`apps/desktop/src-tauri`):

| Code | Bedeutung |
|---|---|
| `E_EQUIPMENT_FILE` | Profil-Austauschdatei nicht lesbar/schreibbar, grösser als 10 MB oder keine Profile gewählt (CAM-001) |
| `E_PHOTO` | Foto nicht lesbar (Datei fehlt, kein Zugriff) beim Einlesen der EXIF-Daten (PRJ-001); eine Datei ohne EXIF ist kein Fehler |
| `E_CALIBRATION_POINTS` | Foto-Kalibrierung (VIS-005): weniger als drei Landmarken |
| `E_CALIBRATION_COLLINEAR` | Foto-Kalibrierung: die Landmarken liegen im Foto fast auf einer Geraden; Punkte über das Bild verteilen |
| `E_CALIBRATION_INPUT` | Foto-Kalibrierung: ungültige Angabe (Bildgrösse, Brennweite, Zahl, Landmarke näher als 100 m am Standort) |
| `E_CALIBRATION_FAILED` | Foto-Kalibrierung: keine Lösung, die Zuordnung der Landmarken passt nicht zusammen |
| `E_PLUGIN_MANIFEST` | Plugin (SEC-002): `plugin.json` fehlt, ist unlesbar oder ungültig (Kennung, Version, Hosts, Dateiname) |
| `E_PLUGIN_API` | Plugin: Schnittstellenversion passt nicht oder ein Pflicht-Export fehlt |
| `E_PLUGIN_MODULE` | Plugin: Modul ungültig, zu gross, nicht startbar oder Prüfsumme stimmt nicht mit dem Manifest überein |
| `E_PLUGIN_IMPORT` | Plugin: das Modul verlangt mehr als `pp.log` und `pp.http_get` (z. B. Dateizugriff); abgewiesen |
| `E_PLUGIN_TRAPPED` | Plugin: ist beim Aufruf abgestürzt; das Projekt ist unberührt |
| `E_PLUGIN_LIMIT` | Plugin: Rechenzeit oder Speicher ausgeschöpft; abgebrochen |
| `E_PLUGIN_RESPONSE` | Plugin: Antwort hat nicht die vereinbarte Form oder Werte ausserhalb des Bereichs; wird nicht angezeigt |
| `E_AI_ENDPOINT` | KI (SRCH-005): Adresse des Modellservers ist ungültig oder nicht der eigene Rechner |
| `E_AI_UNREACHABLE` | KI: Modellserver nicht erreichbar oder meldet einen Fehler (z. B. Modell nicht gefunden) |
| `E_AI_RESPONSE` | KI: Antwort des Modellservers oder der KI hat nicht die vereinbarte Form (kein JSON-Objekt); es wird nichts geraten |
| `E_AI_INPUT` | KI: Wunsch leer oder länger als 500 Zeichen, oder kein Modell gewählt |
| `E_PLUGIN_ERROR` | Plugin: meldet selbst einen Fehler (Code und Text des Plugins stehen in der Meldung) |
| `E_PLUGIN_PERMISSION` | Plugin: Aktion ohne Berechtigung (Host nicht angefragt, falsche Providerart) |
| `E_PLUGIN_DISABLED` | Plugin: ist ausgeschaltet |
| `E_PLUGIN_NOT_FOUND` | Plugin: kein Plugin mit dieser Kennung installiert |
| `E_PLUGIN_STORE` | Plugin: Ablage nicht les- oder schreibbar, oder schon installiert |
| `E_INTERNAL` | Hintergrundrechnung unerwartet abgebrochen (z. B. Finsternissuche); erneut versuchen |
| `E_EXPORT` | Export des Sucherbilds: Bilddaten ungültig, Metadaten zu gross oder Datei nicht schreibbar |
| `E_EXCHANGE_INVALID_INPUT` | Export (PRJ-002): Angabe ungültig, z. B. Koordinate ausserhalb des Wertebereichs, Ende vor Beginn, doppelte Kalenderkennung, Bild kein JPEG |
| `E_EXCHANGE_FORMAT` | Import (PRJ-002): Datei ist kein Projektexport/Projektdokument bzw. kein lesbares GPX/KML, kein UTF-8 oder grösser als 64 MB |
| `E_EXCHANGE_NEWER_VERSION` | Import (PRJ-002): Exportversion oder Projekt-Schemaversion neuer als diese Programmversion |
| `E_EXCHANGE_CHECKSUM` | Import (PRJ-002): Prüfsumme des Projektexports stimmt nicht – Datei nach dem Export verändert oder beschädigt; nichts importiert |
| `E_EXCHANGE_IO` | Import/Export (PRJ-002): Datei nicht lesbar oder nicht schreibbar (Pfad, Rechte); eine Zieldatei wird erst nach vollständigem Schreiben ersetzt |

Seit P3 Etappe 9 kein neuer Code: eine nicht umkehrbare Verzeichnung im Objektivprofil oder in der Kombination und
ein ungültiges Korrekturprofil melden `E_INVALID_CONTRACT` bzw. `E_OUT_OF_RANGE` mit Feld und Grund.

Warnungscodes (`WarningCode`): `HEIGHT_NOT_TRANSFORMED`, `UNKNOWN_HEIGHT_REFERENCE`,
`LEAP_SECOND_TABLE_EXPIRED`, `APPROXIMATE_MODEL`, `OUTSIDE_PRIMARY_DOMAIN`, `UT1_ASSUMED`,
`POLAR_MOTION_IGNORED`, `NO_REFRACTION`, `INCOMPLETE_DATA`.
