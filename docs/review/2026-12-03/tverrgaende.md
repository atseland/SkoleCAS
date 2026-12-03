# Tverrgående gjennomgang av SkoleCAS (gren main, 12ff413)

Kun lesing; ingen filer i repoet er endret (`git status` ren etterpå).

**Hva som er kjørt:** `cargo test --workspace` (debug): 581 bestått, 0 feil, 3 ignorert, 58 s veggklokke inkl. bygg. Prøveprogrammer mot `skolecas_api::rpc` i et eget scratchpad-prosjekt. `cargo tree -d`. **Ikke kjørt:** `ui/e2e`, `pnpm build`, clippy.

«Bekreftet» = reprodusert eller verifisert direkte i koden. «Mistenkt» = slutning som ikke er prøvd.

---

## Konsepttabell: dobbeltfunksjonalitet

| Konsept | Steder | Bør være kilden | Tiltak |
|---|---|---|---|
| Kommandonavn/aliaser | cas/src/command.rs:52; expr/src/builtins.rs:45 (`COMMAND_WORDS`) og :1–43; geo/src/command.rs (`specs!`); geo/src/lists.rs:50; geo/src/fit.rs:33; geo/src/vectors.rs:28; geo/src/space/command.rs; num/src/commands.rs:46; sheet/src/functions.rs; api/src/commands_help/registry.rs (2425 linjer); api/src/a11y/speech.rs | Motorens egen tabell; expr får listen testet mot den | TV-1, TV-7 |
| Tallformatering/avrunding | api/src/format.rs:88–135; sheet/src/format.rs:33,52; cas/src/numeric.rs:751,760; api/src/probability.rs:168,490; api/src/stats.rs:107; api/src/a11y.rs:104; api/src/svg.rs (`n`); space/src/scene.rs:173; api/src/space.rs:73; ui SheetStatsDialog.tsx:29 og ProbabilityChart.tsx:210 (`short`), GraphicsView.tsx:471, ProbabilityChart.tsx:51 | api/format.rs for visning; én `round_significant` i expr | TV-3 |
| Grader/radianer | doc/src/model.rs:469 (`AngleUnit`); api/src/settings.rs:102,246; api/src/document.rs:342; geo/src/angles.rs, compute.rs:559, expression.rs:758,806; cas/src/angle.rs; api/src/cas_engine.rs:25–90; api/src/calculator.rs; eget kalkulatorvalg i ui CalculatorPanel.tsx:26 (localStorage) + prefs.ts:68; ui AnimationExportDialog.tsx:19,123 | geo/cas (som nå) | AnimationExportDialog bør få ferdige gradverdier fra motoren (lav). Kalkulatorens eget valg er bevisst |
| Fordelinger | num/src/commands.rs:17–70 (familier, antall parametre, navn); api/src/probability.rs:223–260 (familier, parametre, grenser) og :260 (validering); api/src/hypothesis.rs; ui probability.ts:8–15; ui ProbabilityDistribution.tsx:128–140 (kommandonavn) | num | TV-8 |
| Statistikk | num/src/stats.rs (brukt av api/stats.rs, geo/lists.rs:527–531, sheet/functions.rs:265–273); eksakt variant geo/lists.rs:561–590 | num (allerede) | Greit. Eksakt og numerisk variant bør ha en felles paritetstest |
| Vektor-/punktmatte | geo/src/geom.rs:13–90 (`Point2`); space/src/vec.rs (`Vec3`); geo/src/vectors.rs:143,151 (symbolsk); geo/src/space/measure.rs:88 | Som nå (2D/3D/symbolsk er ulike) | Ingen |
| Farger | geo/src/style.rs:8 (`PALETTE`-navn); api/src/svg.rs:11–28 (hex for lyst tema); api/src/raster.rs:21 (`INK` igjen), :25; ui styles.css, styles/settings.css:3, styles/a11y.css; ui space/snapshot.ts:27–33 (håndskrevet navneliste); fargevalidering api/props.rs:89, api/settings.rs:49, geo/actions.rs:104, api/svg.rs:37 | Én fargevalidator i geo; hex-tabellen testet mot CSS | TV-12 |
| Tegneliste-rendering | ui/src/render.ts; api/src/svg.rs; api/src/raster.rs; ui/src/space/snapshot.ts. `SLIDER_PX`/`KNOB_PX`/`POINT_LABEL_PX` i svg.rs:31–34, raster.rs:15–17, render.ts:106–107 | svg.rs ↔ raster.rs deler konstanter; helst i DrawList | TV-12 |
| Språk | doc/src/model.rs:479; api/src/commands_help.rs:60; api/src/a11y/speech.rs:11; api/src/protocol.rs:148 (`&str`); api/src/settings.rs:129,139 (`String`); ui/src/i18n/index.ts | Ett `Language`-enum (doc eller api) | TV-6 |
| Feilmeldinger | api/src/errors.rs; ~39 `field_error(`, ~41 `Err("…")` i api; `#[error("…")]` i crates; ui/src/i18n (13 `error.*`-nøkler) | Kode + parametre fra Rust, tekst i i18n | TV-6 |
| Filfiltre/filkommandoer | api/src/rpc.rs:34 og ui/src/transport.ts:9 (identiske lister); src-tauri/src/lib.rs:62 | rpc.rs | TV-9 |
| Filskriving til appdata | doc/src/file.rs:~175 (`write_atomic`); api/settings.rs:319–321; perspectives.rs:128–130; custom_tools.rs:517–520; exam.rs:235–237 | doc::write_atomic | TV-2 |
| Lagring av innstillinger | datamappen (settings.json, perspectives.json, tools.json, exam.json); `.skcas`; ui localStorage (storage.ts: språk, tema, kalkulatorvinkel, hjelpehistorikk) | Delingen er greit begrunnet | Dokumenter hva som bor hvor (lav) |
| Eksamensregler | api/rpc.rs:348; api/host.rs:170,195; api/custom_tools.rs:481–511,625,803; api/exam.rs; ui files.ts:46, FileMenu.tsx:18, exam.ts | Rust/Host | TV-13 |
| Base64 | api/export.rs:75 (dekode), api/space.rs:267 (kode) | én modul i api | TV-12 |
| «Pene» rutenettsteg | api/grid.rs:22; space/scene.rs:156; ui ProbabilityChart.tsx:41 | space::tick_step eller num | TV-12 |

