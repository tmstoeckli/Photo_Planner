/** Sicherung und Sync (PRJ-003, P4 Etappe 8): Texte der Oberfläche; gerechnet wird im Kern. */
import type { AutoSyncOutcome, ConflictChoice, ConflictInfo, ConflictKind, RestoreReport, SyncReport } from "./api.ts";

/** Datum und Uhrzeit (UTC) lesbar, «2026-12-18T10:05:00Z» → «18.12.2026 10:05 UTC». */
export function stamp(iso: string | null | undefined): string {
  if (!iso || iso.length < 16) return "–";
  const [d = "", t = ""] = iso.split("T");
  return `${d.split("-").reverse().join(".")} ${t.slice(0, 5)} UTC`;
}

export const CONFLICT_TEXT: Record<ConflictKind, string> = {
  BOTH_CHANGED: "Auf beiden Seiten geändert",
  DELETED_REMOTE_CHANGED_LOCAL: "Im Sync-Ordner gelöscht, hier geändert",
  DELETED_LOCAL_CHANGED_REMOTE: "Hier gelöscht, im Sync-Ordner geändert",
};

type ChoiceText = { choice: ConflictChoice; label: string; hint: string };

/** Schlüssel eines Konflikts in der Sammlung (`ort:<id>`); Projekt-IDs haben keinen Doppelpunkt. */
export const isLibraryConflict = (id: string) => id.includes(":");

/** Mögliche Entscheide je Art des Konflikts, mit Beschriftung. */
export function conflictChoices(kind: ConflictKind, id = ""): ChoiceText[] {
  const choices = projectChoices(kind);
  if (!isLibraryConflict(id)) return choices;
  // Einträge der Sammlung haben weder Versionen noch Papierkorb.
  return choices.map((c) => ({ ...c, hint: LIBRARY_HINTS[kind][c.choice] ?? c.hint }));
}

const LIBRARY_HINTS: Record<ConflictKind, Partial<Record<ConflictChoice, string>>> = {
  BOTH_CHANGED: {
    LOCAL: "Die Fassung aus dem Sync-Ordner wird verworfen.",
    REMOTE: "Meine Fassung wird verworfen.",
    BOTH: "Die Fassung aus dem Ordner kommt als «Konfliktkopie» daneben.",
  },
  DELETED_REMOTE_CHANGED_LOCAL: { LOCAL: "Der Eintrag kommt in den Sync-Ordner zurück.", REMOTE: "Der Eintrag wird gelöscht." },
  DELETED_LOCAL_CHANGED_REMOTE: {
    REMOTE: "Die geänderte Fassung aus dem Sync-Ordner kommt zurück.",
    LOCAL: "Die Fassung aus dem Ordner wird verworfen.",
  },
};

function projectChoices(kind: ConflictKind): ChoiceText[] {
  switch (kind) {
    case "BOTH_CHANGED":
      return [
        { choice: "LOCAL", label: "Meine Fassung", hint: "Die Fassung aus dem Sync-Ordner bleibt als Version erhalten." },
        { choice: "REMOTE", label: "Fassung aus dem Ordner", hint: "Meine Fassung bleibt als Version erhalten." },
        { choice: "BOTH", label: "Beide behalten", hint: "Die Fassung aus dem Ordner kommt als «Konfliktkopie» daneben." },
      ];
    case "DELETED_REMOTE_CHANGED_LOCAL":
      return [
        { choice: "LOCAL", label: "Behalten", hint: "Das Projekt kommt in den Sync-Ordner zurück." },
        { choice: "REMOTE", label: "Löschen", hint: "Das Projekt kommt in den Papierkorb." },
      ];
    case "DELETED_LOCAL_CHANGED_REMOTE":
      return [
        { choice: "REMOTE", label: "Wiederherstellen", hint: "Die geänderte Fassung aus dem Sync-Ordner kommt zurück." },
        { choice: "LOCAL", label: "Gelöscht lassen", hint: "Die Fassung aus dem Ordner bleibt als Version erhalten." },
      ];
  }
}

