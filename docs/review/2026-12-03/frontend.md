# Kodegjennomgang: kodekvalitet i ui/src

Gren `main` (12ff413). Kun lesing. Stier er relative til `ui/src/` når ikke annet står.

**Metode:** lest det meste av kjernefilene og panelene, grep-/Python-sjekk av eksporter, i18n, rpc-navn og CSS. `pnpm -C ui typecheck` er grønn. FE-3 er i tillegg reprodusert med et lite skript mot solid-js. Ingen funn er prøvd i den kjørende appen, så «Bekreftet» betyr bekreftet ved kodelesing.

**Det som holder mål:** three.js-ressurser disposes (`space/renderer.ts` clear/dispose, SpaceView onCleanup); observere, lyttere og timere ryddes i panelene jeg så (ingen bekreftede minnelekkasjer); tegnelisten forkaster eldre svar; ingen `: any`; nb/nn/en har samme nøkkelsett; alle UI-kommandoer finnes i Rust (`close_window` er skallets). Motorkallene går i rekkefølge, så svar i feil rekkefølge er stort sett ikke et problem. Racene som finnes, skyldes tilstand fanget før `await`.

Ingen kritiske funn. Antall: 0 kritisk, 2 høy, 9 middels, 6 lav.

## Høy

### FE-1 — Innliming i regnearket kan gi andre data enn det som ble kopiert
Høy · feil · **Bekreftet** · `components/SheetPanel.tsx:59, 265, 290` · innsats M
- Modulvariabelen `copied` husker bare område + tekst. Stemmer utklippsteksten, kalles `sheetApi.copyPaste(own.range, dest)`.
- Rust (`crates/skolecas-sheet/src/edit.rs:28-58`) leser kildecellene **slik de er nå**.
- Kopier A1, endre A1, lim inn i B1: B1 får den nye verdien. Etter «Nytt/Åpne» leses området fra det *nye* dokumentet (`copied` nullstilles bare ved innsetting/sletting av rad/kolonne, linje 316).
- Tiltak: la Rust eie et øyeblikksbilde av utklippet (celler + format) ved kopiering, og lim fra det. Minimum: nullstill `copied` ved dokumentbytte og enhver endring.

### FE-2 — Dokumentbundet UI-tilstand overlever dokumentbytte
Høy · feil/struktur · **Bekreftet** (CAS-utkast), **mistenkt** (følgene av resten) · `files.ts:27` (`replacing`) · innsats M
- `components/CasPanel.tsx:47` `drafts` er global, nøklet på radnummer, og nullstilles bare ved radsletting. Et uferdig utkast fra dokument A vises i samme rad i dokument B, og Enter regner det ut der.
- Heller ikke nullstilt: `selection.ts:4` `marked` og `:14` `propertiesFor` (objekt-id-er), `tableApi.ts:41-44` `leftOut`/`manualId`, `sheet.ts:151` `selection`, `copied` (FE-1), `probability.ts` `settings` (vises til `load()` svarer). Gjenbrukes id-er i nytt dokument, treffer merking/egenskaper feil objekter.
- Mistenkt: halvskrevet celle i SheetPanel overlever bytte uten dialog. Kommentaren på `SheetPanel.tsx:615` sier den forsvinner, men effekten lukker bare menyen.
- Tiltak: ett `documentGeneration`-signal (motoren har allerede `generation` i view_state) som alle dokumentbundne lagre abonnerer på, eller samle dem i ett objekt som byttes ut.

## Middels

### FE-3 — Lerreter tegnes med gamle farger ved temabytte
Middels · feil · **Bekreftet** (rekkefølgen reprodusert) · `theme.ts:25-41` · innsats S
- `nextTheme`/`chooseTheme` kaller `setTheme()` før `applyTheme()`. Utenfor `batch` kjører Solid effektene synkront, så de leser `getComputedStyle` før `data-theme` er satt. Skript: `[["light","css=light"],["dark","css=light"]]`.
- Rammer `GraphicsView.tsx:167`, `ProbabilityChart.tsx:228`, `SheetStatsDialog.tsx:54,119`. Lerretet beholder gamle farger til neste omtegning. `SpaceView` omgår det med `queueMicrotask`.
- Tiltak: sett `data-theme` før signalet (eller i `batch`), og fjern omveien.

