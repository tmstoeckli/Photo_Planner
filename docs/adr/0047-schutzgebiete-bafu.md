# ADR-0047: Schutzgebiete Schweiz als Online-Ebene (Daten BAFU)

Status: **Akzeptiert** (Freigabe 2026-12-21)

Bezug: GEO-001, SEC-001; P7 Etappe D4. Vom Auftraggeber am 2026-12-21 gewählt («Schweiz, Wildschutz zuerst»).

## Entscheidung

1. **Quelle:** WMTS von swisstopo, Daten des BAFU und der Kantone, Web Mercator, PNG:
   Wildruhezonen (`ch.bafu.wrz-wildruhezonen_portal`), Jagdbanngebiete (`ch.bafu.bundesinventare-jagdbanngebiete`), Wasser- und
   Zugvogelreservate (`ch.bafu.bundesinventare-vogelreservate`), Nationalpark (`ch.bafu.schutzgebiete-schweizerischer_nationalpark`),
   Moorlandschaften (`ch.bafu.bundesinventare-moorlandschaften`).
2. **Darstellung:** eine zuschaltbare Ebene mit Legende, über Online-Karte, Luftbild und Nachtlichtern; die Grundkarte wird nicht ausgeblendet.
3. **Zustimmung:** eigene (auch wenn das Luftbild schon zugestimmt ist); ohne sie keine Anfrage. Nur im Kartenmodus «online», keine Speicherung.
4. **Keine Rechtsauskunft:** Die Legende sagt, dass die Ebene nicht vollständig ist und die Regeln vor Ort bzw. beim Kanton zu prüfen sind.
5. **Kein Abfragen beim Klick** (Namen der Gebiete) und kein Europa: Die weltweite Datenbank WDPA erlaubt ohne schriftliche Zustimmung keine
   kommerzielle Nutzung; Natura 2000/CDDA ist nicht geprüft.

## Lizenz

Die allgemeinen Bedingungen der Bundes-Geodienste erlauben die kostenlose Nutzung (Fair Use, Quellenangabe nach den Bedingungen des
Datensatzes). Die **datensatzeigenen** Angaben auf geocat.ch sind nicht einzeln geprüft; die Karte nennt «© BAFU, Kantone».
Quelle: <https://www.geo.admin.ch/en/general-terms-of-use-fsdi>.