Jeg fant **ingen** ny flyttallsevaluator utenom `eval_f64` som bryter kontrakten: `impl Env`-ene i sheet, space, cas og geo utvider den som forutsatt; `cas/precise.rs` og `upoly.rs` er eksakt aritmetikk. Alle objekter ligger i `geo::Construction`. Tauri og e2e-serveren bruker begge `rpc::call`/`call_file`; alle 131 navn UI kaller finnes i Rust eller er skall-kommandoer (`engine`, `file`, `close_window`, `print_page`, `set_zoom`, `log_frontend_error`). Filskriving skjer bare til valgt sti eller datamappen.

---

## Funn

### TV-1 — Kommandoer med liten forbokstav gir tøysesvar med status «ok»
**Alvorlighet:** kritisk · **Kategori:** dobbeltfunksjonalitet / feil svar · **Bekreftet** · **Innsats:** S

**Steder:** crates/skolecas-expr/src/builtins.rs:45 (`COMMAND_WORDS`), crates/skolecas-cas/src/command.rs:52 og :120 (`COMMANDS`, `lookup` uten forskjell på store/små), crates/skolecas-expr/src/lexer.rs:383 (`is_command_call`), crates/skolecas-api/src/commands_help/tests.rs:19–30 (test som sammenligner CAS med små bokstaver).

22 navn CAS godtar, mangler i leksikalanalysens liste: `inverse, transpose, rank, rref, reducedrowechelon, reducedrowechelonform, series, identity, taylorpolynomial, percent, percentchange, percentfromfactor, prosentfravekstfaktor, growthfactor, arithmeticsum, arithmeticterm, aritmetiskledd, aritmetisksum, geometricsum, geometricterm, geometriskledd, geometrisksum`. Skrevet små leses de som et produkt av bokstaver (e = Eulers tall, i = imaginær enhet).

