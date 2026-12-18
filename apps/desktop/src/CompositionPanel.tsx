/**
 * Komposition und Export unter dem Sucher (VIS-007, P3 Etappe 8): Hilfslinien, Hoch-/Querformat, Ziel auf einen
 * Bildpunkt legen (die Ausrichtung rechnet der Kern), Vorlagen und Export als PNG oder JPEG.
 */
import { save } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import type { CameraRig } from "@photoplanner/contracts";
import { aimImagePoint, describeError, exportImage, exportPdfFile, type Scene } from "./api.ts";
import { buildReport, safeFileName, type ReportInput } from "./exchange.ts";
import {
  BUILTIN_TEMPLATES,
  type CompositionTemplate,
  EXPORT_MAX_WIDTH,
  EXPORT_MIN_WIDTH,
  exportFileName,
  exportSize,
  type GuideOptions,
  infoText,
  metadataFields,
  parseTemplates,
  type PlanFacts,
  POINT_PRESETS,
  presetById,
} from "./composition.ts";
import { type ImageFormat, renderViewfinder } from "./exportImage.ts";
import { DISPLAY_TIME_ZONE } from "./project.ts";
import { VIEWFINDER_ID, VIEWFINDER_WIDTH } from "./Viewfinder.tsx";
import type { Crop } from "./crop.ts";

export interface ExportSettings {
  format: ImageFormat;
  width: number;
  /** JPEG-Qualität 0,5 … 1. */
  quality: number;
  infoLine: boolean;
  metadata: boolean;
  /** G2: nur den Beschnittrahmen exportieren (wenn einer gesetzt ist). */
  cropOnly: boolean;
}

export const DEFAULT_EXPORT: ExportSettings = { format: "PNG", width: 3000, quality: 0.92, infoLine: true, metadata: true, cropOnly: false };

interface Props {
  guides: GuideOptions;
  onGuides: (g: GuideOptions) => void;
  orientation: "LANDSCAPE" | "PORTRAIT";
  onOrientation: (o: "LANDSCAPE" | "PORTRAIT") => void;
  /** Was auf den Bildpunkt gelegt wird (z. B. «Ziel Eiger», «Mond»); null = nichts im Bild. */
  subject: string | null;
  onPlace: (presetId: string) => void;
  placeBusy: boolean;
  templates: CompositionTemplate[];
  onSaveTemplate: (name: string, point: string) => void;
  onDeleteTemplate: (id: string) => void;
  onApplyTemplate: (t: CompositionTemplate) => void;
  exportSettings: ExportSettings;
  onExportSettings: (e: ExportSettings) => void;
  frame: { widthMm: number; heightMm: number };
  /** Ein Beschnittrahmen ist gesetzt. */
  hasCrop: boolean;
  onExport: () => void;
  exportBusy: boolean;
  /** Bericht als PDF (PRJ-002); fehlt, wenn kein Bericht möglich ist. */
  onReport?: (() => void) | undefined;
  message: string | null;
  error: string | null;
}

