# ADR-0017: Ortssuche offline aus den Kartenpaketen; Ansicht hell/dunkel/Rotlicht

Status: **Akzeptiert** (P2 Etappe 5, Freigabe durch den Auftraggeber 2026-12-15)

## Kontext

- GEO-002 verlangt eine Orts- und Gipfelsuche. Ein Geocoding-Dienst würde Suchbegriffe und IP-Adresse
  übermitteln (SEC-001) und einen neuen Anbieter bringen.
- UX-002 verlangt hell/dunkel/Rotlicht und «keine unkontrolliert hellen Dialoge» im Nachtmodus.
- UX-001 verlangt, dass das Layout nach einem Neustart wiederhergestellt wird und 320 px ohne horizontales Scrollen
  gehen.

Entscheid des Auftraggebers vom 2026-12-15: **Ortssuche offline aus den Paketen**. Umfang: Gipfel, Orte und Hütten
sowie Koordinaten in WGS84, LV95 und Grad-Minuten-Sekunden. Kein Online-Dienst; GPS kommt später.

## Entscheid

1. **Namensindex aus den Grundkarten-Paketen** (neuer Crate `pp-places`):
   - Gelesen werden die Punktobjekte der Ebenen `pois`, `places` und `water`, nur auf der höchsten Zoomstufe des
     Pakets, denn dort sind alle Namen enthalten.
   - Ein eigener, minimaler MVT-Leser genügt dafür; es gibt keine neue Abhängigkeit.
   - Aufgenommen werden Gipfel, Orte, Hütten, Pässe, Aussichtspunkte, Gletscher, Gewässer, Bahnhöfe und
     Sehenswürdigkeiten.
   - Doppelte Einträge gleichen Namens und gleicher Art im Abstand unter etwa 300 m werden zusammengefasst.
   - Die App baut den Index beim ersten Suchen auf (Berner Oberland: 2533 Namen in etwa 0,2 s) und verwirft ihn,
     wenn sich die Pakete ändern.
2. **Suche:**
   - Gross-/Kleinschreibung und Akzente zählen nicht: «Monch» findet «Mönch», «Grosse» findet «Große».
   - Die Reihenfolge der Treffer:
     - zuerst der genaue Name,
     - dann Namen, die mit dem Suchbegriff beginnen,
     - dann Namen, in denen jedes Suchwort einen Wortanfang trifft,
     - dann Namen, die den Suchbegriff irgendwo enthalten;
     - innerhalb jeder Stufe Gipfel vor Orten vor Hütten usw., höhere Gipfel und grössere Orte zuerst.
3. **Koordinateneingabe** in derselben Suchzeile; sie hat Vorrang vor der Namenssuche:
   - **WGS84 dezimal:** mit Punkt oder Komma als Dezimalzeichen und mit Halbkugel (N/S/E/O/W) vor oder hinter
     der Zahl.
   - **Grad-Minuten-Sekunden:** auch als Grad mit Dezimalminuten.
   - **LV95:** mit Apostroph als Tausendertrennzeichen, über die vorhandene Umrechnung in `pp-core`.
   - **LV03:** genähert als LV95 − 2 000 000 / 1 000 000 (Abweichung bis etwa 1,5 m), mit Hinweis.
   - Mehrdeutiges wie «46,5,8,0» wird nicht erraten.
4. **Ansicht:**
   - Die Farben sind CSS-Variablen; zur Wahl stehen «System», «Hell», «Dunkel» und «Rotlicht».
   - Dunkel und Rotlicht schalten `color-scheme: dark`, damit Eingabefelder, Listen und Bildlaufleisten des
     Systems ebenfalls dunkel sind, und dämpfen die Karte.
   - **Rotlicht** setzt einen SVG-Farbfilter auf das Wurzelelement: Die Helligkeit wird nur noch im roten Kanal
     ausgegeben, gedämpft auf 85 %. Das erfasst alles in der Oberfläche, auch die Karte (WebGL), die Diagramme
     und die eigenen Dialoge.
   - Ein Filter am Wurzelelement verschiebt fest positionierte Elemente nicht (CSS Filter Effects).
5. **Kein heller Systemdialog** in den Nacht-Modi: Die Bestätigungen für Download und Löschen sind jetzt ein
   eigener Dialog in der App statt `window.confirm`.
6. **Layout:**
   - Die Seitenleiste lässt sich aus- und einblenden, jeder Abschnitt und jedes Panel einklappen.
   - Das Farbschema, die Seitenleiste und die eingeklappten Abschnitte liegen in `localStorage` und werden nach
     einem Neustart wiederhergestellt.
   - Unter 760 px ist das Layout einspaltig; breite Tabellen scrollen innerhalb ihres Panels.

## Folgen

- Ortsnamen findet die Suche nur in heruntergeladenen Gebieten; Koordinaten funktionieren immer.
- Die Lizenz der Namen (OSM, ODbL) hängt am offenen Lizenzentscheid zu `protomaps-basemap`.
- Die Höhen stammen aus OSM; sie sind nicht amtlich, und die Oberfläche weist darauf hin.
- **Grenze:** Die Dateidialoge von Windows (Höhenkachel importieren, Projekt speichern/öffnen) sind Fenster des
  Systems. Sie folgen dem Farbschema von Windows, nicht dem Rotlicht der App. Für den Einsatz bei Nacht sollte
  Windows auf «Dunkel» stehen.
- Nicht umgesetzt (Auswahl des Auftraggebers):
  - Sichtkegel und Kartenrotation (GEO-004),
  - eine zweite, synchronisierte Karte; die Vorliebe «zweites Fenster» ist vorgemerkt,
  - Favoriten und Notizen,
  - GPS (später).
