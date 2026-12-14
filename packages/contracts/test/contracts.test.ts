import { describe, expect, it } from "vitest";
import {
  CalculationResult,
  CameraRig,
  migrateProject,
  MigrationError,
  ProviderCredential,
  UtcTimestamp,
} from "../src/index.ts";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const fixture = (rel: string): unknown =>
  JSON.parse(
    readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "tests", "contracts", rel), "utf8"),
  );

describe("Zeitstempel", () => {
  it("akzeptiert nur UTC mit Z", () => {
    expect(UtcTimestamp.safeParse("2026-10-25T01:30:00Z").success).toBe(true);
    expect(UtcTimestamp.safeParse("2026-10-25T01:30:00.125Z").success).toBe(true);
    expect(UtcTimestamp.safeParse("2026-10-25T02:30:00+01:00").success).toBe(false);
    expect(UtcTimestamp.safeParse("2026-10-25T02:30:00").success).toBe(false);
  });
});

describe("Sicherheit (EXT-001/SEC-001)", () => {
  it("ProviderCredential weist eingebettete Schlüssel ab", () => {
    const base = {
      schemaVersion: 1,
      providerId: "meteo.example",
      keychainReference: "keychain:photoplanner/meteo.example",
      quotaPolicy: { maxRequestsPerDay: 1000, warnAtFraction: 0.8, allowLocationTransfer: false },
    };
    expect(ProviderCredential.safeParse(base).success).toBe(true);
    expect(ProviderCredential.safeParse({ ...base, apiKey: "geheim" }).success).toBe(false);
    expect(ProviderCredential.safeParse({ ...base, keychainReference: "sk-live-123" }).success).toBe(false);
  });
});

describe("CameraRig", () => {
  it("verlangt customCropFactor genau bei CUSTOM", () => {
    const rig = {
      schemaVersion: 1,
      id: "8a6e0b3e-2f43-4b8e-9d1c-0c9f2a7b5e10",
      label: "Vollformat + 600 mm",
      sensorWidthMm: 36,
      sensorHeightMm: 24,
      focalLengthMm: 600,
      cropMode: "FULL_SENSOR",
      orientation: "LANDSCAPE",
      rollDeg: 0,
      distortionProfileId: null,
    };
    expect(CameraRig.safeParse(rig).success).toBe(true);
    expect(CameraRig.safeParse({ ...rig, customCropFactor: 1.5 }).success).toBe(false);
    expect(CameraRig.safeParse({ ...rig, cropMode: "CUSTOM" }).success).toBe(false);
    expect(CameraRig.safeParse({ ...rig, cropMode: "CUSTOM", customCropFactor: 1.5 }).success).toBe(true);
  });
});

describe("CalculationResult", () => {
  it("verlangt Unsicherheit und konsistente Angaben", () => {
    const ok = fixture("valid/calculation-result.v1.json") as Record<string, unknown>;
    expect(CalculationResult.safeParse(ok).success).toBe(true);
    const unknownWithMagnitude = { ...ok, uncertainty: { status: "unknown", magnitude: 1, unit: "m", note: "x" } };
    expect(CalculationResult.safeParse(unknownWithMagnitude).success).toBe(false);
    const { value: _omit, ...withoutValue } = ok;
    expect(CalculationResult.safeParse(withoutValue).success).toBe(false);
  });
});

describe("Projekt-Migration", () => {
  it("v1 bleibt v1 und wird validiert (Roundtrip)", () => {
    const doc = fixture("valid/project.v1.json");
    const migrated = migrateProject(doc);
    expect(migrated).toEqual(doc);
    expect(migrateProject(JSON.parse(JSON.stringify(migrated)))).toEqual(migrated);
  });

  it("neuere Version wird abgewiesen", () => {
    const doc = { ...(fixture("valid/project.v1.json") as object), schemaVersion: 2 };
    expect(() => migrateProject(doc)).toThrowError(MigrationError);
    try {
      migrateProject(doc);
    } catch (e) {
      expect((e as MigrationError).code).toBe("E_UNSUPPORTED_SCHEMA_VERSION");
    }
  });

  it("Unsinn wird abgewiesen", () => {
    expect(() => migrateProject(null)).toThrowError(MigrationError);
    expect(() => migrateProject({ schemaVersion: "1" })).toThrowError(MigrationError);
  });
});
