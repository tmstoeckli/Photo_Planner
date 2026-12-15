/**
 * Profilverwaltung (CAM-001): Kamera-, Objektiv- und Konverterprofile anlegen, bearbeiten,
 * duplizieren, löschen, importieren und exportieren. Mitgelieferte Profile sind schreibgeschützt
 * (zum Ändern duplizieren). Prüfung mit dem Vertrag (Zod) vor dem Speichern; der Kern prüft erneut.
 */
import { useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  deleteEquipment,
  describeError,
  exportEquipment,
  importEquipment,
  saveEquipment,
  type EquipmentList,
} from "./api.ts";
import {
  ASPECT_RATIOS,
  KIND_LABEL,
  blankProfile,
  checkProfile,
  distortionFromText,
  distortionToText,
  duplicateProfile,
  sourceText,
  type EquipmentProfile,
} from "./equipment.ts";

const KINDS: EquipmentProfile["kind"][] = ["CAMERA_BODY", "LENS", "TELECONVERTER"];

function summary(p: EquipmentProfile): string {
  const f = (v: number) => v.toLocaleString("de-CH", { maximumFractionDigits: 2 });
  switch (p.kind) {
    case "CAMERA_BODY":
      return `${f(p.sensorWidthMm)} × ${f(p.sensorHeightMm)} mm${
        p.pixelsWide ? `, ${p.pixelsWide} × ${p.pixelsHigh} px, Pixelabstand ${f((p.sensorWidthMm / p.pixelsWide) * 1000)} µm` : ""
      }${p.cropModeFactor ? `, Crop ${f(p.cropModeFactor)}×` : ""}`;
    case "LENS":
      return `${p.focalLengthMinMm === p.focalLengthMaxMm ? f(p.focalLengthMinMm) : `${f(p.focalLengthMinMm)}–${f(p.focalLengthMaxMm)}`} mm${
        p.focusBreathing ? ", Breathing" : ""
      }${p.teleconverterCompatible ? ", Konverter" : ""}`;
    case "TELECONVERTER":
      return `${f(p.factor)}×`;
  }
}

export function EquipmentManager({
  list,
  projectOnly,
  onChanged,
  onClose,
}: {
  list: EquipmentList;
  /** Profile, die nur im geöffneten Projekt liegen. */
  projectOnly: EquipmentProfile[];
  onChanged: () => Promise<void>;
  onClose: () => void;
}) {
  const [editing, setEditing] = useState<EquipmentProfile | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);

  const run = async (fn: () => Promise<string>) => {
    try {
      setMessage({ text: await fn(), error: false });
      await onChanged();
    } catch (e) {
      setMessage({ text: describeError(e), error: true });
    }
  };

  const doImport = () =>
    run(async () => {
      const path = await open({ multiple: false, filters: [{ name: "Profile (JSON)", extensions: ["json"] }] });
      if (typeof path !== "string") return "Import abgebrochen.";
      const r = await importEquipment(path);
      const skipped = r.skippedBuiltin.length > 0 ? `; übersprungen (mitgeliefert): ${r.skippedBuiltin.join(", ")}` : "";
      return `Importiert: ${r.added} neu, ${r.replaced} ersetzt${skipped}.`;
    });

  const doExport = () =>
    run(async () => {
      const path = await save({
        defaultPath: "photoplanner-profile.json",
        filters: [{ name: "Profile (JSON)", extensions: ["json"] }],
      });
      if (path === null) return "Export abgebrochen.";
      const n = await exportEquipment(path, [...selected]);
      return `${n} Profil(e) exportiert nach ${path}.`;
    });

  const toggle = (id: string) => {
    const next = new Set(selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    setSelected(next);
  };

  const row = (p: EquipmentProfile, where: "builtin" | "library" | "project") => (
    <tr key={p.id}>
      <td>
        {where !== "project" && (
          <input type="checkbox" aria-label={`${p.label} exportieren`} checked={selected.has(p.id)} onChange={() => toggle(p.id)} />
        )}
      </td>
      <td>
        {p.label}
        <div className="muted">
          {summary(p)} · {where === "project" ? "nur im Projekt" : sourceText(p)}
        </div>
      </td>
      <td className="actions">
        {where === "library" && (
          <button type="button" onClick={() => setEditing(structuredClone(p))}>
            Bearbeiten
          </button>
        )}
        {where === "project" ? (
          <button type="button" onClick={() => run(async () => (await saveEquipment({ ...p, source: { ...p.source, kind: "IMPORTED" } }), `${p.label} in die Bibliothek übernommen.`))}>
            In Bibliothek
          </button>
        ) : (
          <button type="button" onClick={() => setEditing(duplicateProfile(p))}>
            Duplizieren
          </button>
        )}
        {where === "library" &&
          (confirmDelete === p.id ? (
            <button
              type="button"
              className="danger"
              onClick={() =>
                run(async () => {
                  setConfirmDelete(null);
                  await deleteEquipment(p.id);
                  return `${p.label} gelöscht. Projekte behalten ihre Kopie.`;
                })
              }
            >
              Wirklich löschen?
            </button>
          ) : (
            <button type="button" className="link" onClick={() => setConfirmDelete(p.id)}>
              Löschen
            </button>
          ))}
      </td>
    </tr>
  );

  return (
    <div className="modal" role="dialog" aria-modal="true" aria-label="Profile verwalten">
      <div className="modal-box">
        <div className="modal-head">
          <h2>Kamera- und Objektivprofile</h2>
          <button type="button" onClick={onClose}>
            Schliessen
          </button>
        </div>
        {editing ? (
          <ProfileForm
            initial={editing}
            onCancel={() => setEditing(null)}
            onSave={(p) =>
              run(async () => {
                await saveEquipment(p);
                setEditing(null);
                return `${p.label} gespeichert.`;
              })
            }
          />
        ) : (
          <>
            <div className="row wrap">
              {KINDS.map((k) => (
                <button key={k} type="button" onClick={() => setEditing(blankProfile(k))}>
                  + {KIND_LABEL[k]}
                </button>
              ))}
              <button type="button" onClick={doImport}>
                Importieren …
              </button>
              <button type="button" disabled={selected.size === 0} onClick={doExport}>
                Auswahl exportieren ({selected.size}) …
              </button>
            </div>
            {message && <p className={message.error ? "error" : "ok"}>{message.text}</p>}
            {KINDS.map((k) => {
              const own = list.library.filter((p) => p.kind === k);
              const builtin = list.builtin.filter((p) => p.kind === k);
              const proj = projectOnly.filter((p) => p.kind === k);
              return (
                <div key={k}>
                  <h3>{KIND_LABEL[k]}</h3>
                  <table className="equipment">
                    <tbody>
                      {own.map((p) => row(p, "library"))}
                      {proj.map((p) => row(p, "project"))}
                      {builtin.map((p) => row(p, "builtin"))}
                    </tbody>
                  </table>
                </div>
              );
            })}
            <p className="muted">
              Mitgelieferte Profile sind schreibgeschützt; zum Anpassen duplizieren. Herstellerangaben sind ungeprüft. Ein Projekt
              speichert Kopien der verwendeten Profile und bleibt so auch ohne Bibliothek vollständig.
            </p>
          </>
        )}
      </div>
    </div>
  );
}

