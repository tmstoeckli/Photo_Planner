/**
 * Export des Suchers als Bild (VIS-007, P3 Etappe 8): das Sucher-SVG wird unverändert (gleiche viewBox, gleiche
 * Elemente) in der gewählten Grösse gerastert. Die Stile der Sucher-Klassen kommen als <style> ins SVG, damit es
 * auch ausserhalb der Seite gleich aussieht. Optional eine Infozeile am unteren Bildrand.
 */
import { infoBarHeight } from "./composition.ts";

export type ImageFormat = "PNG" | "JPEG";

/** CSS-Regeln, die den Sucher betreffen (Klassen «vf-…» und «viewfinder»). */
function viewfinderCss(): string {
  const out: string[] = [];
  for (const sheet of Array.from(document.styleSheets)) {
    let rules: CSSRuleList;
    try {
      rules = sheet.cssRules;
    } catch {
      continue;
    }
    for (const r of Array.from(rules)) {
      if (r instanceof CSSStyleRule && /\.(vf-|viewfinder)/.test(r.selectorText)) out.push(r.cssText);
    }
  }
  return out.join("\n");
}

/** Eigenständiges SVG des Suchers in der Grösse des Exports. */
export function standaloneSvg(svg: SVGSVGElement, width: number, height: number, viewBox?: { x: number; y: number; w: number; h: number }): string {
  const clone = svg.cloneNode(true) as SVGSVGElement;
  clone.setAttribute("xmlns", "http://www.w3.org/2000/svg");
  clone.setAttribute("width", String(width));
  clone.setAttribute("height", String(height));
  clone.setAttribute("preserveAspectRatio", "none");
  clone.removeAttribute("class");
  clone.removeAttribute("id");
  // Bedienelemente (Beschnittrahmen) gehören nicht ins Bild.
  clone.querySelectorAll(".no-export").forEach((n) => n.remove());
  if (viewBox) clone.setAttribute("viewBox", `${viewBox.x} ${viewBox.y} ${viewBox.w} ${viewBox.h}`);
  const style = document.createElementNS("http://www.w3.org/2000/svg", "style");
  style.textContent = `${viewfinderCss()}\ntext { font-family: system-ui, "Segoe UI", sans-serif; }`;
  clone.insertBefore(style, clone.firstChild);
  return new XMLSerializer().serializeToString(clone);
}

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("Sucherbild konnte nicht gerastert werden"));
    img.src = url;
  });
}

/** Rastert den Sucher; Ergebnis als Base64 (ohne Präfix). */
export async function renderViewfinder(
  svg: SVGSVGElement,
  size: { width: number; height: number },
  format: ImageFormat,
  quality: number,
  info: string | null,
  viewBox?: { x: number; y: number; w: number; h: number },
): Promise<string> {
  const url = URL.createObjectURL(new Blob([standaloneSvg(svg, size.width, size.height, viewBox)], { type: "image/svg+xml" }));
  try {
    const img = await loadImage(url);
    const canvas = document.createElement("canvas");
    canvas.width = size.width;
    canvas.height = size.height;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Kein Zeichenbereich verfügbar");
    ctx.fillStyle = "#000";
    ctx.fillRect(0, 0, size.width, size.height);
    ctx.drawImage(img, 0, 0, size.width, size.height);
    if (info) {
      const bar = infoBarHeight(size.height);
      ctx.fillStyle = "rgba(0, 0, 0, 0.62)";
      ctx.fillRect(0, size.height - bar, size.width, bar);
      ctx.fillStyle = "#fff";
      ctx.font = `${Math.round(bar * 0.62)}px system-ui, "Segoe UI", sans-serif`;
      ctx.textBaseline = "middle";
      let text = info;
      const max = size.width - bar;
      while (text.length > 4 && ctx.measureText(text).width > max) text = `${text.slice(0, -2).trimEnd()}…`;
      ctx.fillText(text, bar / 2, size.height - bar / 2);
    }
    const blob = await new Promise<Blob>((resolve, reject) =>
      canvas.toBlob(
        (b) => (b ? resolve(b) : reject(new Error("Bild konnte nicht erzeugt werden"))),
        format === "PNG" ? "image/png" : "image/jpeg",
        quality,
      ),
    );
    const bytes = new Uint8Array(await blob.arrayBuffer());
    let bin = "";
    for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(bin);
  } finally {
    URL.revokeObjectURL(url);
  }
}
