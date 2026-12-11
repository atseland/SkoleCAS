# Grunnlag for oppdatering til Solid 2

Kartlagt 2026-12-10 i T3-tråden «Tech Stack and Upgrade Benefits», flyttet hit fra en midlertidig mappe 2026-12-11. Planen der er et forslag fra agenten, ikke fasit (brukerens ord). Brukerens valg 2026-12-11: hele stacken oppdateres til siste versjoner, Solid 2 inkludert, og deretter jobbes det med ytelse.

## Filene

- `sites.md`: alle Solid-kallsteder i `ui/src` (TypeScript-AST, 2026-12-10).
- `tsc-solid2-feil.txt`: `tsc` mot Solid 2.0.5 på en kopi av `ui` (294 feil); `feilgrupper.txt` grupperer dem.
- `fase2.md`: gjennomføringen av fase 2 (Solid 2.0.5 i `ui/`), feil funnet underveis, dev-advarsler og testresultater.
- `probe/run.mjs` og `flush-test.mjs`: prøvene som viste at lesing rett etter skriving gir den gamle verdien i Solid 2 til oppdateringene er kjørt (Chromium, Solid 1.9.20 mot 2.0.5).

## Funnene som ikke gir kompileringsfeil (S1–S8)

Lesing rett etter skriving gir den gamle verdien i Solid 2, stille og uten advarsel. Sjekket i koden 2026-12-10:

| | Sted | Hva skjer i 2.0 |
|---|---|---|
| S1 | `ui/src/state.ts` (`setRevision`, så `setCalm(revision())`) | `calmRevision` henger ett steg etter (utklipp, CAS-forslag, spor, a11y) |
| S2 | `ui/src/prefs.ts` (rundt `saveAppSettings`) | Språket lagres ikke ved oppstart |
| S3 | `ui/src/CasController.ts` («Mente du», substitusjon) | Regner på forrige tekst |
| S4 | `ui/src/components/CasRowExtras.tsx` | Skjermleseren sier feil tilstand ved merking |
| S5 | `ui/src/customTools.ts` | Et slettet verktøy forblir valgt |
| S6 | Python-menyene (fil, visning) | Fokus settes ved lukking i stedet for åpning (Python-filfanene er fjernet siden) |
| S7 | `ui/src/components/CalculatorPanel.tsx` | Loggen ruller til forrige bunn |
| S8 | `ui/src/components/PythonEditor.tsx` | Effektene kjører før editoren finnes |

Linjenumrene i tråden er utdatert; finn stedene på nytt. Bare `state.ts`, `selection.ts`, `prefs.ts` og `CasController.ts` ble skannet systematisk.

Andre ting som oppfører seg annerledes: `lazy()` uten `<Suspense>` gir tom app til modulen er lastet; `<Portal ref>` kalles ikke; `createSignal(props.x)` og props lest på toppnivå oppdateres ikke; effekter som skriver må deles i lesing og skriving; `createResource` blir async-memo og `<Loading>` (`.latest` kaster `NotReadyError` før første svar). Åpne Solid-issues med `<Show>` og async: #5160, #5092, #5211.

## Forslag til rekkefølge (agentens forslag)

1. Fase 1 på Solid 1: nye tester for hullene først, så omskriving til former som oppfører seg likt i 1.9 og 2.0.
2. Fase 2 i én gren: bytt til `solid-js` 2 og `@solidjs/vite-plugin` (krever Vite 8), rett typefeilene, la e2e feile på Solid 2 sine dev-advarsler hvis de finnes i bygget e2e bruker.
3. Fase 3 sammen med ytelsesarbeidet: async, `<Loading>` og actions der det lønner seg.
