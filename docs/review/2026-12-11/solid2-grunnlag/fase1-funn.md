# Solid 2, fase 1: funn, tester og versjonsnøytrale omskrivinger

Gren `t3/solid2-phase1-rewrite`, 2026-12-11. Appen står fortsatt på Solid 1.9; fase 2 (pakkebyttet) er ikke startet. Alle omskrivingene under oppfører seg likt i 1.9 og 2.0.

Merking:
- **[kode]**: sjekket i koden på grenen.
- **[kode, skanning]**: funnet av en skanningsagent ved å lese koden, ikke lest på nytt linje for linje her.
- **[docs]**: fra Solids migreringsguide eller kildekode, ikke prøvd mot en installert 2.0-app.

Linjenumrene gjelder grenen etter omskrivingen.

## Hva prøven mot Solid 2.0.5 viste

`flush-test.mjs` og `probe/` ble kjørt i Node med solid-js 2.0.5:
- En vanlig lesing rett etter en skriving gir den **gamle** verdien.
- En funksjonell setter `set(prev => …)` kalles med en gang og får verdien som venter. To funksjonelle settere etter hverandre bygger på hverandre (1, så 3).
- Lesing etter `queueMicrotask`, `Promise.then`, `setTimeout` eller `await` gir den nye verdien, fordi Solids egen oppdatering ligger først i køen.
- Setteren returnerer den nye verdien.

`Portal` i @solidjs/web 2.0.5 legger barna rett i målet mellom to markører. Det finnes ingen omsluttende div, og `ref` kalles ikke [kode, lest i kildekoden til pakken].

Følge for omskrivingene: der koden leser noe den nettopp har satt, sendes verdien med (eller holdes i en vanlig variabel), eller lesingen flyttes til en mikrooppgave.

## Antall funn per mønster

| Mønster | Funn | Skrevet om | Bare notert |
|---|---:|---:|---:|
| Skriving, så lesing (oppførselen endres; tabellen under pluss `updateDrafts`) | 21 | 21 | 0 |
| Skriving, så lesing (ufarlig) | 3 | 0 | 3 |
| `lazy()` uten `<Suspense>` | 3 | 3 | 0 |
| `Portal ref` | 2 | 2 | 0 |
| `createSignal(props.x)`, props lest på toppnivå, `activeElement` når komponenten lages | 23 | 0 | 23 |
| Effekter som både leser og skriver | 24 | 0 | 24 |
| `createResource` | 8 kall i 6 filer | 0 | 8 |
| Rekkefølgen til `onMount` | 6 | 1 | 5 |
| Andre ting fase 2 må ta (kompileringsfeil, måling) | 3 | 0 | 3 |

## A. Skriving, så lesing, som endrer oppførselen (alle skrevet om)

