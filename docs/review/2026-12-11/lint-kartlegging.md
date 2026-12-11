# Lint etter Solid 2, TS 7 og Rust 1.100 (2026-12-11)

Kartlegging uten kodeendring, bestilt av brukeren. Målet er lint-regler som håndhever de nye mønstrene. Tall er målt med
verktøyene i scratchpad (eslint-plugin-solid 0.20.1, oxlint 1.97 + oxlint-tsgolint 7.0, Biome 2.6.10, clippy 0.1.100)
mot `main` 042128a9. Merking: **[målt]** kjørt, **[kode]** lest i koden, **[docs]** fra dokumentasjon,
**[forslag]** agentens.

## Valg

- **Brukerens valg 2026-12-11:** oxlint med `eslint-plugin-solid` v2 som JS-plugin og typebevisste regler
  (tsgolint, bygd på TS 7), Biome er bare formatter. MSRV heves til 1.100. Trinn 1 (oppsett og regler som er rene
  i dag) bygges nå; trinn 2 (opprydding) venter til ytelsesbølgen er flettet.
- Hvorfor oxlint og ikke ESLint [målt]: samme Solid-treff (115 = 115), 0,35 s mot 0,77 s, og typebevisste regler
  virker rett på `tsconfig.json`. typescript-eslint trenger TS sitt JS-API, som TS 7 ikke har.

## Nytt som gjør gamle mønstre utdatert

- **Solid 2** [docs: `ui/node_modules/solid-js/CHEATSHEET.md`, `diagnostics.json`]: `createEffect(compute, apply)`;
  skriving i memo, compute eller komponentkropp kaster i dev; `onSettled` returnerer oppryddingen; klasser som
  objekt eller liste; hendelseshåndterere bindes én gang; memo kan returnere Promise under `<Loading>`/`<Errored>`.
  `createDeferred` med `loadingValue` er riktig 2.0-form for widgets som viser forrige svar, ikke en 1.x-rest.
  Ikke bruk `untrack` for å stille `STRICT_READ_UNTRACKED` (gjelder forslaget i S11 a).
- **TS 6/7** [målt]: `strict`, `esModuleInterop` og `types: []` er standard; `baseUrl`, `node10`, ES5 er fjernet;
  `DOM.Iterable` er tom; ES2025-lib gir Set-metoder og Iterator-hjelpere. Ingen opsjon i `ui/tsconfig.json` er
  fjernet.
- **Rust 1.85–1.100** [docs: RELEASES.md]: let chains, `#[expect(reason)]`, `is_none_or`, `midpoint`,
  `is_multiple_of`, `strict_*`, `array_windows` (1.94); over 1.95: `assert_matches!` (1.96), `map_or_default` (1.98),
  `trim_prefix` (1.100). Clippy flyttet `nonminimal_bool` og `collapsible_else_if` ut av standard.

## Regler etter målt kostnad

| Kode | Nivå | Regler (treff på main) |
|---|---|---|
| L1 | Rene i dag | tsconfig `verbatimModuleSyntax`, `allowUnreachableCode`/`allowUnusedLabels: false` (0). Clippy `manual_let_else`, `dbg_macro`, `todo` (0), `uninlined_format_args` (1). Solid v2: `no-write-in-pure-computation`, `no-single-arg-create-effect`, `no-accessor-as-prop`, `no-store-mutation-outside-setter`, `removed-api` (0). oxlint `no-floating-promises` (0). |
| L2 | Små | `noImplicitOverride` (1), `erasableSyntaxOnly` (6), `noImplicitReturns` (7). Clippy `allow_attributes_without_reason` (7), `nonminimal_bool` (7), `semicolon_if_nothing_returned` (13), `redundant_closure_for_method_calls` (22), `ignored_unit_patterns` (4). |
| L3 | Solid uten reactivity | `components-return-once` (6), `prefer-for` (2), `prefer-structured-class` (2), `style-prop` (1), `no-innerhtml` (2). |
| L4 | Egen bølge | `solid/reactivity` (102, om lag halvparten feiltreff i et utvalg på 6); `no-non-null-assertion` (98); typebevisste `no-unnecessary-condition` (62), `no-unnecessary-type-assertion` (17), `no-misused-promises` (9), `switch-exhaustiveness-check` (3), `no-base-to-string` (4); clippy casts (~500), `float_cmp` (79), `manual_midpoint` (78, kan endre tallsvar), `unwrap_used`/`expect_used` (41 i src med `allow-*-in-tests`, 306 i hjelpere under `tests/`). **Rettet 2026-12-11 (S13, Rust-delen) [målt]:** `manual_midpoint` endrer bare svar nær overflyt (bitlikt `(a + b) / 2` når begge er ≤ `f64::MAX/2`); hjelpekoden hadde 335 unwrap/expect i 94 filer under `tests/` og `examples/` (pluss 1 i `src-tauri/build.rs`), ikke 306, og `src` 40, ikke 41; ingen av de 79 `float_cmp`-treffene er sammenlikning med `0.0` (clippy slipper dem), så `== 0.0`-stedene i S13-briefen (`series.rs`, `conic.rs`, `candidates.rs`, `draw.rs`) er utenfor lintet. **ui-delen 2026-12-11 (S13) [målt]:** `solid/reactivity` 99 treff: 23 begrunnede unntak, 19 navn i `customReactiveFunctions` (køer, abonnementer og hjelpere som tar accessorer), resten rettet; `no-non-null-assertion` 86: 3 unntak (DOM som alltid finnes, prefs lastet ved oppstart); `ui/e2e*` og `ui/scripts`: 38 treff rettet, 1 unntak, og `test`/`describe`/`it` fra node:test unntatt fra `no-floating-promises` (591 treff ellers). |
| L5 | Ikke slå på | `noUncheckedIndexedAccess` (247, ingen ekte feil i 30 lest), `exactOptionalPropertyTypes` (20, ingen ekte feil), Solid `v2-strict` (85, bare SSR), hele `pedantic` (2357), `allow_attributes` (`expect` på `dead_code` i delte testmoduler slår feil), oxlint-kjerneregelen `no-unassigned-vars` (46 feiltreff på Solid-refs). |

