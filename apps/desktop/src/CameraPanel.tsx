/**
 * Kamera-Auswahl in der Seitenleiste (CAM-001): Kamera, Objektiv, Konverter, Crop, Bildformat,
 * Ausrichtung und Fokus. Die Auswahl wird zu einem CameraRig zusammengestellt; gerechnet wird im Kern.
 */
import { FoldToggle, useFold } from "./layout.tsx";
import { useEffect, useState } from "react";
import type { CameraRig } from "@photoplanner/contracts";
import type { FieldOfView, Result } from "./api.ts";
import {
  ASPECT_RATIOS,
  choiceFromRig,
  composeRig,
  sourceText,
  type CameraBodyProfile,
  type EquipmentProfile,
  type LensProfile,
  type Lookup,
  type RigChoice,
  type TeleconverterProfile,
} from "./equipment.ts";

const fmt = (v: number, digits = 1) => v.toLocaleString("de-CH", { maximumFractionDigits: digits, useGrouping: false });
const parse = (t: string) => Number(t.trim().replace(",", "."));

/** Zahlenfeld, das erst beim Verlassen oder mit Enter übernimmt (keine Sprünge beim Tippen). */
export function NumField({
  label,
  value,
  onCommit,
  placeholder,
  allowEmpty = false,
  title,
}: {
  label: string;
  value: number | null;
  onCommit: (v: number | null) => void;
  placeholder?: string;
  allowEmpty?: boolean;
  title?: string;
}) {
  const [text, setText] = useState(value === null ? "" : String(value));
  useEffect(() => setText(value === null ? "" : String(value)), [value]);
  const v = parse(text);
  const empty = text.trim() === "";
  const bad = empty ? !allowEmpty : !Number.isFinite(v) || v <= 0;
  const commit = () => {
    if (empty && allowEmpty) onCommit(null);
    else if (!bad) onCommit(v);
    else setText(value === null ? "" : String(value));
  };
  return (
    <label title={title}>
      {label}
      <input
        inputMode="decimal"
        value={text}
        placeholder={placeholder}
        aria-invalid={bad}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit();
        }}
      />
    </label>
  );
}