Reprodusert:
- CAS `series(k, k, 1, 5)` → `e^2*i*r*s*s(k, k, 1, 5)`, status ok (`Series(...)` → 15)
- CAS `inverse([[1,2],[3,4]])` → `[[e^2*i*n*r*s*v, …]]`, ok (`Inverse`/`invers` → riktig invers)
- CAS `percent(20, 50)` → `(20*e^2*c*n*p*r*t, 50*e^2*c*n*p*r*t)`
- CAS `identity(2)` → `-2*e*d*n*t^2*y`
- Algebra `transpose([[1,2],[3,4]])` **oppretter objektet** `matrise2 := t*r*a*n*s*p*o*s*e*[[1, 2], [3, 4]]`
- Kalkulator `series(k,k,1,5)` → `7.389056099*i*r*s*s(k, k, 1, 5)`

Registertesten gir falsk trygghet: den antar at CAS-navn virker uansett store/små.

**Tiltak:** Legg navnene i `COMMAND_WORDS` (eller la `ParseContext` få listen fra cas). Legg til en test i api: for hvert `skolecas_cas::command_names()` skal `navn(x)` parses til `Expr::Call`. Vurder et varsel når et ord på ≥4 bokstaver foran `(` splittes til bokstavprodukt.

### TV-2 — Appdata skrives ikke atomisk; skadet verktøybibliotek forsvinner stille
**Alvorlighet:** høy · **Kategori:** dobbeltfunksjonalitet / datatap · **Bekreftet** (lasting); overskriving følger direkte av koden · **Innsats:** S

**Steder:** crates/skolecas-api/src/custom_tools.rs:472–476 (lasting) og :517–520 (skriving); settings.rs:146–153 og :319–321; perspectives.rs:72–78 og :128–130; exam.rs:235–237; til sammenligning crates/skolecas-doc/src/file.rs (`write_atomic`) og api/src/host.rs:41–49 (flytter skadet autolagring til side). Eksportfiler: export.rs:165, sheet.rs:583, animate.rs:376, custom_tools.rs:799.

`doc` har allerede atomisk skriving, men fire andre skrivere bruker `fs::write`. En avbrutt skriving (krasj, full disk – skjedde 3.12.) gir halv fil. `load_library`, `AppSettings::load` og `perspectives::load` faller da stille tilbake til tomt. Prøvd: `tools.json` med `[{ truncated` → 0 verktøy, ingen melding, ingen `.damaged`-kopi. Neste lagring til biblioteket skriver over fila, og elevens verktøy er borte. Brukervalgte filer som skrives over ved eksport, har samme risiko.

**Tiltak:** Gjør `write_atomic` offentlig i doc og bruk den alle stedene; flytt uleselige filer til `*.damaged` og meld fra, som for autolagringen.

### TV-3 — Regnearket ignorerer dokumentets avrunding og formaterer tall annerledes
**Alvorlighet:** middels · **Kategori:** dobbeltfunksjonalitet · **Bekreftet** · **Innsats:** M

**Steder:** crates/skolecas-sheet/src/sheet.rs:108 → sheet/src/format.rs:33–54; crates/skolecas-api/src/format.rs:88–135; `format_scope()` brukes ikke i api/src/sheet.rs (heller ikke i stats-/table-kallene); øvrige avrundere i tabellen over.

Med avrunding «2 desimaler»: algebra `q = 1/3` viser `0.33`, celle `=1/3` viser `0.3333333333`. `2.5·10^-12` i algebra vises `2.5e-12` i regnearket; grensene for tierpotens er ulike (10^-7…10^15 mot 10^-9…10^15). `table.rs` og `stats.rs` bruker `decimal_text`, men uten `format_scope` på sine kall (**mistenkt** at verditabell og statistikk også ignorerer valget; bare regnearket er prøvd).

**Tiltak:** La api sende dokumentets avrunding til regnearket (celleformat går foran), og bruk samme tierpotensskrivemåte. Samle `round_significant` (cas, sheet, stats, format) ett sted.

### TV-4 — `median`, `mean`, `gjennomsnitt` virker i regnearket, men ikke i CAS/algebra/kalkulator med liten forbokstav
**Alvorlighet:** middels · **Kategori:** inkonsistens · **Bekreftet** · **Innsats:** S

