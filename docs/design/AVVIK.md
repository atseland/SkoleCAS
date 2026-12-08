# Avvik og valg under implementering av designet

Logg fra nattkjøringen 2026-12-08. Designet ligger i `flater/` (44 flater) og
`system/` (designsystemet), hentet fra Claude Design. `referanse/*.png` er
flatene tegnet lokalt med `render/render.mjs` (kjør fra `ui/`:
`node ../docs/design/render/render.mjs [Navn ...]`).

Merking: **[bruker]** = brukerens valg (designet eller beskjed). **[agent]** =
orkestratorens forslag og avgjørelse under kjøringen; brukeren kan overstyre.

## Avvik

| # | Hva | Avgjørelse | Hvem |
|---|-----|-----------|------|
| A1 | Designet laster fonter fra Google Fonts. Appen kjører offline i Tauri. | Fontene pakkes lokalt (fontsource-pakker / woff2 i repoet). Samme familier. | [agent] |
| A2 | Flatene bruker `lektorseland`-tokens, designsystemet har SkoleCAS-tokenene (norske navn). | Appen bruker SkoleCAS-tokenene fra `system/tokens.css` som eneste kilde. | [agent] |
| A3 | `flater/skolecas.css` er `system/components/bundle.css` pluss regler kun for forhåndsvisning. | Forhåndsvisningsreglene tas ikke med i appen. | [agent] |
