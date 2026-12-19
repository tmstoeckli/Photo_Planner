# P5 Etappe 4 – Bericht (Plugins in der App, SEC-002 Einbindung; im Plan «3b»)

Auftrag: «Nächste Etappe starten» (2026-12-19); Entscheid: **Plugins in die App einbinden**. Grundlage: [ADR-0039](adr/0039-plugins-webassembly.md) (Nachtrag Etappe 4), [plugin-schnittstelle.md](plugin-schnittstelle.md).
Keine neue Bibliothek, kein neuer Datenanbieter, kein Netzzugriff in Tests.

## Was neu ist

1. **Himmelssuche → «In Plugins suchen (n) …»**: erscheint, sobald mindestens ein Katalog-Plugin eingeschaltet ist und Sie mindestens 2 Zeichen eingegeben haben. Gesucht wird **nur auf Knopfdruck**;
   hat ein Plugin Netzfreigaben, fragt die App vorher und nennt die Hosts (SEC-001). Treffer erscheinen als eigene Liste mit Herkunft («von Beispiel-Katalog 1.0.0») und lassen sich als Ziel wählen wie ein Stern.
2. **Ziel aus dem Plugin** hat die Kennung `PLG <Rektaszension°>;<Deklination°>;<mag oder ->;<Name>`: Ort und Name stehen in der Kennung, das Ziel bleibt in Projekt, Ereignisfenster und Sucher auch **ohne das Plugin** auflösbar.
   Der Kern prüft die Bereiche (Rektaszension 0 bis unter 360°, Deklination ±90°, Helligkeit −30 bis 40, Name 1 bis 120 Zeichen). Es hat keine Eigenbewegung und gilt als Ort J2000, ohne Grösse und Umriss.
3. **Wetter → «Plugin-Prognosen abrufen (n) …»**: erscheint bei eingeschalteten Wetter-Plugins; Tabelle «Plugin-Prognosen» zur Zeit der App: der **letzte Punkt bis zu dieser Zeit**, ohne Zwischenrechnung;
   ausserhalb von Prognosebeginn und Gültigkeitsende «ausserhalb» und «–» (MET-004). Der Modellvergleich bleibt unverändert; Plugin-Werte sind **nicht** mit den Modellen verrechnet.

## Nachweise

| Anforderung | Nachweis |
|---|---|
| Ziel aus Plugin wird geprüft und ist selbsttragend | `resolve_plugin_target_is_self_contained_and_checked` (Kern, 8 ungültige Kennungen abgewiesen) |
| Plugin-Ziel steht im Sucher am selben Ort wie das gleiche OpenNGC-Objekt | `plugin_target_matches_the_same_catalog_position` (M 42, Abweichung < 0,01°) |
| Kennung und Treffer aus Plugin-Objekten | `plugins.test.ts` (Kennung, Ablehnung ungültiger Werte, Treffer) |
| Plugin-Prognose ohne Erfindung | `plugins.test.ts` (letzter Punkt bis zur Zeit, ausserhalb der Gültigkeit leer) |
| SEC-001 nur auf Knopfdruck, Bestätigung bei Netzfreigabe | Quelltext `PluginSearch.tsx`, `PluginWeather.tsx`; Handtest 2 und 5 |

## Handtest

Vorbereitung: Einstellungen → Plugins: `beispiel.katalog` und `beispiel.wetter` aus `tests/reference/plugins` installieren (falls entfernt) und **einschalten**. Standort setzen.

| Nr. | Schritt | Erwartung |
|---|---|---|
| 1 | Ohne eingeschaltetes Plugin im Suchfeld «Orion» tippen | kein Knopf «In Plugins suchen» |
| 2 | Katalog-Plugin einschalten, Suchfeld neu eingeben («Andromeda») | Knopf «In Plugins suchen (1) …» (das Beispiel hat keine Netzfreigaben: keine Rückfrage) |
| 3 | Knopf drücken | Liste «Plugin-Treffer» mit Andromedagalaxie (Plugin Beispiel-Katalog) · 3,4 mag · von Beispiel-Katalog 1.0.0, Orionnebel 4,0 mag, Plejaden 1,6 mag |
| 4 | «Orionnebel (Plugin …)» wählen | Ziel erscheint mit Az/Höhe, α/δ; «Sucher ausrichten» richtet den Sucher darauf; Position stimmt mit «M 42» aus der normalen Suche auf unter 0,01° überein |
| 5 | Projekt speichern, öffnen; Plugin ausschalten | Ziel bleibt mit gleichem Namen und Ort erhalten |
| 6 | Wetter: `beispiel.wetter` einschalten, «Plugin-Prognosen abrufen (1) …» | Tabelle: Beispielmodell, gültig bis 2026-12-22 00:00 UTC; zur Zeit der App der letzte Punkt (12-19 −2,5 °C, 20 %, 0,0 mm, 3,0 m/s; ab 12-20 00:00 UTC −1,0 °C, 65 %, 0,4 mm, 5,5 m/s; ab 12-21 00:00 UTC nur 90 %) |
| 7 | Zeit der App nach 2026-12-23 stellen, Tabelle neu abrufen | «ausserhalb», alle Werte «–» |

Hinweis: Die Prognose des Beispiels ist fest und gilt nur bis 2026-12-22; nach diesem Datum zeigt Schritt 6 «ausserhalb».

## Grenzen

- Plugin-Ziele haben keinen Umriss und keinen Bildausschnitt (keine Grösse in der Kennung); sie zählen im Sucher als Stern (Marke), nicht als Deep-Sky-Objekt.
- Die Sichtbarkeitsfenster des Ziels laufen wie bei Sternen; Eigenbewegung fehlt (für Deep-Sky-Objekte vernachlässigbar).
- Plugin-Treffer erscheinen nur nach Knopfdruck, nicht während des Tippens; Plugin-Prognosen sind getrennt vom Modellvergleich.
- Offen bleiben Karten- und Rechner-Provider, Signatur und Vertrieb von Plugins.
- Die Oberfläche der beiden neuen Bereiche ist nicht im Browser mit nachgebildeten Befehlen angesehen, nur durch Typprüfung und die Tests der Hilfsfunktionen abgedeckt.
