/**
 * Fotoeinsätze (PRJ-001, P3 Etappe 6): Einsatz mit Status, Zeitfenster, zugeordneten Varianten, Checkliste
 * (mit Vorlagen), Zeitablauf, Notizen und eingelesenen Fotos (EXIF, Abweichung zur Variante).
 * Fotos werden nur gelesen; im Projekt stehen EXIF-Werte und der Dateipfad.
 * Seit P3 Etappe 9 (CAM-003): Korrekturprofil des Einsatzes (Zeitversatz der Kamera, Richtungskorrektur) mit
 * korrigierten Werten neben den EXIF-Rohwerten, Objektivkonflikt EXIF ↔ Profil und «Variante aus Foto».
 */
import { useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ChecklistTemplate,
  CorrectionProfile,
  type Project,
  type Session,
  type SessionCorrection,
  type SessionPhoto,
} from "@photoplanner/contracts";
import {
  deleteChecklistTemplate,
  deleteCorrectionProfile,
  listChecklistTemplates,
  listCorrectionProfiles,
  localToUtc,
  photoRead,
  saveChecklistTemplate,
  saveCorrectionProfile,
} from "./api.ts";
import type { Lookup } from "./equipment.ts";
import { useLayout } from "./layout.tsx";
import {
  addPhotos,
  BUILTIN_TEMPLATES,
  checklistFromTemplate,
  checklistProgress,
  correctedPhoto,
  correctionApplies,
  correctionFromProfile,
  exposureText,
  lensConflicts,
  parseCorrectionProfiles,
  newSession,
  photoDeviation,
  photoFromFile,
  photoPosition,
  sortedTimeline,
  STATUS_TEXT,
  templateFromChecklist,
  TIME_SOURCE_TEXT,
} from "./sessions.ts";
import { utcToLocalSeconds } from "./timeline.ts";
import { friendlyError as errText } from "./api.ts";

const PHOTO_EXTENSIONS = ["jpg", "jpeg", "tif", "tiff", "arw", "dng", "nef", "cr2", "orf", "rw2", "pef", "heic", "heif", "png", "webp"];

interface Props {
  /** Vorlagen und Korrekturprofile neu laden, wenn sich die Zahl ändert (Sync). */
  libraryVersion: number;
  /** Geprüftes Projekt aus dem Arbeitszustand (Varianten, Standorte, Kameras); `null`, wenn ungültig. */
  project: Project | null;
  sessions: Session[];
  onChange: (sessions: Session[]) => void;
  /** Aktive Variante (Vorgabe für neue Einsätze). */
  activeScenarioId: string | null;
  /** Standort der aktiven Variante (für «Ort = Standort»). */
  activePosition: { latitudeDeg: number; longitudeDeg: number } | null;
  /** Zeit der App setzen (Klick auf einen Schritt im Zeitablauf). */
  onPick: (utc: string) => void;
  onError: (message: string) => void;
  /** Profile (Bibliothek, Projekt, mitgeliefert) für den Objektivkonflikt. */
  find: Lookup;
  /** «Variante aus Foto» (CAM-003): die App zeigt die Felder und erzeugt nach Bestätigung die Variante. */
  onPlanFromPhoto: (sessionId: string, photoId: string) => void;
}

const fmt = (v: number, d = 0) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
const signed = (v: number, d = 0) => `${v > 0 ? "+" : ""}${fmt(v, d)}`;

