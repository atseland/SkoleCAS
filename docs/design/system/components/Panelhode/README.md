Kode: ui/src/components/Panelhode.tsx, ui/src/components/Workspace.tsx

# Panelhode

Panelhodet står øverst i et panel eller kort: tittel til venstre og få, rolige handlinger til høyre. Det brukes i CAS-panelet (2D og 3D), Regneark og 3D-kortet. Grafikken og Python har ikke noe eget panelhode (tittelen er der bare for skjermleser).

- Høyden er `panelhode-hoyde` (60px), med `linje` under. Tittelen er `paneltittel` (Figtree 20 fet). Under tittelen kan det stå en linje (`.panelhode-under`, for eksempel formelen Egenskaper gjelder).
- **Drill-in:** når CAS-panelet viser noe som er åpnet fra loggen (Verditabell, Regresjon eller Steg for steg), får hodet en tilbakepil med navnet «Tilbake til CAS». Loggen beholder teksten og valget mens visningen er åpen. Regresjon lukkes først når det som står i tabellen, er skrevet. Paneler har aldri egne faner.
- Handlinger i CAS-panelet: Verditabell og Regresjon (bare i 2D), Steg for steg (`.tekstknapp` med `aria-pressed`), vinkelmerket «Grader» når vinkelenheten er grader, og Vis grafikken (ikonknapp med `aria-pressed`, i 2D og Regneark).
- 3D-kortet har «Verktøy» (`.tekstknapp.kant`) og segmentet for visning (Standard visning, Ovenfra, Forfra, Fra siden).
- En meny fra panelhodet skal bare ligge øverst så lenge den er åpen. Ellers ville panelhodet lagt seg over dialoger og den mørke bakgrunnen bak dem.
