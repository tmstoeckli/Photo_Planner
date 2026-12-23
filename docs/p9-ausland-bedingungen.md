# Luftbild und Schutzgebiete im Ausland: Stand der Bedingungen (23.12.2026)

Auftrag des Auftraggebers vom 23.12.2026: Nachbarländer (DE, AT, FR, IT, LI), zuerst nur die Bedingungen lesen. **Gelesen wurden nur Suchergebnisse und Beschreibungen;
kein Dienst wurde aufgerufen, nichts geladen.** Die Angaben stammen aus Suchtreffern (teils Dritt-Seiten wie OSM-Wiki und Mailinglisten) und sind **nicht**
an den Originaltexten der Anbieter geprüft. Vor einer Einbindung muss jede Bedingung auf der Seite des Anbieters gelesen werden.

## Luftbild

| Gebiet | Kandidat | Was die Treffer sagen | Eignung |
|---|---|---|---|
| Frankreich | IGN BD ORTHO (Géoportail, WMTS) | Seit 1.1.2021 unter **Licence Ouverte 2.0** (Etalab); die Bedingungen der Webdienste (geoservices.ign.fr) sind nicht gelesen | **Aussichtsreich** |
| Deutschland | Länder-DOP (Bayern, Baden-Württemberg an der Grenze) | Je Bundesland verschieden: Bayern CC BY 4.0 (INSPIRE-Metadaten), Rheinland-Pfalz dl-de/by-2-0, NRW dl-de/zero-2.0; Baden-Württemberg **nicht gefunden** | Möglich, je Land einzeln zu klären |
| Österreich | BEV Orthofoto (WMS), basemap.at | BEV verweist auf Standardentgelte und Anmeldung; für basemap.at wurde nichts gefunden; geoimage.at nur nichtkommerziell | **Offen bis ungünstig** |
| Italien | AGEA-Orthofotos, regionale Dienste | Lizenz für Behörden und Regionen, nicht offen; einzelne Dienste verbieten Weitergabe oder kommerzielle Nutzung | **Ungünstig** |
| Liechtenstein | – | nichts gefunden | offen |
| Europa | EOX Sentinel-2 cloudless | 10 m, kein Luftbild; 2016 CC BY 4.0, ab 2018 CC BY-NC-SA 4.0 (kommerziell nur mit Lizenz) | Nur nichtkommerziell |

## Schutzgebiete

| Kandidat | Was die Treffer sagen | Eignung |
|---|---|---|
| EEA Natura 2000 (WMS `bio.discomap.eea.europa.eu`, EU-weit) | Ausdrückliche Lizenz für den Dienst nicht gefunden; Hinweis, dass keine EU-Billigung suggeriert werden darf | **Aussichtsreich**, Lizenz auf der EEA-Seite zu klären |
| BfN (Deutschland, `geodienste.bfn.de`) | Dienste vorhanden, Lizenz in den Metadaten nicht gefunden | offen |
| WDPA / Protected Planet (weltweit) | Kommerzielle Nutzung nur mit schriftlicher Erlaubnis von UNEP-WCMC, keine Weitergabe, Zugang mit Schlüssel | **Ungeeignet**, falls das Programm kommerziell wird |
| Österreich, Frankreich (INPN), Italien, Liechtenstein | nicht untersucht | offen |

## Folgerung

- Das Programm soll voraussichtlich auch kommerziell nutzbar sein (offene Punkte «Open-Meteo-Abonnement bei kommerzieller Nutzung», Release-Prüfungen). Dienste mit
  Nichtkommerziell-Klausel (EOX ab 2018, WDPA, geoimage.at) fallen deshalb aus.
- Am klarsten sind **Frankreich (Luftbild, offene Lizenz)** und **Natura 2000 über die EEA (Schutzgebiete, EU-weit)**; beides setzt voraus, dass die Bedingungen der Dienste
  auf den Seiten der Anbieter bestätigt werden.
- Deutschland ist je Bundesland zu klären, Österreich und Italien sind für das Luftbild kaum offen, Liechtenstein ist unbekannt.
- Neue Anbieter erfordern Ihre Freigabe je Host; ein Dienst wird erst nach der Freigabe aufgerufen.

## Nachlese auf den Seiten der Anbieter (23.12.2026, nur gelesen, nichts geladen)