/** Zusammenfassung eines Abgleichs in einem Satz. */
export function syncSummary(r: SyncReport): string {
  const parts: string[] = [];
  const add = (n: number, text: string) => {
    if (n > 0) parts.push(`${n} ${text}`);
  };
  add(r.pushed.length, "in den Ordner geschrieben");
  add(r.pulled.length, "aus dem Ordner übernommen");
  add(r.trashed.length, "wegen Löschung im Ordner in den Papierkorb gelegt");
  add(r.removed.length, "wegen Löschung im Ordner hier gelöscht");
  add(r.tombstoned.length, "als gelöscht im Ordner vermerkt");
  add(r.unchanged, "unverändert");
  add(r.conflicts.length, r.conflicts.length === 1 ? "Konflikt (nichts überschrieben)" : "Konflikte (nichts überschrieben)");
  return parts.length === 0 ? "Nichts abzugleichen." : `Abgleich: ${parts.join(", ")}.`;
}

/** Zeile zum letzten Lauf im Hintergrund. */
export function autoSummary(o: AutoSyncOutcome): string {
  const at = stamp(o.at);
  if (o.report) return `Zuletzt im Hintergrund abgeglichen (${at}): ${syncSummary(o.report)}`;
  return o.errorCode === "E_SYNC_LOCKED"
    ? `Hintergrund-Abgleich (${at}) wartet: Die Passphrase des verschlüsselten Ordners fehlt auf diesem Gerät.`
    : `Hintergrund-Abgleich (${at}) fehlgeschlagen: ${o.error ?? "unbekannter Fehler"}`;
}

/** Ob die Passphrase für einen neuen verschlüsselten Ordner brauchbar ist (mindestens 12 Zeichen, zweimal gleich). */
export function passphraseProblem(first: string, second: string): string | null {
  if ([...first].length < 12) return "Die Passphrase braucht mindestens 12 Zeichen (ein ganzer Satz ist am besten).";
  if (first !== second) return "Die beiden Eingaben stimmen nicht überein.";
  return null;
}

/** Ob die Angaben für einen Schlüsselwechsel brauchbar sind (alte Passphrase, neue mit mindestens 12 Zeichen, zweimal gleich, anders). */
export function changePassphraseProblem(old: string, next: string, repeat: string): string | null {
  if (old.length === 0) return "Bitte die alte Passphrase eingeben.";
  const problem = passphraseProblem(next, repeat);
  if (problem) return problem.replace("Die Passphrase", "Die neue Passphrase");
  if (next === old) return "Die neue Passphrase muss sich von der alten unterscheiden.";
  return null;
}

const FIELD_NAMES: Record<string, string> = {
  label: "Name",
  name: "Name",
  note: "Notiz",
  point: "Ort",
  points: "Punkte",
  items: "Punkte der Liste",
  kind: "Art",
  projectId: "Projekt",
  clockOffsetS: "Uhrversatz",
  compassOffsetDeg: "Kompassversatz",
  magneticToTrue: "Missweisung",
};

/** «Geändert: Name, Notiz» aus den Feldnamen einer Version; leer, wenn nichts bekannt ist. */
export function changedText(fields: readonly string[]): string {
  if (fields.length === 0) return "";
  const names = [...new Set(fields.map((f) => FIELD_NAMES[f] ?? f))];
  return `Geändert: ${names.join(", ")}`;
}

/** Zusammenfassung einer Wiederherstellung aus einer Sicherung. */
export function restoreSummary(r: RestoreReport): string {
  const parts = [`${r.projects} Projekte übernommen`];
  if (r.replaced > 0) parts.push(`${r.replaced} geänderte Fassungen als Version erhalten`);
  if (r.movedToTrash > 0) parts.push(`${r.movedToTrash} neuere Projekte in den Papierkorb gelegt`);
  if (r.libraryAdded > 0) parts.push(`${r.libraryAdded} fehlende Profile/Vorlagen/Orte ergänzt`);
  return `Wiederhergestellt: ${parts.join(", ")}.`;
}

/** Titel beider Seiten eines Konflikts: «hier: A (…) · Ordner: B (…)». */
export function conflictSides(c: ConflictInfo): string {
  const side = (title: string | null, at: string | null) => (title ? `«${title}»${at ? `, geändert ${stamp(at)}` : ""}` : "gelöscht");
  return `Hier: ${side(c.localTitle, c.localUpdatedAt)} · Sync-Ordner: ${side(c.remoteTitle, c.remoteUpdatedAt)}`;
}
