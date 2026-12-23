/**
 * Quellenangabe für swisstopo-Höhendaten (Pflicht der Nutzungsbedingungen, Register `swisstopo-geodata`): eine sichtbare Zeile
 * überall dort, wo ein Ergebnis aus swissALTI3D oder swissSURFACE3D gerechnet ist.
 */
export function terrainCredit(sources: { id: string; version: string }[] | undefined | null): string | null {
  const names = new Set<string>();
  for (const s of sources ?? []) {
    if (s.id !== "swisstopo-geodata") continue;
    for (const m of s.version.matchAll(/swiss(?:ALTI|SURFACE)3D/g)) names.add(m[0]);
  }
  return names.size > 0 ? `Höhendaten: ${[...names].join(", ")} © swisstopo` : null;
}
