# ADR-0026: Optische Profile und Foto-Kalibrierung – Verzeichnung im Kern, Korrekturprofile, Variante aus Foto

Status: **Akzeptiert** (Freigabe durch den Auftraggeber 2026-12-17; P3 Etappe 9)

Bezug: VIS-002 (optische Profile), CAM-003 (EXIF und Kalibrierung, Rest nach Etappe 6). Baut auf dem Kameramodell
([ADR-0014](0014-kamera-objektivprofile.md)), dem Sucher ([ADR-0009](0009-sucher-2d.md)), Komposition und Export
([ADR-0025](0025-komposition-export.md)) und den Fotoeinsätzen ([ADR-0023](0023-projektorganisation-einsaetze.md)) auf.

## Kontext

VIS-002: «Verzeichnung, Fokus-Breathing, tatsächlicher Bildwinkel über optionale Kalibrierungsprofile; fehlende
Daten nicht ohne Kennzeichnung schätzen.» Abnahme: «Profil ein/aus zeigt erwartete, reproduzierbare Projektion.»
CAM-003 (Rest): Objektivkonflikte, eigene Korrekturprofile, Abnahme «importiertes Foto erstellt eine bearbeitbare
Planung ohne stilles Überschreiben». Das Objektivprofil hatte seit P2 Etappe 2 ein Feld für k1–k3 je Brennweite,
gerechnet wurde es nicht.

Entscheide des Auftraggebers vom 2026-12-17: **eigene Werte eingeben** (keine lensfun-Daten, keine Kalibrierfotos);
Eingabe **k1–k3 oder «% in der Sensorecke»**; zwischen Brennweiten **linear interpolieren**, ausserhalb «keine
Angabe»; Planung aus dem Foto als **neue Variante** im Projekt; **Korrekturprofile in der App** (Datenbank wie die
Checklisten-Vorlagen), im Einsatz gewählt. Keine neuen Daten, keine neue Bibliothek.

## Entscheidung

1. **Modell:** radial nach Brown-Conrady, `r_d = r_u·(1 + k1·r_u² + k2·r_u⁴ + k3·r_u⁶)`, `r_u` = Lochkamera-Radius,
   beide normiert mit der **halben Sensordiagonale** des Kameraprofils (r = 1 in der Sensorecke). Negativ = Tonne,
   positiv = Kissen; «% in der Sensorecke» = (k1 + k2 + k3)·100 und wird als k1 gespeichert. Das Polynom gilt bis
   r_u = 1,5; Werte müssen dort mit Steigung ≥ 0,05 steigen und r_d(1,5) ≥ 1 erreichen (sonst ist die Abbildung
   nicht umkehrbar oder die Bildecke läge ausserhalb; reines k1: höchstens etwa −14 %). Darüber wird geradlinig
   fortgesetzt (nur Punkte weit neben dem Bild). Die Umkehrung rechnet Newton mit Bisektion als Sicherung (10⁻¹⁴).
2. **Ein Ort für die Projektion:** `ActiveFrame` trägt die Verzeichnung; `CameraPointing::project`/`unproject`
   verschieben den Lochkamera-Bildpunkt danach radial. Damit nutzen Gelände, Sonne, Mond, Bahnen, Ziel, Sterne,
   Spuren, Linien, Deep-Sky, Hindernisse, «… legen auf» (`aim_for_image_point`) und der Export (rastert das
   Sucher-SVG) dieselbe Projektion. Sternbildlinien und -grenzen erhalten mit Verzeichnung 7 Zwischenpunkte je
   Strecke (Grosskreis), weil Geraden dann gebogen sind. Die Waage bleibt eine Gerade durch die Bildmitte (radiale
   Verzeichnung lässt Geraden durch die Mitte gerade); der mathematische Horizont kommt als Kurve (`levelHorizon`).
   Scheibengrössen (Sonne, Mond) gelten mit dem Massstab der Bildmitte.
3. **Tatsächlicher Bildwinkel:** `field_of_view` rechnet Bildrand und -ecke auf die Lochkamera zurück; mit Tonne
   ist der Bildwinkel grösser. Rechner (Panorama, Rückwärtssuche) nutzen denselben Wert. Interpolierte Werte geben
   eine Warnung.
4. **Vertrag:** `CameraRig.distortion` (optional): k1–k3, Objektivbrennweite, `interpolated`, `enabled`. Wie beim
   Fokus-Breathing ist es eine **Kopie** aus dem Objektivprofil, gesetzt beim Zusammenstellen der Kombination;
   `enabled` ist der Schalter «Objektivprofil (Verzeichnung) anwenden» unter dem Sucher und wird im Projekt
   gespeichert. Ohne Werte bei der Brennweite fehlt das Feld: «keine Angabe», Lochkamera. `distortionProfileId`
   bleibt als Altfeld. Das Objektivprofil prüft jede Zeile auf Umkehrbarkeit und doppelte Brennweiten.
