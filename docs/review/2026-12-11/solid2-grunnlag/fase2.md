# Fase 2: ui/ på Solid 2 (2026-12-11)

Gren `t3/solid2-ui-migration`. Oppdraget kom fra orkestratoren: appen skal oppføre seg som før, og
ytelse og nye async-mønstre hører til fase 3. Merking: **[kode]** = sjekket i koden eller kjørt,
**[docs]** = står i dokumentasjon eller typer, ikke prøvd.

## Pakker og utgangspunkt

- `solid-js` 1.9 → 2.0.5, `@solidjs/web` 2.0.5 (erstatter `solid-js/web`), `@solidjs/vite-plugin`
  3.0.1 (erstatter `vite-plugin-solid`) [kode: `ui/package.json`].
- `tsc` etter pakkebyttet: **341 feil** (GO). Tallet i `tsc-solid2-feil.txt` (294) er fra en kopi
  før fase 1 [kode].

## Commits

| Commit | Innhold |
|---|---|
| `318dddea` | Pakkebytte |
| `47ccba62` | Importer, `onMount` → `onSettled`, `For keyed={false}`, `Loading`, JSX-attributter (`class`-objekt, `aria-*` som streng via `ariaBool`) |
| `2db88570` | Stores, memo-valg, `onSettled` uten løfte |
| `c9f46f12` | Avsnitt E: alle effekter delt i beregning og anvendelse; G: `onCleanup` i `onMount` flyttet til opprydding returnert fra `onSettled`; D6 (DeliveryPages) |
| `cc4fb030` | `createResource` → `createDeferred(..., { loadingValue: undefined })`; `flush()` i `documentScope.flushEdits` |
| `41f51012` | Funn fra dev-kjøringen: `flush()` utenfor roten i DeliveryPages; `patterned()` flyttet inn i beregningen i GraphicsView |
| `bde921ac` | `main` flettet inn (ingen konflikter) |
| `4a2d882b` | Funn fra andre dev-runde: `ownedWrite` på signaler som skrives fra opprydding |
| `4d29cbc8` | Funn fra e2e: `currentTarget` i ProtocolPanel, `flush()` i regresjonsvalg |

## Avsnittene fra fase1-funn.md

- **E (effekter som leser og skriver):** alle delt i `createEffect(beregning, anvendelse)`. Det som
  `on(...)` lot være usporet i 1.x, leses i anvendelsen (usporet også i 2.0). `on` er borte fra
  koden [kode].
- **G (`onCleanup` i `onMount`):** `onCleanup` er forbudt i `onSettled`; oppryddingen returneres fra
  `onSettled` i stedet (App, SheetPanel, CloseDialog m.fl.) [kode].
- **D6 (DeliveryPages):** sidene bygges i en egen rot med `runWithOwner(null, ...)`, og `flush()`
  kalles utenfor roten, fordi `flush()` inne i en eid kropp gir `REACTIVE_WRITE_IN_OWNED_SCOPE`.
  Uten det ble PDF-forhåndsvisningen tom i dev [kode, sett i dev-bygget: 2 sider].
- **D (props lest på toppnivå):** ikke endret. Oppførselen er lik i 1.x og 2.0, og dev-advarslene
  (under) bekrefter bare at lesingene er usporet slik de var [kode].
- **`flushEdits`:** `flush()` etter `blur()`/`focus()`, så det halvskrevne er skrevet før lagring
  og oppgavebytte [kode; prøvd i dev: halvskrevet CAS-felt står etter oppgavebytte].
- **`createResource`:** åtte kall i seks filer (ProtocolPanel, CasRowExtras, SettingsPrint ×2,
  SettingsProperties, TraceControls, SheetStatsDialog ×2). `createDeferred` med `loadingValue: undefined` venter aldri,
  gir `undefined` før første svar og står med forrige verdi under ny henting (som `.latest`).
  Der kilden var «av» i 1.x, returnerer beregningen `previous` [kode]. SheetStatsDialog har ingen
  `catch`, som på `main`; motoren svarer med `{status: "error"}`, så et avvist løfte er bare
  IPC-feil, og den kastes ved lesing slik `.latest` gjorde [kode].
