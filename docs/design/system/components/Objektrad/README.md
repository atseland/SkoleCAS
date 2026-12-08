# Objektrad

En rad i Utforsk: ett objekt (funksjon, punkt, glider, flate, legeme).

- `.objekt` har tre kolonner:
  - venstre: `.merke-knapp`, som viser og skjuler objektet (`aria-pressed`)
  - midten: matematikken (`.mat`), med eventuell andre linje i `.mat-s` `blekk-dempet`
  - høyre: `.handlinger` med ≈ og ⋯
- Fargemerket viser det samme som tegnes: strek med samme strektype og farge, et punkt eller en liten flate. Fargen er aldri det eneste som skiller to objekter.
- Valgt rad (`.er-valgt`) får `matte-flate` og en ekstra linje med «Analyser *f* ▾».
- Radene kan sorteres etter Rekkefølge, Type eller Avhengighet. Sortert etter type får hver gruppe en overskrift med antall (`.gruppehode`, `.antall`).