**Steder:** crates/skolecas-geo/src/lists.rs:50–95 (har `sum`, `min`, `product` små, men ikke `median`/`mean`); sheet/src/functions.rs:37 (aliaser uten forskjell på store/små); commands_help/tests.rs:19–30 (ulike regler per motor).

CAS `median({1,2,3,10})`, `mean(...)`, `gjennomsnitt(...)` → «Forventet et uttrykk, ikke en liste.»; `Median(...)` → 5/2. Algebra `median(L)` → «L er en liste, som ikke kan brukes her.» Beslektet: CAS `root(x^2-1)` blir stående urørt mens `Root(x^2-1)` løser, fordi `root` også er n-te rot (cas/command.rs:120–124); feilsvaret forklarer ikke dette.

**Tiltak:** Bestem én regel for store/små bokstaver for alle motorer og håndhev den i registertesten.

### TV-5 — Testene kjører mest en øktkonfigurasjon appen aldri bruker; `Cas`-sømmen er overflødig
**Alvorlighet:** middels · **Kategori:** arkitektur / tester · **Bekreftet** · **Innsats:** M

**Steder:** crates/skolecas-api/src/seams.rs:1–69 (`trait Cas`, `NoCas`, `Engines`); session.rs:~70 (`Default` = `NoCas`); host.rs:56 (appen: `Engines::symbolic()`).

74 forekomster av `Session::new()/default()` i api mot 8 av `Engines::symbolic()` (flere av de siste er hjelpefunksjoner med mange tester bak, så forholdet i antall tester er jevnere enn tallene tyder på). Bl.a. tests/sheet.rs (10), probability/tests.rs (13), session/tests.rs (28) går uten symbolsk motor, altså uten eksakte verdier. Det finnes bare én ekte implementasjon av `Cas`.

**Tiltak:** La `Session::default()` bruke `SymbolicCas`; fjern `NoCas`/`Engines` eller behold bare for en eksplisitt test.

### TV-6 — Språk er modellert fem ganger, og mange motorfeil er bare på bokmål
**Alvorlighet:** middels · **Kategori:** i18n / duplisering · **Bekreftet** (struktur); omfang av uoversatte meldinger er estimert · **Innsats:** L

**Steder:** doc/src/model.rs:479; api/src/commands_help.rs:60; api/src/a11y/speech.rs:11; api/src/protocol.rs:148; api/src/settings.rs:129,139; ui/src/i18n/index.ts:48–52 (`errorText` faller tilbake til `message`); api/src/errors.rs; probability.rs/hypothesis.rs (`field_error`, ~39); ui ProbabilityDistribution.tsx:80,269 viser `message` direkte.

Rust har tre språk-enumer pluss to strengvarianter, med trespråklige tekster i registry.rs, speech.rs og protocol.rs utenfor i18n-JSON. Motsatt er sannsynlighets-, regneark-, CAS- og fil­feil ferdig skrevet på bokmål og vises slik til nynorsk- og engelskbrukere (bare 13 `error.*`-koder oversettes). Den native menyen og filfiltrene er også bare bokmål (src-tauri/src/menu.rs, lib.rs).

**Tiltak:** Ett `Language`-enum; feil som kode + parametre; flytt gradvis tekstene til i18n.

### TV-7 — Kommandoregisteret holdes i synk for hånd på tvers av 8+ tabeller
**Alvorlighet:** middels · **Kategori:** duplisering · **Bekreftet** · **Innsats:** L

**Steder:** se tabellraden «Kommandonavn/aliaser».

Registertestene (commands_help/tests.rs) fanger navn og eksempler, men ikke `COMMAND_WORDS` (TV-1), ikke store/små-regler (TV-4), ikke antall parametre per skrivemåte og ikke kommandonavn skrevet i TypeScript (ProbabilityDistribution.tsx:128–140) eller opplesningsnavnene i speech.rs. Brukstekstene i cas/command.rs:52 («Løs(likning, variabel, antakelse)») er en tredje kopi av signaturene i registry.rs.

**Tiltak:** Én deklarativ navnetabell i det laveste laget (navn, aliaser, aritet) som lexer, motorer og register leser; hent CAS-brukstekst fra registeret.