- **`startPreferences`:** `flush()` kommer etter en `await` og kalles fra `.then` i App, altså uten
  eier [kode].

## Feil funnet underveis

| Hvor | Hva | Rettet | Merke |
|---|---|---|---|
| DeliveryPages | `flush()` i `createRoot`-kroppen kastet i dev; 0 sider i forhåndsvisningen | `41f51012` | regresjon fra grenen [kode] |
| GraphicsView | `patterned()` lest i anvendelsen: mønstre ble ikke tegnet på nytt når valget endret seg | `41f51012` | regresjon fra grenen [kode]; ny tegning ikke sett med øynene |
| Opprydding (dev) | Signalskriving under opprydding kaster `REACTIVE_WRITE_IN_OWNED_SCOPE` i dev, også når en fokushåndterer skriver fordi oppryddingen gir fokus tilbake. Resten av oppryddingen hoppes over. Sjekken finnes ikke i prod-bygget (`dist/prod/index.js` har ingen `ownedWrite`) | `4a2d882b` | regresjon fra grenen, bare dev [kode] |
| ProtocolPanel | `event.currentTarget` lest i `.then`: Solid 2 sletter den når hendelsen er ferdig (`@solidjs/web` `web.js`, `delete e.currentTarget`), så fokus ble ikke satt etter piltast/End. Fase1-funn kalte dette en feil på `main`, men e2e var grønn der, så 1.x lot den stå | `4d29cbc8` | regresjon fra grenen [kode] |
| RegressionPanel | Bytte av grad: «Bruk modellen» ble slått av først ved neste flush, ikke i samme øyeblikk | `4d29cbc8` (`flush()` i `setOption`) | regresjon fra grenen [kode] |

**`ownedWrite` er agentens forslag**, ikke et vedtatt mønster. Satt på signalene som faktisk ble
skrevet fra opprydding i dev-runden: `allToolsOpen`, `shownModel`, `selectedPoint`, CAS-ens
`active`, ToolColumns `rover`, regnearkets `editing`. ProtocolPanel skriver ikke lenger ved
lukking (bare `clearInterval`). Andre fokushåndterere som skriver (CalculatorPanel, MathKeyboard,
Toasts, CommandHelpDialog, de to `focusin`-lytterne på dokumentet) er ikke merket fordi de ikke
kastet i runden; står i `docs/gjenstar.md`.

## Dev-advarsler (bygget med `NODE_ENV=development`, normal bruk)

Bare `STRICT_READ_UNTRACKED` og én `HUGE_FAN_OUT` etter rettingene. Ingen vakt er bygget (oppdraget).

| Sted | Hvorfor | Vurdering |
|---|---|---|
| `selection.ts` anvendelsen leser `marked()` | var usporet i `on(...)` i 1.x | med vilje |
| `Header` anvendelsen leser `app()` | samme | med vilje |
| `CommandHelpDialog` anvendelsen leser `related()`, `items()`, `others()` | `on([selected, query, language])` på `main` | med vilje |
| `PythonConsole` `following()`, `CasController` `taskList()`/`documentState()` | samme | med vilje |
| `prefs.saveAppSettings` standardverdien `appSettings()` | kalles fra anvendelse | med vilje |
| `pythonSettings` `current`/`large` via `PythonEditor.settings()` i anvendelsen | beregningen leser de samme props og sporer dem; anvendelsen leser dem bare igjen | med vilje |
| `PythonEditor` `props.document` | lest i komponentkroppen | med vilje (D) |
| `SpaceView` `revision()`/`orbit()` via `coalescing` | usporet også før | med vilje |
| `CalculatorPanel` og `ToolColumn`: `index()` i `For`-barnet | listene er faste | lik 1.x |
| `ContextMenu` (`at().x`, `returnFocus`) og `panels()`, `t()` i komponentkropper | props/D | lik 1.x |
| `SettingsPreferences` øyeblikksbilder på toppnivå | D, bevisst | lik 1.x |
| `GraphicsView` `<Show when={selectedText()}>{(text) => ...}`: strengen bygges én gang | Show-barn var usporet i 1.x også | feil som fantes på `main` |
| `HUGE_FAN_OUT` i SheetPanel: en memo med 3000 til 5000 abonnenter (cellene) | ytelse | fase 3 |

