/**
 * Ergebnisdetails (FR-003): Methode, Datenquellen mit Version/Dateistand, Rechenzeitpunkt,
 * Unsicherheit und Hinweise auf Einflussgrössen eines Rechenergebnisses aus dem Kern.
 */
import type { Result } from "./api.ts";
import { terrainCredit } from "./credit.ts";

const STATUS: Record<string, string> = {
  bounded: "durch Tests belegte Schranke",
  estimated: "geschätzt",
  unknown: "nicht quantifiziert",
};

export function ResultDetails({ result }: { result: Result<unknown> }) {
  const u = result.uncertainty;
  const credit = terrainCredit(result.sources);
  return (
    <>
    {credit && <p className="muted credit">{credit}</p>}
    <details className="result-details">
      <summary>Ergebnisdetails</summary>
      <dl>
        <dt>Methode</dt>
        <dd>
          {result.method.description} <span className="muted">({result.method.id}{result.method.implementationVersion ? `, Kern ${result.method.implementationVersion}` : ""})</span>
        </dd>
        <dt>Quellen</dt>
        <dd>{result.sources.length ? result.sources.map((s) => `${s.id} ${s.version}`).join(" · ") : "keine externen Daten"}</dd>
        <dt>Berechnet</dt>
        <dd>{result.calculatedAt ? new Date(result.calculatedAt).toLocaleString("de-CH") : "–"}</dd>
        <dt>Unsicherheit</dt>
        <dd>
          {STATUS[u.status] ?? u.status}
          {u.magnitude !== undefined && ` ±${u.magnitude}${u.unit ? ` ${u.unit}` : ""}`}
          {u.note && ` – ${u.note}`}
        </dd>
        {result.warnings.length > 0 && (
          <>
            <dt>Einflussgrössen</dt>
            <dd>
              <ul>
                {result.warnings.map((w, i) => (
                  <li key={`${w.code}-${i}`}>{w.message}</li>
                ))}
              </ul>
            </dd>
          </>
        )}
      </dl>
    </details>
    </>
  );
}