| Kode | Sted | Hva skjer i 2.0 | Omskriving | Test | Merke |
|---|---|---|---|---|---|
| S1 | `ui/src/state.ts:107-109` (`reload`) | `setCalm(revision())` får forrige revisjon; `calmRevision` henger ett steg etter, så panel som følger den, viser forrige tilstand | `nextRevision` regnes ut én gang og brukes til begge | ny: besvarelse «panelet følger endringen rett etter at et punkt er dratt» | [kode] |
| S2 | `ui/src/prefs.ts:197` (`startPreferences`) | `saveAppSettings` leser `appSettings()`, som fortsatt er `undefined`; et språk som bare er husket i nettleseren, kommer aldri til motoren | `saveAppSettings(change, current = appSettings())`, kalt med `found` | ny: settings «sender et språk som bare er husket i nettleseren …» | [kode] |
| S3 | `ui/src/components/CasController.ts:551-553` (`rewrite`) og `:585-586` (`substitute`) | `run` leser utkastet fra før `setDraft`; «Mente du» og «Sett inn» regner på den gamle teksten | `run(row, mode, advance, typed = text(row))`, kalt med den nye teksten | finnes: to-flater «Mente du: (2, 1, 0)», cas (substitusjon) | [kode] |
| S4 | `ui/src/components/CasRowExtras.tsx:229`, `ui/src/selection.ts:20` | Skjermleseren sier motsatt tilstand ved Ctrl/Cmd+Skift+mellomrom | `toggleMark` returnerer den nye tilstanden | ny: cas-merking «Ctrl/Cmd+Skift+mellomrom merker raden …» | [kode] |
| S5 | `ui/src/customTools.ts:88` (`changeTools`) | Et slettet eget verktøy forblir valgt | `usableTools(from = shelves())` og `named(id, from)`, kalt med den nye hyllen | ingen: egne verktøy er slått av (`CUSTOM_TOOLS_ENABLED = false`) | [kode] |
| S6 | `ui/src/components/PythonFileMenu.tsx:57-59`, `PythonViewMenu.tsx:94-96` | `open()` er fortsatt `false` ved åpning: fokus går aldri inn i menyen | `const opening = !open()` brukes videre | ny: python-view «Programmenyen gir fokus …» (visningsmenyen var dekket fra før) | [kode] |
| S7 | `ui/src/components/CalculatorPanel.tsx:95-119` | Loggen ruller før det nye svaret er tegnet og stopper ett svar for kort | Rullingen flyttet til en effekt på `history` som kjører når `follow` er satt | ny: cas «ruller kalkulatorens historikk ned til det nyeste svaret» | [kode] |
| F1 | `ui/src/state.ts:46-52`, `ui/src/tasks.ts:66-73` (`switchNow`) | `loadView()` sender `view_state` med den gamle oppgaven; motoren avviser kallet (`task.notActive`), og eleven får en feilmelding | `setTaskList` setter `activeTask` sammen med signalet, og `onTaskSource` leser den | ny: tasks «et bytte henter visningen for oppgaven det byttes til, uten feilmelding» | [kode] |
| F5 | `ui/src/python/consoleModel.ts:51-100` (`lastLine`), brukt i `PythonPanel.tsx:115` | `flush()` setter `chunks`, og `lastLine` leser den gamle lista; `input()`-feltet mister ledeteksten som navn | Modellen holder sist satte liste i `current` | finnes: python-runtime «input() venter på svar» (feltets navn) | [kode] |
| F6 | `ui/src/keyboard.ts:41-47` (`closeKeyboard`) | `target.focus()` gir `focusin`, som leser valget «open» og åpner tastaturet igjen | Fokus først, så valget og lukkingen | ny: layout-ux «Escape på en tast i skjermtastaturet lukker det med én gang» | [kode] |
| F7 | `ui/src/graphics/camera.ts:12-31`, `GraphicsView.tsx:127` | Klyp panorerer og zoomer i samme tick; zoomen bygger på kameraet fra før panoreringen, så panoreringen går tapt | `cameraMotion(update, size)`: endringene går gjennom en funksjonell setter | finnes: touch (klyp holder midtpunktet) | [kode] |
| F8 | `ui/src/a11y.ts:237-288` (`patterned`) | To 2D-visninger som tegner i samme tick: den andre leser `drawn` fra før den første, og den førstes mønstre forsvinner fra raden ved øyet | `drawnLast` holder det som sist ble satt | ingen: vanskelig å treffe samme tick fra en e2e-test | [kode] |
| F11 | `ui/src/python/consoleModel.ts` (`clear`) | `clear` rett etter `flush` frigjør ikke figurene som nettopp kom | Samme `current` som F5 | ingen | [kode] |
| R1 | `ui/src/components/RegressionPanel.tsx:278-285` (`remove`) | «Fjern rad» sender tabellen med raden | `commit(current = rows())`, kalt med de nye radene | ny: regresjon «‹Fjern rad› sender tabellen uten raden» | [kode] |
| R2 | `RegressionPanel.tsx:333-337` (`paste`) | Det som limes inn, sendes ikke | Samme | finnes: regresjon (innliming) | [kode] |
| R3 | `RegressionPanel.tsx:262-277` (`setField`, `soon`) | `soon` sjekker radene fra før tastetrykket; punktene tegnes ikke mens eleven skriver | `soon(current = rows())`, kalt med de nye radene | ny: regresjon «punktene sendes mens eleven skriver …» | [kode] |
| R4 | `ui/src/components/sheetPointer.ts:117-123`, `sheetEditing.ts:35` | Skift+dobbeltklikk redigerer cellen som var aktiv før klikket | `begin(mode, text?, at = selection().active)`, kalt med cellen som ble klikket | ny: sheet «Skift+dobbeltklikk redigerer cellen som ble klikket» | [kode] |
| A6 | `ui/src/components/AnimationExportDialog.tsx:82-95` (`pick`) | Ved åpning: `found()` er ennå tom, så Fra/Til blir stående 0 og 1. Ved bytte av objekt: området til det forrige objektet | `pick(id, list = found())`, kalt med lista i `onMount` | ny: custom-tools «fyller inn området til objektet som er valgt …» | [kode] |
| A7 | `ui/src/components/AxisNames.tsx:116-118` | `focusButton` treffer den gamle, frakoblede knappen; fokus havner på `body` | `queueMicrotask(() => focusButton(axis))` | finnes: settings «aksenavn …» (fokus tilbake på boksen) | [kode] |
| A8 | `ui/src/components/A11yNavigator.tsx:60-65` (`load`) | `enterNow` finner listen fra før `setContent` | `queueMicrotask(enterNow)` | ingen som skiller: a11y «flytter et punkt med tastaturet fra objektlisten» holdt seg grønn under mutasjonen (listen er alt tegnet fra en tidligere henting, så de gamle elementene er de samme) | [kode] |

