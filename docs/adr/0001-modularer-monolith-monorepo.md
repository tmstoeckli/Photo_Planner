# ADR-0001: Modularer Monolith und Monorepo-Struktur

- Status: Akzeptiert (P0)
- Datum: 2026-12-14
- Bezug: Masterprompt §4, Entwicklungskonzept §3/§3.2

## Kontext
Das Konzept schlägt einen modularen Monolithen mit Ports/Adaptern und eine Monorepo-Struktur vor
(`apps/`, `packages/`, `crates/`, `tests/reference`, `docs/adr`).

## Entscheidung
- Ein Repository, Cargo-Workspace (Rust) und npm-Workspaces (TypeScript) an der Wurzel.
- In P0 werden **nur die Module angelegt, die Code enthalten**: `crates/core` und `packages/contracts`.
  Die übrigen Module aus dem Konzept werden erst mit ihrem ersten Code angelegt (keine leeren
  Platzhalter-Crates, Masterprompt §15 Schritt 3).
- Abhängigkeitsrichtung: `core` hängt von nichts Projektinternem ab. Künftige Crates
  (`astro`, `geo`, `photo`, `search`, `storage`) hängen von `core` ab, nie umgekehrt. Renderer/UI
  erhalten nur fertig berechnete Ergebnisse (read-only DTOs).

Geplante Struktur (Konzept §3.2):

| Pfad | Ab Phase |
|---|---|
| `crates/core` | P0 ✔ |
| `packages/contracts` | P0 ✔ |
| `tests/reference`, `tests/contracts` | P0 ✔ |
| `crates/astro` | Gate B ✔ (ADR-0007) |
| `crates/geo`, `crates/photo`, `crates/storage` | P1 |
| `apps/desktop`, `packages/ui` | P1 (nach Gate A) |
| `crates/search` | P2 |
| `apps/mobile` | nach Gate A / ADR-07 |

## Konsequenzen
Neue Module werden als Workspace-Mitglied ergänzt; die CI erfasst sie automatisch über `--workspace`.
