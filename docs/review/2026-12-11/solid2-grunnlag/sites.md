# Solid-kallsteder i ui/src (utenom generated)

Generert av `/private/tmp/claude-501/-Users-mainframe-ATSeland-SkoleCAS/72fc4813-6d91-4cbf-88ad-8f0bd1ca6082/scratchpad/sites.mjs` (TypeScript AST, les-kun). Stier er fra repo-roten. Filer skannet: 185. Kun faktiske kall/JSX-bruk der kallenavnet er importert fra `solid-js`, `solid-js/store` eller `solid-js/web`. Importlinjer, kommentarer og strenger er ikke med.

## Totaltall

| API | Kall/bruk | Filer | Merknad |
|---|---:|---:|---|
| `createEffect` | 58 | 32 | kall; «med on()» = første arg er on(...) |
| `onMount` | 28 | 27 | kall; async og onCleanup-inni er markert |
| `onCleanup` | 38 | 33 | kall; plassering markert |
| `createMemo` | 27 | 15 | kall; «andre arg» = annet argument enn fn |
| `createResource` | 8 | 6 | kall (resultat bundet eller ikke) |
| `createResource-les` | 26 | 6 | identifikatorer med samme navn som resultatet (.latest, .loading, ()); kan inkludere skygging |
| `batch` | 3 | 2 |  |
| `untrack` | 9 | 8 |  |
| `createRoot` | 8 | 5 |  |
| `createSignal` | 247 | 78 | kall; startverdi fra props markert |
| `lazy` | 3 | 2 |  |
| `JSX <Index>` | 13 | 6 | JSX-bruk (ikke kall) |
| `classList=` | 32 | 23 | JSX-attributt (ikke kall) |
| `createStore` | 3 | 2 | kall |
| `setStore` | 14 | 2 | kall av setteren fra createStore i samme fil |
| `unwrap` | 4 | 2 |  |
| `JSX <Portal>` | 1 | 1 | JSX-bruk (ikke kall) |
| `render` | 1 | 1 |  |
| `from` | 0 | 0 |  |

Solid-importer funnet i kildekoden: Accessor, For, Index, JSX, Match, Portal, Setter, Show, Signal, Switch, batch, createEffect, createMemo, createResource, createRoot, createSignal, createStore, createUniqueId, lazy, on, onCleanup, onMount, render, untrack, unwrap.

## Lister per API

### createEffect (58)

- `ui/src/a11y.ts:112` [uten on()] — `createEffect(() => {`
- `ui/src/App.tsx:52` [uten on()] — `createEffect(() => {`
- `ui/src/App.tsx:56` [med on()] — `createEffect(on(app, hideKeyboard, { defer: true }));`
- `ui/src/App.tsx:58` [med on()] — `createEffect(on(tool, () => void cancel(), { defer: true }));`
- `ui/src/App.tsx:59` [uten on()] — `createEffect(() => {`
- `ui/src/components/A11yNavigator.tsx:77` [uten on()] — `createEffect(() => {`
- `ui/src/components/CasController.ts:95` [med on()] — `createEffect(`
- `ui/src/components/CasTools.ts:14` [uten on()] — `createEffect(() => {`
- `ui/src/components/CommandHelpDialog.tsx:34` [med on()] — `createEffect(`
- `ui/src/components/CommandHelpDialog.tsx:52` [med on()] — `createEffect(`
- `ui/src/components/CommandHelpDialog.tsx:65` [med on()] — `createEffect(`
- `ui/src/components/CompletionLayer.tsx:290` [uten on()] — `createEffect<HTMLInputElement \| undefined>((before) => {`
- `ui/src/components/CompletionLayer.tsx:302` [uten on()] — `createEffect<HTMLInputElement \| undefined>((before) => {`
- `ui/src/components/CompletionLayer.tsx:317` [uten on()] — `createEffect(() => {`
- `ui/src/components/ContextMenu.tsx:82` [med on()] — `createEffect(`
- `ui/src/components/DecimalInput.tsx:24` [uten on()] — `createEffect(() => input.setCustomValidity(problem() ?? ""));`
- `ui/src/components/DecimalInput.tsx:26` [uten on()] — `createEffect(() => {`
- `ui/src/components/ExamBanner.tsx:22` [med on()] — `createEffect(on(incidents, (count, before) => count > (before ?? count) && setWarning(true)));`
- `ui/src/components/GraphicsView.tsx:50` [uten on()] — `createEffect(() => {`
- `ui/src/components/GraphicsView.tsx:58` [uten on()] — `createEffect(() => {`
- `ui/src/components/GraphicsView.tsx:75` [uten on()] — `createEffect(() => {`
- `ui/src/components/Header.tsx:21` [med on()] — `createEffect(`
- `ui/src/components/Header.tsx:68` [uten on()] — `createEffect(() => {`
- `ui/src/components/ProbabilityChart.tsx:272` [uten on()] — `createEffect(() => {`
- `ui/src/components/ProbabilityDistribution.tsx:67` [uten on()] — `createEffect(() => {`
- `ui/src/components/ProbabilityPanel.tsx:12` [med on()] — `createEffect(on(revision, () => void load()));`
- `ui/src/components/PythonConsole.tsx:58` [med on()] — `createEffect(`
- `ui/src/components/PythonConsole.tsx:64` [uten on()] — `createEffect(() => {`
- `ui/src/components/PythonEditor.tsx:438` [uten on()] — `createEffect(() => {`
- `ui/src/components/PythonEditor.tsx:450` [uten on()] — `createEffect(() => {`
- `ui/src/components/PythonEditor.tsx:457` [uten on()] — `createEffect(() => {`
- `ui/src/components/sheetClipboard.ts:29` [uten on()] — `createEffect(() => {`
- `ui/src/components/sheetEditing.ts:64` [uten on()] — `createEffect(() => {`
- `ui/src/components/SheetPanel.tsx:194` [med on()] — `createEffect(on(revision, () => setMenu(undefined), { defer: true }));`
- `ui/src/components/sheetViewport.ts:108` [uten on()] — `createEffect(() => {`
- `ui/src/components/sheetViewport.ts:135` [uten on()] — `createEffect(() => {`
- `ui/src/components/sheetViewport.ts:140` [uten on()] — `createEffect(() => {`
- `ui/src/components/SpaceView.tsx:80` [med on()] — `createEffect(`
- `ui/src/components/SpaceView.tsx:109` [uten on()] — `createEffect(() => {`
- `ui/src/components/SpaceView.tsx:123` [uten on()] — `createEffect(() => {`
- `ui/src/components/SpaceView.tsx:134` [uten on()] — `createEffect(() => {`
- `ui/src/components/SuggestionChips.tsx:48` [uten on()] — `createEffect(() => {`
- `ui/src/components/TablePanel.tsx:45` [uten on()] — `createEffect(() => {`
- `ui/src/components/TablePanel.tsx:51` [uten on()] — `createEffect(() => {`
- `ui/src/components/TablePanel.tsx:203` [uten on()] — `createEffect(() => {`
- `ui/src/components/Toasts.tsx:18` [med on()] — `createEffect(`
- `ui/src/components/Toasts.tsx:31` [uten on()] — `createEffect(() => {`
- `ui/src/components/ViewMenu.tsx:134` [uten on()] — `createEffect(() => {`
- `ui/src/components/Workspace.tsx:145` [med on()] — `createEffect(on(app, () => setPropertiesFor(undefined), { defer: true }));`
- `ui/src/graphics/content.ts:30` [uten on()] — `createEffect(() => {`
- `ui/src/graphics/content.ts:57` [uten on()] — `createEffect(() => {`
- `ui/src/prefs.ts:132` [uten on()] — `createEffect(() => {`
- `ui/src/prefs.ts:175` [uten on()] — `createEffect(() => {`
- `ui/src/prefs.ts:181` [med on()] — `createEffect(`
- `ui/src/prefs.ts:204` [med on()] — `createEffect(`
- `ui/src/selection.ts:10` [med on()] — `createEffect(`
- `ui/src/space/motion.ts:34` [uten on()] — `createEffect(() => {`
- `ui/src/state.ts:185` [med on()] — `createEffect(on(inMotion, (moves) => !moves && setCalm(revision()), { defer: true })),`

### onMount (28)

