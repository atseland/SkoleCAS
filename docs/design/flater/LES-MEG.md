# SkoleCAS – nytt design

Denne mappen er designet for SkoleCAS, tegnet for desktop i 1440 × 900.

## Hva som ligger her

- `ds/skolecas/` er **designsystemet for SkoleCAS**. Start med `ds/skolecas/README.md`. Det har prinsipper, språk, farger, typografi, tilstander, ikoner, tilgjengelighet og en liste over det som er avviklet. Deretter:
  - `arbeidsomrader.md`: layout og mål for hvert arbeidsområde
  - `matematikk.md`: notasjon, alltid stablede brøker
  - `grafikk.md`: 2D, 3D og Python-figurer
  - `hurtigtaster.md`: Windows, Mac og Chromebook
  - `tokens.json` og `tokens.css`: farger i lyst og mørkt tema, typografi, avstand, radius og mål
  - `components/`: én mappe per komponent med `README.md` (regler) og `preview.html` (eksempel), og felles `bundle.css`, samme klasser som flatene. `bundle.js` gir `window.SkoleCAS.snarvei()` for hurtigtaster per plattform.
  - `assets/`: logomerket og alle ikoner som SVG
- `*.dc.html` er flatene. Hver fil er én skjerm eller én tilstand. `canvas.json` sier hvilken side og plass hver flate har:
  - Hovedflater: Graf (`Main`), CAS, Geometri, 3D (`Graf3D`), Regneark, Sannsynlighet, Kalkulator, Verditabell, Steg for steg (`Forklaring`) og mørkt tema
  - Python: kjørt program, feil, input, forslag, storskjerm, mørkt tema og lettlest figur
  - Inntasting og dialoger: Arkiv, Innstillinger, Visning, Egenskaper, Kommandohjelp, små dialoger, høyreklikk, Lag nytt verktøy og varianter per plattform
  - Appdeler: `Toppfelt`, `Panelfaner` (panelhodet) og `Grafikk`
- `skolecas.css` er stilarket flatene bruker. Det er det samme som `ds/skolecas/components/bundle.css`.
- `ds/lektorseland/` er Lektor Seland-profilen designet startet fra. Den er bare referanse. SkoleCAS-systemet gjelder der de er ulike.

## Viktigst å vite

- Bare én hovedknapp per visning. Valgt tilstand vises med lys tone og kant, aldri med mørk fylling.
- Inntastingsfeltet står nederst, med en rund ↑-knapp inne i feltet.
- Matematikk står i STIX med kursive variabler og stablede brøker.
- Python-figurer vises som matplotlib tegner dem. Lettlest må merkes som tilpasset.
- Feil vises aldri i rødt.
- Desimaltegnet er punktum.
- Eksamensmodus og «Tilpass oppsett» er avviklet.
