/**
 * Zugangsreferenz für externe Anbieter – Vertrag `ProviderCredential` v1 (EXT-001, SEC-001).
 *
 * Enthält **nie** den Schlüssel selbst, nur einen Verweis auf den Eintrag im
 * Betriebssystem-Schlüsselbund. Durch `strictObject` werden Felder wie `apiKey` abgewiesen.
 */
import { z } from "zod";

export const PROVIDER_CREDENTIAL_SCHEMA_VERSION = 1 as const;

export const ProviderCredential = z.strictObject({
  schemaVersion: z.literal(PROVIDER_CREDENTIAL_SCHEMA_VERSION),
  providerId: z.string().regex(/^[a-z0-9][a-z0-9.-]{1,63}$/),
  /** Verweis der Form `keychain:<dienst>/<konto>`. */
  keychainReference: z.string().regex(/^keychain:[a-z0-9.-]+\/[a-zA-Z0-9._-]+$/),
  quotaPolicy: z.strictObject({
    maxRequestsPerDay: z.number().int().positive().nullable(),
    warnAtFraction: z.number().gt(0).max(1),
    /** Ohne ausdrückliche Freigabe werden keine Koordinaten übertragen (SEC-001). */
    allowLocationTransfer: z.boolean(),
  }),
});
export type ProviderCredential = z.infer<typeof ProviderCredential>;
