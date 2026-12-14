/**
 * Schema-Migrationen für Projektdokumente (Masterprompt §11).
 *
 * Jede künftige Schemaversion n erhält eine Funktion `n-1 → n`. Unbekannte (neuere)
 * Versionen werden abgewiesen, statt sie still zu interpretieren.
 */
import { Project, PROJECT_SCHEMA_VERSION } from "./project.ts";

type Migration = (doc: Record<string, unknown>) => Record<string, unknown>;

/** Registrierte Migrationen: Schlüssel = Zielversion. In v1 noch leer. */
const MIGRATIONS: Readonly<Record<number, Migration>> = {};

export class MigrationError extends Error {
  readonly code: "E_UNSUPPORTED_SCHEMA_VERSION" | "E_INVALID_CONTRACT";
  constructor(code: MigrationError["code"], message: string) {
    super(message);
    this.code = code;
  }
}

/** Hebt ein Projektdokument auf die aktuelle Version an und validiert es. */
export function migrateProject(input: unknown): Project {
  if (typeof input !== "object" || input === null || Array.isArray(input)) {
    throw new MigrationError("E_INVALID_CONTRACT", "Projektdokument muss ein JSON-Objekt sein");
  }
  let doc = input as Record<string, unknown>;
  const version = doc["schemaVersion"];
  if (typeof version !== "number" || !Number.isInteger(version) || version < 1) {
    throw new MigrationError("E_INVALID_CONTRACT", "schemaVersion fehlt oder ist ungültig");
  }
  if (version > PROJECT_SCHEMA_VERSION) {
    throw new MigrationError(
      "E_UNSUPPORTED_SCHEMA_VERSION",
      `Projekt hat Schemaversion ${version}; diese Programmversion unterstützt bis ${PROJECT_SCHEMA_VERSION}`,
    );
  }
  for (let target = version + 1; target <= PROJECT_SCHEMA_VERSION; target++) {
    const step = MIGRATIONS[target];
    if (!step) throw new MigrationError("E_UNSUPPORTED_SCHEMA_VERSION", `Keine Migration nach v${target}`);
    doc = { ...step(doc), schemaVersion: target };
  }
  const parsed = Project.safeParse(doc);
  if (!parsed.success) {
    throw new MigrationError("E_INVALID_CONTRACT", parsed.error.message);
  }
  return parsed.data;
}
