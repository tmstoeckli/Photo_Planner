import type { ReactNode } from "react";

/**
 * Gruppe innerhalb eines Bereichs: eine Überschrift, die sich ein- und ausklappen lässt, und darunter die
 * zusammengehörigen Felder. Ordnet lange Einstellungsbereiche wie die Bildgestaltung des Suchers.
 */
export function SettingsGroup({ title, hint, defaultOpen = true, children }: { title: string; hint?: string; defaultOpen?: boolean; children: ReactNode }) {
  return (
    <details className="settings-group" open={defaultOpen}>
      <summary>
        {title}
        {hint && <span className="muted"> · {hint}</span>}
      </summary>
      <div className="settings-group-body">{children}</div>
    </details>
  );
}
