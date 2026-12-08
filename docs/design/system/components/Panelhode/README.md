# Panelhode

Panelhodet står øverst i hvert panel og kort: tittel til venstre og få, rolige handlinger til høyre.

- Høyden er `panelhode-hoyde` (60px), med `linje` under. Tittelen er `paneltittel` (Figtree 20 fet).
- **Drill-in:** når panelet viser noe som er åpnet fra Utforsk (Verditabell, Egenskaper, Steg for steg), får hodet en tilbakepil med navnet «Tilbake til Utforsk». Paneler har aldri egne faner.
- Typiske handlinger: Sorter (meny med Rekkefølge, Type og Avhengighet), Steg for steg (`.tekstknapp` med `aria-pressed`) og Vis grafikken (ikonknapp med `aria-pressed`, i CAS og Regneark).
- En meny fra panelhodet skal bare ligge øverst så lenge den er åpen. Ellers ville panelhodet lagt seg over dialoger og den mørke bakgrunnen bak dem.
