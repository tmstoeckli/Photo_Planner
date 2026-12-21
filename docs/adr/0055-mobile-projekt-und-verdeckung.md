# ADR-0055: Projekte vom Desktop und Verdeckung durch Gebäude und Bäume auf dem Telefon (VIS-006)

Status: **Akzeptiert** (Handtest und Freigabe 2026-12-21)

Bezug: VIS-006, TER-004; [ADR-0043](0043-mobile-ar-android.md) (Mobile AR), [ADR-0022](0022-gebaeude-vegetation.md) (Hindernisse). Weg und Umfang vom
Auftraggeber gewählt (2026-12-21): **Datei vom Desktop**; aus dem Projekt **Standorte und Ziele**.

## Entscheidung

1. Der Desktop schreibt eine Datei `*.ppmobile.json` (Format `photoplanner-mobile` v1, Modul `pp-mobile::project`): je Standort Kamerahöhe und
   Umriss von Gebäuden und Bäumen (alle 0,5°, je Schritt der höchste Wert), dazu die Ziele mit Höhe aus dem Höhenmodell.
2. Die App liest sie über die Dateiauswahl des Systems (keine neue Berechtigung, kein Netz) und behält eine Kopie; immer genau ein Projekt.
3. Ziele erscheinen als Marken «◎ Name» vom jetzigen Standort aus, mit Richtung, Entfernung und «verdeckt».
4. Der Umriss und die Kamerahöhe eines Standorts gelten nur, wenn man höchstens 30 m davon entfernt ist (bei ungenauer Ortung bis zur gemeldeten
   Genauigkeit, nie über 60 m).

5. Dafür hat die JNI-Hülle eine vierte native Methode (`project`), mit derselben eng begrenzten `unsafe`-Öffnung wie die drei bisherigen; der
   Sicherheitstest `security_surface` zählt entsprechend vier.

## Verworfen

Übertragung im WLAN (Netzwerkdienst auf dem Desktop) und eigenes Laden von Gebäudedaten auf dem Telefon (neue Anbieter, grosse Downloads).

## Grenzen

- Verdeckung nur an den mitgegebenen Standorten und nur so vollständig wie die Offline-Pakete des Desktops (ohne Vegetationspaket keine Bäume).
- Schon wenige Meter neben dem Standort sieht der Umriss naher Gebäude anders aus.
- Ein Ziel liegt auf Geländehöhe; ist es selbst ein Gebäude oder Turm, kann seine Marke als verdeckt erscheinen.
- Änderungen am Projekt brauchen einen neuen Export.