export function CompositionPanel(p: Props) {
  const [point, setPoint] = useState("thirds-tl");
  const [templateId, setTemplateId] = useState("");
  const [widthText, setWidthText] = useState(String(p.exportSettings.width));
  const g = p.guides;
  const e = p.exportSettings;
  const all = [...BUILTIN_TEMPLATES, ...p.templates];
  const chosen = all.find((t) => t.id === templateId) ?? null;
  const size = exportSize(e.width, p.frame);
  const check = (key: keyof GuideOptions, label: string) => (
    <label className="check">
      <input type="checkbox" checked={g[key]} onChange={(ev) => p.onGuides({ ...g, [key]: ev.target.checked })} />
      {label}
    </label>
  );

  return (
    <div className="composition">
      <div className="row">
        <strong>Hilfslinien</strong>
        {check("thirds", "Drittel")}
        {check("golden", "Goldener Schnitt")}
        {check("diagonals", "Diagonalen")}
        {check("center", "Mitte")}
        {check("level", "Waage")}
        <span className="spacer" />
        <label>
          Format
          <select value={p.orientation} onChange={(ev) => p.onOrientation(ev.target.value as "LANDSCAPE" | "PORTRAIT")}>
            <option value="LANDSCAPE">Quer</option>
            <option value="PORTRAIT">Hoch</option>
          </select>
        </label>
      </div>
      <div className="row">
        <label>
          {p.subject ?? "Ziel"} legen auf
          <select value={point} onChange={(ev) => setPoint(ev.target.value)}>
            {POINT_PRESETS.map((x) => (
              <option key={x.id} value={x.id}>
                {x.label}
              </option>
            ))}
          </select>
        </label>
        <button type="button" disabled={!p.subject || p.placeBusy} onClick={() => p.onPlace(point)}>
          Ausrichten
        </button>
        {!p.subject && <span className="muted">Ziel, Himmelsobjekt oder Mond muss vor der Kamera liegen.</span>}
      </div>
      <div className="row">
        <label>
          Vorlage
          <select value={templateId} onChange={(ev) => setTemplateId(ev.target.value)}>
            <option value="">–</option>
            {all.map((t) => (
              <option key={t.id} value={t.id}>
                {t.name}
                {t.builtin ? "" : " (eigene)"}
              </option>
            ))}
          </select>
        </label>
        <button type="button" disabled={!chosen} onClick={() => chosen && p.onApplyTemplate(chosen)}>
          Anwenden
        </button>
        <button
          type="button"
          onClick={() => {
            const name = window.prompt("Name der Vorlage (Hilfslinien, Format und der gewählte Bildpunkt)");
            if (name?.trim()) p.onSaveTemplate(name.trim(), point);
          }}
        >
          Als Vorlage speichern …
        </button>
        {chosen && !chosen.builtin && (
          <button type="button" onClick={() => (p.onDeleteTemplate(chosen.id), setTemplateId(""))}>
            Vorlage löschen
          </button>
        )}
      </div>
      <div className="row">
        <strong>Export</strong>
        <label>
          <select value={e.format} onChange={(ev) => p.onExportSettings({ ...e, format: ev.target.value as ImageFormat })}>
            <option value="PNG">PNG</option>
            <option value="JPEG">JPEG</option>
          </select>
        </label>
        <label>
          Breite [px]
          <input
            type="text"
            inputMode="numeric"
            style={{ width: "5em" }}
            value={widthText}
            onChange={(ev) => setWidthText(ev.target.value)}
            onBlur={() => {
              const w = exportSize(Number(widthText), p.frame).width;
              setWidthText(String(w));
              if (w !== e.width) p.onExportSettings({ ...e, width: w });
            }}
            onKeyDown={(ev) => ev.key === "Enter" && (ev.target as HTMLInputElement).blur()}
            title={`${EXPORT_MIN_WIDTH} bis ${EXPORT_MAX_WIDTH} px`}
          />
        </label>
        <span className="muted">
          → {size.width} × {size.height} px
        </span>
        {e.format === "JPEG" && (
          <label>
            Qualität
            <select value={e.quality} onChange={(ev) => p.onExportSettings({ ...e, quality: Number(ev.target.value) })}>
              {[0.7, 0.8, 0.85, 0.92, 0.97, 1].map((q) => (
                <option key={q} value={q}>
                  {Math.round(q * 100)} %
                </option>
              ))}
            </select>
          </label>
        )}
        <label className="check">
          <input type="checkbox" checked={e.infoLine} onChange={(ev) => p.onExportSettings({ ...e, infoLine: ev.target.checked })} />
          Infozeile im Bild
        </label>
        <label className="check">
          <input type="checkbox" checked={e.metadata} onChange={(ev) => p.onExportSettings({ ...e, metadata: ev.target.checked })} />
          Angaben in der Datei
        </label>
        {p.hasCrop && (
          <label className="check" title="Nur den Beschnittrahmen des Suchers exportieren; Breite wie gewählt, Höhe im Seitenverhältnis des Beschnitts.">
            <input type="checkbox" checked={e.cropOnly} onChange={(ev) => p.onExportSettings({ ...e, cropOnly: ev.target.checked })} />
            nur Beschnitt
          </label>
        )}
        <button type="button" disabled={p.exportBusy} onClick={p.onExport}>
          {p.exportBusy ? "exportiert …" : "Exportieren …"}
        </button>
        {p.onReport && (
          <button type="button" disabled={p.exportBusy} onClick={p.onReport} title="Planung mit Sucherbild, Sonne, Mond und Planeten als PDF (A4)">
            Bericht (PDF) …
          </button>
        )}
      </div>
      {p.message && <p className="ok">{p.message}</p>}
      {p.error && <p className="error">{p.error}</p>}
    </div>
  );
}

// ---------- Zustand und Abläufe ----------