export function SessionsPanel({ project, sessions, onChange, activeScenarioId, activePosition, onPick, onError, find, onPlanFromPhoto, libraryVersion }: Props) {
  const { confirm } = useLayout();
  const [selectedId, setSelectedId] = useState<string | null>(sessions[0]?.id ?? null);
  const [templates, setTemplates] = useState<{ id: string; template: ChecklistTemplate; builtin: boolean }[]>([]);
  const [templateId, setTemplateId] = useState<string>(BUILTIN_TEMPLATES[0]!.id);
  const [newItem, setNewItem] = useState({ text: "", group: "" });
  const [newStep, setNewStep] = useState({ local: "", label: "" });
  const [reading, setReading] = useState(false);
  const [readNotes, setReadNotes] = useState<string[]>([]);
  const [corrections, setCorrections] = useState<CorrectionProfile[]>([]);
  const [correctionId, setCorrectionId] = useState("");

  const loadCorrections = async () => {
    const list = await listCorrectionProfiles().catch(() => []);
    setCorrections(parseCorrectionProfiles(list.map((c) => c.document)));
  };
  useEffect(() => {
    void loadCorrections();
  }, [libraryVersion]);

  const loadTemplates = async () => {
    const own = await listChecklistTemplates().catch(() => []);
    const parsed = own.flatMap((t) => {
      const r = ChecklistTemplate.safeParse(JSON.parse(t.document));
      return r.success ? [{ id: r.data.id, template: r.data, builtin: false }] : [];
    });
    setTemplates([...BUILTIN_TEMPLATES.map((t) => ({ id: t.id, template: t, builtin: true })), ...parsed]);
  };
  useEffect(() => {
    void loadTemplates();
  }, [libraryVersion]);

  useEffect(() => {
    if (!sessions.some((s) => s.id === selectedId)) setSelectedId(sessions[0]?.id ?? null);
  }, [sessions, selectedId]);

  const session = sessions.find((s) => s.id === selectedId) ?? null;
  const update = (s: Session) => onChange(sessions.map((x) => (x.id === s.id ? s : x)));
  const template = templates.find((t) => t.id === templateId)?.template ?? null;
  const scenarios = project?.scenarios ?? [];
  const scenarioLabel = (id: string | null) => scenarios.find((s) => s.id === id)?.label ?? "–";

  const create = () => {
    const sc = scenarios.find((s) => s.id === activeScenarioId) ?? null;
    const date = sc ? utcToLocalSeconds(sc.timeWindow.startUtc).slice(0, 10).split("-").reverse().join(".") : "";
    const s = newSession(`Einsatz ${sessions.length + 1}${date ? ` · ${date}` : ""}`, sc, template);
    onChange([...sessions, s]);
    setSelectedId(s.id);
  };

  const remove = async (s: Session) => {
    const ok = await confirm({
      title: "Einsatz löschen?",
      ok: "Einsatz löschen",
      danger: true,
      body: (
        <p>
          «{s.label}» mit Checkliste ({s.checklist.length} Punkte), Zeitablauf ({s.timeline.length}) und {s.photos.length} Fotoverweisen wird
          aus dem Projekt entfernt (erst beim Speichern endgültig). Die Fotodateien selbst bleiben unberührt.
        </p>
      ),
    });
    if (ok) onChange(sessions.filter((x) => x.id !== s.id));
  };

  /** Lokale Zeit (Zeitzone des Einsatzes) → UTC über den Kern; doppelte Stunde: die frühere. */
  const toUtc = async (local: string, s: Session) => (await localToUtc(local, s.displayTimeZone, "earlier")).utc;

  const readPhotos = async (s: Session) => {
    const selected = await open({ multiple: true, filters: [{ name: "Fotos", extensions: PHOTO_EXTENSIONS }] });
    const files = selected === null ? [] : Array.isArray(selected) ? selected : [selected];
    if (files.length === 0) return;
    setReading(true);
    setReadNotes([]);
    try {
      const items = await photoRead(files, s.displayTimeZone);
      const notes: string[] = [];
      const photos: SessionPhoto[] = [];
      for (const it of items) {
        if (it.photo) {
          photos.push(photoFromFile(it.photo, s));
          for (const n of it.photo.notes) notes.push(`${it.photo.fileName}: ${n}`);
        } else notes.push(`${it.path}: ${it.error ?? "nicht lesbar"}`);
      }
      const { session: next, skipped } = addPhotos(s, photos);
      if (skipped.length) notes.unshift(`Schon im Einsatz, übersprungen: ${skipped.join(", ")}`);
      update(next);
      setReadNotes(notes);
    } catch (e) {
      onError(errText(e));
    } finally {
      setReading(false);
    }
  };

  const setPhoto = (s: Session, p: SessionPhoto) => update({ ...s, photos: s.photos.map((x) => (x.id === p.id ? p : x)) });

  const progress = session ? checklistProgress(session.checklist) : null;
  const groups = useMemo(() => {
    if (!session) return [];
    const map = new Map<string, Session["checklist"]>();
    for (const c of session.checklist) map.set(c.group ?? "", [...(map.get(c.group ?? "") ?? []), c]);
    return [...map.entries()];
  }, [session]);

  return (
    <div className="sessions">
      <div className="row">
        <label>
          Einsatz
          <select value={selectedId ?? ""} onChange={(e) => setSelectedId(e.target.value || null)} disabled={sessions.length === 0}>
            {sessions.length === 0 && <option value="">– noch keiner –</option>}
            {sessions.map((s) => (
              <option key={s.id} value={s.id}>
                {s.label} ({STATUS_TEXT[s.status]})
              </option>
            ))}
          </select>
        </label>
        <label>
          Checkliste aus Vorlage
          <select value={templateId} onChange={(e) => setTemplateId(e.target.value)}>
            <option value="">keine</option>
            {templates.map((t) => (
              <option key={t.id} value={t.id}>
                {t.template.label}
                {t.builtin ? "" : " (eigene)"}
              </option>
            ))}
          </select>
        </label>
        <button type="button" onClick={create}>
          Neuer Einsatz
        </button>
        {templateId && !templates.find((t) => t.id === templateId)?.builtin && (
          <button
            type="button"
            className="link danger"
            onClick={() =>
              void deleteChecklistTemplate(templateId)
                .then(loadTemplates)
                .then(() => setTemplateId(BUILTIN_TEMPLATES[0]!.id))
                .catch((e: unknown) => onError(errText(e)))
            }
          >
            Vorlage löschen
          </button>
        )}
      </div>

      {session && (
        <>
          <div className="row">
            <label>
              Name
              <input value={session.label} onChange={(e) => update({ ...session, label: e.target.value || session.label })} />
            </label>
            <label>
              Status
              <select value={session.status} onChange={(e) => update({ ...session, status: e.target.value as Session["status"] })}>
                {Object.entries(STATUS_TEXT).map(([k, v]) => (
                  <option key={k} value={k}>
                    {v}
                  </option>
                ))}
              </select>
            </label>
            {(["startUtc", "endUtc"] as const).map((k) => (
              <label key={`${session.id}${k}`}>
                {k === "startUtc" ? "Beginn" : "Ende"} ({session.displayTimeZone})
                <input
                  type="datetime-local"
                  defaultValue={session[k] ? utcToLocalSeconds(session[k]).slice(0, 16) : ""}
                  onBlur={(e) => {
                    const v = e.target.value;
                    if (!v) {
                      const rest: Session = { ...session };
                      delete rest[k];
                      update(rest);
                      return;
                    }
                    void toUtc(v, session)
                      .then((utc) => {
                        const next = { ...session, [k]: utc };
                        if (next.startUtc && next.endUtc && next.startUtc > next.endUtc) onError("Beginn liegt nach dem Ende.");
                        else update(next);
                      })
                      .catch((er: unknown) => onError(errText(er)));
                  }}
                />
              </label>
            ))}
            <button type="button" className="link danger" onClick={() => void remove(session)}>
              Einsatz löschen
            </button>
          </div>

          <fieldset>
            <legend>Varianten im Einsatz</legend>
            {scenarios.length === 0 && <span className="muted">keine Varianten</span>}
            {scenarios.map((sc) => (
              <label key={sc.id} className="check">
                <input
                  type="checkbox"
                  checked={session.scenarioIds.includes(sc.id)}
                  onChange={(e) => {
                    const ids = e.target.checked ? [...session.scenarioIds, sc.id] : session.scenarioIds.filter((x) => x !== sc.id);
                    update({
                      ...session,
                      scenarioIds: ids,
                      photos: session.photos.map((p) => (p.scenarioId !== null && !ids.includes(p.scenarioId) ? { ...p, scenarioId: null } : p)),
                    });
                  }}
                />{" "}
                {sc.label}
                {sc.id === activeScenarioId ? " (aktiv)" : ""}
              </label>
            ))}
          </fieldset>

          <h3>
            Checkliste{" "}
            {progress && progress.total > 0 && (
              <span className={progress.done === progress.total ? "ok" : "muted"}>
                {progress.done} von {progress.total} erledigt
              </span>
            )}
          </h3>
          {groups.map(([g, items]) => (
            <div key={g || "–"} className="checklist-group">
              {g && <strong>{g}</strong>}
              <ul className="checklist">
                {items.map((c) => (
                  <li key={c.id}>
                    <label className="check">
                      <input
                        type="checkbox"
                        checked={c.done}
                        onChange={(e) =>
                          update({ ...session, checklist: session.checklist.map((x) => (x.id === c.id ? { ...x, done: e.target.checked } : x)) })
                        }
                      />{" "}
                      {c.text}
                    </label>
                    <button
                      type="button"
                      className="link danger"
                      aria-label={`${c.text} entfernen`}
                      onClick={() => update({ ...session, checklist: session.checklist.filter((x) => x.id !== c.id) })}
                    >
                      ×
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          ))}
          <div className="row">
            <input placeholder="Neuer Punkt" value={newItem.text} onChange={(e) => setNewItem({ ...newItem, text: e.target.value })} />
            <input placeholder="Gruppe (optional)" value={newItem.group} onChange={(e) => setNewItem({ ...newItem, group: e.target.value })} />
            <button
              type="button"
              disabled={!newItem.text.trim()}
              onClick={() => {
                const group = newItem.group.trim();
                update({
                  ...session,
                  checklist: [...session.checklist, { id: crypto.randomUUID(), text: newItem.text.trim(), done: false, ...(group ? { group } : {}) }],
                });
                setNewItem({ text: "", group: newItem.group });
              }}
            >
              Hinzufügen
            </button>
            <button
              type="button"
              disabled={!template}
              onClick={() => template && update({ ...session, checklist: [...session.checklist, ...checklistFromTemplate(template)] })}
            >
              Vorlage einfügen
            </button>
            <button
              type="button"
              disabled={session.checklist.length === 0}
              onClick={() => {
                const t = templateFromChecklist(`${session.label} (Vorlage)`, session.checklist);
                void saveChecklistTemplate(JSON.stringify(t))
                  .then(loadTemplates)
                  .then(() => setTemplateId(t.id))
                  .catch((e: unknown) => onError(errText(e)));
              }}
            >
              Als Vorlage speichern
            </button>
          </div>

          <h3>Zeitablauf</h3>
          {session.timeline.length > 0 && (
            <table className="bodies timeline-steps">
              <tbody>
                {sortedTimeline(session).map((t) => (
                  <tr key={t.id}>
                    <td>
                      <input
                        type="checkbox"
                        aria-label="erledigt"
                        checked={t.done ?? false}
                        onChange={(e) =>
                          update({ ...session, timeline: session.timeline.map((x) => (x.id === t.id ? { ...x, done: e.target.checked } : x)) })
                        }
                      />
                    </td>
                    <td>
                      <button type="button" className="link" title="Zeit der App auf diesen Schritt setzen" onClick={() => onPick(t.utc)}>
                        {utcToLocalSeconds(t.utc).slice(0, 16).replace("T", " ")}
                      </button>
                    </td>
                    <td>{t.label}</td>
                    <td>
                      <button
                        type="button"
                        className="link danger"
                        aria-label={`${t.label} entfernen`}
                        onClick={() => update({ ...session, timeline: session.timeline.filter((x) => x.id !== t.id) })}
                      >
                        ×
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <div className="row">
            <input
              type="datetime-local"
              aria-label="Zeit des Schritts"
              value={newStep.local}
              onChange={(e) => setNewStep({ ...newStep, local: e.target.value })}
            />
            <input placeholder="Schritt, z. B. Ankunft am Standort" value={newStep.label} onChange={(e) => setNewStep({ ...newStep, label: e.target.value })} />
            <button
              type="button"
              disabled={!newStep.local || !newStep.label.trim()}
              onClick={() =>
                void toUtc(newStep.local, session)
                  .then((utc) => {
                    update({ ...session, timeline: [...session.timeline, { id: crypto.randomUUID(), utc, label: newStep.label.trim() }] });
                    setNewStep({ local: newStep.local, label: "" });
                  })
                  .catch((e: unknown) => onError(errText(e)))
              }
            >
              Schritt hinzufügen
            </button>
          </div>

          <h3>Notizen</h3>
          <textarea
            rows={3}
            value={session.notes ?? ""}
            onChange={(e) => {
              const next: Session = { ...session, notes: e.target.value };
              if (!e.target.value) delete next.notes;
              update(next);
            }}
          />

          <CorrectionEditor
            session={session}
            profiles={corrections}
            selectedId={correctionId}
            onSelect={setCorrectionId}
            onApply={(c) => {
              const next: Session = { ...session };
              if (c) next.correction = c;
              else delete next.correction;
              update(next);
            }}
            onSaveProfile={(c) => {
              const prof = CorrectionProfile.parse({
                schemaVersion: 1,
                id: crypto.randomUUID(),
                label: c.label,
                ...(c.cameraModel ? { cameraModel: c.cameraModel } : {}),
                clockOffsetS: c.clockOffsetS,
                compassOffsetDeg: c.compassOffsetDeg,
                magneticToTrue: c.magneticToTrue,
              });
              void saveCorrectionProfile(JSON.stringify(prof))
                .then(loadCorrections)
                .then(() => {
                  setCorrectionId(prof.id);
                  update({ ...session, correction: correctionFromProfile(prof) });
                })
                .catch((e: unknown) => onError(errText(e)));
            }}
            onDeleteProfile={(id) =>
              void deleteCorrectionProfile(id)
                .then(loadCorrections)
                .then(() => setCorrectionId(""))
                .catch((e: unknown) => onError(errText(e)))
            }
          />

          <h3>
            Fotos{" "}
            <button type="button" disabled={reading} onClick={() => void readPhotos(session)}>
              {reading ? "lese …" : "Fotos einlesen …"}
            </button>
          </h3>
          <p className="muted">
            Gelesen werden nur die EXIF-Daten; im Projekt stehen die Werte und der Dateipfad, nicht das Bild. Kamerazeiten ohne Zeitversatz
            gelten als {session.displayTimeZone}.
          </p>
          {readNotes.length > 0 && (
            <ul className="notice read-notes">
              {readNotes.map((n, i) => (
                <li key={i}>{n}</li>
              ))}
            </ul>
          )}
          {session.photos.length > 0 && (
            <table className="bodies photos">
              <thead>
                <tr>
                  <th>Foto</th>
                  <th>Aufnahme</th>
                  <th>Kamera</th>
                  <th>Ort</th>
                  <th>Variante</th>
                  <th>Abweichung zur Variante</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {session.photos.map((p) => {
                  const pos = photoPosition(p);
                  const dev = project ? photoDeviation(p, project, session.correction) : null;
                  const g = p.exif.gps;
                  const cor = correctedPhoto(p, session.correction);
                  const conflicts = project ? lensConflicts(p, project, find) : [];
                  return (
                    <tr key={p.id}>
                      <td title={p.path}>{p.fileName}</td>
                      <td>
                        {p.captureUtc ? (
                          <button type="button" className="link" title="Zeit der App auf die Aufnahme setzen" onClick={() => onPick(p.captureUtc!)}>
                            {utcToLocalSeconds(p.captureUtc).replace("T", " ")}
                          </button>
                        ) : (
                          <input
                            type="datetime-local"
                            step={1}
                            aria-label="Aufnahmezeit von Hand"
                            defaultValue={p.exif.dateTimeOriginal ?? ""}
                            onBlur={(e) =>
                              e.target.value &&
                              void toUtc(e.target.value, session)
                                .then((utc) => setPhoto(session, { ...p, captureUtc: utc, captureTimeSource: "MANUAL" }))
                                .catch((er: unknown) => onError(errText(er)))
                            }
                          />
                        )}
                        <div className="muted">{TIME_SOURCE_TEXT[p.captureTimeSource]}</div>
                        {cor.timeCorrected && (
                          <div className="ok" title="Zeitversatz aus dem Korrekturprofil; der EXIF-Wert oben bleibt unverändert">
                            korrigiert {utcToLocalSeconds(cor.captureUtc!).replace("T", " ")}
                          </div>
                        )}
                      </td>
                      <td>
                        {exposureText(p)}
                        {conflicts.map((c) => (
                          <div key={c.kind} className="error" title="Objektivkonflikt EXIF ↔ Kamera-Kombination der Variante">
                            ⚠ {c.text}
                          </div>
                        ))}
                      </td>
                      <td>
                        {pos ? `${fmt(pos.latitudeDeg, 5)}° N, ${fmt(pos.longitudeDeg, 5)}° O${pos.manual ? " (von Hand)" : ""}` : "kein Ort"}
                        {g?.imgDirectionDeg != null && (
                          <div className="muted">
                            Richtung {fmt(g.imgDirectionDeg, 1)}° {g.directionRef === "MAGNETIC" ? "(magnetisch)" : ""}
                            {cor.directionCorrected && (
                              <span className="ok">
                                {" "}
                                → korrigiert {fmt(cor.directionDeg!, 1)}°{cor.directionRef === "TRUE" ? " (geografisch)" : " (magnetisch)"}
                              </span>
                            )}
                          </div>
                        )}
                        {!g && activePosition && (
                          <button
                            type="button"
                            className="link"
                            onClick={() => setPhoto(session, { ...p, manualPosition: activePosition })}
                          >
                            Ort = Standort der aktiven Variante
                          </button>
                        )}
                      </td>
                      <td>
                        <select
                          aria-label="Variante des Fotos"
                          value={p.scenarioId ?? ""}
                          onChange={(e) => setPhoto(session, { ...p, scenarioId: e.target.value || null })}
                        >
                          <option value="">–</option>
                          {session.scenarioIds.map((id) => (
                            <option key={id} value={id}>
                              {scenarioLabel(id)}
                            </option>
                          ))}
                        </select>
                      </td>
                      <td>
                        {dev ? (
                          <>
                            {dev.distanceM !== null && <div>Ort {fmt(dev.distanceM)} m vom Standort</div>}
                            {dev.timeMin !== null && <div>Zeit {signed(dev.timeMin, 1)} min</div>}
                            {dev.focalMm !== null && <div>Brennweite {signed(dev.focalMm)} mm</div>}
                            {dev.directionDeg !== null && <div>Richtung {signed(dev.directionDeg, 1)}° zum Sucherziel</div>}
                          </>
                        ) : (
                          <span className="muted">keine Variante</span>
                        )}
                      </td>
                      <td>
                        <button
                          type="button"
                          className="link"
                          title="Neue, bearbeitbare Variante aus Standort, Zeit, Kamera/Objektiv, Brennweite und Richtung dieses Fotos (fehlende Felder aus der Variante; vor dem Erzeugen werden alle Felder gezeigt)"
                          disabled={!project || project.scenarios.length === 0}
                          onClick={() => onPlanFromPhoto(session.id, p.id)}
                        >
                          Variante aus Foto
                        </button>
                        <button
                          type="button"
                          className="link danger"
                          aria-label={`${p.fileName} entfernen`}
                          onClick={() => update({ ...session, photos: session.photos.filter((x) => x.id !== p.id) })}
                        >
                          ×
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </>
      )}
    </div>
  );
}

/** Korrekturprofil des Einsatzes: Profil wählen, Werte bearbeiten, als Profil speichern (CAM-003). */
function CorrectionEditor({
  session,
  profiles,
  selectedId,
  onSelect,
  onApply,
  onSaveProfile,
  onDeleteProfile,
}: {
  session: Session;
  profiles: CorrectionProfile[];
  selectedId: string;
  onSelect: (id: string) => void;
  onApply: (c: SessionCorrection | null) => void;
  onSaveProfile: (c: SessionCorrection) => void;
  onDeleteProfile: (id: string) => void;
}) {
  const c = session.correction;
  const chosen = profiles.find((p) => p.id === selectedId) ?? null;
  const applies = c ? session.photos.filter((p) => correctionApplies(c, p)).length : 0;
  const numIn = (label: string, value: number, min: number, max: number, step: number, set: (v: number) => void, title: string) => (
    <label title={title}>
      {label}
      <input
        key={`${session.id}${label}${value}`}
        type="number"
        step={step}
        min={min}
        max={max}
        defaultValue={value}
        onBlur={(e) => {
          const v = Number(e.target.value.replace(",", "."));
          if (Number.isFinite(v) && v >= min && v <= max) set(v);
          else e.target.value = String(value);
        }}
      />
    </label>
  );
  return (
    <>
      <h3>Korrektur der Fotos</h3>
      <div className="row">
        <label>
          Korrekturprofil
          <select value={selectedId} onChange={(e) => onSelect(e.target.value)}>
            <option value="">– wählen –</option>
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
                {p.cameraModel ? ` (${p.cameraModel})` : ""}
              </option>
            ))}
          </select>
        </label>
        <button type="button" disabled={!chosen} onClick={() => chosen && onApply(correctionFromProfile(chosen))}>
          Im Einsatz anwenden
        </button>
        {chosen && (
          <button type="button" className="link danger" onClick={() => onDeleteProfile(chosen.id)}>
            Profil löschen
          </button>
        )}
        {!c && (
          <button
            type="button"
            onClick={() =>
              onApply({ label: "Eigene Korrektur", clockOffsetS: 0, compassOffsetDeg: 0, magneticToTrue: false })
            }
          >
            Eigene Werte
          </button>
        )}
      </div>
      {c ? (
        <>
          <div className="row">
            <label>
              Name
              <input
                key={`${session.id}label${c.label}`}
                defaultValue={c.label}
                onBlur={(e) => e.target.value.trim() && onApply({ ...c, label: e.target.value.trim().slice(0, 200) })}
              />
            </label>
            <label title="Nur Fotos mit diesem EXIF-Kameramodell (z. B. ILCE-7RM5); leer = alle Fotos des Einsatzes">
              Kameramodell
              <input
                key={`${session.id}model${c.cameraModel ?? ""}`}
                defaultValue={c.cameraModel ?? ""}
                placeholder="alle"
                onBlur={(e) => {
                  const v = e.target.value.trim().slice(0, 200);
                  const next: SessionCorrection = { ...c };
                  if (v) next.cameraModel = v;
                  else delete next.cameraModel;
                  onApply(next);
                }}
              />
            </label>
            {numIn(
              "Kamerauhr geht vor [s]",
              c.clockOffsetS,
              -31_622_400,
              31_622_400,
              1,
              (v) => onApply({ ...c, clockOffsetS: v }),
              "Kamerazeit minus wahre Zeit; positiv = Kamera geht vor. Korrigiert = Kamerazeit − Wert. Gilt nicht für GPS- und Handzeiten.",
            )}
            {numIn(
              "Richtungskorrektur [°]",
              c.compassOffsetDeg,
              -180,
              180,
              0.1,
              (v) => onApply({ ...c, compassOffsetDeg: v }),
              "Korrigiert = EXIF-Richtung + Wert (Kompassfehler, bei magnetischer Richtung auch die Missweisung).",
            )}
            <label className="check" title="Der Wert enthält die Missweisung: eine magnetische Richtung gilt nach der Korrektur als geografisch.">
              <input type="checkbox" checked={c.magneticToTrue} onChange={(e) => onApply({ ...c, magneticToTrue: e.target.checked })} />
              enthält Missweisung
            </label>
          </div>
          <div className="row">
            <span className="muted">
              Gilt für {applies} von {session.photos.length} Fotos. Die EXIF-Werte bleiben unverändert; korrigierte Werte stehen grün daneben.
            </span>
            <button type="button" onClick={() => onSaveProfile(c)}>
              Als Profil speichern
            </button>
            <button type="button" className="link danger" onClick={() => onApply(null)}>
              Korrektur entfernen
            </button>
          </div>
        </>
      ) : (
        <p className="muted">Keine Korrektur: Zeiten und Richtungen gelten wie in EXIF.</p>
      )}
    </>
  );
}
