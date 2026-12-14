# ADR-0003: Zeitbasis – UTC, Zeitzonen, Zeitskalen

- Status: Akzeptiert (P0)
- Bezug: FR-002, Masterprompt §8.1/§8.3, T-02/GC-02

## Entscheidung
1. **Interne Zeitpunkte:** `UtcInstant` (chrono `DateTime<Utc>`, ns-Auflösung). Eingabe nur als
   ISO 8601 mit `Z`; Offsets wie `+02:00` werden abgewiesen, damit keine stille Umrechnung passiert.
2. **Lokale Zeit** nur an Schnittstellen, mit IANA-Zeitzone (`chrono-tz`, eingebettete tzdb).
   `resolve_local_time` liefert ausdrücklich `Unique`, `Ambiguous{earlier, later}` oder
   `NonExistent{shifted_forward}`. Erst eine bewusste `AmbiguityPolicy` (`Reject`, `Earlier`, `Later`)
   erzeugt einen Zeitpunkt. Standard für Benutzereingaben: `Reject` und Rückfrage in der UI.
3. **Zeitskalen:** TAI über eingebettete IERS-Schaltsekundentabelle (ab 1972), TT = TAI + 32,184 s,
   TDB über die Näherung nach USNO Circular 179 (Unsicherheit wenige 10 µs).
   **UT1 nur mit übergebenem UT1−UTC**; ohne Wert wird nichts geschätzt (`jdUt1 = null`).
4. **Julianisches Datum** zweiteilig (`jd1 + jd2`) wie in SOFA/ERFA.

## Bekannte Grenzen
- Zeitpunkte innerhalb einer Schaltsekunde (23:59:60) werden abgewiesen.
- Vor 1972 keine Zeitskalen-Umrechnung (Fehler `E_UTC_BEFORE_1972`).
- Die Schaltsekundentabelle ist bis 2026-06-28 bestätigt hinterlegt; spätere Zeitpunkte erhalten
  die Warnung `LEAP_SECOND_TABLE_EXPIRED`. **Aktueller Stand von IERS Bulletin C ist zu prüfen und
  nachzutragen** – das betrifft auch das heutige Datum.
- Ob für Mond-Topozentrik UT1 nötig ist (|UT1−UTC| < 0,9 s ≈ bis 0,004° Erddrehung), entscheidet ADR-02.