const TEMPLATES_KEY = "photoplanner.compositionTemplates";
const EXPORT_KEY = "photoplanner.exportSettings";

function loadExport(): ExportSettings {
  try {
    const raw = JSON.parse(localStorage.getItem(EXPORT_KEY) ?? "{}") as Partial<ExportSettings>;
    return {
      format: raw.format === "JPEG" ? "JPEG" : "PNG",
      width: exportSize(Number(raw.width ?? DEFAULT_EXPORT.width), { widthMm: 3, heightMm: 2 }).width,
      quality: typeof raw.quality === "number" && raw.quality >= 0.5 && raw.quality <= 1 ? raw.quality : DEFAULT_EXPORT.quality,
      infoLine: raw.infoLine !== false,
      metadata: raw.metadata !== false,
      cropOnly: raw.cropOnly === true,
    };
  } catch {
    return DEFAULT_EXPORT;
  }
}

interface SectionProps {
  scene: Scene;
  rig: CameraRig;
  onRig: (rig: CameraRig) => void;
  guides: GuideOptions;
  onGuides: (g: GuideOptions) => void;
  /** Sucher auf Azimut/Höhe ausrichten (Ausrichtung mit 6 Nachkommastellen). */
  onAim: (azimuthDeg: number, elevationDeg: number) => void;
  /** Bezeichnung des Sucherziels (Zielpunkt), falls einer gesetzt ist. */
  targetLabel: string | null;
  title: string;
  utc: string;
  latitudeDeg: number | null;
  longitudeDeg: number | null;
  /** Beschnittrahmen des Suchers (G2) oder null. */
  crop: Crop | null;
  /** Angaben für den PDF-Bericht (PRJ-002); `null` = kein Bericht. */
  report: (() => ReportInput) | null;
}

/** Was auf einen Bildpunkt gelegt wird: Zielpunkt, sonst Himmelsobjekt, sonst Mond (muss vor der Kamera liegen). */
export function placementSubject(
  scene: Scene,
  targetLabel: string | null,
): { label: string; u: number; v: number } | null {
  const near = (p: { u: number; v: number } | null | undefined) => !!p && Math.abs(p.u) < 20 && Math.abs(p.v) < 20;
  if (scene.target && near(scene.target.image)) return { label: targetLabel ?? "Ziel", ...scene.target.image! };
  const sky = scene.sky?.target;
  if (sky?.image && near(sky.image)) return { label: sky.label, ...sky.image };
  const moon = scene.bodies.find((b) => b.body === "moon");
  if (moon?.image && near(moon.image)) return { label: "Mond", ...moon.image };
  return null;
}

