# ADR-0002: Rust-Rechenkern, TypeScript-Verträge, npm-Workspaces

- Status: Akzeptiert (P0); vom Auftraggeber am 2026-12-14 bestätigt (Rust installieren statt TS-Kern)
- Bezug: Masterprompt §5, Konzept §4 (Gate B)

## Kontext
Der Masterprompt erlaubt eine andere, sinnvollere Engine. Geprüft wurden:

| Option | Bewertung |
|---|---|
| Rechenkern in Rust | deterministisch, schnell (Rückwärtssuche, DEM), plattformübergreifend inkl. Mobile; Tauri benötigt Rust ohnehin. Mehr Aufwand bei der Einrichtung. |
| Rechenkern in TypeScript | sofort lauffähig, eine Sprache. Aber: Rechenlast der Suche (NFR-03/04), schwächere numerische Typisierung, ein späterer Umstieg wäre eine Neuimplementierung. |
| Rechenkern in C++ | grösste Auswahl an Geo-/Astro-Bibliotheken (PROJ, GDAL, SOFA nativ), aber höheres Sicherheits- und Wartungsrisiko. |

## Entscheidung
- **Rust** für alle fachlichen Berechnungen (`crates/*`), ohne `unsafe` (`unsafe_code = "forbid"`).
- **TypeScript + Zod** für externe JSON-Verträge, später UI (`packages/*`).
- **npm-Workspaces** statt pnpm: npm ist mit Node vorhanden, keine Zusatzinstallation nötig.
  `package-lock.json` wird versioniert.
- Native C-Bibliotheken (PROJ, GDAL) werden erst eingebunden, wenn ein Anwendungsfall sie erfordert
  (frühestens P1 für DEM/GeoTIFF), da sie den plattformübergreifenden Build erschweren.

## Konsequenzen
Entwicklungsrechner brauchen rustup und unter Windows die MSVC Build Tools.
