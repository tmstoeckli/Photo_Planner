# ADR-0005: Datenverträge – Zod führend, JSON Schema, gemeinsame Fixtures

- Status: Akzeptiert (P0)
- Bezug: Masterprompt §11, Konzept §5/§5.2

## Entscheidung
1. **Führend** sind die Zod-Schemas in `packages/contracts/src`. Aus ihnen werden JSON-Schemas
   (Draft 2020-12) nach `packages/contracts/schemas` erzeugt und versioniert; die CI bricht ab, wenn
   sie veraltet sind (`npm run schemas:check`).
2. **Der Rust-Kern** spiegelt nur die Verträge, die er selbst liest oder schreibt (in P0: `Observer`,
   `CalculationResult`). Drift-Schutz: Beide Seiten prüfen dieselben Dateien in `tests/contracts/`.
3. **Konventionen:** UUIDs, UTC-Zeitstempel mit `Z`, strikte Objekte (unbekannte Felder → Fehler),
   Winkel an Schnittstellen in Grad mit Suffix `Deg`, Längen mit `M`/`Mm`. Intern rechnet Rust in Radiant.
4. **Versionierung:** Jedes Objekt trägt `schemaVersion` (in P0 überall 1). Projekte durchlaufen
   `migrateProject`; neuere Versionen werden mit `E_UNSUPPORTED_SCHEMA_VERSION` abgewiesen.
5. **Sicherheit:** `ProviderCredential` enthält nur einen Schlüsselbund-Verweis (`keychain:…`); Felder
   wie `apiKey` sind durch strikte Objekte ausgeschlossen (EXT-001).

## Konsequenzen
Referenzprüfungen über mehrere Objekte (z. B. Szenario → Observer) existieren nur in Zod, nicht im
JSON-Schema. Externe Werkzeuge, die nur JSON Schema nutzen, prüfen diese Regeln nicht.