export function CompositionSection(s: SectionProps) {
  const [templates, setTemplates] = useState<CompositionTemplate[]>(() => parseTemplates(localStorage.getItem(TEMPLATES_KEY)));
  const [exp, setExp] = useState<ExportSettings>(loadExport);
  const [placeBusy, setPlaceBusy] = useState(false);
  const [exportBusy, setExportBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const subject = placementSubject(s.scene, s.targetLabel);
  const orientation = s.rig.orientation === "PORTRAIT" ? "PORTRAIT" : "LANDSCAPE";

  const saveTemplates = (t: CompositionTemplate[]) => {
    setTemplates(t);
    localStorage.setItem(TEMPLATES_KEY, JSON.stringify(t));
  };
  const place = async (presetId: string, rigAfter: CameraRig | null) => {
    const preset = presetById(presetId);
    if (!preset || !subject) return;
    setPlaceBusy(true);
    setError(null);
    try {
      const r = await aimImagePoint(
        s.rig,
        { azimuthDeg: s.scene.pointing.azimuthDeg, elevationDeg: s.scene.pointing.elevationDeg },
        { u: subject.u, v: subject.v },
        { u: preset.u, v: preset.v },
        rigAfter,
      );
      if (rigAfter) s.onRig(rigAfter);
      s.onAim(r.azimuthDeg, r.elevationDeg);
      setMessage(`${subject.label} liegt jetzt auf «${preset.label}».`);
    } catch (e) {
      setError(describeError(e));
    } finally {
      setPlaceBusy(false);
    }
  };
  const facts = (): PlanFacts => ({
    title: s.title || "PhotoPlanner Pro",
    utc: s.utc,
    timeZone: DISPLAY_TIME_ZONE,
    latitudeDeg: s.latitudeDeg,
    longitudeDeg: s.longitudeDeg,
    rigLabel: s.rig.label,
    focalLengthMm: s.rig.focalLengthMm,
    orientation,
    azimuthDeg: s.scene.pointing.azimuthDeg,
    elevationDeg: s.scene.pointing.elevationDeg,
    rollDeg: s.scene.pointing.rollDeg,
  });
  const doExport = async () => {
    const svg = document.getElementById(VIEWFINDER_ID);
    if (!(svg instanceof SVGSVGElement)) return;
    setError(null);
    setMessage(null);
    const f = facts();
    const path = await save({
      defaultPath: exportFileName(s.utc, DISPLAY_TIME_ZONE, exp.format),
      filters: [exp.format === "PNG" ? { name: "PNG", extensions: ["png"] } : { name: "JPEG", extensions: ["jpg", "jpeg"] }],
    });
    if (!path) return;
    setExportBusy(true);
    try {
      const frame = s.scene.fieldOfView.frame;
      const c = exp.cropOnly ? s.crop : null;
      const size = exportSize(exp.width, c ? { widthMm: c.w * frame.widthMm, heightMm: c.h * frame.heightMm } : frame);
      const info = infoText(f);
      const vh = (VIEWFINDER_WIDTH * frame.heightMm) / frame.widthMm;
      const viewBox = c ? { x: c.x * VIEWFINDER_WIDTH, y: c.y * vh, w: c.w * VIEWFINDER_WIDTH, h: c.h * vh } : undefined;
      const data = await renderViewfinder(svg, size, exp.format, exp.quality, exp.infoLine ? info : null, viewBox);
      const bytes = await exportImage(
        path,
        exp.format,
        data,
        exp.metadata ? { title: f.title, description: info, fields: metadataFields(f) } : null,
      );
      setMessage(
        `Gespeichert: ${path} (${size.width} × ${size.height} px, ${(bytes / 1_048_576).toLocaleString("de-CH", { maximumFractionDigits: 1 })} MB)`,
      );
    } catch (e) {
      setError(describeError(e));
    } finally {
      setExportBusy(false);
    }
  };

  const doReport = async () => {
    if (!s.report) return;
    setError(null);
    setMessage(null);
    const input = s.report();
    const path = await save({ defaultPath: safeFileName(s.title || "Bericht", "pdf"), filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!path) return;
    setExportBusy(true);
    try {
      const svg = document.getElementById(VIEWFINDER_ID);
      const frame = s.scene.fieldOfView.frame;
      const jpeg =
        svg instanceof SVGSVGElement ? await renderViewfinder(svg, exportSize(1600, frame), "JPEG", 0.9, null) : null;
      const r = await exportPdfFile(path, buildReport(input, jpeg));
      setMessage(
        `Gespeichert: ${path} (${(r.bytes / 1024).toLocaleString("de-CH", { maximumFractionDigits: 0 })} KB${jpeg ? "" : ", ohne Sucherbild: Sucher nicht geöffnet"})`,
      );
    } catch (e) {
      setError(describeError(e));
    } finally {
      setExportBusy(false);
    }
  };

  return (
    <CompositionPanel
      guides={s.guides}
      onGuides={s.onGuides}
      orientation={orientation}
      onOrientation={(o) => s.onRig({ ...s.rig, orientation: o })}
      subject={subject?.label ?? null}
      onPlace={(id) => void place(id, null)}
      placeBusy={placeBusy}
      templates={templates}
      onSaveTemplate={(name, point) =>
        saveTemplates([...templates, { id: crypto.randomUUID(), name, guides: s.guides, point, orientation }])
      }
      onDeleteTemplate={(id) => saveTemplates(templates.filter((t) => t.id !== id))}
      onApplyTemplate={(t) => {
        s.onGuides(t.guides);
        const rigAfter = t.orientation && t.orientation !== orientation ? { ...s.rig, orientation: t.orientation } : null;
        if (t.point && subject) void place(t.point, rigAfter);
        else if (rigAfter) s.onRig(rigAfter);
      }}
      exportSettings={exp}
      onExportSettings={(e) => {
        setExp(e);
        localStorage.setItem(EXPORT_KEY, JSON.stringify(e));
      }}
      frame={s.scene.fieldOfView.frame}
      hasCrop={s.crop !== null}
      onExport={() => void doExport()}
      onReport={s.report ? () => void doReport() : undefined}
      exportBusy={exportBusy}
      message={message}
      error={error}
    />
  );
}