### TV-8 — Fordelingsfamiliene er definert i num, api og to steder i TypeScript
**Alvorlighet:** lav · **Kategori:** duplisering · **Bekreftet** · **Innsats:** M

**Steder:** num/src/commands.rs:17–70; api/src/probability.rs:223–330; ui/src/probability.ts:8–15; ui/src/components/ProbabilityDistribution.tsx:128–140.

Parameterantall, navn og gyldighetsområder gjentas; UI bygger kommandostrengen selv, mot ARCHITECTURE («ui er kun visning»).

**Tiltak:** La num eksponere familiene med id, kommandonavn og parametre; returner kommandoteksten i `probability_compute`.

### TV-9 — Håndsynkede lister mellom Rust, skall og TypeScript uten test
**Alvorlighet:** lav · **Kategori:** duplisering / kontrakt · **Bekreftet** (ingen test); konsekvensen for `READS` er **mistenkt** · **Innsats:** S–M

**Steder:** api/src/rpc.rs:34 ↔ ui/src/transport.ts:9; src-tauri/src/lib.rs:62 (filtyper); src-tauri/src/coalesce.rs:10–25 (`SUPERSEDABLE`, `READS`); api/src/dto.rs (398 linjer) ↔ ui/src/api.ts + 8 `*Api.ts` (kommentaren i api/src/lib.rs: «endres den ene, må den andre endres»); ui/src/space/snapshot.ts:27.

I dag er `FILE_COMMANDS` like. En glemt oppføring gir feil bare i Tauri-appen, ikke i e2e (testserveren ruter etter Rust-listen). `READS` ble ikke utvidet med nyere lesekommandoer (`a11y_view`, `trace_info`, `protocol`, `table_values` …), så sammenslåing av drag stopper ved dem.

**Tiltak:** Test som leser transport.ts og sammenligner; vurder generering av TS-typer (ts-rs/specta).

### TV-10 — Skallets egne mekanismer er utenfor e2e, og det finnes ingen CI
**Alvorlighet:** middels · **Kategori:** testhull · **Bekreftet** · **Innsats:** M

**Steder:** crates/skolecas-api/examples/e2e_server.rs (tråd per tilkobling, ingen motorkø/coalesce, standard filvelger-overstyringer mangler for `open_tools_path`/`*_csv_path`, så trait-standardene brukes); src-tauri/src/lib.rs:62–100,147–186; src-tauri/src/exam.rs, menu.rs (0 tester; bare coalesce.rs har 4); ingen `.github/` eller annen CI-konfigurasjon i repoet.

Motorkøen, svar til sammenslåtte kommandoer, vindusreglene under eksamen, filtervalg og `close-requested` prøves ikke automatisk. Sjekkene i CLAUDE.md er manuelle.

**Tiltak:** Flytt `filter` og eksamensbeslutningene til ren, testbar kode; enhetstest dem. Legg opp en CI-jobb med de fire sjekkene + e2e.

### TV-11 — Docs stemmer ikke med koden; bølge-markørene bør ryddes
**Alvorlighet:** lav · **Kategori:** arkitektur / dokumentasjon · **Bekreftet** · **Innsats:** M

**Dokumentasjon (docs/ARCHITECTURE.md):**
- :25–45 workspace-oversikten mangler `skolecas-sheet` og `skolecas-space`; api «kobler expr+cas+num+geo+doc».
- :47 `expr ← cas ← num ← sheet` og «num kan bruke cas»: num avhenger **bare** av expr; sheet bare av expr+num; geo av cas direkte. Ingen sykluser eller brudd oppover.
- :39 doc «eksport PNG/SVG»: SVG/raster ligger i api (svg.rs, raster.rs).
- Kjernekontraktene nevner `view_draw_list`, `tool_action`; faktiske navn er `draw_list` (session.rs:525) og `tool_click` (:610).
- Reglene for bølge 1–3 og «én integrasjonsagent» er historiske.

**Kode:** api/src/lib.rs:7–8 `use skolecas_num as _; // Koblet opp for kommende arbeid` er utdatert (num brukes i a11y, stats, probability, hypothesis). doc/src/model.rs:489 `ExamMode` («Reservert for eksamensmodus») brukes ikke utenfor doc, mens eksamen lagres i api/exam.rs (`Record`).

