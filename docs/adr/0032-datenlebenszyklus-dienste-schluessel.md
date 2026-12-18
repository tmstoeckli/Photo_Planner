# ADR-0032: Datenlebenszyklus, Online-Dienste mit Kontingent und Schlüsselablage (OFF-003, EXT-001)

Status: **Akzeptiert** (Freigabe 2026-12-18, P4 Etappe 4)

Bezug: OFF-003 «Datenlebenszyklus: Versionen, Zeitstempel, Aktualisierungsprotokoll, Ersatzquellen, Warnungen für
veraltete TLE/Wetter/Kometendaten, keine ungeprüften Lizenzverletzungen», Abnahme «abgelaufene Daten sind sichtbar und
aktualisierbar»; EXT-001 «Schlüssel im Schlüsselspeicher des Betriebssystems, Anbieterwechsel, Kontingente,
Kostenwarnungen, Freigabe, Offline-Ersatz; keine Secrets im Code oder Export», Abnahme «Test mit erschöpftem Kontingent
zeigt einen verständlichen Ersatz»; SEC-001, EXT-002. Baut auf den Offline-Paketen ([ADR-0016](0016-offline-pakete.md))
und dem Vertrag `ProviderCredential` v1 ([ADR-0005](0005-datenvertraege.md)) auf.

## Kontext

Bis Etappe 3 trugen Pakete zwar Datenstand und Ablaufdatum im Manifest, die App zeigte aber weder Alter noch Gültigkeit,
führte kein Protokoll und zählte keine Abrufe. Die eingebaute Schaltsekundentabelle (Bulletin C 70) war seit
2026-06-28 abgelaufen. Kein bisheriger Dienst braucht einen API-Schlüssel; die Ablage wird für spätere Dienste
(z. B. Wetter, Etappe 6) vorbereitet. Entscheide des Auftraggebers vom 2026-12-18:

| Frage | Entscheid |
|---|---|
| Schlüsselablage | **windows-sys direkt** (Windows-Anmeldeinformationsverwaltung), keine neue Bibliothek |
| Kontingente | **für alle Online-Dienste** der App |
| Datenübersicht | **Pakete und eingebaute Daten**, mit Aktualisierungsprotokoll |
| Schaltsekunden | **aktualisierbar**: Download der IERS-Datei nach Bestätigung, eingebaute Tabelle auf den aktuellen Stand |

## Entscheidung

1. **Online-Dienste (`pp_offline::providers`):** Liste aller Dienste der App mit Server, Zweck, Kosten (laut Register),
   was der Dienst vom Standort erfährt, und Ersatz. Jeder HTTP-Abruf im Kern (`fetch`: HEAD, GET, Teilabruf, Download)
   geht vorher durch `admit`: Unbekannte Server werden abgewiesen (`E_PROVIDER_UNKNOWN`, nur HTTPS), ausgeschaltete
   Dienste (`E_PROVIDER_DISABLED`) und erschöpfte Tageskontingente (`E_QUOTA_EXHAUSTED`) ebenso – mit einer Meldung, die
   den Ersatz nennt. Gezählt wird je Abruf und UTC-Tag; Zähler und Einstellungen (Freigabe, Kontingent, Warnschwelle,
   Standard: frei, ohne Grenze, Warnung ab 80 %) stehen in `packages/providers.json`. Die Online-Karte (OpenFreeMap)
   wird vom Kartenteil der Oberfläche abgerufen und ist nur aufgeführt, nicht gezählt; ihr Ersatz ist der Modus
   «Offline aus Paketen». Ein abgebrochener Download lässt wie bisher nur Arbeitsordner zurück (ADR-0016).
