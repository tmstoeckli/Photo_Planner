/**
 * Enter übernimmt die Eingabe: Die meisten Felder übernehmen ihren Wert erst beim Verlassen (`onBlur`). Ein Enter im
 * Feld nimmt ihm deshalb den Fokus, damit derselbe Weg läuft. Ausgenommen sind Felder, die Enter selbst behandeln
 * (`preventDefault`), Suchfelder, Schalter, Regler und Felder mit `data-keep-focus`.
 */

/** Was vom Ereignis gebraucht wird (zum Testen ohne Browser). */
export interface EnterEvent {
  key: string;
  defaultPrevented: boolean;
  isComposing?: boolean;
  shiftKey?: boolean;
  ctrlKey?: boolean;
  altKey?: boolean;
  metaKey?: boolean;
  target: { tagName?: string; type?: string; dataset?: Record<string, string | undefined>; blur?: () => void } | null;
}

const NO_BLUR = new Set(["checkbox", "radio", "button", "submit", "reset", "file", "range", "color", "image", "search"]);

/** Nimmt dem Eingabefeld den Fokus, wenn ein einfaches Enter darin gedrückt wurde; `true`, wenn es das tat. */
export function commitOnEnter(e: EnterEvent): boolean {
  if (e.key !== "Enter" || e.defaultPrevented || e.isComposing || e.shiftKey || e.ctrlKey || e.altKey || e.metaKey) return false;
  const t = e.target;
  if (!t || t.tagName !== "INPUT" || typeof t.blur !== "function") return false;
  if (NO_BLUR.has((t.type ?? "text").toLowerCase()) || t.dataset?.keepFocus !== undefined) return false;
  t.blur();
  return true;
}

/** Hängt die Regel an das Dokument (Bubble-Phase, nach den Handlern der Felder selbst). */
export function installEnterCommit(doc: Document = document): () => void {
  const listener = (e: KeyboardEvent) => void commitOnEnter(e as unknown as EnterEvent);
  doc.addEventListener("keydown", listener);
  return () => doc.removeEventListener("keydown", listener);
}