**Markører:** 1067 treff på `// ---`/`/* ---` i crates, src-tauri/src og ui/src; flest i geo/symbolic.rs (70), session.rs (48), expression.rs (47), registry.rs (40), geo/lib.rs, command.rs (37). Etiketter som `cas-matrices-series-growth-trig`, `ytelse`, `settings/export/exam` er grennavn, ikke struktur. rpc.rs har fem ulike rutemønstre (prefiks, `handles()`, direkte match, `COMMANDS`-konstant, prefikskonstant).

**Tiltak:** Fjern markørene i ett mekanisk steg når ingen grener er åpne; la hver modul i api eie `handles`+`rpc` på samme form; del geo/symbolic.rs og session.rs der markørene viser naturlige moduler; oppdater ARCHITECTURE.md og opphev bølgereglene.

### TV-12 — Mindre dupliseringer: farger, tegnekonstanter, base64, rutenettsteg
**Alvorlighet:** lav · **Kategori:** duplisering · **Bekreftet** · **Innsats:** S

**Steder:** se tabellen. `svg.rs:11` gjentar CSS-fargene i lyst tema uten test mot styles.css (verdiene stemmer for dem jeg sammenlignet). `svg.rs:28` og `raster.rs:21` har hver sin `INK`. svg.rs:37 godtar `#abc`, props.rs:89 og settings.rs:49 krever `#aabbcc`. «Må stemme med»-kommentarer holder tre tegneimplementasjoner sammen.

**Tiltak:** Del konstanter svg↔raster; test PALETTE mot styles.css; én fargevalidator.

### TV-13 — Eksamensreglene er spredt
**Alvorlighet:** lav · **Kategori:** duplisering / sikkerhetsregel · **Bekreftet** (spredning); jeg fant ingen omgåelse · **Innsats:** S

**Steder:** rpc.rs:348 (`matches!(command, "open" | "sheet_import_csv")`), host.rs:170,195, custom_tools.rs:481,487,498,511,625,803.

En ny importkommando er tillatt under eksamen med mindre noen husker å legge den til.

**Tiltak:** Én `FileChooser`-innpakning/policy: kommandoer merkes «leser fil», og alle slike avvises sentralt. Test som går gjennom `FILE_COMMANDS`.

### TV-14 — Duplisering i e2e-testene
**Alvorlighet:** lav · **Kategori:** tester · **Bekreftet** · **Innsats:** S

**Steder (ui/e2e):**
- `typeAll` identisk ×4: conics:46, geometry-dynamics:30, input-language:15, lists-vectors:16
- `written` (fil via dialog) ×3: conics:60, geometry-dynamics:38, settings:63 (bare én venter `idle` først – mulig ustabilitet, **mistenkt**)
- `menu` (Arkiv) ×4: a11y:108, conics:54, custom-tools:54 (uten `idle`), settings:27
- `drawn(name)` ×5 med ulik viewport: app:22, geometry-dynamics:24, lists-vectors:19, ode:17, settings:21
- `coordinates` ×4: conics:42, input-language:19, lists-vectors:28, space:102
- `near`/`rowFor` ×2, `dialog(name)` ×3

`harness.mjs` (334 linjer) er riktig sted. Skjermbildeskriptene (`*screenshot.mjs`) bruker faste `waitForTimeout`, men er ikke tester. Ingen `skip`/`only` i e2e.

**Tiltak:** Flytt hjelperne til harness.mjs med felles VIEWPORT.

### TV-15 — Rust-testsuiten: status, trege og ignorerte tester
**Alvorlighet:** lav · **Kategori:** tester · **Bekreftet** · **Innsats:** S

- Tid: `cas/tests/adversarial.rs` 24,9 s, `properties.rs` 16,5 s, `fuzz.rs` 4,4 s – ca. 46 av 54 s samlet testtid. Resten ≤1,5 s.
- Ignorert (3): cas/tests/fuzz.rs:302 `fuzz_full` (minutter, release), num/src/sample.rs:537 `timing` (tidsmåling), space `function_surface_200x200_is_fast` (bare release). Rimelige, men ingenting kjører dem jevnlig.
- Hull: ingen test for TV-1-klassen (alle aliaser gjennom lexeren); ingen test for skadede appdatafiler unntatt autolagring/eksamen (**mistenkt**, søkt grovt); src-tauri se TV-10; rpc.rs har ingen egne enhetstester og dekkes bare indirekte.
- Testfordeling: geo 169, api 164, cas 78, num 69, space 32, sheet 28, expr 18 (men tabelldrevne), doc 17, app 4.
- Jeg har **ikke** gjort en systematisk jakt på dupliserte Rust-tester eller tester på implementasjonsdetaljer; det bør crate-reviewerne dekke.