2. **Schlüsselablage (`pp-keystore`):** generische Windows-Anmeldeinformation `PhotoPlannerPro/<dienst>`, Ablage
   «lokaler Computer» (nur das angemeldete Windows-Konto), über `CredWriteW`/`CredReadW`/`CredDeleteW` aus `windows-sys`
   0.61, das schon über Tauri im Projekt ist (nur zwei Merkmale zugeschaltet; `Cargo.lock` erhält keine fremde
   Bibliothek). Der Workspace verbietet `unsafe` («forbid»); der kleine Crate setzt eigene Lints und erlaubt `unsafe` nur
   im Modul mit den vier Systemaufrufen. Die Oberfläche erfährt nur «hinterlegt» und den Verweis
   `keychain:photoplannerpro/<dienst>` (Vertrag `ProviderCredential`), nie den Schlüssel; Projekte und Exporte enthalten
   keinen Schlüssel. Andere Betriebssysteme: `E_KEYSTORE` «nicht unterstützt».
3. **Datenübersicht (`pp_offline::lifecycle`):** alle Pakete, selbst importierten Höhenkacheln und eingebauten Daten
   (Schaltsekunden, Zeitzonen-Datenbank, SOFA/plan94) mit Quelle (Register-ID), Stand, Alter, Gültigkeit und Ersatz.
   Zustände: `abgelaufen` (Ablaufdatum erreicht), `läuft bald ab` (30 Tage davor), `veraltet` (Grundkarte älter als
   die Regel, Standard 365 Tage, einstellbar 1–3650), `aktuell`, `unbegrenzt` (feste Ausgabe). Sind Daten abgelaufen,
   veraltet oder bald ablaufend, zeigt die App in allen Arbeitsbereichen ausser «Einstellungen» einen Hinweis mit
   Sprung zu den Einstellungen. Aktualisieren: Grundkarte → Gebiet und Zoom werden in den Download-Manager übernommen
   (gleiche Paket-ID, neuester Build ersetzt das Paket atomar); Schaltsekunden → IERS-Download nach Bestätigung oder
   Import aus Datei.
4. **Aktualisierungsprotokoll (`pp_offline::datalog`):** `packages/log.jsonl`, eine Zeile je Ereignis: übernommen,
   ersetzt (mit altem und neuem Datenstand), gelöscht, importiert (Höhenkachel), gesperrt (Dienst/Kontingent), geprüft
   (kein neuerer Stand). Schreibfehler werden übergangen.
5. **Schaltsekunden:** Die eingebaute Tabelle steht auf **IERS Bulletin C 72 (2026-07), gültig bis 2027-06-28**
   (keine neue Schaltsekunde seit 2017). Zur Laufzeit kann eine neuere `Leap_Second.dat` übernommen werden: Der Kern
   liest die Datei (Kopf «Updated through IERS Bulletin … issued in …», «File expires on …», Zeilen MJD/Datum/TAI−UTC,
   MJD muss zum Datum passen), verlangt die eingebaute Tabelle unverändert als Anfang, nur angehängte Sprünge von +1 s
   und ein Ablaufdatum nach der letzten Schaltsekunde. Übernommen wird nur, was mindestens so lange gilt wie die
   verwendete Tabelle; gleicher Stand → «kein neuerer Stand» (Protokoll «geprüft»), älterer → `E_LEAP_TABLE`. Das Paket
   `iers.leap-seconds` trägt das Ablaufdatum im Manifest und wird beim Start in den Kern übernommen. Warnung und
   Provenienz nennen den verwendeten Stand.

## Folgen

- Für die späteren Etappen mit TLE, Kometen und Wetter (5–7) stehen Ablaufdatum, Zustände, Protokoll, Zählung und
  Schlüsselablage bereit; neue Dienste brauchen einen Eintrag in `CATALOG` und im Register, sonst werden ihre Abrufe
  abgewiesen.
- Kosten: Alle bisherigen Dienste sind kostenlos; die Kostenwarnung ist die Warnschwelle des Kontingents. Ein Dienst mit
  Preisen bekäme seinen Preis im Register und eine passende Voreinstellung.
- Die Zählung gilt je Abruf (ein Kartenauszug besteht aus vielen Teilabrufen). Ein knappes Kontingent kann einen
  Kartendownload mitten im Lauf stoppen; der Download lässt dann nur Arbeitsordner zurück und setzt später fort.
- Tests und Beispielprogramme ohne eingerichtete Zählung prüfen nur, ob der Server bekannt ist.
- Nur Windows: macOS/Linux bräuchten eine eigene Anbindung (Keychain, Secret Service).
