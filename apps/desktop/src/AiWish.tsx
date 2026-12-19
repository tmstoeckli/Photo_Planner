/**
 * Wunsch in Worten (SRCH-005, AI-001; ADR-0042): Ein lokales Modell übersetzt den Wunsch in Suchfilter. Die Antwort wird vom Kern
 * geprüft; die App zeigt die Interpretation zur Korrektur, bevor gesucht wird. Gerechnet wird nicht von der KI, sondern von der Suche.
 */
import { useState } from "react";
import { aiInterpretSearch, aiListModels, type AiInterpretation } from "./api.ts";
import { applyIntent, type SearchForm } from "./search.ts";

const KEY_ENDPOINT = "pp.ai.endpoint";
const KEY_MODEL = "pp.ai.model";
const DEFAULT_ENDPOINT = "http://127.0.0.1:11434";

const read = (key: string, fallback: string) => {
  try {
    return window.localStorage.getItem(key) ?? fallback;
  } catch {
    return fallback;
  }
};
const write = (key: string, value: string) => {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    /* Speicher gesperrt: Einstellung gilt nur bis zum Schliessen. */
  }
};
const errorText = (e: unknown) =>
  typeof e === "object" && e !== null && "message" in e ? String((e as { message: unknown }).message) : String(e);
const todayLocal = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

interface Props {
  form: SearchForm;
  onChange: (f: SearchForm) => void;
  targets: { id: string; label: string }[];
}

export function AiWish({ form, onChange, targets }: Props) {
  const [endpoint, setEndpoint] = useState(() => read(KEY_ENDPOINT, DEFAULT_ENDPOINT));
  const [model, setModel] = useState(() => read(KEY_MODEL, ""));
  const [models, setModels] = useState<string[]>([]);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<{ ai: AiInterpretation; applied: string[]; notes: string[] } | null>(null);

  const loadModels = async () => {
    setBusy(true);
    setError(null);
    try {
      const list = await aiListModels(endpoint);
      write(KEY_ENDPOINT, endpoint);
      setModels(list);
      if (!list.length) setError("Der Modellserver hat kein Modell geladen. Zuerst ein Modell installieren (z. B. mit «ollama pull»).");
      else if (!list.includes(model)) {
        const first = list[0] ?? "";
        setModel(first);
        write(KEY_MODEL, first);
      }
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const interpret = async () => {
    setBusy(true);
    setError(null);
    setResult(null);
    try {
      write(KEY_ENDPOINT, endpoint);
      write(KEY_MODEL, model);
      const ai = await aiInterpretSearch(endpoint, model, text, todayLocal(), targets.map((t) => t.label));
      const { form: next, applied, notes } = applyIntent(form, ai.intent, targets);
      onChange(next);
      setResult({ ai, applied, notes });
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <fieldset className="ai-wish">
      <legend>Wunsch in Worten (lokale KI)</legend>
      <p className="muted">
        Ein Modell auf Ihrem Rechner übersetzt den Wunsch in die Felder unten. Es gehen nur der Wunsch, das heutige Datum und die Namen der Ziele an den
        Modellserver, nichts ins Netz. Die KI rechnet nichts: Winkel, Zeiten und Treffer kommen allein aus der Suche. Prüfen Sie die Felder, bevor Sie suchen.
      </p>
      <div className="row">
        <label>
          Modellserver (eigener Rechner)
          <input value={endpoint} onChange={(e) => setEndpoint(e.target.value)} spellCheck={false} />
        </label>
        <button type="button" onClick={() => void loadModels()} disabled={busy}>
          Modelle laden
        </button>
        <label>
          Modell
          {models.length ? (
            <select
              value={model}
              onChange={(e) => {
                setModel(e.target.value);
                write(KEY_MODEL, e.target.value);
              }}
            >
              {models.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
            </select>
          ) : (
            <input value={model} onChange={(e) => setModel(e.target.value)} placeholder="z. B. llama3.2" spellCheck={false} />
          )}
        </label>
      </div>
      <label>
        Ihr Wunsch
        <textarea
          rows={2}
          maxLength={500}
          value={text}
          placeholder="z. B. Vollmond hinter dem Eiger, im Winter, zur blauen Stunde"
          onChange={(e) => setText(e.target.value)}
        />
      </label>
      <div className="row">
        <button type="button" onClick={() => void interpret()} disabled={busy || !text.trim() || !model.trim()}>
          {busy ? "Die KI arbeitet …" : "In Suchfelder übersetzen"}
        </button>
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {result && (
        <div className="ai-result" aria-live="polite">
          <p>
            <strong>So hat die KI den Wunsch verstanden</strong> (Modell {result.ai.model}; die Felder unten sind angepasst, bitte prüfen):
          </p>
          {result.applied.length ? (
            <ul>
              {result.applied.map((a) => (
                <li key={a}>{a}</li>
              ))}
            </ul>
          ) : (
            <p className="muted">Es wurde kein Feld gesetzt.</p>
          )}
          {[...result.notes, ...result.ai.intent.unclear.map((u) => `Unklar: ${u}`)].map((n) => (
            <p key={n} className="muted">
              {n}
            </p>
          ))}
          {result.ai.rejected.length > 0 && (
            <p className="muted">Ungültige Angaben der KI wurden nicht übernommen: {result.ai.rejected.join("; ")}.</p>
          )}
          {result.ai.ignored.length > 0 && (
            <p className="muted">
              Fremde Angaben der KI wurden ignoriert ({result.ai.ignored.join(", ")}): Die KI darf keine astronomischen Werte liefern.
            </p>
          )}
        </div>
      )}
    </fieldset>
  );
}