### TV-16 — Avhengigheter
**Alvorlighet:** lav · **Kategori:** avhengigheter · **Bekreftet** (grep i `src/`) · **Innsats:** S

- Ubrukt: `thiserror` i skolecas-api, `serde` i skolecas-cas, `num-integer` i skolecas-expr (0 treff). Verifiser med `cargo build` etter fjerning.
- crates/skolecas-sheet/Cargo.toml og skolecas-space/Cargo.toml mangler `rust-version` og `publish.workspace = true` (publish er dermed ikke sperret).
- `zip`, `tiny-skia`, `ttf-parser`, `gif`, `epaint_default_fonts` står bare lokalt i crate-ene; greit, men ARCHITECTURE kan nevne dem.
- `cargo tree -d`: duplikatene (base64, hashbrown, indexmap, getrandom, miniz_oxide, syn) kommer transitivt, hovedsakelig fra Tauri/zip/png. Ikke verdt tiltak.
- `epaint_default_fonts` (≈1,4 MB skrifter) brukes bare for animasjonseksport; akseptert og dokumentert.
- npm: pakkelisten er liten (4 kjøretid, 7 utvikling); jeg så ingen åpenbart overflødige, men søket etter ubrukte npm-pakker ble ikke fullført maskinelt.

### TV-17 — Ubrukte i18n-nøkler og kommandoer
**Alvorlighet:** lav · **Kategori:** død kode · **Mistenkt** (tekstsøk; dynamiske nøkler kan unnslippe) · **Innsats:** S

- 836 nøkler × 3 språk, alle komplette (typesjekken håndhever det).
- Kandidater uten bruk: `graphics.canvas`, `graphics.contains`, `graphics.nothing`, `space.canvas`, `space.contains`, `space.nothing`, `group.distributions`, `settings.color`, `settings.colorN`, `settings.title`, `settings.width` (nb.json). Sjekk A11yNavigator for sammensatte nøkler før sletting.
- 68 like tekster under flere nøkler (f.eks. «Sannsynlighet» ×4) – i hovedsak greit.
- `sheet_cell` (api/src/sheet.rs:500) kalles ikke av UI; `autosave` (rpc.rs:267) brukes bare av e2e.
- `panel.later` (ui Workspace.tsx:28) er reservetekst for paneler som ikke finnes lenger (**mistenkt**).

---

## Undersøkt og avkreftet
- Stakkoverflyt ved åpning av dype uttrykk på Tauris `file`-tråd (uten 64 MB stakk): parserens lengde- og dybdegrenser avviser dem før de blir objekter; åpning på 2 MB tråd gikk bra i prøvene.
- Parallelle evaluatorer/objektmodeller, rpc-kommandoer bare i det ene skallet, skriving utenfor valgt sti/datamappe, sykliske crate-avhengigheter: ingen funn.

## Antall
kritisk 1 · høy 1 · middels 6 (TV-3, 4, 5, 6, 7, 10) · lav 9 (TV-8, 9, 11–17)

## Topp-5
1. **TV-1** – `series(`, `inverse(`, `percent(` m.fl. med liten forbokstav gir tøysesvar med status ok (S).
2. **TV-2** – ikke-atomisk skriving av appdata; skadet `tools.json` tømmer biblioteket uten varsel (S).
3. **TV-3** – regnearket ignorerer dokumentets avrunding og skriver tall annerledes (M).
4. **TV-7/TV-4** – kommandonavn i 8+ håndsynkede tabeller med ulike regler for store/små bokstaver; årsaken bak TV-1 (S for regelen, L for samling).
5. **TV-5** – mange api-tester kjører med `NoCas`, en konfigurasjon appen aldri bruker (M).