5. **Korrekturprofile** (`CorrectionProfile` v1, Datenbankversion 4, Tabelle `correction_profiles`): Name,
   optional EXIF-Kameramodell, Gang der Kamerauhr [s] (positiv = Kamera geht vor; korrigiert = Kamerazeit − Wert),
   Richtungskorrektur [°] (korrigiert = EXIF + Wert) und «enthält Missweisung» (eine magnetische Richtung gilt danach
   als geografisch). Der Einsatz speichert eine **Kopie** (`Session.correction`). Die Zeitkorrektur gilt nur für
   Zeiten aus der Kamerauhr (EXIF mit Versatz, Zeitzone), nicht für GPS- und Handzeiten. **EXIF-Werte und die
   gespeicherte Aufnahmezeit bleiben unverändert**; korrigierte Werte werden angezeigt und für Abweichungen und
   «Variante aus Foto» verwendet.
6. **Objektivkonflikt:** EXIF-Kameramodell und -Objektiv werden mit den Profilen der Kombination der Variante
   verglichen (Namen ohne Gross-/Kleinschreibung, Leerzeichen, Klammern; Gedankenstrich = Bindestrich; einer im
   anderen enthalten), die Brennweite mit dem Zoombereich (mit und ohne Konverter/Adapter, ±0,5 mm). Generische
   Profile werden nicht verglichen. Konflikte stehen rot beim Foto.
7. **Variante aus Foto:** Grundlage ist die Variante des Fotos (sonst die aktive); sie wird **kopiert, nie
   geändert**. Aus dem Foto: Standort (GPS oder von Hand, als neuer Standort; Höhe aus dem Höhenmodell), Zeit (mit
   Korrektur), Kamera und Objektiv (Profil mit passendem Namen), Brennweite, Hoch-/Querformat (EXIF-Ausrichtung 5–8
   = hoch) und Richtung (nur geografisch, als Schwenk gegen das Sucherziel mit der Kugelrichtung wie bei den
   Abweichungen). Neigung steht nicht in EXIF. Was fehlt, kommt aus der Grundlage und ist als «aus der Variante
   übernommen – bitte von Hand prüfen» gekennzeichnet. Vor dem Erzeugen zeigt ein Dialog jedes Feld mit Herkunft;
   danach ist die neue Variante aktiv, dem Einsatz zugeordnet, das Foto gehört zu ihr, und die Herkunft steht in den
   Notizen der Variante. Eine neue Kombination entsteht nur, wenn sie sich von der der Grundlage unterscheidet.

## Nachweise

- `crates/photo/tests/distortion_vis002.rs`: Vorwärts gegen die Formel (10⁻¹²), Umkehrung gegen die geschlossene
  Lösung der Kubik (Cardano bzw. trigonometrisch, 10⁻¹³), `unproject∘project` = Identität (10⁻¹¹), «… legen auf» mit
  Verzeichnung (10⁻⁹ mm), Bildwinkel gegen die geschlossene Lösung (10⁻¹⁰), aus = Lochkamera, ein = reproduzierbar,
  Vertrag weist nicht umkehrbare Werte ab.
- `crates/viewfinder/tests/distortion_in_viewfinder.rs` (**Abnahme VIS-002**): Mit Profil liegt jeder Punkt von
  Gelände, Sonne, Mond, Bahnen, Ziel, Sternen und Spuren genau an der Formelstelle des Lochkamera-Punkts (10⁻⁹ mm);
  Azimut und Höhe unverändert; aus = ohne Profil (ganze Szene gleich); zweimal gerechnet identisch. Der VIS-004-Test
  `switching_the_display_changes_no_coordinates` gilt weiter.
- Vitest `equipment.test.ts` (Interpolation, Eingabe in %, Schalter bleibt), `photoPlan.test.ts` (Korrektur,
  Konflikte, **Abnahme CAM-003**: Grundlage, Standorte, Kombinationen, Ziele und EXIF bleiben, neue Variante
  bearbeitbar und gültig), Speicher `correction_profiles`, Fixtures (gültig/ungültig).

## Folgen

- Ältere Projekte laden unverändert (keine Verzeichnung = Lochkamera wie bisher).
- Werte im Objektivprofil gelten für den Sensor, an dem sie bestimmt wurden; an einer Kamera mit anderer
  Sensordiagonale skaliert die Normierung mit (dokumentiert, keine Umrechnung).
- Geänderte Werte im Objektivprofil wirken erst, wenn die Kombination neu zusammengestellt wird (Kopie wie beim
  Fokus-Breathing).
- Tangentiale Verzeichnung, Vignettierung und Kalibrierung aus Fotos sind nicht enthalten.

## Verworfen

- **lensfun-Datenbank** und **Kalibrierung aus Fotos**: vom Auftraggeber nicht gewählt.
- **Normierung mit der Brennweite** (OpenCV): bei Tele werden die k-Werte sehr gross; die Sensorecke ist für eigene
  Werte anschaulicher.
- **Fotos mit korrigierten Werten überschreiben**: widerspricht «nichts still überschreiben».
