# Architecture Decision Records – Register

Status: **Akzeptiert** = gilt für die Umsetzung; **Vorgeschlagen** = Empfehlung, Freigabe durch den
Auftraggeber ausstehend; **Offen** = Entscheidung steht aus (Gate laut Entwicklungskonzept).

Technische ADRs aus P0 sind für die P0-Umsetzung akzeptiert, stehen aber unter dem Vorbehalt der
fachlichen und technischen Freigabe durch den Auftraggeber (Masterprompt §3, Rangfolge).

| ADR | Titel | Status | Gate / Entscheid vor |
|---|---|---|---|
| [0001](0001-modularer-monolith-monorepo.md) | Modularer Monolith und Monorepo-Struktur | Akzeptiert (P0) | – |
| [0002](0002-rust-kern-typescript-vertraege.md) | Rust-Rechenkern, TypeScript-Verträge, npm-Workspaces | Akzeptiert (P0) | – |
| [0003](0003-zeitbasis.md) | Zeitbasis: UTC, Zeitzonen, Zeitskalen | Akzeptiert (P0) | – |
| [0004](0004-koordinatenbasis-lv95.md) | Koordinatenbasis und LV95-Transformation | Akzeptiert (P0) | Gate B (Verifikation) |
| [0005](0005-datenvertraege.md) | Datenverträge: Zod führend, JSON Schema, gemeinsame Fixtures | Akzeptiert (P0) | – |
| [0006](0006-toolchain-ci.md) | Toolchain-Pinning und CI | Akzeptiert (P0) | – |
| [0007](0007-astronomiebibliothek.md) | Astronomiebibliothek: sofars (IAU SOFA), Port für DE440 | Akzeptiert (Gate B Astronomie) | – |
| ADR-01 (Konzept) | Desktop-/Mobile-Shell (Tauri 2 oder Alternative) | Offen | Gate A, vor P1 |
| ADR-02 (Konzept) | Astronomiebibliothek, Ephemeriden, Zeitskalen-Präzision | **Entschieden → [ADR-0007](0007-astronomiebibliothek.md)** | Gate B |
| ADR-03 (Konzept) | CesiumJS vs. Three.js, Offline-Terrain | Offen | Gate C, vor P1 |
| ADR-04 (Konzept) | DEM-/Kartenanbieter, Caching- und Weitergaberechte | Offen | Gate D, vor P1 |
| ADR-05 (Konzept) | Numerische Toleranzmatrix, Referenzhardware | Offen – Entwurf in [toleranzmatrix.md](../toleranzmatrix.md) | vor P1 |
| ADR-06 (Konzept) | Sync-Protokoll und Konfliktstrategie | Offen | vor P4 |
| ADR-07 (Konzept) | Mobile AR-Bridge | Offen | vor P5 |
| ADR-08 (Konzept) | Lokales KI-Modell / Online-Provider | Offen | vor P5 |

## ADR-02 Kandidaten (historisch)

Entschieden in [ADR-0007](0007-astronomiebibliothek.md). Ursprüngliche Kandidatenliste: Zu prüfen im Gate B mit mindestens 20 unabhängigen Sonne-/Mond-Referenzfällen:

- **IAU SOFA / ERFA** (Referenzimplementierung der IAU-Standards für Präzession, Nutation, Zeitskalen) –
  Einbindung aus Rust über C-Bindings oder Portierung; Lizenzen von SOFA und ERFA unterscheiden sich.
- **JPL-Ephemeriden (DE440/DE441)** über einen SPICE-Kernel-Leser; in Rust z. B. die Bibliothek ANISE.
  Höchste Genauigkeit, aber grosse Datendateien und eigene Lizenz-/Versionsfragen.
- **Astronomy Engine** (MIT, C/JS/Python u. a.) – kompakt und offline, Genauigkeit laut Projekt im
  Bogenminutenbereich; für Mond-hinter-Gipfel bei 600 mm ggf. nicht ausreichend.

Alle Angaben zu Versionen, APIs und Lizenzen sind vor der Entscheidung an den offiziellen Quellen zu
verifizieren (Masterprompt §5). Der Rust-Kern ist so geschnitten, dass die Bibliothek hinter einem
Adapter im künftigen Crate `crates/astro` liegt.