export function CameraPanel({
  rig,
  profiles,
  find,
  fov,
  onChange,
  onManage,
}: {
  rig: CameraRig;
  /** Alle verfügbaren Profile (mitgeliefert, Bibliothek, nur im Projekt). */
  profiles: EquipmentProfile[];
  find: Lookup;
  fov: Result<FieldOfView> | null;
  onChange: (rig: CameraRig, used: EquipmentProfile[]) => void;
  onManage: () => void;
}) {
  const choice = choiceFromRig(rig, find);
  const [notes, setNotes] = useState<string[]>([]);
  const bodies = profiles.filter((p): p is CameraBodyProfile => p.kind === "CAMERA_BODY");
  const lenses = profiles.filter((p): p is LensProfile => p.kind === "LENS");
  const tcs = profiles.filter((p): p is TeleconverterProfile => p.kind === "TELECONVERTER");
  // Verweis auf ein Profil, das weder in Bibliothek noch Projekt liegt (z. B. gelöscht).
  const missing = [rig.cameraBodyId, rig.lensId, rig.teleconverterId].filter((id) => id !== undefined && !find(id));

  const apply = (patch: Partial<RigChoice>) => {
    const { rig: next, notes } = composeRig(rig, { ...choice, ...patch });
    setNotes(notes);
    const used = [next.cameraBodyId, next.lensId, next.teleconverterId]
      .map((id) => find(id))
      .filter((p): p is EquipmentProfile => p !== undefined);
    onChange(next, used);
  };

  const { body, lens, tc } = choice;
  const zoom = lens && lens.focalLengthMinMm < lens.focalLengthMaxMm;
  const aspects = body ? ASPECT_RATIOS.filter((a) => body.aspectRatios.includes(a)) : ASPECT_RATIOS;
  const frame = fov?.value.frame;

  return (
    <section {...useFold("camera")}>
      <h2>
        <FoldToggle id="camera" label="Kamera" />
        Kamera
      </h2>
      <label>
        Kamera
        <select
          value={body?.id ?? ""}
          onChange={(e) => {
            const b = bodies.find((p) => p.id === e.target.value) ?? null;
            apply({ body: b, crop: b ? choice.crop && b.cropModeFactor !== undefined : choice.crop });
          }}
        >
          <option value="">Von Hand (Sensormasse eingeben)</option>
          {bodies.map((p) => (
            <option key={p.id} value={p.id}>
              {p.label}
            </option>
          ))}
        </select>
      </label>
      {!body && (
        <div className="row">
          <NumField label="Sensor B [mm]" value={choice.sensorWidthMm} onCommit={(v) => v !== null && apply({ sensorWidthMm: v })} />
          <NumField label="Sensor H [mm]" value={choice.sensorHeightMm} onCommit={(v) => v !== null && apply({ sensorHeightMm: v })} />
        </div>
      )}
      <label>
        Objektiv
        <select
          value={lens?.id ?? ""}
          onChange={(e) => {
            const l = lenses.find((p) => p.id === e.target.value) ?? null;
            apply({ lens: l, tc: l?.teleconverterCompatible ? tc : null });
          }}
        >
          <option value="">Von Hand (Brennweite eingeben)</option>
          {lenses.map((p) => (
            <option key={p.id} value={p.id}>
              {p.label}
            </option>
          ))}
        </select>
      </label>
      <div className="row">
        {(!lens || zoom) && (
          <NumField
            label={lens ? `Brennweite ${fmt(lens.focalLengthMinMm)}–${fmt(lens.focalLengthMaxMm)} mm` : "Brennweite [mm]"}
            value={Math.round(choice.lensFocalMm * 1000) / 1000}
            onCommit={(v) => v !== null && apply({ lensFocalMm: v })}
          />
        )}
        <label>
          Telekonverter
          <select
            value={tc?.id ?? ""}
            disabled={!lens?.teleconverterCompatible}
            title={lens ? undefined : "Nur mit Objektivprofil"}
            onChange={(e) => apply({ tc: tcs.find((p) => p.id === e.target.value) ?? null })}
          >
            <option value="">ohne</option>
            {tcs.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="row">
        <label>
          Format
          <select
            value={choice.orientation}
            onChange={(e) => apply({ orientation: e.target.value as CameraRig["orientation"] })}
          >
            <option value="LANDSCAPE">Quer</option>
            <option value="PORTRAIT">Hoch</option>
          </select>
        </label>
        <label>
          Bildformat
          <select value={choice.aspectRatio} onChange={(e) => apply({ aspectRatio: e.target.value as RigChoice["aspectRatio"] })}>
            {aspects.map((a) => (
              <option key={a} value={a}>
                {a === "NATIVE" ? "Sensorformat" : a}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="row">
        {body?.cropModeFactor !== undefined && (
          <label>
            Ausschnitt
            <select value={choice.crop ? "crop" : "full"} onChange={(e) => apply({ crop: e.target.value === "crop" })}>
              <option value="full">Ganzer Sensor</option>
              <option value="crop">Crop-Modus ({fmt(body.cropModeFactor, 2)}×)</option>
            </select>
          </label>
        )}
        <NumField
          label="Fokus [m]"
          value={choice.focusDistanceM}
          allowEmpty
          placeholder="∞"
          title="Leer = Unendlich. Wirkt auf den Bildwinkel, wenn das Objektivprofil Fokus-Breathing angibt."
          onCommit={(v) => apply({ focusDistanceM: v })}
        />
      </div>
      {notes.map((n) => (
        <p key={n} className="notice">
          {n}
        </p>
      ))}
      {missing.length > 0 && (
        <p className="error">Profil nicht gefunden ({missing.join(", ")}): Werte stammen aus dem gespeicherten Rig.</p>
      )}
      {fov && frame && (
        <p className="muted">
          Bildwinkel {fmt(fov.value.horizontalDeg, 3)}° × {fmt(fov.value.verticalDeg, 3)}° · Brennweite{" "}
          {fmt(frame.focalLengthMm, 1)} mm
          {tc ? ` (${fmt(choice.lensFocalMm)} mm × ${fmt(tc.factor, 2)})` : ""}
          {frame.focalLengthMm !== rig.focalLengthMm ? " wirksam (Fokus-Breathing)" : ""} · Bildfeld {fmt(frame.widthMm, 2)} ×{" "}
          {fmt(frame.heightMm, 2)} mm
        </p>
      )}
      {fov?.warnings.map((w) => (
        <p key={w.message} className="notice">
          {w.message}
        </p>
      ))}
      {[body, lens, tc]
        .filter((p): p is NonNullable<typeof p> => p !== null)
        .filter((p) => !p.source.verified)
        .map((p) => (
          <p key={p.id} className="muted">
            {p.label}: {sourceText(p)}
            {p.source.note ? ` – ${p.source.note}` : ""}
          </p>
        ))}
      <button type="button" onClick={onManage}>
        Profile verwalten …
      </button>
    </section>
  );
}
