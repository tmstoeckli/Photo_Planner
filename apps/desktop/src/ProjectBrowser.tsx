/**
 * Projektliste als Ordnerbaum mit Suchfilter und Favoriten (PRJ-001, P3 Etappe 6).
 */
import { useState } from "react";
import type { ProjectSummary } from "./api.ts";
import { filterProjects, folderTree, type FolderNode } from "./sessions.ts";

interface Props {
  projects: ProjectSummary[];
  activeId: string;
  onOpen: (id: string) => void;
  onDelete: (p: ProjectSummary) => void;
}

export function ProjectBrowser({ projects, activeId, onOpen, onDelete }: Props) {
  const [query, setQuery] = useState("");
  const [favorites, setFavorites] = useState(false);
  const shown = filterProjects(projects, query, favorites);
  const root = folderTree(shown);
  const filtered = query.trim() !== "" || favorites;

  const item = (p: ProjectSummary) => (
    <li key={p.id} className={p.id === activeId ? "active" : ""}>
      <button type="button" className="link" onClick={() => onOpen(p.id)} title={p.tags?.length ? `Tags: ${p.tags.join(", ")}` : undefined}>
        {p.favorite ? "★ " : ""}
        {p.title}
      </button>
      <span className="muted">
        {p.category ? ` · ${p.category}` : ""}
        {p.sessions ? ` · ${p.sessions} ${p.sessions === 1 ? "Einsatz" : "Einsätze"}` : ""}
      </span>
      <button type="button" className="link danger" aria-label={`${p.title} löschen`} onClick={() => onDelete(p)}>
        ×
      </button>
    </li>
  );

  const folder = (n: FolderNode) => (
    <details key={n.path} open={filtered || undefined} className="folder">
      <summary>
        📁 {n.name} <span className="muted">({n.count})</span>
      </summary>
      <ul className="projects">
        {n.folders.map(folder)}
        {n.projects.map(item)}
      </ul>
    </details>
  );

  return (
    <div className="project-browser">
      <div className="row">
        <input
          type="search"
          placeholder="Suchen (Titel, Ordner, Kategorie, Tags)"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          aria-label="Projekte suchen"
        />
        <label className="check">
          <input type="checkbox" checked={favorites} onChange={(e) => setFavorites(e.target.checked)} /> nur ★
        </label>
      </div>
      {shown.length === 0 ? (
        <p className="muted">{projects.length === 0 ? "Noch keine gespeicherten Projekte." : "Kein Projekt passt zum Filter."}</p>
      ) : (
        <ul className="projects">
          {root.folders.map(folder)}
          {root.projects.map(item)}
        </ul>
      )}
    </div>
  );
}