## Funn i koden (spor, ikke bekreftet som feil)

- **F1 Solid:** effekter som kopierer avledet tilstand bør være memo: `prefs.ts:211`, `RegressionPanel.tsx:171`,
  `sheetViewport.ts:143`, `CasTools.ts:14`. Klassestreng med template: `DeliveryPages.tsx:104`,
  `PythonConsole.tsx:113`/`:164`, `PythonRunStrip.tsx:100`, `Dialog.tsx:38`, `SettingsTabs.tsx:19`. `.map` i JSX:
  `ExamDialogs.tsx:99`. [kode] **Status 2026-12-11 (S13, `t3/ui-solid2-lint-cleanup`):** `sheetViewport` bruker en
  skrivbar avledet signal, `CasTools` et verktøyhandlingsregister (`onToolAction`); klassene er arrayer, og ingen
  template-klasser eller `.map` i JSX står igjen. `prefs.ts:211` (zoom til Tauri) og `RegressionPanel.tsx:171`
  (speiler til global `shownModel`) er ekte sideeffekter og står som effekter.
- **F2 Solid:** `SheetStatsDialog.tsx:228`/`:236` henter uten `.catch`, og ingen `<Errored>` finnes i `ui/src`. [kode]
- **F3 Solid:** 13 props lest på toppnivå i komponentkroppen og 7 `createSignal(props.x)`; oppfører seg som i 1.x, og
  omskriving endrer semantikk (fase 3). [kode] **Status 2026-12-11 (S13):** øyeblikksbildene står, med begrunnet
  `solid/reactivity`-unntak; `PythonFigure` (markører og mønstre) fulgte ikke skalaen `k` og er rettet.
- **F4 Solid:** 17 `onCleanup` i komponentkropp ved siden av `onSettled`; kan returneres fra `onSettled`. [kode]
  **Status 2026-12-11 (S13):** de 17 er flyttet inn i eller returneres fra `onSettled`. `onCleanup` står der den
  skriver signaler eller teller (AllTools, AnimationExportDialog, ProtocolPanel, RegressionPanel,
  SettingsProperties, CasController, AnswerPanel, DeliveryPages, DeliveryPreview, AdjustFigure).
- **F5 TS:** manuelle mengdeoperasjoner (`selection.ts:14`, `GraphicsView.tsx:85`, `SettingsPrint.tsx:57`) kan bli
  Set-metoder med ES2025-lib, hvis WKWebView og WebView2 har dem (ikke sjekket). [kode]
- **F6 Rust:** lexeren slicer streng på byteindeks (`lexer/literals.rs:23`, `:34`, `words.rs:45`, `:75`); panikk ved
  æøå hvis indeksene ikke ligger på tegngrense. Ikke sjekket. [kode] **Status 2026-12-11:** ingen panikk; låst
  med `lexer/unicode_tests.rs` (E27 i gjenstar.md, `9a0d24e9`).
- **F7 Rust:** unwrap/expect som kunne gitt feil: `tasks.rs:266`, `parser/operands.rs:186`,
  `python_graphics.rs:108`, `symbolic/piecewise.rs:134`. [kode] **Sjekket 2026-12-11 (S13):** `tasks.rs`
  (`activate`) og `piecewise.rs` gir nå feil, `python_graphics.rs` (`number`) gir `None` og et brudd i lista.
  Ingen av dem ble nådd fra vanlig inndata: alle kallene på `activate` har gyldig indeks, punktene er filtrert til
  endelige tall før `number`, og parseren avviser betingelser uten grenser (`domain::normalize` gir `Shape`),
  som er det som trengs for å nå `piecewise.rs`. Om en gammel fil kan laste inn en slik betingelse forbi
  parseren, er ikke sjekket. `parser/operands.rs:186` er en invariant (armen `2 =>`) og har `#[expect]`.
- **F8 TS (oxlint typebevisst):** `String(reason())` i `AnswerPanel.tsx:213` og `DeliveryPreview.tsx:74` kan vise
  «[object Object]»; async-håndterere uten fanget avvisning i `RenameDialog.tsx:32`, `SettingsPreferences.tsx:492`,
  `ToolValueDialog.tsx:41`, `A11yNavigator.tsx:254`, `ProbabilityTests.tsx:98`, `SheetPanel.tsx:227`,
  `PythonFigureActions.tsx:39`, `PythonSendDialog.tsx:113`, `PythonPanel.tsx:609`; switch uten alle tilfeller i
  `ProbabilityDistribution.tsx:216` (`"between"`), `PythonPanel.tsx:190`, `pythonLint.ts:52`. [målt]
  **Status 2026-12-11:** rettet og reglene på som `error` (E26 i gjenstar.md, `345a0e3f`).
