/**
 * @photoplanner/contracts – versionierte, validierbare Datenverträge (P0).
 * Führende Definition der externen JSON-Verträge; JSON-Schemas werden daraus erzeugt.
 */
export * from "./common.ts";
export * from "./observer.ts";
export * from "./target.ts";
export * from "./camera-rig.ts";
export * from "./equipment.ts";
export * from "./photo-calc.ts";
export * from "./scenario.ts";
export * from "./search-query.ts";
export * from "./search-job.ts";
export * from "./calculation-result.ts";
export * from "./data-package.ts";
export * from "./provider-credential.ts";
export * from "./session.ts";
export * from "./project.ts";
export * from "./migrations.ts";

import { CalculationResult } from "./calculation-result.ts";
import { CameraRig } from "./camera-rig.ts";
import { DataPackage } from "./data-package.ts";
import { EquipmentLibrary, EquipmentProfile } from "./equipment.ts";
import { Observer } from "./observer.ts";
import { PhotoCalcSettings } from "./photo-calc.ts";
import { Project } from "./project.ts";
import { ChecklistTemplate, CorrectionProfile } from "./session.ts";
import { ProviderCredential } from "./provider-credential.ts";
import { Scenario } from "./scenario.ts";
import { SearchJob } from "./search-job.ts";
import { SearchQuery } from "./search-query.ts";
import { Target } from "./target.ts";

/** Alle Verträge nach Name – Grundlage für Schema-Export und Fixture-Tests. */
export const CONTRACTS = {
  Project,
  Scenario,
  Observer,
  Target,
  CameraRig,
  EquipmentProfile,
  EquipmentLibrary,
  PhotoCalcSettings,
  SearchJob,
  SearchQuery,
  CalculationResult,
  DataPackage,
  ProviderCredential,
  ChecklistTemplate,
  CorrectionProfile,
} as const;
export type ContractName = keyof typeof CONTRACTS;