### FE-4 — Ctrl/Cmd+Z i tekstområde angrer i dokumentet
Middels · feil · **Bekreftet** · `App.tsx:92` · innsats S
- Unntaket gjelder bare `HTMLInputElement` av type text/number. `<textarea>` utenfor dialog (`ProbabilityTests.tsx:128`, datalister) får `preventDefault()` og `undo()` på dokumentet.
- Tiltak: unnta textarea, contenteditable og alle tekstlignende input-typer.

### FE-5 — Valg av resultatform (=, ≈, →) finnes flere steder og spriker
Middels · logikk-i-UI/duplisering/feil · **Bekreftet** · `components/AlgebraRow.tsx` `result()`, `components/CasPanel.tsx:39`, `components/SettingsPrint.tsx:79-90`, i tillegg `crates/skolecas-api/src/protocol.rs:199` · innsats M
- Utskriften viser alltid `decimalValue` med ≈ og ser bort fra `o.exact`. En rad som viser eksakt svar på skjermen, skrives ut som desimaltall. Objekter med bare `exactValue` får ikke noe resultat.
- AlgebraRow og CasPanel gjetter tegnet ut fra `text.includes("=")`.
- Tiltak: Rust leverer ferdig `shown: { sign, value }` i `ObjectDto`/`CasRow`; slett heuristikkene (også `lists.ts` som bygger LaTeX).

### FE-6 — Hver revisjon utløser en vifte av rpc-kall, også per bilde under dra/animasjon
Middels · ytelse · **Bekreftet** (kallene), effekten ikke målt · `state.ts:26-50` · innsats L (S for de verste)
- `refresh()` henter alltid objekter, CAS-rader og dokumenttilstand. `revision` utløser så: `draw_list` per visning, `customtool_list` (`customTools.ts:44`, også uten verktøy i bruk), `suggestions` for valgt rad (`AlgebraRow.tsx:45`), to `sheet_view` og **to `sheet_copy` på opptil 20 000 celler** som forhåndshenting (`SheetPanel.tsx:245-248`), protokoll, spor og perspektivliste når de vises.
- Animasjon (`state.ts` `play`) går denne runden så fort motoren svarer.
- Tiltak: motoren svarer med hva som faktisk er endret (revisjon per del), eller ett øyeblikksbilde. Hopp over forhåndshenting/verktøyliste/forslag mens en gest pågår.

### FE-7 — Forretningslogikk og kommandobygging i TypeScript
Middels · logikk-i-UI · **Bekreftet** · innsats L (kan tas bit for bit)
- Glideranimasjon (fart, vending, steg): `state.ts:84-150`. Gliderverdi fra piksel: `GraphicsView.tsx:216`.
- Sannsynlighet: stegvis flytting, avrunding og klemming av grenser (`ProbabilityDistribution.tsx:97`) og bygging av kommandoen `Binomisk(…, sann)` med egen navnetabell (`:128`).
- CAS: `Substituer(src, x = v)` settes sammen i TS, med `source.includes(":=")` som parser (`CasPanel.tsx:147-158`).
- Kalkulator: historikk og `ans`-tilstand eies av UI og sendes tilbake som tekst (`CalculatorPanel.tsx:25, 68`).
- Tallparsing med komma tre ulike steder (`ProbabilityDistribution.tsx:36`, `TablePanel.tsx:30` som også tar «−», `A11yNavigator.tsx:195`). Samme inndata godtas ulikt.
- Celleadresser, `COLS`/`ROWS` og områdeparsing dupliserer `skolecas-sheet` (`sheet.ts:10-148`).
- Egen tallformatering som ignorerer dokumentets avrunding (`SheetStatsDialog.tsx:29`, `short` i ProbabilityChart, koordinatvisningen i GraphicsView).
- Treffsøk for tekst gjettes ut fra tegnantall × 0,55 (`GraphicsView.tsx:255`).
- Tiltak: flytt parsing, kommandobygging, historikk og formatering til rpc. Behold ren skjermgeometri (kamera, piksler) i UI.