I tillegg er `updateDrafts` i `CasController.ts:45-56` skrevet om til å regne ut inne i den funksjonelle setteren. To oppdateringer i samme tick (`moveToSpace`) bygger da på hverandre i begge versjoner [kode].

### Ufarlige (ikke skrevet om)

- `CasController.ts:590` `fillComposer`: `setSelectionRange` på et felt som ennå ikke har den nye teksten. Nettleseren flytter markøren til slutten når verdien settes, så det er trolig ufarlig [kode, skanning].
- `CasController.ts` `focusRow`: feltene finnes uavhengig av `active` [kode, skanning].
- F10, settere som ikke er funksjonelle (`geometryTools:74`, `help:22`, `delivery:51`, `theme:25`, `tools` `togglePin:81`): bare et problem om de kalles to ganger i samme tick, og det gjør de ikke i dag [kode, skanning].

Disse er vurdert som trygge fordi lesingen skjer etter en `await`, en mikrooppgave eller `requestAnimationFrame` (se prøven):
- TablePanel:81
- TaskTabs:27/44/108
- RenameDialog:35
- RegressionPanel:299
- SuggestionChips:50
- ViewMenu:138
- SpaceView:101/128
- SettingsProperties:105
- AxisNames:104
- CommandHelpDialog:44/86/100
- ProbabilitySwitch:25
- PythonConsole:58/63
- Header:53

[kode, skanning]

## B. `lazy()` uten `<Suspense>` (skrevet om)

| Sted | Omskriving | Merke |
|---|---|---|
| `ui/src/components/Workspace.tsx:37` `SpaceView` | `<Suspense>` uten reserveinnhold rundt bare kortet (`:81`) | [kode] |
| `ui/src/components/Workspace.tsx:39` `PythonPanel` | Samme (`:76`) | [kode] |
| `ui/src/components/SettingsDialogs.tsx:14` `AboutDialog` | Samme (`:37`) | [kode] |

Ingen `createResource` ligger under disse tre, så den nye grensen fanger ikke noe annet [kode].

## C. `Portal ref` (skrevet om)

| Sted | Omskriving | Merke |
|---|---|---|
| `ui/src/components/ProtocolPanel.tsx:99` | Klassen `print-view` står på selve dialogen, slik `SettingsPrint` gjør | [kode] |
| `ui/src/components/DeliveryPreview.tsx:113` | En `div.delivery-print` med `aria-hidden` inne i Portal | [kode] |

Utskriftsreglene tåler begge plasseringene:
- `ui/src/styles/settings.css`: `.app > :not(.print-view, :has(> .print-view))`.
- `ui/src/styles/delivery.css`: `body > :not(.delivery-print, :has(> .delivery-print))`.

`:has` finnes i WKWebView (Safari 15.4+) og WebView2 (Chromium 105+).

## D. Props kopiert eller lest på toppnivå (bare notert)

