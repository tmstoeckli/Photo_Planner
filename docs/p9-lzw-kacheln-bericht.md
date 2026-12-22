# P9: Unlesbare swissALTI3D-Kacheln («no lzw end code found»)

Stand: 22.12.2026. Umgesetzt und abgenommen (Handtest i.O.).

## Befund
- Ein Durchlauf über alle 475 swissALTI3D-Kacheln im Datenordner des Auftraggebers (`cargo run --release -p pp-geo --example tile_scan -- <Ordner>`) fand **69 unlesbare**, nicht 8 wie in der ersten Meldung. Alle mit «Rasterdaten nicht lesbar: no lzw end code found».
- Ursache: Bei einzelnen Randblöcken von 128 × 128 Zellen bricht die Bibliothek `tiff` ab. Der Strom enthält alle Daten; entpackt man ihn mit `weezl` selbst, kommen 65 536 Byte (= 128 × 128 × 4) heraus.
- Folge bisher: Die Kachel galt als «keine Daten», dort rechnete die App mit Copernicus (30 m) statt swissALTI3D (2 m); das zeigte sich als Meldung «Höhenkachel … nicht lesbar» im Terminal.

## Behebung
- `weezl` ist (mit Ihrer Freigabe vom 22.12.2026) direkte Abhängigkeit von `pp-geo`. Bricht ein Block nur mit dieser Meldung ab, liest `pp-geo` seine Bytes selbst und entpackt sie (`crates/geo/src/geotiff.rs`, `read_chunk_tolerant`, `decode_lzw_f32`). Das gilt nur für 32-Bit-Fliesskomma mit LZW ohne Prädiktor und nur, wenn der Strom mindestens so viele Werte liefert wie der Block braucht; sonst bleibt es ein Fehler.
- Der Leser für ganze Kacheln (LV95) und der für Ausschnitte (WGS84) benutzen diesen Weg.

## Geprüft
- Alle 475 Kacheln sind jetzt lesbar (der eine Rest im Ordner ist das WGS84-Paket von Copernicus, das der LV95-Leser absichtlich abweist).
- Naht an Kachel 2646-1157 (wiederhergestellter Block 3 gegen den lesbaren Block 2): mittlerer Höhenunterschied benachbarter Zellen über die Naht 0,54 m, im lesbaren Block 0,58 m, im wiederhergestellten 0,73 m; Höhen im Block bis 2638 m. Die Werte passen also zu ihren Nachbarn.
- Zwei Unit-Tests: Entpacken in beiden Byte-Reihenfolgen und mit mehr Zellen im Strom als gewollt; Ablehnen, wenn der Strom zu kurz, abgeschnitten, ohne Abschluss des Kodierers (Verlust der letzten Bytes) oder Unsinn ist.

## Nicht geprüft
- Ein automatischer Test mit einer Datei, bei der genau diese Meldung der Bibliothek `tiff` ausgelöst wird: Eine solche Datei lässt sich mit dem Kodierer der Bibliothek nicht erzeugen, und die echten Kacheln (swisstopo, rund 1 MB je Datei) liegen nicht im Repository. Der Weg über die ganze Datei ist damit nur am echten Ordner geprüft (Durchlauf, Naht), nicht in `npm run verify`.
- Warum die Bibliothek `tiff` bei diesen Blöcken abbricht, ist nicht abschliessend geklärt (der Strom enthält die Daten).
- Das Aussehen im Sucher und in der 3D-Szene dort, wo jetzt 2 m statt 30 m gelten.
