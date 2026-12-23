/**
 * Sicherung und Sync (PRJ-003, P4 Etappe 8, ADR-0036): Ordner-Sync mit Konflikterkennung, automatische Sicherungen mit
 * Wiederherstellung, Versionen je Projekt, Papierkorb. Nichts wird still überschrieben: jede unterlegene Fassung bleibt
 * als Version erhalten.
 */
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  backupNow,
  backupRestore,
  describeError,
  libraryTrash,
  libraryTrashRestore,
  libraryVersionRestore,
  libraryVersions,
  projectRestoreVersion,
  projectVersions,
  safetySetSettings,
  safetyStatus,
  syncEncryptionChange,
  syncEncryptionDisable,
  syncEncryptionEnable,
  syncEncryptionUnlock,
  syncPassphraseForget,
  syncResolve,
  syncRun,
  syncSetAuto,
  syncSetFolder,
  trashDelete,
  trashRestore,
  type LibraryTrashItem,
  type LibraryVersion,
  type ProjectSummary,
  type SafetySettings,
  type SafetyStatus,
  type SyncReport,
  type VersionInfo,
} from "./api.ts";
import { FoldToggle, useFold, useLayout } from "./layout.tsx";
import { formatBytes } from "./offline.ts";
import {
  autoSummary,
  changedText,
  changePassphraseProblem,
  conflictChoices,
  CONFLICT_TEXT,
  conflictSides,
  passphraseProblem,
  restoreSummary,
  stamp,
  syncSummary,
} from "./safety.ts";

/** Zeilen der früheren Fassungen der Sammlung, die zuerst gezeigt werden. */
const LIBRARY_ROWS = 30;

interface Props {
  projects: ProjectSummary[];
  /** Nach einer Änderung an den Projekten: Liste neu holen. */
  onProjectsChanged: () => void;
  /** Nach Abgleich oder Wiederherstellung: Ausrüstung, Vorlagen, Orte und Formen neu laden. */
  onLibraryChanged: () => void;
}