Alle er bevisste øyeblikksbilder, eller komponenten lages på nytt når verdien endres. Oppførselen er lik i 1.9 og 2.0, så ingenting er skrevet om [kode, skanning]. Stiene er under `ui/src/components/`:
- `RenameDialog.tsx:10`, `SettingsTabs.tsx:13`, `SettingsProperties.tsx:31-32`, `SheetStatsDialog.tsx:174-178`, `SettingsPreferences.tsx:35-41`.
- `SettingsExport.tsx`, `SettingsPrint.tsx`, `SheetGrid.tsx`, `ToolValueDialog.tsx`: skanningen oppga ikke linje, og et søk fant dem ikke igjen (ikke verifisert).
- `CommandHelpDialog.tsx:18-23` (keyed `Show`), `CustomToolDialogs.tsx:286-288`, `PythonSendDialog.tsx:34-35`, `PythonTurtle.tsx:33`, `AdjustFigure.tsx:41-42`.
- `ContextMenu.tsx:39`, `GraphicsView.tsx:46` og `:66-69` (`props.view` er fast per visning), `PythonEditor.tsx:264`, `CasRow.tsx:22-27` (`props.index` er et tall under `For keyed={false}` [docs]), `PythonFigure.tsx:20` og `:46`, `CasComposer.tsx:12`, `CasNextSteps.tsx:18`.
- `Dialog.tsx:22`, `AllTools.tsx:22`, `ContextMenu.tsx:39` tar `document.activeElement` når komponenten lages. I 2.0 skjer det i oppdateringen; ingen kaller flytter fokus mellom settingen og oppdateringen.

## E. Effekter som både leser og skriver (bare notert)

I 2.0 deles slike effekter i en beregning og en anvendelse (`createEffect(compute, apply)`) [docs]. Den formen finnes ikke i 1.9, så delingen kan ikke gjøres versjonsnøytralt. Den hører til fase 2. Ingen av effektene under endrer oppførsel av at de kjører i Solids oppdatering i stedet for med en gang: skrivingene er vaktet eller nullstiller seg selv [kode, skanning].

- `ui/src/selection.ts:10`
- `ui/src/a11y.ts:112` (`useSpeech`)
- `ui/src/regression.ts:97`, `:130`
- `ui/src/graphics/content.ts:30`, `:57`
- `ui/src/App.tsx:56/58` (`hideKeyboard`, `cancel`)
- `ui/src/prefs.ts:132`, `:175`, `:181`, `:204`
- `ui/src/state.ts:222` (`on(inMotion)`)
- `RegressionPanel.tsx:165` `setShownModel`
- `Toasts.tsx:32`
- `sheetViewport.ts:135`
- `CasController.ts:115-134`: telleren `evaluating` forutsetter at effekten kjører før `.finally`. Det holder fordi settingen skjer i `refresh()` før `change()` løses, men det er skjørt.
- `CasTools.ts:14-18`
- `GraphicsView.tsx:51-57`, `:59-65`
- `DecimalInput.tsx:24-32`
- `ExamBanner.tsx:22`
- `Header.tsx:22-32`
- `CommandHelpDialog.tsx:34-80`

Mulig følge i 2.0, ikke prøvd: én ekstra lagring av innstillinger ved oppstart.

## Notater som ikke er verifisert

- **`unwrap` på en store-skriving som venter.** `TablePanel` (fjerning) og `SettingsProperties` setter og sender så inne i en `saves`-oppgave. Lesingen er asynkron og derfor trygg for signaler; om `unwrap` ser en store-skriving som venter i 2.0, er ikke prøvd [kode, skanning].
- **`documentScope` `flushEdits`.** En avhengighet som kan endre rekkefølge i 2.0 er nevnt av skanningen og ikke sjekket [kode, skanning].
- **F9, glidebryteren og `inMotion`.** Liten endring i når `calmRevision` følger etter et grep; bare notert [kode, skanning].
- **F12, lesing etter `await`.** Trygt ifølge prøven; ingen endring.
- **`space/motion.ts:23-30` `pan`.** Leser `orbit()` og setter uten funksjon. Klyp i 3D kaller `pan` og så `zoom`, og `zoom` er funksjonell, så den bygger på panoreringen også i 2.0. Ikke skrevet om [kode].
- **Feil som ikke har med Solid å gjøre: `ProtocolPanel.tsx:220-224`.** `event.currentTarget` leses i `.then`, etter at hendelsen er ferdig, og er da alltid `null`. Fokus flyttes aldri til steget etter piltaster, Home eller End [kode, skanning].

## Hvor skanningen gikk

