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
| A4 | Designet har «Som systemet / Lyst / Mørkt» i Visning. | Beholder `THEMES` (system, light, dark) uendret. | [bruker], fra designet |
| A5 | Designet sier eksamensmodus er avviklet. ARCHITECTURE.md: «koden beholdes … ikke slett» (brukerens beslutning 2026-12-07). | Fjerner bare inngangene i UI (Arkiv o.l.). Koden bak `EXAM_MODE_ENABLED` blir liggende. | [agent], begge brukervalg respektert |
| A6 | Perspektiver, «Grafikk 2» og sidepaneler er avviklet, men ligger i filformatet (`graphics2`, `perspective`, `panels`). | Fjernes fra UI. Rust-feltene og innlesingen beholdes, så gamle `.skcas` åpnes. Fjerning av feltene er backlog. | [agent] |
| A7 | Designet setter matte i STIX med `.brok`. Appen bruker KaTeX. | Beholder KaTeX og gir det STIX-skrift og designets farger. Ingen ny matte-renderer i natt. | [agent] |
| A8 | Tekststørrelse Normal/Stor/Størst. Appen har `font_size` i px via zoom. | Tre trinn i UI oppå dagens zoom-mekanisme, med mindre CSS-skalering viser seg billig. | [agent] |
| A9 | Repo-CLAUDE.md sier push av `main` etter hver bølge. `origin` er offentlig, og designkildene (inkl. Lektor Seland-profilen) er nye i repoet. Brukeren vil reviewe hele leveransen etterpå. | Ingen push i natt. Alt ligger committet lokalt på `main`. Brukeren avgjør push etter review. | [agent] |
| A10 | Designet har to kurvefarger. Appen har seks objektfarger. | `--obj-3..6` beholder gamle farger; objekter skilles i tillegg med mønster og form, nå på som standard. | [agent] (1F) |
| A11 | Hovedknapp: `--primar` (navy i lyst, grønn i mørkt). Appens `--accent` peker på `matte`. | Som designet; `--accent` brukes for markering, `--primar` bare for hovedknappen. | [agent] (1F) |
| A12 | `prefers-contrast: more` finnes ikke i designet. | Appens høykontrast-overstyringer beholdes, med feilfarge byttet fra rød til mørk rav. | [agent] (1F) |
| A13 | Kodemarkering i editoren har ikke eget token. | `color-mix` av `matte` og `flate`. | [agent] (1F) |
| A14 | Brøker: motoren lager `\frac`, KaTeX stabler dem. Skråstrek kan bare dukke opp der appen viser ren tekst. | Ingen endring i motoren. | [agent] (1F, verifisert i Graf) |
| A15 | Storskjerm finnes i Visning (globalt) og i Python. | Én kilde: global `largeScreen`. `python.large` i gamle innstillinger migreres. | [agent] (1R) |
| A16 | Regneark lagres i filen som `"regneark"`. En eldre app åpner slike filer i Graf. | Akseptert. | [agent] (1R) |
| A17 | Skjuler eleven alle arbeidsområder i Innstillinger, vises CAS igjen. | Minst ett må synes. | [agent] (1R) |
| A18 | Verditabell ligger i designet i «Analyser f ▾». | Midlertidig ikonknapp i Utforsk-hodet til Analyser-menyen er bygget. | [agent] (2S) |
| A19 | Steg for steg i designet bare i Geometri. | Bare i Geometri. 3D har det ikke. | [agent] (2S) |
| A20 | Tekststørrelse Normal/Stor/Størst. | 14, 18 og 22 px (100/129/157 % zoom). | [agent] (2S) |
| A21 | Verktøyene i Geometri og 3D. | Midlertidig verktøypanel (168 px) mellom Utforsk og grafikk til verktøykolonnen er bygget. | [agent] (2S) |
| A22 | Paneler med fast bredde; ingen dragbar delelinje utenom Python («Tilpass oppsett» er avviklet). | Fjernet `Splitter`. Under 900 px stables kortene. | [agent] (2S) |
| A23 | Filknappen har synlig navn og status. | Tilgjengelig navn «Arkiv: navn status», bygget av synlig tekst (axe-krav). | [agent] (2S) |
| A24 | «Nylige filer» er ikke tegnet i Arkiv. | Beholdt i Arkiv. | [agent] (2S) |

## Ramme for natten

- Tilbakerullingspunkt: tag `for-redesign` (commit før første kodeendring).
- **Ferdig når:** alle 44 flater er bygget eller har et begrunnet avvik her, berørte tester er grønne, og hver bølge har skjermbilder av appen ved siden av referansen.
- **Stopp når:** en bølge ikke konvergerer etter to rettingsrunder, eller disk under 20 GB.
- **Prioritet hvis natten tar slutt:** 1) fundament og toppfelt, 2) Graf/Utforsk og CAS, 3) Python, Kalkulator, Sannsynlighet, 4) dialoger og Innstillinger, 5) Regneark, 3D, 6) Geometriens verktøykolonne (største nybygg).

## Bølger

| Bølge | Spor | Status |
|---|---|---|
| 1 | F: tokens, fonter, basisstil. R: Rust/kontrakt (8 arbeidsområder, nye innstillinger) | flettet (e981f8b, bcf9b2f) |
| 2 | Skall: toppfelt, Visning, Arkiv, faste oppsett, panelhode, harness | flettet (ca89835) |
| 3 | P: Python. G: Graf/Utforsk og CAS. K: Kalkulator og Sannsynlighet | startet |