### FE-8 — DTO-er og kommandolister speiles for hånd, med strenger som kontrakt
Middels · robusthet/duplisering · **Bekreftet** (ingen drift funnet i stikkprøven `ObjectDto`/`ObjectKind`) · `api.ts`, `prefsApi.ts` og øvrige `*Api.ts`; `transport.ts:9`; `i18n/index.ts:31` · innsats M
- Ingen ts-rs/specta. Rundt femten filer med manuelle typer. `ObjectProps.kind`, `A11yObject.kind` er bare `string`; `Done` er definert flere ganger.
- `FILE_COMMANDS` må holdes i takt med Rust for hånd; glemmes en, går filkommandoen på motortråden.
- 23 `as Key`-kast. `t()` gjør `DICTIONARIES[…][key].replace` uten vern: ukjent nøkkel fra motoren (`suggest.${key}`, `sheet.stat.${row.key}`) gir TypeError i rendering. Alle dagens nøkler finnes.
- Tiltak: generer TS-typer og kommandoliste fra Rust; la `t()` falle tilbake til nøkkelen; samle API-ene i `api/`.

### FE-9 — Minst ti hjemmelagde køer og «nyeste vinner»-mønstre
Middels · duplisering · **Bekreftet** · innsats M
- `transport.previous`, `state.refresh`, `state.latest`, `sheet.edit/settled`, `probability.ts:170`, `tools.ts:41`, `CasPanel` queue, `TablePanel.tsx:168`, `A11yNavigator.tsx:100`, `SpaceView.tsx:308`, `GraphicsView.rubberBand`, `SpaceView.load`, pluss egne sekvenstellere i fem-seks komponenter.
- Hver har sin egen variant av feilhåndtering, rekkefølge og «ventende»-sporing, så en rettelse ett sted gjelder ikke de andre.
- Tiltak: tre hjelpere (`serial`, `latest`, `useLatestResource`) i `state.ts`.

### FE-10 — Gudkomponenter og duplisert visningskode i 2D/3D
Middels · struktur · **Bekreftet** · `SheetPanel.tsx` (889 linjer), `SpaceView.tsx` (683), `GraphicsView.tsx` (617) · innsats L
- SheetPanel blander virtualisering, redigering, utklipp, tastatur, peker, kolonnebredde og kommandoer.
- GraphicsView og SpaceView har hver sin kopi av hjulzoom (`:310` / `:412`, samme magiske 0.01/0.0015), WebKit-klyp (`:484` / `:513`), to-finger-zoom, angre/gjør om-hjørnet, `nudge` og N/Enter-valg.
- Tiltak: felles `usePointerCamera`/`CornerButtons`; del SheetPanel i hooks (utklipp, redigering, tastatur).

### FE-11 — Preferanser lagres på fire måter, og lagene går i ring
Middels · duplisering/struktur · **Bekreftet** · `storage.ts`, `prefs.ts`, `theme.ts`, `i18n/index.ts`, `a11y.ts:153`, `CalculatorPanel.tsx:27`, `help.ts` · innsats M
- Språk og tema: både localStorage og Rust `AppSettings` (synket via effekt i `prefs.ts:167`).
- Mønstre (tilgjengelighet): bare localStorage, selv om valget står i innstillingsdialogen.
- Vinkelenhet i kalkulatoren: localStorage som overstyres av dokumentets (`prefs.ts:68`). `prefs.ts:5` importerer fra en komponent.
- Delapp/paneler/utsnitt: Rust view_state via 200 ms utsatt sending. Tabell-/regnearkvalg: bare minne.
- Tiltak: Rust eier alle appvalg; localStorage bare som oppstartsbuffer. Flytt vinkelvalget ut av komponenten.

## Lav

### FE-12 — Tilstand fanget før `await` overskriver nyere inndata
Lav · race · **Bekreftet** (kodevei) / **mistenkt** (hvor lett å treffe) · innsats S
- `ProbabilityDistribution.tsx:73-95`: `solve` lagrer `{...current, ...bounds}`; endringer gjort mens svaret ventes, går tapt.
- `AlgebraPanel.tsx:24-36` og `CalculatorPanel.tsx:74`: `setInput("")` sletter tekst skrevet mens utregningen pågikk (CasPanel håndterer dette).
- Piltastflytting i GraphicsView/SpaceView regner fra tegnelisten som kan være gammel, så raske trykk kan gå tapt (A11yNavigator har egen kø for dette).
- Mistenkt: `AlgebraRow.tsx:86` Enter fulgt av blur før svaret kommer sender `updateObject` to ganger.

