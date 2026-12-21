/** Sicherung und Sync (PRJ-003, P4 Etappe 8): Texte der Oberfläche; gerechnet wird im Kern. */
import type { ConflictChoice, ConflictInfo, ConflictKind, RestoreReport, SyncReport } from "./api.ts";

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

/** Mögliche Entscheide je Art des Konflikts, mit Beschriftung. */
export function conflictChoices(kind: ConflictKind): { choice: ConflictChoice; label: string; hint: string }[] {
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
  add(r.tombstoned.length, "als gelöscht im Ordner vermerkt");
  add(r.unchanged, "unverändert");
  add(r.conflicts.length, r.conflicts.length === 1 ? "Konflikt (nichts überschrieben)" : "Konflikte (nichts überschrieben)");
  return parts.length === 0 ? "Keine Projekte abzugleichen." : `Abgleich: ${parts.join(", ")}.`;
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
  const side = (title: string | null, at: string | null) => (title ? `«${title}», geändert ${stamp(at)}` : "gelöscht");
  return `Hier: ${side(c.localTitle, c.localUpdatedAt)} · Sync-Ordner: ${side(c.remoteTitle, c.remoteUpdatedAt)}`;
}