Alle «med vilje» kan pakkes i `untrack()` for å få stille konsoll; ikke gjort (oppdraget ba om en liste).

## Tester

- `pnpm -C ui build` grønn (check-design: 38 dokumenter OK) [kode].
- E2e-filene fra oppdraget (20 filer): første kjøring 227/233, 2 feil (ProtocolPanel og
  RegressionPanel over). Etter retting **229/233, 4 hoppet over, 0 feil** (samme som `main`) [kode].
- `pnpm -C ui e2e:app` (WKWebView): **24/24** [kode].
- Dev-bygget for hånd: CAS, Løs, punkter og linje, menyer, innstillinger (tema, dysleksi, 16 px), 3D
  og rotering, regneark med SUM og statistikk, halvskrevet celle og bytte av fane, Python (kjøring og
  ulagret tekst ved bytte), sannsynlighet, kalkulator, PDF-forhåndsvisning, Steg for steg (lukket ved
  steg 0: hele konstruksjonen vises igjen), Alle verktøy, Regresjon, Verditabell, F1, egenskaper med
  halvskrevet bildetekst, Skriv ut, radmeny med forslag, oppgavebytte med halvskrevet felt [kode].
- Dev-bygget etter `4d29cbc8`: Steg for steg med ArrowUp og End (fokus følger steget), Regresjon med
  gradbytte og begge knappene for e-form (ingen feil, bare kjente advarsler), oppgavebytte med fokus
  fortsatt i CAS-feltet, så `flush()` i `flushEdits` kjører (utkastet står) [kode].
- Ikke nådd i dev-runden: TraceControls, Skriv ut fra 3D (der `picture`/`image` hentes),
  kontekstmenyen i grafikken (syntetisk hendelse åpnet ingenting), toasts, animasjonseksport med et
  objekt som kan animeres, automatisk rotering i 3D.
- Sett i dev, ikke sjekket mot `main`: Home i Steg for steg (til steg 0) lar fokus falle til `body`.
  Trolig et kappløp mellom fokus og den nye hentingen av stegene (`go(0)` returnerer før
  oppslaget som de andre stegene venter på). Står i `docs/gjenstar.md`.

## Minst sikker (til Codex-review)

1. DeliveryPages: rot med `runWithOwner(null)`, `flush()` utenfor, sider laget med `runWithOwner(owner)`.
2. `flush()` i `flushEdits` og i `RegressionPanel.setOption`: begge i hendelser; ikke kalt fra effekt eller action.
3. `createDeferred` med `previous` når kilden er «av», og `isPending` i SheetStatsDialog `waiting`.
4. ProtocolPanel leser `found()` i `onCleanup` (en ryddet node gir siste verdi, lest i `dev-shared.js`).
5. `ownedWrite` som svar på skriving under opprydding (forslag); alternativet er å flytte fokus ut av oppryddingene.
6. Rekkefølgen i opprydding: `onSettled`-oppryddingen i SheetPanel (`cell.commit()`) før eierens egne; prøvd i dev for regnearket.
7. CompletionLayer: lukkede variabler i stedet for effektens forrige verdi; PythonEditor-dokumenteffekten; `regression.ts` `runWithOwner(null)`; CasTools-substitusjonen.
