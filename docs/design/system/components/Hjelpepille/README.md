Kode: ui/src/components/ToolGuide.tsx, ui/src/styles/geometri.css, ui/src/design/components.css

# Hjelpepille

Forteller hva det aktive verktøyet i grafikken venter på. Den brukes i både 2D (`GraphicsView.tsx`) og 3D (`SpaceView.tsx`).

- Pillen (`.hjelpepille`) står øverst og midt i grafikken. Den har `flate`, `kontur`-kant og `radius-pille`. Teksten ligger i en `aria-live`-region (`role="status"`).
- Den viser ikonet til verktøyet (i `matte`), «**Verktøy:** neste steg» med elevens ord og «Avbryt Esc» (en `.tekstknapp.kant`). Når flere objekter er valgt, står antallet ved siden av.
- Teksten endrer seg for hvert klikk: «Velg sentrum, og så et punkt på sirkelen.»
- Uten aktivt verktøy er pillen skjult, men området finnes, så skjermleseren leser opp verktøyet når det velges.