export function SafetyPanel({ projects, onProjectsChanged, onLibraryChanged }: Props) {
  const { confirm } = useLayout();
  const fold = useFold("safety");
  const [status, setStatus] = useState<SafetyStatus | null>(null);
  const [report, setReport] = useState<SyncReport | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [versionsFor, setVersionsFor] = useState("");
  const [versions, setVersions] = useState<VersionInfo[]>([]);
  const [draft, setDraft] = useState<SafetySettings | null>(null);
  const [pass, setPass] = useState("");
  const [pass2, setPass2] = useState("");
  const [encForm, setEncForm] = useState(false);
  const [chgForm, setChgForm] = useState(false);
  const [oldPass, setOldPass] = useState("");
  const [newPass, setNewPass] = useState("");
  const [newPass2, setNewPass2] = useState("");
  const [libOpen, setLibOpen] = useState(false);
  const [libMore, setLibMore] = useState(false);
  const [libVersions, setLibVersions] = useState<LibraryVersion[]>([]);
  const [libTrash, setLibTrash] = useState<LibraryTrashItem[]>([]);
  /** Zuletzt gesehener Zähler der Läufe im Hintergrund (nur bei Änderung die Listen neu laden). */
  const seenAuto = useRef<number | null>(null);

  const refresh = useCallback(async () => {
    try {
      const s = await safetyStatus();
      setStatus(s);
      setDraft((d) => d ?? s.settings);
    } catch (e) {
      setError(describeError(e));
    }
  }, []);
  useEffect(() => {
    void refresh();
  }, [refresh]);
  // Läufe im Hintergrund: Stand regelmässig holen; haben sie lokale Daten verändert, die Listen neu laden.
  useEffect(() => {
    const t = window.setInterval(() => void refresh(), 30_000);
    return () => window.clearInterval(t);
  }, [refresh]);
  useEffect(() => {
    const a = status?.auto;
    if (!a) return;
    if (seenAuto.current !== null && a.counter !== seenAuto.current && a.last?.localChanged) {
      onProjectsChanged();
      onLibraryChanged();
    }
    seenAuto.current = a.counter;
  }, [status?.auto, onProjectsChanged, onLibraryChanged]);
  useEffect(() => {
    if (!versionsFor) {
      setVersions([]);
      return;
    }
    projectVersions(versionsFor)
      .then(setVersions)
      .catch((e: unknown) => setError(describeError(e)));
  }, [versionsFor, projects]);

  // Frühere Fassungen und gelöschte Einträge der Sammlung nur laden, solange der Abschnitt offen ist (die Texte können gross sein).
  useEffect(() => {
    if (!libOpen) return;
    Promise.all([libraryVersions(), libraryTrash()])
      .then(([v, t]) => {
        setLibVersions(v);
        setLibTrash(t);
      })
      .catch((e: unknown) => setError(describeError(e)));
  }, [libOpen, status]);

  const run = async (f: () => Promise<string | null>) => {
    setBusy(true);
    setError(null);
    try {
      setMessage(await f());
    } catch (e) {
      setError(describeError(e));
    } finally {
      setBusy(false);
      await refresh();
      onProjectsChanged();
    }
  };

  const chooseFolder = async () => {
    const path = await open({ directory: true, multiple: false, title: "Sync-Ordner wählen" });
    if (typeof path === "string")
      await run(async () => {
        await syncSetFolder(path);
        return `Sync-Ordner: ${path}`;
      });
  };

  const enableEncryption = () =>
    run(async () => {
      const n = await syncEncryptionEnable(pass);
      setPass("");
      setPass2("");
      setEncForm(false);
      return `Sync-Ordner verschlüsselt (${n} Datei(en) umgestellt). Die Passphrase ist in der Anmeldeinformationsverwaltung von Windows gemerkt.`;
    });

  const changePassphrase = () =>
    run(async () => {
      const n = await syncEncryptionChange(oldPass, newPass);
      setOldPass("");
      setNewPass("");
      setNewPass2("");
      setChgForm(false);
      return `Passphrase gewechselt (${n} Datei(en) umgestellt). Andere Geräte fragen einmal nach der neuen Passphrase; die neue ist hier in der Anmeldeinformationsverwaltung von Windows gemerkt.`;
    });

  const unlockFolder = () =>
    run(async () => {
      await syncEncryptionUnlock(pass);
      setPass("");
      return "Passphrase stimmt; der Ordner ist auf diesem Gerät entsperrt.";
    });

  const disableEncryption = async () => {
    const ok = await confirm({
      title: "Verschlüsselung ausschalten?",
      ok: "Ausschalten",
      danger: true,
      body: (
        <p>
          Alle Dateien im Sync-Ordner werden wieder unverschlüsselt abgelegt, auch für Cloud-Clients und andere, die den Ordner sehen. Die gemerkte
          Passphrase wird gelöscht. Andere Geräte mit dem alten Stand melden den Ordner dann als geändert.
        </p>
      ),
    });
    if (ok) await run(async () => `Verschlüsselung ausgeschaltet (${await syncEncryptionDisable()} Datei(en) umgestellt).`);
  };

  const sync = () =>
    run(async () => {
      const r = await syncRun();
      setReport(r);
      onLibraryChanged();
      return syncSummary(r);
    });

  const restoreBackup = async (name: string) => {
    const ok = await confirm({
      title: "Aus Sicherung wiederherstellen?",
      ok: "Wiederherstellen",
      danger: true,
      body: (
        <>
          <p>
            Die Projekte werden auf den Stand von <code>{name}</code> gesetzt. Vorher wird der aktuelle Stand gesichert.
          </p>
          <p>
            Geänderte Projekte bleiben als Version erhalten, Projekte, die es in der Sicherung nicht gab, kommen in den Papierkorb. Nichts geht
            verloren. Profile, Vorlagen und gemerkte Orte werden nur ergänzt.
          </p>
        </>
      ),
    });
    if (ok)
      await run(async () => {
        const r = await backupRestore(name);
        onLibraryChanged();
        return restoreSummary(r);
      });
  };

  const saveSettings = () => draft && run(async () => (await safetySetSettings(draft), "Einstellungen gespeichert."));
  const num = (v: number, set: (n: number) => void, label: string, min: number, max: number) => (
    <label>
      {label}{" "}
      <input type="number" className="num" min={min} max={max} value={v} onChange={(e) => set(Number(e.target.value))} />
    </label>
  );

  return (
    <section className="panel safety" {...fold}>
      <h2>
        <FoldToggle id="safety" label="Sicherung und Sync" />
        Sicherung und Sync{status && status.conflicts.length > 0 ? <span className="warn-text"> · {status.conflicts.length} Konflikt(e)</span> : ""}
      </h2>
      {message && <p className="ok">{message}</p>}
      {error && <p className="error">{error}</p>}
      {status && (
        <>
          <h3>Sync-Ordner</h3>
          <p>
            <button type="button" disabled={busy} onClick={() => void chooseFolder()}>
              Ordner wählen …
            </button>{" "}
            {status.syncFolder && (
              <>
                <button type="button" disabled={busy} onClick={() => void sync()}>
                  Jetzt abgleichen
                </button>{" "}
                <button type="button" disabled={busy} onClick={() => void run(async () => (await syncSetFolder(null), "Sync ausgeschaltet."))}>
                  Ausschalten
                </button>{" "}
                <code>{status.syncFolder}</code>
              </>
            )}
            {!status.syncFolder && <span className="muted">Kein Sync-Ordner gewählt (Netzlaufwerk oder Ordner eines Cloud-Clients).</span>}
          </p>
          <p className="muted">
            Jedes Projekt liegt als eigene Datei im Ordner, gelöschte als Löschmarke. Abgeglichen werden auch Ausrüstung, Checklistenvorlagen,
            Korrekturprofile, gemerkte Orte sowie Linien und Flächen (Unterordner «bibliothek»), nicht der Suchverlauf. Das Programm hat kein Konto und
            keinen eigenen Cloud-Dienst; die Übertragung besorgt das Laufwerk oder der Cloud-Client.{" "}
            {status.syncEncryption?.encrypted
              ? "Die Dateien sind verschlüsselt; Dateinamen, Anzahl und Zeitpunkte der Änderungen bleiben sichtbar."
              : "Die Dateien sind unverschlüsselt."}
          </p>
          {status.syncFolder && (
            <>
              <p>
                <label>
                  <input
                    type="checkbox"
                    checked={status.syncAuto}
                    disabled={busy}
                    onChange={(e) => void run(async () => ((await syncSetAuto(e.target.checked)) ? "Abgleich im Hintergrund eingeschaltet." : "Abgleich im Hintergrund ausgeschaltet."))}
                  />{" "}
                  Im Hintergrund abgleichen
                </label>{" "}
                <span className="muted">
                  Beim Start, 30 s nach dem Speichern eines Projekts und alle 15 min, solange das Programm läuft. Konflikte entscheidet der Abgleich nie von
                  selbst.
                </span>
              </p>
              {status.syncAuto && status.auto.last && (
                <p className={status.auto.last.error ? "warn-text" : "muted"}>{autoSummary(status.auto.last)}</p>
              )}
              {status.syncEncryption && !status.syncEncryption.encrypted && (
                <>
                  <p>
                    {!encForm ? (
                      <button type="button" disabled={busy} onClick={() => setEncForm(true)}>
                        Ordner verschlüsseln …
                      </button>
                    ) : (
                      <span>
                        <label>
                          Passphrase{" "}
                          <input type="password" autoComplete="new-password" value={pass} onChange={(e) => setPass(e.target.value)} />
                        </label>{" "}
                        <label>
                          Wiederholen{" "}
                          <input type="password" autoComplete="new-password" value={pass2} onChange={(e) => setPass2(e.target.value)} />
                        </label>{" "}
                        <button type="button" disabled={busy || passphraseProblem(pass, pass2) !== null} onClick={() => void enableEncryption()}>
                          Verschlüsseln
                        </button>{" "}
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() => {
                            setEncForm(false);
                            setPass("");
                            setPass2("");
                          }}
                        >
                          Abbrechen
                        </button>
                      </span>
                    )}
                  </p>
                  {encForm && (
                    <p className={passphraseProblem(pass, pass2) && pass ? "warn-text" : "muted"}>
                      {(pass && passphraseProblem(pass, pass2)) ||
                        "Es gibt kein Konto und keine Wiederherstellung: Wer die Passphrase vergisst, kann den Ordner nicht mehr lesen (die Projekte hier bleiben erhalten). Auf jedem weiteren Gerät geben Sie sie einmal ein."}
                    </p>
                  )}
                </>
              )}
              {status.syncEncryption?.encrypted && !status.syncEncryption.unlocked && (
                <p>
                  <span className="warn-text">Der Ordner ist verschlüsselt.</span>{" "}
                  <label>
                    Passphrase{" "}
                    <input type="password" autoComplete="current-password" value={pass} onChange={(e) => setPass(e.target.value)} />
                  </label>{" "}
                  <button type="button" disabled={busy || pass.length === 0} onClick={() => void unlockFolder()}>
                    Entsperren
                  </button>
                </p>
              )}
              {status.syncEncryption?.encrypted && status.syncEncryption.unlocked && status.syncEncryption.changing && (
                <p className="warn-text">
                  Ein Schlüsselwechsel ist nicht abgeschlossen; der Abgleich ruht, bis er beendet ist. Wiederholen Sie «Passphrase ändern» mit denselben
                  Angaben wie beim ersten Versuch. Sollte eine Datei als beschädigt gemeldet werden, stellen Sie sie wieder her oder entfernen Sie sie aus dem
                  Ordner.
                </p>
              )}
              {status.syncEncryption?.encrypted && status.syncEncryption.unlocked && (chgForm || status.syncEncryption.changing) && (
                <>
                  <p>
                    <label>
                      Alte Passphrase{" "}
                      <input type="password" autoComplete="current-password" value={oldPass} onChange={(e) => setOldPass(e.target.value)} />
                    </label>{" "}
                    <label>
                      Neue Passphrase{" "}
                      <input type="password" autoComplete="new-password" value={newPass} onChange={(e) => setNewPass(e.target.value)} />
                    </label>{" "}
                    <label>
                      Wiederholen{" "}
                      <input type="password" autoComplete="new-password" value={newPass2} onChange={(e) => setNewPass2(e.target.value)} />
                    </label>{" "}
                    <button
                      type="button"
                      disabled={busy || changePassphraseProblem(oldPass, newPass, newPass2) !== null}
                      onClick={() => void changePassphrase()}
                    >
                      Passphrase ändern
                    </button>{" "}
                    {!status.syncEncryption.changing && (
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => {
                          setChgForm(false);
                          setOldPass("");
                          setNewPass("");
                          setNewPass2("");
                        }}
                      >
                        Abbrechen
                      </button>
                    )}
                  </p>
                  <p className={changePassphraseProblem(oldPass, newPass, newPass2) && newPass ? "warn-text" : "muted"}>
                    {(newPass && changePassphraseProblem(oldPass, newPass, newPass2)) ||
                      "Alle Dateien im Ordner werden mit der neuen Passphrase neu verschlüsselt; bricht es ab, lässt es sich mit denselben Angaben wiederholen und nichts wird unlesbar. Es gibt weiterhin keine Wiederherstellung."}
                  </p>
                </>
              )}
              {status.syncEncryption?.encrypted && status.syncEncryption.unlocked && (
                <p>
                  <span className="ok">Verschlüsselt und entsperrt</span>{" "}
                  <span className="muted">(XChaCha20-Poly1305, Schlüssel aus der Passphrase mit Argon2id).</span>{" "}
                  {status.syncPassphraseStored && (
                    <button type="button" disabled={busy} onClick={() => void run(async () => (await syncPassphraseForget(), "Passphrase auf diesem Gerät vergessen."))}>
                      Passphrase hier vergessen
                    </button>
                  )}{" "}
                  {!chgForm && !status.syncEncryption.changing && (
                    <button type="button" disabled={busy} onClick={() => setChgForm(true)}>
                      Passphrase ändern …
                    </button>
                  )}{" "}
                  <button type="button" disabled={busy} onClick={() => void disableEncryption()}>
                    Verschlüsselung ausschalten
                  </button>
                </p>
              )}
            </>
          )}
          {report && report.problems.length > 0 && (
            <ul className="warn">
              {report.problems.map((p) => (
                <li key={p}>{p}</li>
              ))}
            </ul>
          )}
          {report && report.foreignFiles > 0 && <p className="muted">{report.foreignFiles} Datei(en) im Ordner gehören nicht zum Abgleich und werden ignoriert.</p>}
          {status.conflicts.length > 0 && (
            <>
              <h3>Konflikte</h3>
              {status.conflicts.map((c) => (
                <div key={c.projectId} className="conflict">
                  <p>
                    <strong>{c.localTitle ?? c.remoteTitle ?? c.projectId}</strong> · {CONFLICT_TEXT[c.kind]} (erkannt {stamp(c.detectedAt)})
                    <br />
                    <span className="muted">{conflictSides(c)}</span>
                  </p>
                  <p>
                    {conflictChoices(c.kind, c.projectId).map((o) => (
                      <button
                        key={o.choice}
                        type="button"
                        disabled={busy}
                        title={o.hint}
                        onClick={() =>
                          void run(async () => {
                            const r = await syncResolve(c.projectId, o.choice);
                            onLibraryChanged();
                            return `${o.label}: ${o.hint}${r.copyId ? " Die Kopie ist angelegt." : ""}`;
                          })
                        }
                      >
                        {o.label}
                      </button>
                    ))}
                  </p>
                </div>
              ))}
            </>
          )}

          <h3>Sicherungen</h3>
          <p>
            <button type="button" disabled={busy} onClick={() => void run(async () => `Sicherung ${await backupNow()} angelegt.`)}>
              Jetzt sichern
            </button>{" "}
            <span className="muted">
              Täglich beim ersten Start, {status.settings.backupDays} Tage aufbewahrt, in <code>{status.backupDir}</code>.
            </span>
          </p>
          {status.backups.length === 0 ? (
            <p className="muted">Noch keine Sicherung.</p>
          ) : (
            <table className="bodies" aria-label="Sicherungen">
              <thead>
                <tr>
                  <th>Sicherung</th>
                  <th>Grösse</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {status.backups.map((b) => (
                  <tr key={b.name}>
                    <td>{b.name}</td>
                    <td className="num">{formatBytes(b.sizeBytes)}</td>
                    <td>
                      <button type="button" disabled={busy} onClick={() => void restoreBackup(b.name)}>
                        Wiederherstellen …
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          <h3>Versionen</h3>
          <p>
            <select value={versionsFor} onChange={(e) => setVersionsFor(e.target.value)} aria-label="Projekt für Versionen">
              <option value="">Projekt wählen …</option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.title}
                </option>
              ))}
            </select>{" "}
            <span className="muted">Bei jedem Speichern bleibt die bisherige Fassung erhalten (die letzten {status.settings.versionsKeep}).</span>
          </p>
          {versionsFor && versions.length === 0 && <p className="muted">Keine früheren Fassungen.</p>}
          {versions.length > 0 && (
            <table className="bodies" aria-label="Versionen">
              <thead>
                <tr>
                  <th>Nr.</th>
                  <th>Titel</th>
                  <th>Fassung vom</th>
                  <th>Abgelegt</th>
                  <th>Anlass</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {versions.map((v) => (
                  <tr key={v.versionNo}>
                    <td className="num">{v.versionNo}</td>
                    <td>{v.title}</td>
                    <td>{stamp(v.updatedAt)}</td>
                    <td>{stamp(v.savedAt)}</td>
                    <td>{v.reason}</td>
                    <td>
                      <button
                        type="button"
                        disabled={busy}
                        title="Die aktuelle Fassung bleibt als Version erhalten"
                        onClick={() => void run(async () => `Version ${v.versionNo} von «${(await projectRestoreVersion(v.projectId, v.versionNo)).title}» wiederhergestellt.`)}
                      >
                        Wiederherstellen
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          <h3>Papierkorb</h3>
          {status.trash.length === 0 ? (
            <p className="muted">Leer. Gelöschte Projekte bleiben {status.settings.trashDays} Tage wiederherstellbar.</p>
          ) : (
            <table className="bodies" aria-label="Papierkorb">
              <thead>
                <tr>
                  <th>Projekt</th>
                  <th>Gelöscht</th>
                  <th>Anlass</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {status.trash.map((t) => (
                  <tr key={t.id}>
                    <td>{t.title}</td>
                    <td>{stamp(t.deletedAt)}</td>
                    <td>{t.reason}</td>
                    <td>
                      <button type="button" disabled={busy} onClick={() => void run(async () => `«${(await trashRestore(t.id)).title}» wiederhergestellt.`)}>
                        Wiederherstellen
                      </button>{" "}
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() =>
                          void confirm({
                            title: "Endgültig löschen?",
                            ok: "Endgültig löschen",
                            danger: true,
                            body: <p>«{t.title}» wird aus dem Papierkorb entfernt und lässt sich nicht mehr wiederherstellen (frühere Versionen bleiben bis zu ihrer Grenze).</p>,
                          }).then((ok) => {
                            if (ok) void run(async () => (await trashDelete(t.id), `«${t.title}» endgültig gelöscht.`));
                          })
                        }
                      >
                        Endgültig löschen
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          <h3>Sammlung</h3>
          <p>
            <button type="button" onClick={() => setLibOpen((o) => !o)} aria-expanded={libOpen}>
              {libOpen ? "Frühere Fassungen ausblenden" : "Frühere Fassungen und gelöschte Einträge anzeigen"}
            </button>{" "}
            <span className="muted">
              Ausrüstung, Checklistenvorlagen, Korrekturprofile, gemerkte Orte sowie Linien und Flächen: je Eintrag bleiben die letzten 10 Fassungen erhalten,
              gelöschte Einträge {status.settings.trashDays} Tage.
            </span>
          </p>
          {libOpen && (
            <>
              {libVersions.length === 0 ? (
                <p className="muted">Noch keine früheren Fassungen.</p>
              ) : (
                <table className="bodies" aria-label="Frühere Fassungen der Sammlung">
                  <thead>
                    <tr>
                      <th>Art</th>
                      <th>Name</th>
                      <th>Abgelegt</th>
                      <th>Anlass</th>
                      <th>Unterschied zu heute</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {(libMore ? libVersions : libVersions.slice(0, LIBRARY_ROWS)).map((v) => (
                      <tr key={`${v.kind}:${v.entryId}:${v.versionNo}`}>
                        <td>{v.kindLabel}</td>
                        <td>{v.title}</td>
                        <td>{stamp(v.savedAt)}</td>
                        <td>{v.reason}</td>
                        <td>{v.exists ? changedText(v.changed) || "gleich" : "gelöscht"}</td>
                        <td>
                          <button
                            type="button"
                            disabled={busy}
                            title="Die aktuelle Fassung bleibt als Version erhalten"
                            onClick={() =>
                              void run(async () => {
                                await libraryVersionRestore(v.kind, v.entryId, v.versionNo);
                                onLibraryChanged();
                                return `«${v.title}» auf die Fassung vom ${stamp(v.savedAt)} gesetzt; die bisherige bleibt als Version erhalten.`;
                              })
                            }
                          >
                            Wiederherstellen
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
              {libVersions.length > LIBRARY_ROWS && !libMore && (
                <p>
                  <button type="button" onClick={() => setLibMore(true)}>
                    Alle {libVersions.length} anzeigen
                  </button>
                </p>
              )}
              {libTrash.length === 0 ? (
                <p className="muted">Keine gelöschten Einträge.</p>
              ) : (
                <table className="bodies" aria-label="Gelöschte Einträge der Sammlung">
                  <thead>
                    <tr>
                      <th>Art</th>
                      <th>Name</th>
                      <th>Gelöscht</th>
                      <th>Anlass</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {libTrash.map((t) => (
                      <tr key={`${t.kind}:${t.entryId}`}>
                        <td>{t.kindLabel}</td>
                        <td>{t.title}</td>
                        <td>{stamp(t.deletedAt)}</td>
                        <td>{t.reason}</td>
                        <td>
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() =>
                              void run(async () => {
                                await libraryTrashRestore(t.kind, t.entryId);
                                onLibraryChanged();
                                return `«${t.title}» zurückgeholt.`;
                              })
                            }
                          >
                            Zurückholen
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </>
          )}

          {draft && (
            <p className="settings-row">
              {num(draft.versionsKeep, (n) => setDraft({ ...draft, versionsKeep: n }), "Versionen je Projekt", 1, 200)}{" "}
              {num(draft.backupDays, (n) => setDraft({ ...draft, backupDays: n }), "Sicherungen (Tage)", 1, 90)}{" "}
              {num(draft.trashDays, (n) => setDraft({ ...draft, trashDays: n }), "Papierkorb (Tage)", 1, 365)}{" "}
              <button type="button" disabled={busy} onClick={() => void saveSettings()}>
                Speichern
              </button>
            </p>
          )}
        </>
      )}
    </section>
  );
}