Tre skanningsagenter delte `ui/src` (utenom `generated/`):
- toppnivåfilene og undermappene;
- `components/` A til P;
- `components/` R til Z.

Utenom `components/` er det fem filer i undermappene som importerer Solid. To var med i skanningen: `graphics/content.ts` og `python/consoleModel.ts`. De tre andre er lest her: `python/announcer.ts` (ingen lesing etter skriving), `space/motion.ts` (se notatet over) og `space/orbit.ts` (bare signaler). Filer som tar imot signaler uten å importere Solid, som `graphics/camera.ts` og `graphics/pointer.ts`, er fulgt fra stedene som kaller dem. Ellers er de ikke gjennomgått.

Agentene oppga ikke en fullstendig filliste for toppnivået. Om hver toppnivåfil med Solid ble lest linje for linje, er ikke verifisert.

## F. `createResource` (bare notert)

`createResource` er fjernet i 2.0 og blir en asynkron memo med `<Loading>` [docs]. Det gir kompileringsfeil, ikke stille feil. Kallene:
- `ProtocolPanel.tsx:130` (`.latest`)
- `CasRowExtras.tsx:137` (`.latest`)
- `SettingsPrint.tsx:29`, `:36`
- `SettingsProperties.tsx:380`: henteren kaller `props.onClose`.
- `SheetStatsDialog.tsx:203`, `:207` (`.latest`, `.loading`)
- `TraceControls.tsx:9` (`.latest`)

En felles hjelper ville ikke gjort fase 2 enklere: kallene bruker `.latest`, `.loading` og lesing før første svar på ulike måter, og hvert sted må uansett ta stilling til `<Loading>`. De er latt være.

## G. Rekkefølgen til `onMount`

| Sted | Hva skjer i 2.0 | Gjort | Merke |
|---|---|---|---|
| S8 `ui/src/components/PythonEditor.tsx:260, 440-467` | Effektene kjører før `onMount` har laget editoren og ser `view === undefined` | `ready` settes i `onMount`; de tre effektene leser `ready()`. I 1.9 er `ready` alt sann når de kjører første gang, så innstillingene sendes én gang ved oppstart, som før | [kode] |
| `onCleanup` inne i `onMount`: `SheetPanel.tsx:187`, `sheetViewport.ts:197`, `SuggestionChips.tsx:42`, `SpaceView.tsx:235`, `Workspace.tsx:175` | Ikke prøvd om oppryddingen fortsatt registreres | Notert til fase 2 | [kode, skanning] |

S8 har ingen test som skiller versjonene: feillinjen (`errorAt`) er tom når editoren lages, så effektenes første kjøring gjør ingenting synlig.

## H. Andre ting fase 2 må ta

- **D6 `ui/src/components/DeliveryPages.tsx:287-310`.** `createRoot` bygger sidene, og `paginate` måler `scrollHeight` med en gang. I 2.0 kan dynamisk tekst og formler mangle når det måles, så sidedelingen i PDF-en blir feil. 1.9 har ingen `flush()`, så det kan ikke skrives om likt for begge versjoner. Fase 2: `flush()` etter at blokkene er bygd og i `page()`. Dekkes av besvarelse-pdf «mange og brede rader deles på sider …» [kode, skanning; ikke prøvd i 2.0].
- **`ui/src/components/PythonPanel.tsx:333`.** `createMemo(fn, initial, { equals })`: i 2.0 er det andre argumentet valg. Det gir kompileringsfeil, og `equals` mistes om det flyttes ukritisk [kode, docs].
- **`ui/src/components/CompletionLayer.tsx:290`, `:302`.** Effekter med forrige verdi må over i beregning og anvendelse [kode, docs].

## Testene

Nye tester, alle grønne på dagens kode:
- besvarelse (S1)
- settings: S2, og `data-dysleksi`/`data-storskjerm` på roten fra appens valg
- cas-merking (S4)
- python-view (S6)
- cas (S7)
- layout-ux (F6)
- regresjon (R1, R3)
- sheet (R4)
- custom-tools (A6)
- tasks (F1)

### Mutasjonskjøringen