- `ui/src/App.tsx:126` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/AllTools.tsx:26` [vanlig] — `onMount(() => search.focus());`
- `ui/src/components/AnimationExportDialog.tsx:89` [async] — `onMount(async () => {`
- `ui/src/components/CalculatorPanel.tsx:93` [vanlig] — `onMount(fetchHistory);`
- `ui/src/components/Clip.tsx:7` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/CloseDialog.tsx:15` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/CompletionLayer.tsx:264` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/ContextMenu.tsx:70` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/CustomToolDialogs.tsx:72` [vanlig] — `onMount(() => {`
- `ui/src/components/CustomToolDialogs.tsx:390` [vanlig] — `onMount(() => void loadTools());`
- `ui/src/components/Dialog.tsx:25` [vanlig] — `onMount(() => dialog.showModal());`
- `ui/src/components/GraphicsView.tsx:163` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/Header.tsx:54` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/ProbabilityChart.tsx:264` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/PythonEditor.tsx:390` [vanlig] — `onMount(() => {`
- `ui/src/components/PythonFileMenu.tsx:42` [vanlig] — `onMount(() => document.addEventListener("pointerdown", outside));`
- `ui/src/components/PythonFileTabs.tsx:51` [vanlig] — `onMount(() => document.addEventListener("pointerdown", outside));`
- `ui/src/components/PythonPanel.tsx:155` [vanlig] — `onMount(() => {`
- `ui/src/components/PythonTurtle.tsx:35` [vanlig] — `onMount(() => {`
- `ui/src/components/PythonViewMenu.tsx:79` [vanlig] — `onMount(() => document.addEventListener("pointerdown", outside));`
- `ui/src/components/RecoveryDialog.tsx:13` [vanlig] — `onMount(() => {`
- `ui/src/components/SettingsProperties.tsx:98` [vanlig] — `onMount(() => {`
- `ui/src/components/SheetPanel.tsx:186` [har onCleanup inni] — `onMount(() =>`
- `ui/src/components/sheetViewport.ts:197` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/SpaceView.tsx:235` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/SuggestionChips.tsx:42` [har onCleanup inni] — `onMount(() => {`
- `ui/src/components/Workspace.tsx:151` [har onCleanup inni] — `onMount(() => {`
- `ui/src/cover.ts:8` [vanlig] — `onMount(() => {`

### onCleanup (38)

- `ui/src/a11y.ts:133` [inni createEffect] — `onCleanup(() => {`
- `ui/src/App.tsx:131` [inni onMount] — `onCleanup(() => {`
- `ui/src/App.tsx:138` [inni onMount] — `onCleanup(watchExam());`
- `ui/src/components/A11yNavigator.tsx:88` [inni createEffect] — `onCleanup(() => {`
- `ui/src/components/AllTools.tsx:27` [direkte i funksjon AllTools (komponent)] — `onCleanup(() => {`
- `ui/src/components/AllTools.tsx:58` [direkte i funksjon AllTools (komponent)] — `onCleanup(() => window.removeEventListener("keydown", escape, true));`
- `ui/src/components/AnimationExportDialog.tsx:108` [direkte i funksjon ExportDialog (komponent)] — `onCleanup(() => {`
- `ui/src/components/CasController.ts:196` [direkte i funksjon createCasController] — `onCleanup(() => shiftListeners.delete(listener));`
- `ui/src/components/Clip.tsx:21` [inni onMount] — `onCleanup(() => {`
- `ui/src/components/CloseDialog.tsx:16` [inni onMount] — `onCleanup(`
- `ui/src/components/CompletionLayer.tsx:279` [inni onMount] — `onCleanup(() => {`
- `ui/src/components/ContextMenu.tsx:75` [inni onMount] — `onCleanup(() => {`
- `ui/src/components/Dialog.tsx:26` [direkte i funksjon Dialog (komponent)] — `onCleanup(() => {`
- `ui/src/components/ExamBanner.tsx:18` [direkte i funksjon Active (komponent)] — `onCleanup(() => clearInterval(timer));`
- `ui/src/components/GraphicsView.tsx:171` [inni onMount] — `onCleanup(() => {`
- `ui/src/components/Header.tsx:62` [inni onMount] — `onCleanup(() => {`
- `ui/src/components/ProbabilityChart.tsx:269` [inni onMount] — `onCleanup(() => observer.disconnect());`
- `ui/src/components/ProtocolPanel.tsx:189` [direkte i funksjon ProtocolPanel (komponent)] — `onCleanup(() => {`
- `ui/src/components/PythonEditor.tsx:463` [direkte i funksjon PythonEditor (komponent)] — `onCleanup(() => view?.destroy());`
- `ui/src/components/PythonFileMenu.tsx:43` [direkte i funksjon PythonFileMenu (komponent)] — `onCleanup(() => document.removeEventListener("pointerdown", outside));`
- `ui/src/components/PythonFileTabs.tsx:52` [direkte i funksjon PythonFileTabs (komponent)] — `onCleanup(() => document.removeEventListener("pointerdown", outside));`
- `ui/src/components/PythonPanel.tsx:173` [direkte i funksjon PythonPanel (komponent)] — `onCleanup(() => {`
- `ui/src/components/PythonTurtle.tsx:44` [direkte i funksjon PythonTurtle (komponent)] — `onCleanup(() => player?.dispose());`
- `ui/src/components/PythonViewMenu.tsx:80` [direkte i funksjon PythonViewMenu (komponent)] — `onCleanup(() => document.removeEventListener("pointerdown", outside));`
- `ui/src/components/SettingsProperties.tsx:80` [direkte i funksjon Form (komponent)] — `onCleanup(unregister);`
- `ui/src/components/SettingsProperties.tsx:93` [direkte i funksjon Form (komponent)] — `onCleanup(() => void commit());`
- `ui/src/components/SettingsProperties.tsx:102` [direkte i funksjon Form (komponent)] — `onCleanup(() => {`
- `ui/src/components/sheetEditing.ts:20` [direkte i funksjon sheetEditing] — `onCleanup(onNewDocument(() => setEditing(undefined)));`
- `ui/src/components/SheetPanel.tsx:187` [inni onMount] — `onCleanup(() => {`
- `ui/src/components/sheetViewport.ts:205` [inni onMount] — `onCleanup(() => observer.disconnect());`
- `ui/src/components/SpaceView.tsx:91` [direkte i funksjon SpaceView (komponent)] — `onCleanup(unsettle);`
- `ui/src/components/SpaceView.tsx:249` [inni onMount] — `onCleanup(() => {`
- `ui/src/components/SuggestionChips.tsx:45` [inni onMount] — `onCleanup(() => observer.disconnect());`
- `ui/src/components/Toasts.tsx:23` [inni createEffect] — `onCleanup(() => clearTimeout(timer));`
- `ui/src/components/ViewMenu.tsx:139` [inni createEffect] — `onCleanup(() => {`
- `ui/src/components/Workspace.tsx:154` [inni onMount] — `onCleanup(() => watch.disconnect());`
- `ui/src/cover.ts:18` [direkte i funksjon useCover] — `onCleanup(() => {`
- `ui/src/space/motion.ts:49` [inni createEffect] — `onCleanup(() => cancelAnimationFrame(tick));`

### createMemo (27)

- `ui/src/a11y.ts:215` [ett arg] — `createMemo(() => {`
- `ui/src/components/AllTools.tsx:33` [ett arg] — `const groups = createMemo<Group[]>(() => {`
- `ui/src/components/AxisNames.tsx:30` [ett arg] — `const names = createMemo(() =>`
- `ui/src/components/CasRowExtras.tsx:130` [ett arg] — `const asked = createMemo(() => {`
- `ui/src/components/Formula.tsx:37` [ett arg] — `const html = createMemo(() => {`
- `ui/src/components/GraphicsView.tsx:47` [ett arg] — `const camera = createMemo<Camera>(() => ({ ...base(), ratio: ratioOf(props.view) }));`
- `ui/src/components/ProbabilityDistribution.tsx:77` [ett arg] — `const lastValid = createMemo<Computed \| undefined>((last) => {`
- `ui/src/components/ProbabilityDistribution.tsx:159` [ett arg] — `const probabilityText = createMemo(() => result()?.probabilityText ?? "");`
- `ui/src/components/ProbabilityDistribution.tsx:179` [ett arg] — `const text = createMemo(() => boundText(key));`
- `ui/src/components/ProbabilityDistribution.tsx:208` [ett arg] — `const mode = createMemo(() => s().mode);`
- `ui/src/components/ProbabilityDistribution.tsx:291` [ett arg] — `const text = createMemo(() => parameterText(p()));`
- `ui/src/components/ProbabilityTests.tsx:123` [ett arg] — `const text = createMemo(() => test().fields[item.key] ?? "");`
- `ui/src/components/ProtocolPanel.tsx:138` [ett arg] — `const breakpoints = createMemo(() => steps().filter((s) => s.breakpoint).map((s) => s.nr));`
- `ui/src/components/PythonFigure.tsx:72` [ett arg] — `const fills = createMemo(() => {`
- `ui/src/components/PythonFigure.tsx:369` [ett arg] — `const readable = createMemo(() =>`
- `ui/src/components/PythonPanel.tsx:413` [andre arg: undefined as unknown as EditorDocument] — `const shownDocument = createMemo<EditorDocument>(`
- `ui/src/components/PythonSendDialog.tsx:40` [ett arg] — `const lists = createMemo(() => new Set(objects().filter((o) => o.kind === "list" && o.name).map((o) => o.name!)));`
- `ui/src/components/PythonSendDialog.tsx:42` [ett arg] — `const names = createMemo(() => {`
- `ui/src/components/sheetViewport.ts:57` [ett arg] — `const widths = createMemo(() => {`
- `ui/src/components/sheetViewport.ts:65` [ett arg] — `const offsets = createMemo(() => {`
- `ui/src/components/sheetViewport.ts:85` [andre arg: undefined] — `const window_ = createMemo(`
- `ui/src/components/sheetViewport.ts:100` [ett arg] — `const rowList = createMemo(() => range(window_()[0], window_()[1]));`
- `ui/src/components/sheetViewport.ts:101` [ett arg] — `const colList = createMemo(() => range(window_()[2], window_()[3]));`
- `ui/src/components/sheetViewport.ts:125` [ett arg] — `const cells = createMemo(() => new Map(view().cells.map((c) => [c.row * COLS + c.col, c])));`
- `ui/src/components/sheetViewport.ts:159` [ett arg] — `const area = createMemo(() => bounds(selection()));`
- `ui/src/components/SpaceView.tsx:72` [ett arg] — `const box = createMemo(() => JSON.stringify(viewBox(orbit())));`
- `ui/src/components/ToolColumn.tsx:30` [ett arg] — `const active = createMemo(() => {`

### createResource (8)

- `ui/src/components/CasRowExtras.tsx:137` [resultat bundet] — `const [suggestions] = createResource(asked, async (key) => {`
- `ui/src/components/ProtocolPanel.tsx:129` [resultat bundet] — `const [found] = createResource(`
- `ui/src/components/SettingsPrint.tsx:29` [resultat bundet] — `const [picture] = createResource(`
- `ui/src/components/SettingsPrint.tsx:36` [resultat bundet] — `const [image] = createResource(`
- `ui/src/components/SettingsProperties.tsx:380` [resultat bundet] — `const [found] = createResource(`
- `ui/src/components/SheetStatsDialog.tsx:203` [resultat bundet] — `const [one] = createResource(`
- `ui/src/components/SheetStatsDialog.tsx:207` [resultat bundet] — `const [two] = createResource(`
- `ui/src/components/TraceControls.tsx:9` [resultat bundet] — `const [info] = createResource(`

### createResource-les (26)

- `ui/src/components/CasRowExtras.tsx:144` [suggestions.latest] — `const answer = suggestions.latest;`
- `ui/src/components/ProtocolPanel.tsx:133` [found.latest] — `const steps = () => found.latest?.steps ?? [];`
- `ui/src/components/ProtocolPanel.tsx:134` [found.latest] — `const current = () => found.latest?.current ?? steps().length;`
- `ui/src/components/ProtocolPanel.tsx:146` [found annet] — `return found ?? from;`
- `ui/src/components/ProtocolPanel.tsx:191` [found.latest] — `if (found.latest?.current != null) void change(protocolApi.show(null));`
- `ui/src/components/SettingsPrint.tsx:74` [image()] — `<Show when={image()}>{(src) => <img src={src()} alt={t("panel.graphics")} />}</Show>`
- `ui/src/components/SettingsPrint.tsx:75` [picture()] — `<Show when={picture()}>{(src) => <img src={src()} alt={t("panel.graphics3d")} />}</Show>`
- `ui/src/components/SettingsProperties.tsx:30` [found annet] — `function Form(props: { found: ObjectProps[]; onClose: () => void }) {`
- `ui/src/components/SettingsProperties.tsx:176` [found annet] — `{(found) => (`
- `ui/src/components/SettingsProperties.tsx:183` [found()] — `value={found()[key]}`
- `ui/src/components/SettingsProperties.tsx:185` [found()] — `setRange({ ...(range() ?? found()), [key]: value });`
- `ui/src/components/SettingsProperties.tsx:392` [found()] — `<Show when={found()?.length}>`
- `ui/src/components/SettingsProperties.tsx:394` [found annet] — `<Form found={found()!} onClose={props.onClose} />`
- `ui/src/components/SettingsProperties.tsx:394` [found()] — `<Form found={found()!} onClose={props.onClose} />`
- `ui/src/components/SheetStatsDialog.tsx:214` [one.latest] — `const reply = mode() === "one" ? one.latest : two.latest;`
- `ui/src/components/SheetStatsDialog.tsx:214` [two.latest] — `const reply = mode() === "one" ? one.latest : two.latest;`
- `ui/src/components/SheetStatsDialog.tsx:220` [one.latest] — `const stats = mode() === "one" ? result(one.latest) : undefined;`
- `ui/src/components/SheetStatsDialog.tsx:229` [two.latest] — `const points = result(two.latest)?.points;`
- `ui/src/components/SheetStatsDialog.tsx:240` [one.latest] — `const stats = mode() === "one" ? result(one.latest) : undefined;`
- `ui/src/components/SheetStatsDialog.tsx:242` [two.latest] — `const fit = result(two.latest);`
- `ui/src/components/SheetStatsDialog.tsx:246` [one.loading] — `const waiting = () => (mode() === "one" ? one.loading : two.loading);`
- `ui/src/components/SheetStatsDialog.tsx:246` [two.loading] — `const waiting = () => (mode() === "one" ? one.loading : two.loading);`
- `ui/src/components/SheetStatsDialog.tsx:330` [one.latest] — `<Show when={mode() === "one" && result(one.latest)}>`
- `ui/src/components/SheetStatsDialog.tsx:352` [two.latest] — `<Show when={mode() === "two" && result(two.latest)}>`
- `ui/src/components/SheetStatsDialog.tsx:382` [two.latest] — `disabled={!result(two.latest)}`
- `ui/src/components/TraceControls.tsx:27` [info.latest] — `checked={info.latest?.keep ?? false}`

### batch (3)

- `ui/src/components/sheetViewport.ts:117` — `batch(() => {`
- `ui/src/state.ts:75` — `batch(() => {`
- `ui/src/state.ts:174` — `batch(() => {`

### untrack (9)

- `ui/src/a11y.ts:280` — `const merged = new Map([...untrack(drawn), ...final]);`
- `ui/src/components/CasController.ts:210` — `const home = untrack(() => documentState().surface);`
- `ui/src/components/PythonEditor.tsx:447` — `view.dispatch({ effects: [setErrorLine.of(untrack(() => props.errorLine)), setErrorWord.of(untrack(() => props.errorWord))] });`
- `ui/src/components/PythonEditor.tsx:447` — `view.dispatch({ effects: [setErrorLine.of(untrack(() => props.errorLine)), setErrorWord.of(untrack(() => props.errorWord))] });`
- `ui/src/components/PythonPanel.tsx:418` — `const text = untrack(() => (key === "" ? mainCode : (files().find((f) => f.name === key)?.text ?? "")));`
- `ui/src/components/sheetClipboard.ts:34` — `const at = untrack(revision);`
- `ui/src/components/SpaceView.tsx:116` — `untrack(() => {`
- `ui/src/components/ToolValueDialog.tsx:23` — `const { kind, initial } = untrack(() => props.question);`
- `ui/src/state.ts:34` — `onSurfaceSource(() => untrack(() => documentState().surface));`

### createRoot (8)

- `ui/src/a11y.ts:214` — `const marks = createRoot(() =>`
- `ui/src/a11y.ts:237` — `const [drawn, setDrawn] = createRoot(() => createSignal<ReadonlyMap<number, PatternMark>>(new Map()));`
- `ui/src/components/CasController.ts:94` — `createRoot(() =>`
- `ui/src/prefs.ts:131` — `createRoot(() => {`
- `ui/src/prefs.ts:174` — `createRoot(() => {`
- `ui/src/prefs.ts:203` — `createRoot(() => {`
- `ui/src/selection.ts:9` — `createRoot(() =>`
- `ui/src/state.ts:184` — `createRoot(() =>`

### createSignal (247)

- `ui/src/a11y.ts:40` [annen startverdi] — `const [announcement, setAnnouncement] = createSignal("");`
- `ui/src/a11y.ts:111` [annen startverdi] — `const [said, setSaid] = createSignal<string>();`
- `ui/src/a11y.ts:154` [annen startverdi] — `const [reducedMotion, setReducedMotion] = createSignal(motion.matches);`
- `ui/src/a11y.ts:237` [annen startverdi] — `const [drawn, setDrawn] = createRoot(() => createSignal<ReadonlyMap<number, PatternMark>>(new Map()));`
- `ui/src/calm.ts:5` [annen startverdi] — `export const [dragging, setDragging] = createSignal(false);`
- `ui/src/calm.ts:6` [annen startverdi] — `export const [animating, setAnimating] = createSignal(false);`
- `ui/src/choices.ts:26` [annen startverdi] — `const [value, setValue] = createSignal(initial);`
- `ui/src/commands.ts:17` [annen startverdi] — `export const [dialog, setDialog] = createSignal<AppDialog>();`
- `ui/src/components/A11yNavigator.tsx:49` [annen startverdi] — `const [open, setOpen] = createSignal(false);`
- `ui/src/components/A11yNavigator.tsx:50` [annen startverdi] — `const [content, setContent] = createSignal<A11yView>({ summary: "", step: [1, 1], objects: [] });`
- `ui/src/components/A11yNavigator.tsx:51` [annen startverdi] — `const [x, setX] = createSignal("0");`
- `ui/src/components/A11yNavigator.tsx:52` [annen startverdi] — `const [y, setY] = createSignal("0");`
- `ui/src/components/AllTools.tsx:21` [annen startverdi] — `const [query, setQuery] = createSignal("");`
- `ui/src/components/AnimationExportDialog.tsx:60` [annen startverdi] — `const [view, setView] = createSignal<ViewId>("graphics");`
- `ui/src/components/AnimationExportDialog.tsx:61` [annen startverdi] — `const [found, setFound] = createSignal<Animatable[]>();`
- `ui/src/components/AnimationExportDialog.tsx:62` [annen startverdi] — `const [chosen, setChosen] = createSignal<number>();`
- `ui/src/components/AnimationExportDialog.tsx:63` [annen startverdi] — `const [from, setFrom] = createSignal(0);`
- `ui/src/components/AnimationExportDialog.tsx:64` [annen startverdi] — `const [to, setTo] = createSignal(1);`
- `ui/src/components/AnimationExportDialog.tsx:65` [annen startverdi] — `const [frames, setFrames] = createSignal(40);`
- `ui/src/components/AnimationExportDialog.tsx:66` [annen startverdi] — `const [fps, setFps] = createSignal(15);`
- `ui/src/components/AnimationExportDialog.tsx:67` [annen startverdi] — `const [size, setSize] = createSignal("480x320");`
- `ui/src/components/AnimationExportDialog.tsx:68` [annen startverdi] — `const [format, setFormat] = createSignal<AnimationRequest["format"]>("gif");`
- `ui/src/components/AnimationExportDialog.tsx:69` [annen startverdi] — `const [progress, setProgress] = createSignal<{ done: number; total: number }>();`
- `ui/src/components/AnimationExportDialog.tsx:70` [annen startverdi] — `const [working, setWorking] = createSignal(false);`
- `ui/src/components/AnimationExportDialog.tsx:71` [annen startverdi] — `const [ready, setReady] = createSignal(false);`
- `ui/src/components/AnimationExportDialog.tsx:72` [annen startverdi] — `const [status, setStatus] = createSignal<string>();`
- `ui/src/components/AnimationExportDialog.tsx:73` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/AxisNames.tsx:33` [annen startverdi] — `const [editing, setEditing] = createSignal<Axis>();`
- `ui/src/components/AxisNames.tsx:34` [annen startverdi] — `const [draft, setDraft] = createSignal("");`
- `ui/src/components/CalculatorPanel.tsx:22` [annen startverdi] — `const [history, setHistory] = createSignal<CalcEntry[]>([]);`
- `ui/src/components/CalculatorPanel.tsx:23` [annen startverdi] — `const [decimal, setDecimal] = createSignal(false);`
- `ui/src/components/CalculatorPanel.tsx:86` [annen startverdi] — `const [input, setInput] = createSignal("");`
- `ui/src/components/CalculatorPanel.tsx:87` [annen startverdi] — `const [error, setError] = createSignal<SourcedFailure>();`
- `ui/src/components/CalculatorPanel.tsx:89` [annen startverdi] — `const [stop, setStop] = createSignal("f0");`
- `ui/src/components/CasController.ts:39` [annen startverdi] — `const [allDrafts, setAllDrafts] = createSignal<Partial<Record<SurfaceKind, Record<number, string>>>>({});`
- `ui/src/components/CasController.ts:169` [annen startverdi] — `const [active, setActive] = createSignal<number>();`
- `ui/src/components/CasController.ts:170` [annen startverdi] — `const [error, setError] = createSignal<RowFailure>();`
- `ui/src/components/CasController.ts:171` [annen startverdi] — `const [substituting, setSubstituting] = createSignal<number>();`
- `ui/src/components/CasController.ts:172` [annen startverdi] — `const [more, setMore] = createSignal<MenuAt>();`
- `ui/src/components/CasController.ts:173` [annen startverdi] — `const [reading, setReading] = createSignal<MenuAt>();`
- `ui/src/components/CasRowExtras.tsx:34` [annen startverdi] — `const [tables, setTables] = createSignal<ReadonlySet<number>>(new Set<number>());`
- `ui/src/components/CasSubstituteDialog.tsx:10` [annen startverdi] — `const [variable, setVariable] = createSignal("x");`
- `ui/src/components/CasSubstituteDialog.tsx:11` [annen startverdi] — `const [value, setValue] = createSignal("");`
- `ui/src/components/Clip.tsx:6` [annen startverdi] — `const [more, setMore] = createSignal(false);`
- `ui/src/components/CloseDialog.tsx:12` [annen startverdi] — `const [closing, setClosing] = createSignal(false);`
- `ui/src/components/CloseDialog.tsx:13` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/CommandHelpDialog.tsx:19` [annen startverdi] — `const [query, setQuery] = createSignal(python?.query ?? "");`
- `ui/src/components/CommandHelpDialog.tsx:21` [annen startverdi] — `const [category, setCategory] = createSignal<Category \| null>(python ? "python" : null);`
- `ui/src/components/CommandHelpDialog.tsx:22` [annen startverdi] — `const [items, setItems] = createSignal<HelpItem[]>([]);`
- `ui/src/components/CommandHelpDialog.tsx:23` [startverdi fra props] — `const [selected, setSelected] = createSignal(props.request.topic);`
- `ui/src/components/CommandHelpDialog.tsx:24` [annen startverdi] — `const [details, setDetails] = createSignal<Help[]>([]);`
- `ui/src/components/CommandHelpDialog.tsx:25` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/CommandHelpDialog.tsx:29` [annen startverdi] — `const [others, setOthers] = createSignal<HelpItem[]>([]);`
- `ui/src/components/CompletionLayer.tsx:42` [annen startverdi] — `const [popup, setPopup] = createSignal<Popup>();`
- `ui/src/components/CompletionLayer.tsx:43` [annen startverdi] — `const [hint, setHint] = createSignal<Shown>();`
- `ui/src/components/CompletionLayer.tsx:44` [annen startverdi] — `const [active, setActive] = createSignal(0);`
- `ui/src/components/CompletionLayer.tsx:45` [annen startverdi] — `const [announcement, setAnnouncement] = createSignal("");`
- `ui/src/components/CompletionLayer.tsx:47` [annen startverdi] — `const [scrolled, setScrolled] = createSignal(0);`
- `ui/src/components/CustomToolDialogs.tsx:45` [annen startverdi] — `const [name, setName] = createSignal("");`
- `ui/src/components/CustomToolDialogs.tsx:46` [annen startverdi] — `const [help, setHelp] = createSignal("");`
- `ui/src/components/CustomToolDialogs.tsx:47` [annen startverdi] — `const [icon, setIcon] = createSignal<string>(ICONS[0]);`
- `ui/src/components/CustomToolDialogs.tsx:48` [annen startverdi] — `const [outputs, setOutputs] = createSignal<number[]>([]);`
- `ui/src/components/CustomToolDialogs.tsx:49` [annen startverdi] — `const [candidates, setCandidates] = createSignal<Candidate[]>([]);`
- `ui/src/components/CustomToolDialogs.tsx:51` [annen startverdi] — `const [inputs, setInputs] = createSignal<number[]>([]);`
- `ui/src/components/CustomToolDialogs.tsx:52` [annen startverdi] — `const [library, setLibrary] = createSignal(false);`
- `ui/src/components/CustomToolDialogs.tsx:53` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/CustomToolDialogs.tsx:55` [annen startverdi] — `const [step, setStep] = createSignal(1);`
- `ui/src/components/CustomToolDialogs.tsx:285` [annen startverdi] — `const [editing, setEditing] = createSignal(false);`
- `ui/src/components/CustomToolDialogs.tsx:286` [startverdi fra props] — `const [name, setName] = createSignal(props.tool.name);`
- `ui/src/components/CustomToolDialogs.tsx:287` [startverdi fra props] — `const [help, setHelp] = createSignal(props.tool.help);`
- `ui/src/components/CustomToolDialogs.tsx:288` [startverdi fra props] — `const [icon, setIcon] = createSignal(props.tool.icon);`
- `ui/src/components/CustomToolDialogs.tsx:388` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/CustomToolDialogs.tsx:389` [annen startverdi] — `const [status, setStatus] = createSignal<string>();`
- `ui/src/components/ExamBanner.tsx:12` [annen startverdi] — `const [now, setNow] = createSignal(Date.now());`
- `ui/src/components/ExamBanner.tsx:20` [annen startverdi] — `const [warning, setWarning] = createSignal(false);`
- `ui/src/components/ExamDialogs.tsx:12` [annen startverdi] — `const [blockPaste, setBlockPaste] = createSignal(true);`
- `ui/src/components/ExamDialogs.tsx:75` [annen startverdi] — `const [saved, setSaved] = createSignal(false);`
- `ui/src/components/FileMenu.tsx:15` [annen startverdi] — `const [menu, setMenu] = createSignal<{ x: number; y: number; recent: RecentFile[] }>();`
- `ui/src/components/GraphicsView.tsx:48` [annen startverdi] — `const [size, setSize] = createSignal<Size>({ width: 0, height: 0 });`
- `ui/src/components/GraphicsView.tsx:67` [annen startverdi] — `const [cursor, setCursor] = createSignal<Vec2>();`
- `ui/src/components/GraphicsView.tsx:68` [annen startverdi] — `const [hover, setHover] = createSignal<PointItem>();`
- `ui/src/components/GraphicsView.tsx:69` [annen startverdi] — `const [selected, setSelected] = createSignal<number \| null>(null);`
- `ui/src/components/GraphicsView.tsx:71` [annen startverdi] — `const [summary, setSummary] = createSignal("");`
- `ui/src/components/MathKeyboard.tsx:94` [annen startverdi] — `const [tab, setTab] = createSignal<(typeof TABS)[number]>("123");`
- `ui/src/components/MathKeyboard.tsx:95` [annen startverdi] — `const [upper, setUpper] = createSignal(false);`
- `ui/src/components/ProbabilityChart.tsx:260` [annen startverdi] — `const [size, setSize] = createSignal({ width: 0, height: 0 });`
- `ui/src/components/ProbabilityChart.tsx:262` [annen startverdi] — `const [hover, setHover] = createSignal<number>();`
- `ui/src/components/ProbabilityDistribution.tsx:59` [annen startverdi] — `const [computed, setComputed] = createSignal<Computed>();`
- `ui/src/components/ProbabilityDistribution.tsx:61` [annen startverdi] — `const [solveError, setSolveError] = createSignal<string>();`
- `ui/src/components/ProbabilityDistribution.tsx:62` [annen startverdi] — `const [inexact, setInexact] = createSignal(false);`
- `ui/src/components/ProbabilityTests.tsx:62` [annen startverdi] — `const [shown, setShown] = createSignal<{ test: string; reply: TestReply }>();`
- `ui/src/components/ProtocolPanel.tsx:135` [annen startverdi] — `const [onlyBreakpoints, setOnlyBreakpoints] = createSignal(false);`
- `ui/src/components/ProtocolPanel.tsx:136` [annen startverdi] — `const [timer, setTimer] = createSignal<ReturnType<typeof setInterval>>();`
- `ui/src/components/ProtocolPanel.tsx:137` [annen startverdi] — `const [printing, setPrinting] = createSignal(false);`
- `ui/src/components/PythonConsole.tsx:42` [annen startverdi] — `const [following, setFollowing] = createSignal(true);`
- `ui/src/components/PythonConsole.tsx:43` [annen startverdi] — `const [missed, setMissed] = createSignal(false);`
- `ui/src/components/PythonFigure.tsx:334` [annen startverdi] — `const [how, setHow] = createSignal(false);`
- `ui/src/components/PythonFigureActions.tsx:26` [annen startverdi] — `const [copied, setCopied] = createSignal<"yes" \| "no" \| null>(null);`
- `ui/src/components/PythonFileMenu.tsx:27` [annen startverdi] — `const [open, setOpen] = createSignal(false);`
- `ui/src/components/PythonFileMenu.tsx:28` [annen startverdi] — `const [confirming, setConfirming] = createSignal(false);`
- `ui/src/components/PythonFileTabs.tsx:35` [annen startverdi] — `const [adding, setAdding] = createSignal(false);`
- `ui/src/components/PythonFileTabs.tsx:36` [annen startverdi] — `const [problem, setProblem] = createSignal<string \| null>(null);`
- `ui/src/components/PythonPanel.tsx:59` [annen startverdi] — `const [phase, setPhase] = createSignal<Phase>("preparing");`
- `ui/src/components/PythonPanel.tsx:60` [annen startverdi] — `const [queued, setQueued] = createSignal(false);`
- `ui/src/components/PythonPanel.tsx:61` [annen startverdi] — `const [loading, setLoading] = createSignal<string[] \| null>(null);`
- `ui/src/components/PythonPanel.tsx:63` [annen startverdi] — `const [packages, setPackages] = createSignal<string[]>([]);`
- `ui/src/components/PythonPanel.tsx:65` [annen startverdi] — `const [sending, setSending] = createSignal<{ n: number; data: FigureData } \| null>(null);`
- `ui/src/components/PythonPanel.tsx:66` [annen startverdi] — `const [elapsed, setElapsed] = createSignal(0);`
- `ui/src/components/PythonPanel.tsx:68` [annen startverdi] — `const [errorAt, setErrorAt] = createSignal<{ file: string; line: number; word: string \| null } \| null>(null);`
- `ui/src/components/PythonPanel.tsx:70` [annen startverdi] — `const [files, setFiles] = createSignal<UserFile[]>([]);`
- `ui/src/components/PythonPanel.tsx:72` [annen startverdi] — `const [active, setActive] = createSignal("");`
- `ui/src/components/PythonPanel.tsx:73` [annen startverdi] — `const [waitingFor, setWaitingFor] = createSignal<string \| null>(null);`
- `ui/src/components/PythonPanel.tsx:74` [annen startverdi] — `const [stale, setStale] = createSignal(false);`
- `ui/src/components/PythonPanel.tsx:75` [annen startverdi] — `const [ranOnce, setRanOnce] = createSignal(false);`
- `ui/src/components/PythonPanel.tsx:79` [annen startverdi] — `const [loaded, setLoaded] = createSignal(false);`
- `ui/src/components/PythonPanel.tsx:80` [annen startverdi] — `const [saved, setSaved] = createSignal(false);`
- `ui/src/components/PythonPanel.tsx:82` [annen startverdi] — `const [rejected, setRejected] = createSignal(false);`
- `ui/src/components/PythonPanel.tsx:84` [annen startverdi] — `const [position, setPosition] = createSignal({ line: 1, column: 1 });`
- `ui/src/components/PythonPanel.tsx:85` [annen startverdi] — `const [editorFocused, setEditorFocused] = createSignal(false);`
- `ui/src/components/PythonPanel.tsx:87` [annen startverdi] — `const [full, setFull] = createSignal(false);`
- `ui/src/components/PythonPanel.tsx:89` [annen startverdi] — `const [finishedIn, setFinishedIn] = createSignal(0);`
- `ui/src/components/PythonPanel.tsx:90` [annen startverdi] — `const [stoppedAt, setStoppedAt] = createSignal<number \| null>(null);`
- `ui/src/components/PythonPanel.tsx:92` [annen startverdi] — `const [runs, setRuns] = createSignal(0);`
- `ui/src/components/PythonSendDialog.tsx:34` [annen startverdi] — `const [chosen, setChosen] = createSignal(series().map(() => true));`
- `ui/src/components/PythonSendDialog.tsx:35` [annen startverdi] — `const [useView, setUseView] = createSignal(props.data.view !== null);`
- `ui/src/components/PythonSendDialog.tsx:36` [annen startverdi] — `const [problem, setProblem] = createSignal<string \| null>(null);`
- `ui/src/components/PythonSendDialog.tsx:37` [annen startverdi] — `const [busy, setBusy] = createSignal(false);`
- `ui/src/components/PythonTurtle.tsx:32` [annen startverdi] — `const [done, setDone] = createSignal(false);`
- `ui/src/components/PythonTurtle.tsx:33` [annen startverdi] — `const [label, setLabel] = createSignal(t("python.turtle.drawingNow", { n: props.n }));`
- `ui/src/components/PythonViewMenu.tsx:66` [annen startverdi] — `const [open, setOpen] = createSignal(false);`
- `ui/src/components/RecoveryDialog.tsx:11` [annen startverdi] — `const [name, setName] = createSignal<string>();`
- `ui/src/components/RenameDialog.tsx:12` [annen startverdi] — `const [name, setName] = createSignal(before);`
- `ui/src/components/RenameDialog.tsx:13` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/SettingsExport.tsx:17` [annen startverdi] — `const [view, setView] = createSignal<Source>(only3d ? "graphics3d" : "graphics");`
- `ui/src/components/SettingsExport.tsx:18` [annen startverdi] — `const [scale, setScale] = createSignal(2);`
- `ui/src/components/SettingsExport.tsx:19` [annen startverdi] — `const [transparent, setTransparent] = createSignal(false);`
- `ui/src/components/SettingsExport.tsx:20` [annen startverdi] — `const [status, setStatus] = createSignal<string>();`
- `ui/src/components/SettingsExport.tsx:21` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/SettingsPreferences.tsx:120` [annen startverdi] — `const [tab, setTab] = createSignal<TabId>("general");`
- `ui/src/components/SettingsPreferences.tsx:121` [annen startverdi] — `const [chosenPatterns, setChosenPatterns] = createSignal(patterns());`
- `ui/src/components/SettingsPreferences.tsx:122` [annen startverdi] — `const [chosenFont, setChosenFont] = createSignal(fontSize());`
- `ui/src/components/SettingsPreferences.tsx:123` [annen startverdi] — `const [view, setView] = createSignal<ViewId>("graphics");`
- `ui/src/components/SettingsPreferences.tsx:124` [annen startverdi] — `const [asDefault, setAsDefault] = createSignal(false);`
- `ui/src/components/SettingsPreferences.tsx:128` [annen startverdi] — `const [hidden, setHidden] = createSignal<string[]>(app?.hiddenApps ?? []);`
- `ui/src/components/SettingsPreferences.tsx:129` [annen startverdi] — `const [dyslexia, setDyslexia] = createSignal(app?.dyslexia ?? false);`
- `ui/src/components/SettingsPreferences.tsx:130` [annen startverdi] — `const [largeScreen, setLargeScreen] = createSignal(app?.largeScreen ?? false);`
- `ui/src/components/SettingsPreferences.tsx:131` [annen startverdi] — `const [figures, setFigures] = createSignal<PythonFigures>(app?.pythonFigures ?? "asPython");`
- `ui/src/components/SettingsPreferences.tsx:142` [annen startverdi] — `const [rounding, setRounding] = createSignal(standard() ? "standard" : draft.rounding.mode);`
- `ui/src/components/SettingsProperties.tsx:35` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/SettingsProperties.tsx:37` [annen startverdi] — `const [range, setRange] = createSignal<{ min: number; max: number; step: number }>();`
- `ui/src/components/SettingsTabs.tsx:13` [startverdi fra props] — `const [current, setCurrent] = createSignal(props.tabs[0].id);`
- `ui/src/components/sheetEditing.ts:18` [annen startverdi] — `const [editing, setEditing] = createSignal<Editing>();`
- `ui/src/components/SheetPanel.tsx:59` [annen startverdi] — `const [menu, setMenu] = createSignal<{ x: number; y: number }>();`
- `ui/src/components/SheetPanel.tsx:60` [annen startverdi] — `const [address, setAddress] = createSignal<string>();`
- `ui/src/components/sheetPointer.ts:35` [annen startverdi] — `const [fillTo, setFillTo] = createSignal<Selection>();`
- `ui/src/components/SheetStatsDialog.tsx:174` [startverdi fra props] — `const [mode, setMode] = createSignal(props.request.mode);`
- `ui/src/components/SheetStatsDialog.tsx:175` [annen startverdi] — `const [model, setModel] = createSignal<Model>("linear");`
- `ui/src/components/SheetStatsDialog.tsx:176` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/SheetStatsDialog.tsx:198` [annen startverdi] — `const [part, setPart] = createSignal(`
- `ui/src/components/sheetViewport.ts:49` [annen startverdi] — `const [view, setView] = createSignal<SheetView>({ cells: [], usedRows: 0, usedCols: 0, widths: [] });`
- `ui/src/components/sheetViewport.ts:50` [annen startverdi] — `const [scroll, setScroll] = createSignal({ ...scrollMemory });`
- `ui/src/components/sheetViewport.ts:51` [annen startverdi] — `const [size, setSize] = createSignal({ width: 600, height: 400 });`
- `ui/src/components/sheetViewport.ts:53` [annen startverdi] — `const [resizing, setResizing] = createSignal<{ col: number; width: number }>();`
- `ui/src/components/sheetViewport.ts:106` [annen startverdi] — `const [loaded, setLoaded] = createSignal<number[]>();`
- `ui/src/components/sheetViewport.ts:129` [annen startverdi] — `const [known, setKnown] = createSignal({ name: "", input: "" });`
- `ui/src/components/SliderControl.tsx:18` [annen startverdi] — `const [editing, setEditing] = createSignal(false);`
- `ui/src/components/SpaceView.tsx:44` [annen startverdi] — `const [ready, setReady] = createSignal(false);`
- `ui/src/components/SpaceView.tsx:45` [annen startverdi] — `const [size, setSize] = createSignal({ width: 0, height: 0 });`
- `ui/src/components/SpaceView.tsx:46` [annen startverdi] — `const [content, setContent] = createSignal<{ scene: Scene; quality: Quality; revision: number }>();`
- `ui/src/components/SpaceView.tsx:48` [annen startverdi] — `const [selected, setSelected] = createSignal<number \| null>(null);`
- `ui/src/components/SpaceView.tsx:49` [annen startverdi] — `const [hover, setHover] = createSignal<Hit>();`
- `ui/src/components/SpaceView.tsx:50` [annen startverdi] — `const [spinning, setSpinning] = createSignal(false);`
- `ui/src/components/SpaceView.tsx:52` [annen startverdi] — `const [summary, setSummary] = createSignal("");`
- `ui/src/components/SpaceView.tsx:55` [annen startverdi] — `const [clicks, setClicks] = createSignal(0);`
- `ui/src/components/SuggestionChips.tsx:14` [annen startverdi] — `const [fitting, setFitting] = createSignal(Infinity);`
- `ui/src/components/SuggestionChips.tsx:15` [annen startverdi] — `const [menu, setMenu] = createSignal<{ x: number; y: number }>();`
- `ui/src/components/TablePanel.tsx:37` [annen startverdi] — `const [loaded, setFunctions] = createSignal<FunctionColumn[] \| undefined>(undefined, {`
- `ui/src/components/TablePanel.tsx:42` [annen startverdi] — `const [table, setTable] = createSignal<Table>();`
- `ui/src/components/TablePanel.tsx:188` [annen startverdi] — `const [lists, setLists] = createSignal<ManualTable[]>([]);`
- `ui/src/components/TablePanel.tsx:189` [annen startverdi] — `const [rows, setRows] = createSignal<Point[]>([["", ""]]);`
- `ui/src/components/Toasts.tsx:17` [annen startverdi] — `const [held, setHeld] = createSignal(false);`
- `ui/src/components/ToolColumn.tsx:27` [annen startverdi] — `const [menu, setMenu] = createSignal<{ core: CoreTool; x: number; y: number }>();`
- `ui/src/components/ToolColumn.tsx:29` [annen startverdi] — `const [rover, setRover] = createSignal<string>();`
- `ui/src/components/ToolValueDialog.tsx:24` [annen startverdi] — `const [text, setText] = createSignal(initial);`
- `ui/src/components/ToolValueDialog.tsx:25` [annen startverdi] — `const [problem, setProblem] = createSignal<string>();`
- `ui/src/components/ViewCorner.tsx:20` [annen startverdi] — `const [axesMenu, setAxesMenu] = createSignal<{ x: number; y: number }>();`
- `ui/src/components/ViewMenu.tsx:112` [annen startverdi] — `const [open, setOpen] = createSignal(false);`
- `ui/src/components/Workspace.tsx:150` [annen startverdi] — `const [room, setRoom] = createSignal(0);`
- `ui/src/documentScope.ts:46` [annen startverdi] — `const [epoch, setEpoch] = createSignal(1);`
- `ui/src/documentScope.ts:50` [annen startverdi] — `const [surfaces, setSurfaces] = createSignal(1);`
- `ui/src/exam.ts:13` [annen startverdi] — `export const [exam, setExam] = createSignal<ExamStatus>({`
- `ui/src/exam.ts:33` [annen startverdi] — `export const [summary, setSummary] = createSignal<ExamSummary>();`
- `ui/src/files.ts:17` [annen startverdi] — `export const [waiting, setWaiting] = createSignal<() => Promise<void>>();`
- `ui/src/geometryTools.ts:41` [annen startverdi] — `export const [allToolsOpen, setAllToolsOpen] = createSignal(false);`
- `ui/src/graphics/content.ts:16` [annen startverdi] — `const [preview, setPreview] = createSignal<DrawList>(NOTHING);`
- `ui/src/graphics/content.ts:53` [annen startverdi] — `const [list, setList] = createSignal<GraphicsFrame>({ items: [], pointerDecimals: 2 });`
- `ui/src/help.ts:34` [annen startverdi] — `export const [helpRequest, setHelpRequest] = createSignal<HelpRequest>();`
- `ui/src/keyboard.ts:5` [annen startverdi] — `export const [keyboardOpen, setKeyboardOpen] = createSignal(false);`
- `ui/src/layout.ts:88` [annen startverdi] — `export const [app, setAppSignal] = createSignal<AppId>(DEFAULT_APP);`
- `ui/src/layout.ts:89` [annen startverdi] — `export const [tool, setTool] = createSignal("move");`
- `ui/src/layout.ts:92` [annen startverdi] — `const [hiddenGraphics, setHiddenGraphics] = createSignal<Partial<Record<AppId, boolean>>>({});`
- `ui/src/layout.ts:94` [annen startverdi] — `export const [drill, setDrill] = createSignal<Drill>();`
- `ui/src/layout.ts:118` [annen startverdi] — `const [custom, setCustom] = createSignal<Partial<Record<AppId, number>>>({});`
- `ui/src/layout.ts:120` [annen startverdi] — `const [protocolWidth, setProtocolWidth] = createSignal(PROTOCOL_WIDTH);`
- `ui/src/prefs.ts:32` [annen startverdi] — `export const [docSettings, setDocSettings] = createSignal<DocSettings>({`
- `ui/src/prefs.ts:40` [annen startverdi] — `export const [appSettings, setAppSettings] = createSignal<AppSettings>();`
- `ui/src/prefs.ts:41` [annen startverdi] — `export const [fontSize, setFontSizeSignal] = createSignal(BASE_FONT);`
- `ui/src/probability.ts:66` [annen startverdi] — `export const [settings, setSettings] = createSignal<Settings>();`
- `ui/src/probability.ts:68` [annen startverdi] — `export const [section, setSection] = createSignal<"distributions" \| "tests">("distributions");`
- `ui/src/probability.ts:69` [annen startverdi] — `export const [view, setView] = createSignal<"chart" \| "table">("chart");`
- `ui/src/python/announcer.ts:19` [annen startverdi] — `const [polite, setPolite] = createSignal("");`
- `ui/src/python/announcer.ts:20` [annen startverdi] — `const [alert, setAlert] = createSignal("");`
- `ui/src/python/consoleModel.ts:45` [annen startverdi] — `const [chunks, setChunks] = createSignal<Chunk[]>([]);`
- `ui/src/selection.ts:6` [annen startverdi] — `export const [marked, setMarked] = createSignal<ReadonlySet<number>>(new Set<number>());`
- `ui/src/selection.ts:27` [annen startverdi] — `export const [propertiesFor, setPropertiesFor] = createSignal<number[]>();`
- `ui/src/selection.ts:37` [annen startverdi] — `export const [renaming, setRenaming] = createSignal<number>();`
- `ui/src/sheet.ts:91` [annen startverdi] — `export const [selection, setSelection] = createSignal<Selection>({ active: A1, end: A1 });`
- `ui/src/sheet.ts:103` [annen startverdi] — `export const [statsRequest, setStatsRequest] = createSignal<StatsRequest>();`
- `ui/src/sheet.ts:106` [annen startverdi] — `export const [commaRange, setCommaRange] = createSignal<string>();`
- `ui/src/space/orbit.ts:6` [annen startverdi] — `export const [orbit, setOrbit] = createSignal<Orbit>(HOME);`
- `ui/src/space/orbit.ts:8` [annen startverdi] — `export const [spaceSize, setSpaceSize] = createSignal<{ width: number; height: number }>();`
- `ui/src/state.ts:21` [annen startverdi] — `const [objects, setObjects] = createSignal<ObjectDto[]>([]);`
- `ui/src/state.ts:22` [annen startverdi] — `const [casRows, setCasRows] = createSignal<CasRow[]>([]);`
- `ui/src/state.ts:23` [annen startverdi] — `const [documentState, setDocumentState] = createSignal<DocumentState>({`
- `ui/src/state.ts:36` [annen startverdi] — `const [revision, setRevision] = createSignal(0);`
- `ui/src/state.ts:50` [annen startverdi] — `const [shelves, setShelves] = createSignal<Shelves>({`
- `ui/src/state.ts:68` [annen startverdi] — `const [calm, setCalm] = createSignal(0);`
- `ui/src/state.ts:171` [annen startverdi] — `const [playing, setPlaying] = createSignal<ReadonlySet<number>>(new Set<number>());`
- `ui/src/tableApi.ts:21` [annen startverdi] — `export const [tableMode, setTableMode] = createSignal<"functions" \| "points">("functions");`
- `ui/src/tableApi.ts:23` [annen startverdi] — `export const [leftOut, setLeftOut] = createSignal<ReadonlySet<number>>(new Set<number>());`
- `ui/src/tableApi.ts:24` [annen startverdi] — `export const [tableInterval, setTableInterval] = createSignal({ start: "-5", end: "5", step: "1" });`
- `ui/src/tableApi.ts:26` [annen startverdi] — `export const [manualId, setManualId] = createSignal<number \| null>(null);`
- `ui/src/theme.ts:7` [annen startverdi] — `const [systemDark, setSystemDark] = createSignal(dark.matches);`
- `ui/src/toast.ts:22` [annen startverdi] — `const [notices, setNotices] = createSignal<Wording[]>([]);`
- `ui/src/toast.ts:31` [annen startverdi] — `export const [toast, setToast] = createSignal<Toast>();`
- `ui/src/tools.ts:15` [annen startverdi] — `export const [picked, setPicked] = createSignal<number[]>([]);`
- `ui/src/tools.ts:17` [annen startverdi] — `export const [pickCount, setPickCount] = createSignal(0);`
- `ui/src/tools.ts:19` [annen startverdi] — `export const [pickedNames, setPickedNames] = createSignal<string[]>([]);`
- `ui/src/tools.ts:20` [annen startverdi] — `export const [pickNext, setPickNext] = createSignal<NextPick>();`
- `ui/src/tools.ts:22` [annen startverdi] — `export const [asked, setAsked] = createSignal<ValueQuestion>();`
- `ui/src/viewstate.ts:11` [annen startverdi] — `graphics: createSignal<Camera>(HOME),`
- `ui/src/viewstate.ts:12` [annen startverdi] — `graphics2: createSignal<Camera>(HOME),`
- `ui/src/viewstate.ts:17` [annen startverdi] — `graphics: createSignal<Size>(),`
- `ui/src/viewstate.ts:18` [annen startverdi] — `graphics2: createSignal<Size>(),`
- `ui/src/viewstate.ts:22` [annen startverdi] — `export const [pending, setPending] = createSignal<Partial<Record<ViewId, Bounds>>>({});`
- `ui/src/viewstate.ts:41` [annen startverdi] — `export const [fitRequests, setFitRequests] = createSignal<Partial<Record<ViewId, Waiting>>>({});`
- `ui/src/wording.ts:11` [annen startverdi] — `const [held, setHeld] = createSignal<{ say: Wording }>();`

### lazy (3)

- `ui/src/components/SettingsDialogs.tsx:14` — `const AboutDialog = lazy(() => import("./AboutDialog"));`
- `ui/src/components/Workspace.tsx:35` — `const SpaceView = lazy(() => import("./SpaceView"));`
- `ui/src/components/Workspace.tsx:37` — `const PythonPanel = lazy(() => import("./PythonPanel"));`

### JSX <Index> (13)

- `ui/src/components/CasLog.tsx:14` — `<Index each={casRows()}>{(slot, index) => <CasRow ctx={props.ctx} slot={slot} index={index} />}</Index>`
- `ui/src/components/CasNextSteps.tsx:22` — `<Index each={props.figure ? [] : PRIMARY}>`
- `ui/src/components/ProbabilityDistribution.tsx:289` — `<Index each={params()}>`
- `ui/src/components/ResultLines.tsx:28` — `<Index each={props.lines}>`
- `ui/src/components/SheetGrid.tsx:41` — `<Index each={view.colList()}>`
- `ui/src/components/SheetGrid.tsx:73` — `<Index each={view.rowList()}>`
- `ui/src/components/SheetGrid.tsx:112` — `<Index each={view.rowList()}>`
- `ui/src/components/SheetGrid.tsx:118` — `<Index each={view.colList()}>`
- `ui/src/components/TablePanel.tsx:150` — `<Index each={data().columns}>`
- `ui/src/components/TablePanel.tsx:160` — `<Index each={data().rows}>`
- `ui/src/components/TablePanel.tsx:164` — `<Index each={row().values}>{(value) => <td>{value()}</td>}</Index>`
- `ui/src/components/TablePanel.tsx:300` — `<Index each={rows()}>`
- `ui/src/components/TablePanel.tsx:303` — `<Index each={point()}>`

### classList= (32)

- `ui/src/App.tsx:143` — `<div class="app" classList={{ examining: examActive() }}>`
- `ui/src/components/A11yNavigator.tsx:210` — `classList={{ open: open() }}`
- `ui/src/components/AllTools.tsx:76` — `classList={{ "fra-hode": props.fromHeader }}`
- `ui/src/components/AxisNames.tsx:62` — `<div class="axis-names" classList={{ clickable: tool() === "move" }}>`
- `ui/src/components/AxisNames.tsx:83` — `<div class="axis-name" classList={{ editing: editing() === axis }} data-axis={axis} style={style()}>`
- `ui/src/components/CalculatorPanel.tsx:289` — `classList={{ [tast.look ?? ""]: tast.look !== undefined }}`
- `ui/src/components/CalculatorPanel.tsx:334` — `<div class="panel-body kalk" classList={{ "med-tall": numberKeys() }}>`
- `ui/src/components/CasRow.tsx:47` — `classList={{`
- `ui/src/components/CasRow.tsx:76` — `classList={{ vist: slot().shown }}`
- `ui/src/components/CasRow.tsx:183` — `<span class="cas-tag" classList={{ definisjon: !!slot().defines }}>`
- `ui/src/components/CasRow.tsx:197` — `classList={{ definisjon: found().reading === "definition" }}`
- `ui/src/components/CommandHelpDialog.tsx:119` — `<div class="help-search" classList={{ "uten-kategori": !!python }}>`
- `ui/src/components/ContextMenu.tsx:103` — `classList={{ "to-linjer": item.detail !== undefined && item.checked !== undefined }}`
- `ui/src/components/CustomToolDialogs.tsx:133` — `<li aria-current={step() === at() + 1 ? "step" : undefined} classList={{ ferdig: step() > at() + 1 }}>`
- `ui/src/components/GraphicsView.tsx:178` — `<div class="graphics" classList={{ "med-kolonne": columned() }}>`
- `ui/src/components/Komponist.tsx:47` — `<div class="inntasting" classList={{ "er-feil": props.invalid }}>`
- `ui/src/components/MathKeyboard.tsx:121` — `classList={{ dokket: props.docked }}`
- `ui/src/components/MathKeyboard.tsx:170` — `classList={{ wide: key.wide, action: key.run !== undefined }}`
- `ui/src/components/Panelhode.tsx:14` — `<div class="panelhode" classList={{ "med-tilbake": props.back !== undefined }}>`
- `ui/src/components/ProbabilityDistribution.tsx:493` — `<div class="probability-display" classList={{ stale: stale() }}>`
- `ui/src/components/ProbabilityTable.tsx:26` — `<tr classList={{ selected: bar.selected, "er-valgt": bar.selected }} data-x={bar.x}>`
- `ui/src/components/ProbabilityTests.tsx:125` — `<label class="probability-field" classList={{ wide: item.area }}>`
- `ui/src/components/ProtocolPanel.tsx:46` — `classList={{ current: step.nr === props.current, later: step.nr > props.current }}`
- `ui/src/components/PythonConsole.tsx:216` — `classList={{ "python-to-answer": props.waitingFor !== null }}`
- `ui/src/components/PythonRunStrip.tsx:60` — `classList={{ primar: !props.canStop, kant: props.canStop, "python-stop": props.canStop }}`
- `ui/src/components/SheetGrid.tsx:46` — `classList={{ selected: col() >= view.area().left && col() <= view.area().right }}`
- `ui/src/components/SheetGrid.tsx:79` — `classList={{ selected: row() >= view.area().top && row() <= view.area().bottom }}`
- `ui/src/components/SheetGrid.tsx:134` — `classList={{`
- `ui/src/components/SheetGrid.tsx:163` — `classList={{ editing: visibleEditor() }}`
- `ui/src/components/Toasts.tsx:51` — `classList={{ "error-toast": shown().kind === "error" }}`
- `ui/src/components/ToolGuide.tsx:33` — `<div class="tool-guide" classList={{ idle: !active() }}>`
- `ui/src/components/Workspace.tsx:163` — `classList={{ "panel-fast": fixed(panel) !== undefined }}`

### createStore (3)

- `ui/src/components/SettingsPreferences.tsx:112` — `const [draft, setDraft] = createStore<DocSettings>(structuredClone(unwrap(docSettings())));`
- `ui/src/components/SettingsPreferences.tsx:132` — `const [python, setPython] = createStore<Partial<PythonSettings>>({`
- `ui/src/components/SettingsProperties.tsx:33` — `const [values, setValues] = createStore<ObjectProps>({ ...first });`

### setStore (14)

- `ui/src/components/SettingsPreferences.tsx:146` [setDraft: sti-argumenter] — `setDraft(view(), key as "ratio", value as number);`
- `ui/src/components/SettingsPreferences.tsx:219` [setDraft: sti-argumenter] — `if (v === "decimals") setDraft("rounding", { mode: v, digits: 2 });`
- `ui/src/components/SettingsPreferences.tsx:220` [setDraft: sti-argumenter] — `if (v === "significantFigures") setDraft("rounding", { mode: v, digits: 3 });`
- `ui/src/components/SettingsPreferences.tsx:235` [setDraft: sti-argumenter] — `if (Number.isInteger(value)) setDraft("rounding", "digits", value);`
- `ui/src/components/SettingsPreferences.tsx:244` [setDraft: sti-argumenter] — `onChange={(v) => setDraft("answerForm", v)}`
- `ui/src/components/SettingsPreferences.tsx:250` [setDraft: sti-argumenter] — `onChange={(v) => setDraft("angleUnit", v)}`
- `ui/src/components/SettingsPreferences.tsx:257` [setDraft: sti-argumenter] — `onChange={(v) => setDraft("labeling", v)}`
- `ui/src/components/SettingsPreferences.tsx:338` [setPython: sti-argumenter] — `onChange={(wrap) => setPython("wrap", wrap)}`
- `ui/src/components/SettingsPreferences.tsx:343` [setPython: sti-argumenter] — `onChange={(on) => setPython("liveCheck", on)}`
- `ui/src/components/SettingsPreferences.tsx:349` [setPython: sti-argumenter] — `onChange={(on) => setPython("completion", on)}`
- `ui/src/components/SettingsPreferences.tsx:355` [setPython: sti-argumenter] — `onChange={(on) => setPython("completionKeywords", on)}`
- `ui/src/components/SettingsPreferences.tsx:363` [setPython: sti-argumenter] — `onChange={(v) => setPython("layout", v)}`
- `ui/src/components/SettingsPreferences.tsx:370` [setPython: sti-argumenter] — `onChange={(v) => setPython("verbosity", v)}`
- `ui/src/components/SettingsProperties.tsx:84` [setValues: sti-argumenter] — `setValues(key, value as never);`

### unwrap (4)

- `ui/src/components/SettingsPreferences.tsx:112` — `const [draft, setDraft] = createStore<DocSettings>(structuredClone(unwrap(docSettings())));`
- `ui/src/components/SettingsPreferences.tsx:149` — `const next = structuredClone(unwrap(draft));`
- `ui/src/components/SettingsPreferences.tsx:159` — `const docChanged = stable(next) !== stable(unwrap(docSettings()));`
- `ui/src/components/SettingsProperties.tsx:49` — `for (const key of sent) patch[key] = unwrap(values)[key];`

### JSX <Portal> (1)

- `ui/src/components/ProtocolPanel.tsx:99` — `<Portal mount={document.querySelector(".app") ?? document.body} ref={(e) => (e.className = "print-view")}>`

### render (1)

- `ui/src/index.tsx:14` — `render(() => <App />, document.getElementById("root")!);`

### from (0)

_ingen_

## Eksporterte setter-funksjoner (state.ts, selection.ts, prefs.ts, CasController.ts)

Setter = eksportert signal-/store-setter, eller eksportert funksjon som kaller en setter (direkte, eller via en annen setter i listen). Kallsteder: direkte kall i definisjonsfilen og kall av importert navn i andre filer (importkilde sjekket). Kall via ikke-eksporterte hjelpere er ikke sporet.

| Eksport | Fil:linje | Hvorfor | Kall (antall, filer) |
|---|---|---|---|
| `setFontSize` | `ui/src/prefs.ts:52` | kaller setFontSizeSignal | 3 (3 filer): `ui/src/components/SettingsPreferences.tsx`, `ui/src/components/ViewMenu.tsx`, `ui/src/prefs.ts` |
| `loadView` | `ui/src/prefs.ts:74` | kaller setDocSettings | 5 (4 filer): `ui/src/components/PythonSendDialog.tsx`, `ui/src/components/RecoveryDialog.tsx`, `ui/src/files.ts`, `ui/src/prefs.ts` |
| `flushView` | `ui/src/prefs.ts:104` | kaller loadView | 3 (3 filer): `ui/src/components/PythonSendDialog.tsx`, `ui/src/files.ts`, `ui/src/prefs.ts` |
| `applySettings` | `ui/src/prefs.ts:142` | kaller setDocSettings | 6 (5 filer): `ui/src/components/AxisNames.tsx`, `ui/src/components/SettingsPreferences.tsx`, `ui/src/components/ViewCorner.tsx`, `ui/src/dataView.ts`, `ui/src/prefs.ts` |
| `setDegrees` | `ui/src/prefs.ts:155` | kaller applySettings | 3 (2 filer): `ui/src/components/AngleBadge.tsx`, `ui/src/components/CalculatorPanel.tsx` |
| `saveAppSettings` | `ui/src/prefs.ts:162` | kaller setAppSettings, setDocSettings | 4 (3 filer): `ui/src/components/SettingsPreferences.tsx`, `ui/src/components/ViewMenu.tsx`, `ui/src/prefs.ts` |
| `startPreferences` | `ui/src/prefs.ts:191` | kaller setAppSettings, saveAppSettings, setFontSize, loadView | 1 (1 filer): `ui/src/App.tsx` |
| `toggleMark` | `ui/src/selection.ts:19` | kaller setMarked | 3 (3 filer): `ui/src/components/CasRow.tsx`, `ui/src/components/CasRowExtras.tsx`, `ui/src/graphics/pointer.ts` |
| `clearMarks` | `ui/src/selection.ts:25` | kaller setMarked | 3 (3 filer): `ui/src/components/CasRow.tsx`, `ui/src/graphics/pointer.ts`, `ui/src/selection.ts` |
| `openProperties` | `ui/src/selection.ts:30` | kaller setPropertiesFor | 5 (4 filer): `ui/src/components/A11yNavigator.tsx`, `ui/src/components/CasRowExtras.tsx`, `ui/src/graphics/keys.ts`, `ui/src/graphics/pointer.ts` |
| `closeProperties` | `ui/src/selection.ts:34` | kaller setPropertiesFor | 0 (0 filer): _ingen_ |
| `showShelves` | `ui/src/state.ts:60` | kaller setShelves | 1 (1 filer): `ui/src/customTools.ts` |

### Kallsteder per setter

#### `setFontSize` — `ui/src/prefs.ts:52`

- `ui/src/components/SettingsPreferences.tsx:161` — `if (size !== fontSize()) setFontSize(size);`
- `ui/src/components/ViewMenu.tsx:150` — `setFontSize(step);`
- `ui/src/prefs.ts:199` — `if (found.fontSize) setFontSize(found.fontSize);`

#### `loadView` — `ui/src/prefs.ts:74`

- `ui/src/components/PythonSendDialog.tsx:78` — `await loadView();`
- `ui/src/components/RecoveryDialog.tsx:27` — `await loadView();`
- `ui/src/files.ts:53` — `await loadView();`
- `ui/src/prefs.ts:117` — `if (!ack.accepted && generation === sent) await loadView();`
- `ui/src/prefs.ts:212` — `await loadView();`

#### `flushView` — `ui/src/prefs.ts:104`

- `ui/src/components/PythonSendDialog.tsx:70` — `await flushView();`
- `ui/src/files.ts:23` — `await flushView();`
- `ui/src/prefs.ts:128` — `timer = setTimeout(() => void flushView(), 200);`

#### `applySettings` — `ui/src/prefs.ts:142`

- `ui/src/components/AxisNames.tsx:43` — `await applySettings({ ...settings, [props.view]: { ...settings[props.view], [key]: text } }).catch(fail);`
- `ui/src/components/SettingsPreferences.tsx:172` — `if (docChanged) await applySettings(next);`
- `ui/src/components/ViewCorner.tsx:25` — `void applySettings({`
- `ui/src/dataView.ts:47` — `await applySettings({ ...settings, graphics });`
- `ui/src/dataView.ts:69` — `await applySettings({ ...docSettings(), graphics: settings.graphics }).catch(fail);`
- `ui/src/prefs.ts:159` — `await applySettings({ ...docSettings(), angleUnit: on ? "degrees" : radianChoice });`

#### `setDegrees` — `ui/src/prefs.ts:155`

- `ui/src/components/AngleBadge.tsx:18` — `onClick={() => void setDegrees(false).catch(fail)}`
- `ui/src/components/CalculatorPanel.tsx:337` — `{choice("calc.radians", !inDegrees(), () => void setDegrees(false).catch(fail))}`
- `ui/src/components/CalculatorPanel.tsx:338` — `{choice("calc.degrees", inDegrees(), () => void setDegrees(true).catch(fail))}`

#### `saveAppSettings` — `ui/src/prefs.ts:162`

- `ui/src/components/SettingsPreferences.tsx:163` — `await saveAppSettings({`
- `ui/src/components/ViewMenu.tsx:147` — `void saveAppSettings(change).catch(fail);`
- `ui/src/prefs.ts:197` — `else if (language() !== "nb") await saveAppSettings({ language: language() });`
- `ui/src/prefs.ts:207` — `([language, theme]) => void saveAppSettings({ language, theme }).catch(fail),`

#### `startPreferences` — `ui/src/prefs.ts:191`

- `ui/src/App.tsx:139` — `void refreshExam().then(() => (void offerPendingLog(), startPreferences()));`

#### `toggleMark` — `ui/src/selection.ts:19`

- `ui/src/components/CasRow.tsx:40` — `toggleMark(found.id);`
- `ui/src/components/CasRowExtras.tsx:229` — `toggleMark(object.id);`
- `ui/src/graphics/pointer.ts:104` — `toggleMark(id);`

#### `clearMarks` — `ui/src/selection.ts:25`

- `ui/src/components/CasRow.tsx:41` — `} else if (!(event.target as Element).closest(".cas-side, .nestesteg")) clearMarks();`
- `ui/src/graphics/pointer.ts:148` — `if (!found) clearMarks();`
- `ui/src/selection.ts:40` — `clearMarks();`

#### `openProperties` — `ui/src/selection.ts:30`

- `ui/src/components/A11yNavigator.tsx:154` — `openProperties(object);`
- `ui/src/components/CasRowExtras.tsx:112` — `onClick={() => openProperties(found().id)}`
- `ui/src/components/CasRowExtras.tsx:213` — `{ label: t("row.settings"), run: () => openProperties(object.id) },`
- `ui/src/graphics/keys.ts:43` — `if (chosen !== null) openProperties(chosen);`
- `ui/src/graphics/pointer.ts:229` — `if (id != null) openProperties(id);`

#### `closeProperties` — `ui/src/selection.ts:34`

_ingen kall funnet_

#### `showShelves` — `ui/src/state.ts:60`

- `ui/src/customTools.ts:86` — `showShelves(next);`

Setter i disse filene som ikke er eksportert (kan kalles internt): `setAllDrafts`, `setDocSettings`, `setAppSettings`, `setFontSizeSignal`, `setMarked`, `setPropertiesFor`, `setRenaming`, `setObjects`, `setCasRows`, `setDocumentState`, `setRevision`, `setShelves`, `setCalm`, `setPlaying`