**Frankreich, IGN / cartes.gouv.fr** (die alten Adressen von geoservices.ign.fr leiten auf cartes.gouv.fr um; gelesen: die Nutzungsbedingungen, Fassung vom 15.10.2024):
- Die Lizenz steht je Datensatz in den Metadaten des Datensatzes; ohne Angabe gilt die Licence Ouverte (Etalab). **Dass BD ORTHO unter Licence Ouverte 2.0 steht, ist auf den gelesenen Seiten nicht bestätigt.**
- Die Bedingungen unterscheiden «öffentliche» Endpunkte (ohne Zugriffskontrolle, für freie Daten) und private (mit Schlüssel). Welcher Typ für das Orthophoto gilt, steht dort nicht. Ein Konto ist kostenlos.
- Mengengrenzen: für WMTS in der Tabelle «nicht begrenzt» (Zuordnung in der Tabelle nicht ganz eindeutig); Zwischenspeichern und Offline-Nutzung sind nicht geregelt.
- **Nicht gefunden:** Host und Ebenenname des WMTS, Wortlaut der Quellenangabe, kommerzielle Nutzung ausdrücklich. Der Katalog unter cartes.gouv.fr (Datensatz BD ORTHO) wäre die nächste Stelle.

**EEA, Natura 2000** (gelesen: Katalogeintrag, Rechtshinweis der EEA; der Katalog auf sdi.eea.europa.eu war nicht erreichbar, HTTP 503):
- Dienst: WMS «Protected sites» unter `bio.discomap.eea.europa.eu/arcgis/services/ProtectedSites/Natura2000Sites/MapServer/WMSServer`; ein Abfragedienst pro Klick ist nicht genannt, GetFeatureInfo nicht geprüft.
- Der Rechtshinweis der EEA: Material der EEA darf auch kommerziell ohne Erlaubnis weiterverwendet werden, wenn die EEA als Quelle genannt wird (CC BY). **Das gilt für EEA-Material; die Natura-2000-Daten nennen die Europäische Kommission als Organisation, eine eigene Lizenz steht nicht auf der Seite.** Ausnahmen für einzelne Daten sind vorgesehen.
- Zwischenspeichern: nicht geregelt.

**Folgerung:** Keine der beiden Quellen ist nach dem Lesen der Seiten freigegeben. Offen bleibt die Lizenz je Datensatz (Frankreich) und die Lizenz der Natura-2000-Grenzen
(EEA oder Kommission). Beides lässt sich nur beim Anbieter bestätigen, etwa über die Metadaten im Katalog oder eine Anfrage.

## Katalog gelesen (23.12.2026, nur gelesen, nichts geladen)

**Frankreich, BD ORTHO:** Auf data.gouv.fr (Produzent IGN, Stand 19.11.2026) steht als Lizenz «Licence Ouverte / Open Licence version 2.0». Damit ist die Lizenz des **Datensatzes**
belegt. **Nicht belegt:** ob der WMTS ohne Schlüssel läuft, Host und Ebenenname, Wortlaut der Quellenangabe, kommerzielle Nutzung und Zwischenspeichern. Die Katalogseiten von
cartes.gouv.fr laden ihren Inhalt per JavaScript und waren nicht lesbar; die Produktseite geoservices.ign.fr/bdortho wurde nicht gelesen.

**EEA, Natura 2000:** Der Eintrag auf der EEA-Datenseite (Stand 25.9.2026) nennt nur den WMS (GetCapabilities). **Keine** Angabe zu Lizenz, Nutzungsbeschränkung, Quellenangabe, Zwischenspeichern
oder GetFeatureInfo. Der Katalog sdi.eea.europa.eu gab 503, die Seite der EU-Kommission wurde nicht gelesen. Nächste Quellen: EEA-Datenpolitik und Metadaten-Factsheet.

## Entscheid des Auftraggebers (23.12.2026)

Natura 2000 (EEA) darf **privat** verwendet werden. Eine Lizenz für kommerzielle Nutzung ist damit nicht geklärt; sie bleibt als Bedingung für eine spätere Weitergabe des Programms offen
(Register: Hinweis «nur private Nutzung», Status bis dahin nicht «cleared» für die Auslieferung).

## Abruf versucht (23.12.2026, Host vom Auftraggeber freigegeben)

Zwei Abrufe der Dienstbeschreibung (GetCapabilities) von `bio.discomap.eea.europa.eu` ergaben **HTTP 403 Forbidden** (Azure Application Gateway), einmal mit einem Entwicklungs-Namen, einmal mit der Standardkennung
von curl. Der Dienst verweigert damit automatisierte Abrufe von hier. Es wurde nichts umgangen. Ohne Dienstbeschreibung sind Ebenennamen, Koordinatensysteme und die Eignung als Kartenebene unbekannt.