Den viser at testene fanger den gamle verdien. På hvert sted ble lesingen byttet med den verdien Solid 2 ville gitt, og de berørte testene kjørt én gang:
- S1: `setCalm(nextRevision - 1)`
- S2: lagringen hoppes over når `appSettings()` var tom
- S3: `run` med teksten fra før
- S4: motsatt kunngjøring
- S6: `!opening`
- S7: rulling før `setHistory`
- F1: `activeTask` settes i en mikrooppgave
- F6: tastaturet åpnes igjen etter lukking
- R1/R3: radene fra før
- R4: cellen fra før
- A6: tom liste

Resultatet: 12 av 12 tester feilet. A6-testen feilet først fordi den lette etter feil rolle (`spinbutton`; feltene er tekstfelt). Etter rettingen feilet den på verdiene, slik den skal. Underveis kom to ting fram, og begge er rettet:
- Den første S2-mutasjonen var feil. `undefined` utløste standardverdien, som leser den nye verdien.
- Den eksisterende oppgavetesten fanget ikke F1: `fail()` viser bare en melding og logger ikke til konsollen i nettleseren. Derfor kom den nye F1-testen.

En andre mutasjonskjøring prøvde de eksisterende testene som er oppgitt å dekke funn:
- **Feilet, som de skal:** S3 `substitute` (cas «… substituerer»), F5 (python-runtime «input() venter på svar fra eleven», feltet med navnet «Hva heter du?» finnes ikke), F7 (touch «zoomer 2D om midten mellom fingrene …», midtpunktet flytter seg), R2 (regresjon «to kolonner kan limes inn …») og A7 (settings «står som bokser med x og y …», fokus tilbake på boksen).
- **Grønn:** A8 (a11y «flytter et punkt med tastaturet fra objektlisten …»). A8 står derfor som «ingen som skiller» i tabellen.

Mutasjonene til F7, A7 og A8:
- **F7:** alle kameraendringer i samme tick bygger på kameraet fra starten av ticken.
- **A7:** fokus på knappen som fantes før redigeringen sluttet.
- **A8:** fokus på listeelementene som fantes før `setContent`.

### Kjøringene etter omskrivingen (Solid 1.9)

**Berørte e2e-filer (17 av 55):** 216 tester, 207 bestått, 4 hoppet over, 5 feilet.
- Én av feilene var A6-testens rolle, rettet og grønn etterpå (custom-tools: 4 bestått, 3 hoppet over).
- Fire feiler også med kildekoden fra `main` (0c207423) og er ikke fra grenen:
  - a11y «har nok kontrast på objektfarger og fokusring» (light, light høy kontrast, dark høy kontrast): `obj-1 mot surface: NaN`. Testen var sist grønn 2026-12-10 kl. 20:21, før a226bfaf (designtokens). Den sammenhengen bygger bare på tidspunktet; årsaken er ikke funnet.
  - cas-merking «viser kjeglesnittet i generell form …»: svaret er `c: 4x^2 + 9y^2 - 36 = 0` der testen venter det uten `c: `. Årsaken er ikke funnet.
  - Sammenligningen er gjort med `ui/src` fra `main` og `ui/e2e` fra grenen.

**Seks filer til som rører endret kode:** vindusbytte, cas-tools, graph-search, pupil-ux, shared-ui og language. Til sammen 44 tester: 43 bestått, 1 feilet.
- Feilen er shared-ui «spør nettleseren om skrift, oppløsning og bilder av lerreter ett sted». Det er en statisk sjekk som finner `data:image/svg+xml` i `ui/src/answers.ts`.
- Grenen har ikke endret den fila, så feilen fantes på `main`.

**`pnpm -C ui e2e:app`:** 24 tester, 22 bestått.
- De 2 feilene er WebGL med låst skjerm («webviewen er hidden»), altså miljøet.
- PDF-eksporten med den nye diven i Portal besto i WKWebView.
- Python-editoren (S8) kjøres ikke av e2e-app.

### Etter flettingen til `main` (4f081349)
- Feilene over som fantes på `main` (a11y-kontrast, cas-merking, shared-ui, WebGL) ble rettet på `main` før flettingen (f191fbdf, 1d33db99).
- Codex-review: VERDICT CLEAN. De tre P2-funnene om svake tester er rettet i 4f081349.
- 20 berørte e2e-filer: 233 tester, 229 bestått, 4 hoppet over, 0 feilet. `e2e:app`: 24 av 24.
