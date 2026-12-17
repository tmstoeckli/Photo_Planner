/**
 * Varianten des Projekts: Liste und Vergleich, aktiv setzen, duplizieren, umbenennen, löschen
 * (PRJ-001 Variantenvergleich, P3 Etappe 6).
 */
import { useState } from "react";
import type { Project } from "@photoplanner/contracts";
import { scenarioRows } from "./sessions.ts";
import { utcToLocalInput } from "./project.ts";

interface Props {
  project: Project | null;
  onActivate: (id: string) => void;
  onDuplicate: (label: string) => void;
  onRename: (id: string, label: string) => void;
  onDelete: (id: string) => void;
}

export function ScenarioPanel({ project, onActivate, onDuplicate, onRename, onDelete }: Props) {
  const [editing, setEditing] = useState<{ id: string; label: string } | null>(null);
  if (!project || project.scenarios.length === 0)
    return <p className="muted">Eine Variante entsteht, sobald ein Standort gesetzt ist.</p>;
  const rows = scenarioRows(project);
  const fmt = (v: number) => v.toLocaleString("de-CH", { maximumFractionDigits: 0 });
  return (
    <>
      <table className="bodies scenarios">
        <thead>
          <tr>
            <th>Variante</th>
            <th>Standort</th>
            <th>Ziele</th>
            <th>Zeit (Anzeige)</th>
            <th>Kamera</th>
            <th>Refraktion</th>
            <th>Einsätze</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.id} className={r.active ? "active" : ""}>
              <td>
                {editing?.id === r.id ? (
                  <input
                    autoFocus
                    value={editing.label}
                    aria-label="Name der Variante"
                    onChange={(e) => setEditing({ id: r.id, label: e.target.value })}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" && editing.label.trim()) {
                        onRename(r.id, editing.label.trim());
                        setEditing(null);
                      }
                      if (e.key === "Escape") setEditing(null);
                    }}
                    onBlur={() => {
                      if (editing.label.trim()) onRename(r.id, editing.label.trim());
                      setEditing(null);
                    }}
                  />
                ) : (
                  <>
                    {r.active ? "● " : ""}
                    {r.label}
                  </>
                )}
              </td>
              <td>{r.observer}</td>
              <td>{r.targets}</td>
              <td>{utcToLocalInput(r.startUtc).replace("T", " ")}</td>
              <td>
                {r.rig}
                {r.focalMm !== null ? ` · ${fmt(r.focalMm)} mm` : ""}
              </td>
              <td>{r.refraction}</td>
              <td>{r.sessions.join(", ") || "–"}</td>
              <td className="actions">
                {!r.active && (
                  <button type="button" className="link" onClick={() => onActivate(r.id)}>
                    aktiv setzen
                  </button>
                )}
                <button type="button" className="link" onClick={() => setEditing({ id: r.id, label: r.label })}>
                  umbenennen
                </button>
                {!r.active && (
                  <button type="button" className="link danger" onClick={() => onDelete(r.id)}>
                    löschen
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="row">
        <button type="button" onClick={() => onDuplicate(`Variante ${project.scenarios.length + 1}`)}>
          Aktive Variante kopieren
        </button>
        <span className="muted">
          Die aktive Variante (●) bestimmt Standort, Zeit, Kamera und Sucher. Änderungen gehören zur aktiven Variante.
        </span>
      </div>
    </>
  );
}