function ProfileForm({
  initial,
  onSave,
  onCancel,
}: {
  initial: EquipmentProfile;
  onSave: (p: EquipmentProfile) => void;
  onCancel: () => void;
}) {
  const [p, setP] = useState<EquipmentProfile>(initial);
  const [distortionText, setDistortionText] = useState(initial.kind === "LENS" ? distortionToText(initial) : "");
  const set = (patch: Record<string, unknown>) => setP({ ...p, ...patch } as EquipmentProfile);
  const num = (t: string) => (t.trim() === "" ? undefined : Number(t.replace(",", ".")));

  // Prüfung mit dem Vertrag; leere optionale Felder fallen weg.
  const candidate: Record<string, unknown> = { ...p };
  for (const [k, v] of Object.entries(candidate)) if (v === undefined || (typeof v === "number" && Number.isNaN(v))) delete candidate[k];
  let distortionError: string | null = null;
  if (p.kind === "LENS") {
    const d = distortionFromText(distortionText);
    distortionError = d.error;
    if (d.value) candidate["distortion"] = d.value;
    else delete candidate["distortion"];
  }
  const { profile, errors } = checkProfile(candidate);
  const allErrors = distortionError ? [distortionError, ...errors] : errors;

  const text = (key: string, label: string, optional = false) => (
    <label>
      {label}
      <input
        value={(p as Record<string, unknown>)[key] as string | undefined ?? ""}
        onChange={(e) => set({ [key]: optional && e.target.value.trim() === "" ? undefined : e.target.value })}
      />
    </label>
  );
  const number = (key: string, label: string) => (
    <label>
      {label}
      <input
        inputMode="decimal"
        defaultValue={((p as Record<string, unknown>)[key] as number | undefined)?.toString() ?? ""}
        onChange={(e) => set({ [key]: num(e.target.value) })}
      />
    </label>
  );

  return (
    <form
      className="profile-form"
      onSubmit={(e) => {
        e.preventDefault();
        if (profile && allErrors.length === 0) onSave(profile);
      }}
    >
      <h3>
        {KIND_LABEL[p.kind]} {initial.source.kind === "USER" && initial.label.startsWith("Neu") ? "anlegen" : "bearbeiten"}
      </h3>
      {text("label", "Name")}
      {text("manufacturer", "Hersteller (optional)", true)}
      {p.kind === "CAMERA_BODY" && (
        <>
          <div className="row">
            {number("sensorWidthMm", "Sensor B [mm]")}
            {number("sensorHeightMm", "Sensor H [mm]")}
          </div>
          <div className="row">
            {number("pixelsWide", "Pixel B (optional)")}
            {number("pixelsHigh", "Pixel H (optional)")}
          </div>
          {number("cropModeFactor", "Crop-Modus Faktor (optional, z. B. 1,5)")}
          <fieldset>
            <legend>Bildformate</legend>
            {ASPECT_RATIOS.map((a) => (
              <label key={a} className="check">
                <input
                  type="checkbox"
                  disabled={a === "NATIVE"}
                  checked={p.aspectRatios.includes(a)}
                  onChange={(e) =>
                    set({
                      aspectRatios: ASPECT_RATIOS.filter((x) => (x === a ? e.target.checked : p.aspectRatios.includes(x))),
                    })
                  }
                />
                {a === "NATIVE" ? "Sensorformat" : a}
              </label>
            ))}
          </fieldset>
        </>
      )}
      {p.kind === "LENS" && (
        <>
          <div className="row">
            {number("focalLengthMinMm", "Brennweite min [mm]")}
            {number("focalLengthMaxMm", "Brennweite max [mm]")}
          </div>
          <div className="row">
            {number("maxApertureF", "Lichtstärke f/ (optional)")}
            {number("minFocusDistanceM", "Naheinstellgrenze [m] (optional)")}
          </div>
          <label className="check">
            <input
              type="checkbox"
              checked={p.teleconverterCompatible}
              onChange={(e) => set({ teleconverterCompatible: e.target.checked })}
            />
            Telekonverter verwendbar
          </label>
          <label>
            Fokus-Breathing
            <select
              value={p.focusBreathing?.kind ?? ""}
              onChange={(e) => {
                const k = e.target.value;
                set({
                  focusBreathing:
                    k === "THIN_LENS"
                      ? { kind: "THIN_LENS" }
                      : k === "MEASURED"
                        ? { kind: "MEASURED", scaleAtMinFocus: 1, minFocusDistanceM: p.minFocusDistanceM ?? 1 }
                        : undefined,
                });
              }}
            >
              <option value="">unbekannt (Bildwinkel für Unendlich)</option>
              <option value="THIN_LENS">Dünne Linse mit Auszug: f·u/(u − f)</option>
              <option value="MEASURED">Gemessen: Massstab bei Naheinstellgrenze</option>
            </select>
          </label>
          {p.focusBreathing?.kind === "MEASURED" && (
            <div className="row">
              <label>
                Massstab (z. B. 0,85)
                <input
                  inputMode="decimal"
                  defaultValue={String(p.focusBreathing.scaleAtMinFocus)}
                  onChange={(e) => set({ focusBreathing: { ...p.focusBreathing, scaleAtMinFocus: num(e.target.value) } })}
                />
              </label>
              <label>
                bei Distanz [m]
                <input
                  inputMode="decimal"
                  defaultValue={String(p.focusBreathing.minFocusDistanceM)}
                  onChange={(e) => set({ focusBreathing: { ...p.focusBreathing, minFocusDistanceM: num(e.target.value) } })}
                />
              </label>
            </div>
          )}
          <p className="muted">Massstab &lt; 1: Bildwinkel wird beim Nahfokus weiter (typisch bei Innenfokus-Zooms).</p>
          <label>
            Verzeichnung (optional; je Zeile «Brennweite k1 k2 k3», wird gespeichert, noch nicht gerechnet)
            <textarea rows={3} value={distortionText} onChange={(e) => setDistortionText(e.target.value)} />
          </label>
        </>
      )}
      {p.kind === "TELECONVERTER" && number("factor", "Faktor (z. B. 1,4)")}
      <label>
        Quelle / Notiz
        <input value={p.source.note} onChange={(e) => set({ source: { ...p.source, note: e.target.value } })} />
      </label>
      <label className="check">
        <input
          type="checkbox"
          checked={p.source.verified}
          onChange={(e) => set({ source: { ...p.source, verified: e.target.checked } })}
        />
        Werte geprüft (gemessen oder gegen Quelle verglichen)
      </label>
      {allErrors.length > 0 && (
        <ul className="error">
          {allErrors.map((e) => (
            <li key={e}>{e}</li>
          ))}
        </ul>
      )}
      <div className="row">
        <button type="submit" disabled={allErrors.length > 0}>
          Speichern
        </button>
        <button type="button" className="link" onClick={onCancel}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