### FE-13 — Feil svelges eller maskeres
Lav · robusthet · **Bekreftet** · innsats S
- `AlgebraRow.tsx:45` `.catch(() => [])`; tomme `catch` i `a11y.ts:71, 99, 138`.
- `SheetPanel.tsx:280, 308`: alle feil, også fra motoren, vises som utklippstavlefeil.
- `transport.ts:107`: feiler `listen("close-requested")`, får ingen beskjed, og lukkedialogen kommer aldri.
- Ett globalt `notice` som overskrives; ingen logg.

### FE-14 — Dupliserte byggeklokker
Lav · duplisering · **Bekreftet** · innsats M
- To utskriftsvisninger med egen modal/inert-logikk utenom `Dialog` (`SettingsPrint.tsx`, `ProtocolPanel.tsx:85`), med ulik avgrensning av hva som gjøres inert.
- Fire-fem oppslag av CSS-variabel til lerretsfarge (`render.ts` painter, ProbabilityChart, SheetStatsDialog, SpaceView, `space/snapshot.ts`) og tre DPR-oppsett.
- PNG/utklipp to ganger (`exporting.ts`, `space/snapshot.ts`).
- Verktøymetadata spredt: `layout.ts` PRESETS, `customTools.ts:12`, `Icon.tsx`, og startverdi + nestet ternær-kjede for etikett i `ToolValueDialog.tsx:11, 33`. Motoren bør si hvilken verdi den ber om.

### FE-15 — Konstanter og CSS som må holdes i takt for hånd
Lav · duplisering · **Bekreftet** · innsats S
- `SLIDER_PX/KNOB_PX` tre steder: `render.ts:106`, `svg.rs:33`, `raster.rs:16`.
- Palett (6 farger) og variabelnavn hardkodet i `space/snapshot.ts:27`, `SettingsProperties.tsx` PALETTE og `a11y.ts` `paletteIndex`; `#1b2430` gjentatt utenfor variabler.
- `styles/a11y.css` definerer 13 selektorer fra `styles.css` på nytt (`.sidebar`, `.key`, `.splitter` …; ikke sjekket hvor mange som står i mediespørringer). Overstyringer avhenger av importrekkefølgen.
- z-index uten skala (1, 2, 4, 10, 15, 20, 30, 40).
- «// --- funksjon ---»-blokkene fra bølgearbeidet ligger igjen i importer, typer og JSX; bør ryddes nå som parallellfasen er over.

### FE-16 — i18n-hull
Lav · i18n · **Bekreftet** · innsats S
- `crash.ts:14` er bare bokmål. Motorfeil vises som rå norsk tekst uansett språk (`fail`/`String(reason)`).
- Desimaltegn i UI-formatert tall følger ikke språket.

### FE-17 — Død kode
Lav · død kode · **Bekreftet** · innsats S
- 11 ubrukte nøkler i alle tre språk: `settings.title`, `settings.color`, `settings.colorN`, `settings.width`, `graphics.canvas`, `graphics.nothing`, `graphics.contains`, `group.distributions`, `space.canvas`, `space.nothing`, `space.contains`.
- `.cas-entry` (`styles.css:602`) brukes ikke i TSX.
- Rundt 50 eksporter brukes bare i egen fil (mest typer, noen settere som `setObjects`, `setDocumentState`); fjern `export` på setterne så global tilstand ikke kan skrives utenfra. Ingen ubrukte api-metoder.

## Topp-5
1. **FE-1** Innliming i regnearket henter gjeldende (eller annet dokuments) celler i stedet for det kopierte.
2. **FE-2** CAS-utkast og annen dokumentbundet tilstand følger med til neste dokument.
3. **FE-5** Utskrift og skjerm viser ulik resultatform; tegnlogikken er triplisert i TS.
4. **FE-3** + **FE-4** To små, tydelige feil: feil lerretsfarger ved temabytte, og Ctrl+Z i tekstområde angrer dokumentet.
5. **FE-6** Rpc-vifte per revisjon, med stor regnearkkopi, under dra og animasjon.
