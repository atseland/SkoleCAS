# SkoleCAS – arkitektur

Mål: én desktop-app for matematikk i skolen som tar det beste fra to referanseapper
(GeoGebra Classic 6 og GeoGebra Calculator Suite), med **backend i Rust**.

- Fra *Calculator Suite*: moderne, enkel UI, app-velger, matematisk tastatur, verditabell,
  eksamensmodus. Delappene i dag er CAS (med grafikk og geometri i én flate), 3D, Regneark, Python,
  Sannsynlighet og Kalkulator (`APPS` i `crates/skolecas-api/src/settings.rs`).
- Fra *Classic 6*: kraften – flere visninger samtidig (perspektiver), regneark, CAS-visning med
  rader, full verktøylinje for konstruksjon, inntastingsfelt med kommandoer, Grafikk 2, egenskapsdialog.

## Clean room

Vi kopierer **ingen** kode, tekst, ikoner, navn eller ressurser fra referanseappene. Vi bygger fra
funksjonsbeskrivelser (docs/study/) og egen matematikk. Eget navn, egen visuell profil, eget filformat.
Kommandospråket er vårt eget (norsk + engelske aliaser), men skal være kjent for brukere av slike verktøy.

## Stack

- **Tauri 2** desktop-skall. All logikk (parsing, CAS, geometri, numerikk, dokumentmodell, lagring) i Rust.
- **Frontend** (`ui/`): TypeScript + Vite + SolidJS. Kun rendering og input. Tegner grafikk på
  Canvas 2D fra ferdige primitive tegnelister som backend leverer; 3D via WebGL (three.js).
  Matte-visning med KaTeX (LaTeX produseres av Rust).
- Kommunikasjon: Tauri-kommandoer (`invoke`) med serde-JSON-typer definert i `skolecas-api`.
- Lisens: Apache-2.0 med `NOTICE` (kreditering og navnet). Om-dialogen (`ui/src/components/AboutDialog.tsx`)
  viser `NOTICE`, `LICENSE` og tredjepartslisensene i `docs/lisenser-*.md` og `docs/lisenser/`.

## Cargo-workspace

```
crates/
  skolecas-expr     Lexer, parser, AST, pretty-print (tekst + LaTeX), den felles evaluatoren,
                    tallformateringen, meldingskodene, kommandoregisteret og utmultipliseringen av
                    polynomer med flyttallskoeffisienter.
  skolecas-num      Numerikk: adaptiv funksjonssampling m/ diskontinuiteter, implisitte kurver,
                    rotfinning (ett søk: `roots_in_checked`), numerisk integrasjon, differensiallikninger,
                    regresjon, statistikk (`summarize`: den ene flyttallsregningen for Sum, Maks, Snitt,
                    Median, kvartiler m.fl., og `exact`: nøyaktige summer for regnearket) og
                    sannsynlighetsfordelinger.
  skolecas-cas      Symbolsk motor: eksakte rasjonale tall (num-bigint/num-rational), forenkle,
                    expand, faktoriser, løs, derivere, integrere, grenser, summer, ODE og matriser.
                    `reduce` er den eksakte regningen for Sum, Produkt, Min, Maks, Snitt, Median,
                    kvartiler, varians og standardavvik av flere ledd.
                    Numerisk fallback går gjennom skolecas-num.
  skolecas-sheet    Regneark: celler, referanser, formler og omregning.
  skolecas-space    3D: flater, kurver og 3D-geometri med tegnelister for 3D-visningen.
  skolecas-geo      Geometrikjernen og objektmodellen: objektgraf (DAG) med avhengigheter,
                    konstruksjonsverktøy, drag, angre/gjør om. Eier også regnearket og 3D-objektene
                    i et dokument.
  skolecas-doc      Dokumentmodell og lagring i eget format (.skcas = zip med JSON), grenser for
                    filinnhold, sikker skriving og listen over nylige filer.
  skolecas-api      Serde-DTO-er, fasaden `Session`, appverten `Host` og kommandotolken `rpc`.
                    Lager tegnelistene og eksportene (SVG, PNG, GIF, Markdown, CSV). Svaret
                    på `draw_list` sendes med forenklede kurver (`draw::slim`); eksport,
                    spor og skjermleser bruker de fulle.
src-tauri/          Tauri-appen: motortråd, vindu, filvelgere og meny rundt `skolecas_api::rpc`,
                    PDF-utskrift (`pdf.rs`), eksamenspolicy og Python-selvtesten.
ui/                 Frontend.
```

Avhengighetsretning (`a ← b` betyr at `b` avhenger av `a`; dette er nøyaktig det `Cargo.toml`-ene
sier):

- `expr` avhenger ikke av andre crates i arbeidsområdet.
- `expr ← doc`: doc bruker expr til feilmeldingene.
- `expr ← num ← cas`: num kjenner ikke den symbolske motoren, og cas bruker num til alt numerisk.
- `expr, num ← sheet` (regnearket regner flyttall med `skolecas_num::exact` og leser medianer og kvartiler fra num); `expr ← space`.
- `expr, num, cas, sheet, space ← geo`.
- `expr, cas, num, geo, space, doc ← api ← src-tauri`. Regnearket når api gjennom geo.

## Kjernekontrakter

- `skolecas_expr::Expr` – AST (tall, symbol, binær/unær op, funksjonskall, liste, likning, ulikhet, punkt/vektor-tuppel).
- `skolecas_expr::parse(&str) -> Result<Expr, ParseError>` og `to_latex(&Expr) -> String`.
- `skolecas_expr::{eval_f64, Env, BindVar, EmptyEnv, EvalError, gamma}` er den **eneste**
  flyttallsevaluatoren. Andre crates utvider den via `Env`, aldri med egne evaluatorer.
- `skolecas_geo::Construction` er det **eneste** lageret for objekter (tall, glidere, funksjoner,
  likninger, lister, tekst, geometri). Et dokument har to flater ([to-flater.md](to-flater.md)):
  `Session` holder én `Construction` per flate (`session/surface.rs`), 2D (`Dimension::Plane`) og 3D
  (`Dimension::Space`), hver med egen CAS-logg og angrehistorikk, og én «ulagret»-teller for
  dokumentet. Rommet avgjør hvordan et uttrykk tolkes (`space::gate`). Hvert kall fra grensesnittet
  bærer flaten sin (`surface`); `set_surface` styrer bare visningen. Regneark, Python, statistikk og
  tabell hører til 2D (`rpc::is_plane_command`). Angreloggen og gruppene står i
  `construction/history.rs`, dragingen i `construction/drag.rs`.
- `Session` har metodene bak kommandoene, blant annet `eval_input`, `draw_list`, `undo`/`redo`,
  `cas_eval` (`session/rows.rs`), `tool_click` (`session/tools.rs`) og `save_to`/`open`
  (`session/storage.rs`).
- Navnet objektet har, står også i CAS-raden (`skolecas-api/src/cas_names.rs`), uansett om navnelappen
  vises i grafikken (`style.label_visible` brukes ikke; brukerens valg 2026-12-10, «navnelappen
  eksisterer i CAS uansett»). En rad uten navn som lager synlige, tegnbare objekter (hovedobjektet og
  `own_companions`) svarer `→ A = (1, 2)` og setter `defines`; inndataen skrives ikke om. Ligninger
  (linjer, kjeglesnitt, funksjoner) bruker kolonformen: `c: x^2 + y^2 = 4`, `g: y = 2x - 2`. Sidene i
  en mangekant og selve mangekanten holdes utenfor raden (forslag fra implementøren, godtatt av
  brukeren 2026-12-10). Navnene settes ved lesing i `Session::rows_of` etter `row_memo`, så
  hurtigbufferen er fortsatt innholdsbasert. Gjelder begge flater og raden `cas_move_to_space` flytter.
- Skjæringspunkter, nullpunkter og ekstremalpunkter i 2D får eksakt svar i CAS-raden
  (`skolecas-api/src/cas_points.rs`, brukerens valg 2026-12-10): ligningene bygges fra definisjonene
  (funksjoner, skrevne ligninger, `Sirkel(M, r)`, `Sirkel(M, P)`, `Linje(P, Q)`) og løses med
  `skolecas_cas::solve`. Punktene i `Sirkel` og `Linje` leses fra definisjonene (`A := (1/3, 1)`), ikke
  fra f64-verdiene; et punkt uten skrevet koordinatpar gir ≈. I gradmodus leses alt som er skrevet
  (ligninger, koordinater, radius) i grader (`angles::radian_form`). Hver løsning vurderes for seg:
  bare `Solution::Values { exact: true, conditions: [] }` uten desimaltall teller som eksakt, vist
  tekst tolkes aldri, og de andre får ≈. Et punkt kobles til nærmeste eksakte løsning når den ligger
  innenfor f64-avrundingen pluss `1e-6` (ikke relativt til størrelsen) og høyst en fjerdedel av
  avstanden til nærmeste andre gren, også de numeriske; løsninger som ikke kan skilles som f64 gir ≈.
  Er flere punkter på samme løsning (dobbeltrot), får alle den. Et punkt viser `A = (-1, 0)` når det
  er koblet, ellers `A ≈ (...)`, også for punktet raden har navnet på (`P := Skjæring(c, l, 1)`).
  Raden regnet numerisk (Ctrl/Cmd+Enter) eller i desimalform får ikke eksakte punktlinjer. Oppslaget
  (derivasjonen til `Ekstremalpunkt` inkludert) har 200 ms (`skolecas_cas::with_time_limit`, der den
  korteste av nøstede grenser gjelder og grensen settes tilbake også ved panic). Går tiden ut, står ≈
  nå, og oppslaget prøves på nytt først etter 10 s: utløpet er maskinlast, ikke et svar om likningene.
  Geometriobjektene beholder f64 og grafikken er uendret. 3D-`Skjæring` (`Op::Space`) er ikke berørt,
  og registeret (`commands.rs`) er uendret.
- Oppsummeringene (`Sum`, `Produkt`, `Min`, `Maks`, `Snitt`, `Median`, `Kvartil1`/`Kvartil3`,
  `Varians`, `Standardavvik`, `Antall`) er `ListOp`-radene i registeret. De tar én liste eller flere
  ledd og betyr det samme i CAS-raden, algebrafeltet og kalkulatoren, uansett store og små
  bokstaver (`max` er et alias). Eksakt regning er `skolecas_cas::reduce`, flyttall er
  `skolecas_num::summarize`; regnearket har egne Excel-navn og former (`SheetOp`) og deler bare
  regnemåten. Kallet med feil form (`Maks(x^2, x, 0, 2)`, `Median()`) gir en feilmelding.
  Rekken skrives med semikolon, `Sum(k^2; k, 1, 10)` (`commands::series_arguments`); `Sum(k^2, k, 1, 10)`
  med komma er fire ledd og gir en melding om `;` (`series_with_commas`), og en oppsummering i
  funksjonsform (`Maks(x^2, x, 0, 2)`) avvises av `looks_like_function_form` (docs/inntasting.md).
  `Lengde` er bare geometrisk lengde.
- `DrawList` – liste av primitiver (`DrawItem`: polylinje, punkt, tekst, polygon, sirkel, markør,
  tekstboks) i verdenskoordinater med stil; frontend transformerer til skjerm. Aksenavnene er
  `DrawItem::Text` med feltet `axis`; lerretet hopper over dem, og UI tegner dem som redigerbare
  bokser (`ui/src/components/AxisNames.tsx`). Eksport (SVG, PNG, GIF) tegner dem som vanlig tekst.
  Tomt aksenavn i `GraphicsView` betyr standardnavnet x eller y.

**Oppgaver (B9 fase 1, filformat 3.0).** Et dokument har én eller flere oppgaver
(`skolecas_doc::Task`), vist som faner under toppfeltet (`ui/src/components/TaskTabs.tsx`). Hver
oppgave er det et dokument var før: 2D og 3D med CAS-logg og angring, regneark, Python-programmet,
sannsynlighet, dynamikk, egne verktøy og layout. `Host` eier listen (`skolecas-api/src/tasks.rs`,
`Tasks`): den valgte oppgaven er `host.session`, de andre ligger parkert som egne `Session`-er.
Felles for hele dokumentet er toppteksten (`Header`), innstillingene (`set_settings` går til alle
øktene; de lagres fra den valgte), appvalg, verktøybibliotek, perspektiver, kalkulatorhistorikk,
utklippet (følger med ved bytte) og sikkerhetskopien. Hver økt har sitt eget
`document_generation`, så et oppgavebytte bygger arbeidsflaten på nytt som ved «Åpne»; lagring,
ulagret-status og «Lagre som» gjelder hele dokumentet (`Host::dirty`, `document_revision`,
`whole_document`). Den sist slettede oppgaven kan gis tilbake med `task_restore` til dokumentet
byttes ut; den siste oppgaven kan ikke slettes. Filer i format 2.x avvises (`file.formatTooOld`).
Oppgave-id-ene brukes aldri på nytt mens appen kjører. Grensesnittet sender id-en til oppgaven som
vises, med hvert kall som `task` (`ui/src/transport.ts`, holdt fast gjennom køene som `surface`), og
`rpc::check_task` avviser et kall med en annen id enn den valgte oppgavens (`task.notActive`), også
en fra et dokument som er byttet ut: et kall som var underveis da oppgaven eller dokumentet ble
byttet, treffer ikke det nye. Etter nytt, åpne, gjenoppretting og eksamensstart henter grensesnittet
derfor den nye id-en (`followTasks` i `ui/src/state.ts`) før det sender noe annet. Grensesnittet
bytter én oppgave om gangen, med arbeidsflaten `inert` til den nye vises (`ui/src/tasks.ts`), og
CAS-utkastene står per oppgave og flate. Felt utenfor arbeidsflaten (besvarelsen) tar ikke imot
tekst mens et bytte pågår (`whileLeaving` i `ui/src/documentScope.ts`).

**Deloppgavemerker (B9 fase 2).** En CAS-rad med bare `b)` er et merke (`skolecas-api/src/subtasks.rs`
eier regelen, grupperingen og neste bokstav). Merket er vanlig inndata: `cas_rows::compute` tolker
det ikke, gir det ikke svar og setter `CasRowDto::subtask` (og `note` `cas.subtaskAgain` når bokstaven
alt står over i loggen); `check_row` slipper det gjennom. Skrives en rad med objekt om til et merke,
tar `write_row` bort objektet ut fra den gamle teksten; bygger andre på det, står det skjult, og
merket holder på det (`Row::parked`, mens `Row::object` er tom for et merke), så raden tar det igjen
når den skrives tilbake til samme navn. `Session::subtasks` grupperer radene i begge logger (2D før
3D) og gir neste bokstav; den følger med `ui_snapshot` til knappen «Ny deloppgave d)» og
<kbd>Alt</kbd>+<kbd>D</kbd> (`event.code === "KeyD"`, `CasController.newSubtask`), som kaller
`cas_add_subtask`: motoren velger bokstaven og legger merket nederst, og grensesnittet sender ikke
noe radnummer.

**Besvarelsen (B9 fase 3, filformat 3.1).** `skolecas-api/src/answers.rs` eier visningen
(`answer_view`: grupperingen fra `subtasks` med radene slik CAS viser dem), svarene per bokstav
(`Task::answers`, utenfor angreloggen som Python), «mangler svar» (`TaskDto::missing`, regnet for
alle oppgaver, også parkerte) og figuren per deloppgave (`answer_figure`: objektene radene som er med
lager i 2D, utvidet med `Construction::lineage`, tegnet med eget `DrawCache` i et utsnitt tilpasset
objektene eller lagret i `Task::figures`). ●/○ er `CasRow::included` (tomt: regelen
`included_by_rule`, rader med feil er ute) og lagres i radens tagg som `*1`/`*0`, så det angres
som en radendring (`cas_include`). I grensesnittet eier `ui/src/answers.ts` utkastene: de sendes
etter en kort pause og alltid før dokumentet byttes (`onPendingEdits`), og et avvist utkast
stopper byttet. Panelet (`components/AnswerPanel.tsx`) står ved siden av `.content` i alle
arbeidsområder og bygges på nytt med dokumentet.

**Besvarelsen som PDF (B9 fase 4, filformat 3.2).** `skolecas-api/src/delivery.rs` gir det som
leveres (`delivery_view`: oppgavene i rekkefølge med radene som er med, figur og svar, svar uten
deloppgave, og hele CAS-loggen når den er lagt ved), toppteksten (`Document::header`) og valget om
vedlegg (`cas_log_attached`); begge endrer revisjonen og gjør dokumentet ulagret. `export_pdf` er en
filkommando (`files.rs`) som ber skallet skrive ut (`FileChooser::print_pdf`, `src-tauri/src/pdf.rs`:
WKWebView på macOS, WebView2 `PrintToPdf` på Windows) og skriver fila selv, etter å ha sjekket at
PDF-en har sidetallet grensesnittet la ut og tekst på hver side (`check_pdf`, `lopdf`). Grensesnittet eier sidene:
`ui/src/delivery.ts` (utkast til topptekst, sendt før bytte som svarene, og eksporten) og
`components/DeliveryPages.tsx` (deler i A4-sider), brukt både i forhåndsvisningen og i kopien som
skrives ut (`delivery.css`).

Delansvar i `Session` og `Host` som har egne invarianter, ligger bak egne typer med private felt:
klikkverktøyet som er i bruk (`session/active.rs`: høyst ett, og alle valg i planet går gjennom
`Session::plane_pick`), filen dokumentet hører til og hva som er lagret (`FileStatus` i
`session/storage.rs`) og sikkerhetskopien (`backup.rs`).

## Kommandotolken (rpc)

- Tauri-appen og e2e-testserveren (`crates/skolecas-api/examples/e2e_server.rs`) deler én
  kommandotolk, `skolecas_api::rpc`: JSON inn og ut. Kommandonavnene er blant annet `eval_input`,
  `draw_list`, `ui_snapshot`, `tool_click`, `tool_value`, `tool_preview`, `cas_eval`, `undo`, `save`
  og `open`; hele listen står i `skolecas_api::contract`.
- En modul med egne kommandoer har `handles` (hvilke) og `rpc` (utfør), og dispatcheren bare spør.
  Der to deler et prefiks (utklipp og `sheet_`, flyt og `stats_`), står den med de navngitte
  kommandoene først.
- Argumentene leses og svaret pakkes med `wire::{arguments, reply}`; ingen modul har egne.
- Kommandoer som kan vise en filvelger, står én gang i tabellen i `files.rs`, med hva de gjør med
  filen og hvem som utfører dem. `rpc::FILE_COMMANDS` leses derfra, og de kjøres med
  `rpc::call_file`.

## Feil og meldinger

En feil er en kode med parametre (`skolecas_expr::Message`, laget med `msg!`). Tekstene står bare i
`ui/src/i18n/errors/{nb,nn,en}.json` under `error.<kode>`; Rust bygger inn bokmålsfilen, som gir
`Display` og reserveteksten. Gjennom rpc har alle feil formen `ErrorDto { code, params, message }`,
også avviste kommandoer, filfeil og `enginePanic`; felt- og inntastingsfeil legger til `field`
eller `start`/`end`. Grensesnittet oversetter med `errorText` og viser `message` for en kode det
ikke kjenner. En parameter er data (et navn, et tall) eller en annen melding, aldri en tekst på et
språk. `crates/skolecas-expr/tests/messages.rs` sjekker kodene i kildekoden mot katalogen, at alle
språk har de samme parametrene, og at ingen tekster er ubrukte. Tekst fra biblioteker og
operativsystemet sendes som den er (`raw`).

Språkvalget er ett enum, `skolecas_doc::Language`, i dokumentet, appinnstillingene og alle
kommandoer som tar et språk. (`skolecas_expr::commands::Language` sier hvilket språk en
kommandoskrivemåte hører til.)

**Tekst motoren selv skriver** (bindeord i betingede svar, «sann»/«usann», «Uten navn», foreslåtte
filnavn, eksamensloggen, CAS-eksporten, README i filene) er meldingskoder, skrevet på språket i
appvalgene. `Host` gir det til økten (`Session::set_language`), og `Session::format_scope` setter
det for tråden (`skolecas_expr::language_scope`), så koden skriver med `Message::localized`; uten
omfang gjelder bokmål. Svar regnes ut av dokumentet ved hvert bilde og følger derfor et språkbytte.
Kalkulatorens historikk (`calculator/history.rs`, hos `Host`) regnes ikke ut på nytt, så hvert
svar har med de andre ordlydene (`CalcDto::translations`). Filens språk bytter aldri brukerens.

**I grensesnittet** går all tekst gjennom `t()`; `e2e/i18n-text.test.mjs` finner tekst som står
utenfor. Tekst som kan stå framme når språket byttes (varsler, forklaringer ved felt), lagres som en
funksjon (`Wording`, `ui/src/wording.ts`), ikke som en ferdig streng.

## Frontend-struktur

- App-velger (Suite-stil) + "Perspektiver" (Classic-stil, flere paneler side om side, kan dras).
- **Startdelapp: CAS.** Elever begynner å skrive i den første flaten de ser, så den første er den de
  leverer fra. Rekkefølgen i delapp-raden (CAS, 3D, Regneark, Python, Sannsynlighet, Kalkulator) er
  `APPS` i `skolecas-api/src/settings.rs` (kontrakten gir den til `ui/src/generated/contract.ts`).
  Graf og Geometri er fjernet (brukerens valg 2026-12-09): grafer, verktøy, verditabell og
  Forklaring brukes i CAS-fanen, ved siden av grafikken. Delapper har ingen
  nummererte hurtigtaster; raden nås med Tab og piltaster, så tastaturrekkefølgen følger den
  visuelle. Appen husker ikke siste delapp. Delappen kommer fra dokumentet: et dokument med lagret
  oppsett åpnes i den delappen (gamle filer og perspektiver som før), og et dokument uten (første
  oppstart, «Nytt», eksamen) får `DEFAULT_APP` (`showDefaultApp` i `loadView`, `ui/src/prefs.ts`).
  `Layout::sub_app` er `Cas` når feltet mangler, og en fil lagret i Graf eller Geometri åpnes i CAS
  (`skolecas-doc`, `lenient`); ellers er filformatet uendret.
- **Én henting per åpning og bytte.** Etter at dokumentet eller oppgaven er byttet i motoren, henter
  `loadView` (`ui/src/prefs.ts`) innholdet én gang, etter flatebyttet (`restoringSurface` i
  `ui/src/layout.ts`); den som kaller, henter ikke selv. Grafikken ber ikke om tegnelister mens
  `loadView` pågår (`drawingHeld` i `ui/src/state.ts`), og opplest matematikk samles i ett
  `a11y_speech`-kall (`ui/src/a11y.ts`). `e2e/ytelse.test.mjs` låser antall kall.
- **Utforsk (panel-id `algebra`) er fjernet** (bølge 3 i [en-flate.md](en-flate.md)). 3D har
  CAS-panelet ved siden av rommet, og romverktøyene gir én CAS-rad per handling (`as_cas_row`).
  Egenskaper åpnes alltid i en dialog (agentens forslag 2026-12-09: «nærmest planet»). En fil lagret med panelet `algebra` åpnes med CAS i stedet
  (`restoreLayout`), og objekter uten rad får en rad når filen åpnes (`give_loaded_rows`).
  `Field::Algebra` i kommandohjelpen og i18n-nøklene `algebra.list`/`algebra.makeSlider*` beholder
  det interne navnet. Kommandokategorien «Algebra» er faget, ikke flaten, og står.
- Paneler (`PANELS` i `ui/src/layout.ts`): CAS, Verditabell,
  Regneark, Grafikk, Grafikk 2, 3D, Sannsynlighet, Kalkulator, Forklaring (`protocol`) og Python.
- **Python-delappen** (`python`) er en Python-editor med Pyodide i en Web
  Worker, lagret i dokumentet (`python/` i `.skcas`) og med «Send til grafikk» som lager punktlister
  og `Polylinje`. Den krever at vinduet er cross-origin-isolert (COOP/COEP i `tauri.conf.json`,
  Vite og e2e-serveren). Se [python.md](python.md), [python-kjoring.md](python-kjoring.md) og
  [python-selvtest.md](python-selvtest.md).
- Verktøylinje med verktøygrupper, inntastingsfelt med autoforslag, matematisk tastatur.
- Språk: norsk bokmål (standard), nynorsk og engelsk via i18n-filer.
- **Vindusbytte sender ikke inn** (F3, brukerens valg): et felt som sender inn på `blur`, må spørre
  `leftWithWindow(event)` i `ui/src/windowFocus.ts` og la teksten stå når vinduet mistet fokus.
  Tekstfelt som sender inn med `change`, er dekket av `holdChangeOnWindowSwitch()` (installert i
  `index.tsx`) uten endring. Målt i WKWebView: ved vindusbytte kommer `change`, `blur` på feltet og
  `blur` på `window`, og aktivt element er fortsatt feltet; ingen `focusout` eller `visibilitychange`.

## CI

CI er slått av til lansering (CLAUDE.md): `ci.yml` og `slow-tests.yml` ligger i `.github/workflows/`,
men er deaktivert på GitHub, og lokalt kjøres bare de berørte testene. `ci.yml` kjører Rust-sjekkene
i CLAUDE.md på macOS og Linux, og e2e delt i tre samtidige biter per nettleser: Chromium på Linux og
WebKit på macOS, ved push til `main` (ikke for endringer bare i `docs/` og `*.md`). `slow-tests.yml`
kjører de ignorerte og tidsfølsomme testene i release hver mandag og på bestilling. `python-selftest.yml`
er aktiv og startes bare manuelt ([python-selvtest.md](python-selvtest.md)); den bygger også
Windows-appen som `ui/e2e-app` kjøres mot i en VM på hermes ([windows-test.md](windows-test.md)).
Hvilke tester som kjøres når, står i CLAUDE.md («Tester»); testregimet i [TESTING.md](TESTING.md).

## Kvalitetskrav

`cargo fmt`, `cargo clippy --workspace --all-targets -D warnings`, `cargo nextest run` og `cargo test --doc` for de berørte cratene grønt. CAS har omfattende
enhetstester (tabelldrevne). Frontend: `pnpm -C ui build` og typecheck grønt. `build` kjører `pnpm lint`
(oxlint med `eslint-plugin-solid` v2 og typebevisste regler, `ui/.oxlintrc.json`): oxlint fordi det har Solid
2-reglene og typebevisste regler på TS 7, som typescript-eslint ikke støtter; Biome formaterer bare
([lint-kartlegging.md](review/2026-12-11/lint-kartlegging.md)).

## Faste regler

- Navneoppløsning (`xy` → `x*y` vs. definert `xy`) gjøres med `ParseContext` fra api/`Session`,
  som kjenner definerte navn.
- All numerikk (rotsøk, ekstremalpunkter, Newtons metode, numerisk integrasjon, grenseanslag,
  eliminasjon) ligger i num og regner på `f64`-funksjoner; cas bygger på num, ikke omvendt. Det cas eier selv, er veien fra
  symbolsk uttrykk til pålitelig flyttall (`cas/src/numeric.rs`), arbeidsbudsjettet (gis til søkene
  som en `Charge`) og feilmeldingene. num har to søk med ulike garantier og én
  integrasjon, se modulkommentarene i `num/src/search` og `num/src/quadrature`.
- `.skcas` lagrer hvert objekts kanoniske tekst (`to_text`) + stil/metadata, ikke serialisert AST
  (unngår serde-rekursjonsgrense; formatet blir lesbart og stabilt). Objektene spilles av i
  avhengighetsrekkefølge; `toolDefinition` holder variantnavn og argumenter.
- Felt appen ikke kjenner, skrives tilbake: nye strukturer i `skolecas-doc` har
  `unknown: UnknownFields`, og det api skriver på nytt av konstruksjonen, går gjennom
  `skolecas-api/src/preserved.rs` (der reglene står).
- Objektfunksjoner (`x(A)`, `Distance(A,B)`, `Area(poly1)`) evalueres via `Env::call_expr`, som får
  uevaluerte argumenter før innebygde funksjoner. `ParseContext::define_point` gjør at `x(A)` blir
  et kall, mens `x(x+1)` og `x(a)` forblir multiplikasjon.
- Filer skrives kun til en sti brukeren har valgt, eller til appens datamappe (autolagring, nylige filer).
- Ingen sender syntetisk input til brukerens skrivebord. Grensesnittet verifiseres i headless
  nettleser mot ekte `Session` (`ui/e2e`, Chromium og WebKit), og i den ekte appen med WebDriver
  (`ui/e2e-app`, `pnpm -C ui e2e:app`). Featuren `e2e-webdriver` er bare for debug-bygg og skal aldri
  med i et bygg som sendes ut.

- **Én flate** (brukerens valg 2026-12-09, [en-flate.md](en-flate.md)): CAS-loggen eier objektene, og
  Utforsk, Graf og Geometri er fjernet. Det som går mellom figuren og radene, skal være synlig:
  - Glidere lages bare eksplisitt. `Construction::input`/`edit_input` avviser navn som ikke er
    definert med `GeoError::UndefinedNames` (`geo.undefinedName(s)`, med navnene som liste), og
    `input_with`/`edit_input_with` med `Sliders::Create` lager dem i samme angresteg. Feilen er en
    tørrkjøring: den samme koden lager gliderne og rulles tilbake, så navnene er nøyaktig dem
    valget ville laget, og en feil som ellers ville kommet, kommer først. Grensesnittets knapp
    «Lag glidere a, b» sender den samme inntastingen på nytt med `createSliders` (`eval_input`,
    `ObjectPatch`, `cas_show`). Filer, angre, sikkerhetskopi og egne verktøy går utenom `input`
    og er uberørt.
  - En CAS-rad som bruker navn hentet fra dokumentets objekter, merkes med
    `CasRowDto.from_figure` («Fra figuren: a = 1, b = 1»). Merket regnes ut av de samme oppslagene
    som svaret, og følger derfor verdiene.
  - **Rekursive følger** i CAS-rader (`a(n) := Følge(2a(n-1) + 3a(n-2), a(1) = 2, a(2) = 4; n >= 3)`, med
    `n >= k` valgfri, eller `a(1) := 2` og `a(n) := …` på hver sin rad). Skrivemåten eies av
    `skolecas_expr::sequence` (formen er `Expr::Assign` med en liste som verdi, og
    `Expr::Equation` for `a(1) := 2`; ingen egen AST-variant). `cas_sequences.rs` samler radene
    til én `Sequence` per navn i `Definitions`, og motoren (`geo/symbolic/sequence.rs`, via
    `Binding::Sequence`) regner leddene eksakt, ett om gangen, til og med `MAX_INDEX` (1 000; skolebruk trenger sjelden mer, og store ledd vokser kvadratisk i tid).
    Radene vises som de står og regnes først ut når `a(k)` brukes; følger vises ikke i grafikken.
  - Kalkulatoren (`Session::calculate`) er frakoblet og leser ikke dokumentets objekter: den regner
    på et tomt dokument med dokumentets vinkelenhet. `a + b` med glidere `a` og `b` i figuren
    gir det samme som uten dem (`a + b`, uten verdi). Det er CAS som regner med figuren.

Dette finnes ett sted og skal ikke kopieres:

- **Tall som tekst** og «pene» delesteg til rutenett: `skolecas_expr::format` (`nice_step`).
- **Farger skrevet som hex:** `skolecas_geo::{hex_digits, long_hex}` (`#rgb` eller `#rrggbb`,
  lagres langt).
- **Eksportpaletten** (`PALETTE` og `INK` i `skolecas-api/src/svg.rs`, brukt av både SVG og PNG)
  følger det lyse temaet i CSS-variablene; en test i `svg.rs` sammenligner dem.
- **Mål og faste verdier grensesnittet og motoren deler** (`POINT_LABEL_PX`, `SLIDER_PX`,
  `KNOB_PX`, visningene, delappene, temaene, språkene, menyvalgene, forstavelsen til egne verktøy):
  `skolecas_api::contract`, som skriver dem til `ui/src/generated/`.
- **Klikkverktøyene** (navnet grensesnittet sender, verktøyet i motoren og hva det spør om når
  klikkene er gjort): `skolecas-api/src/toolbox.rs`. Spørsmålet følger med `ToolResult.asks`, og
  navnene skrives til `ui/src/generated/` (`ToolId`).
- **Celleadresser brukeren skriver** tolkes i motoren (`sheet_address`). Grensesnittet lager bare
  navn til celler og områder det alt har som tall (`cellName`/`rangeName`), og sender områder
  videre som grenser, ikke som tekst det må tolke igjen.
- **Base64:** `skolecas-api/src/base64.rs`.

Det som varer lenger enn én kommando utenom dokumentet, har hver sin type med private felt:
eksamenstilstanden (`exam::Exam`), animasjonseksporten (`animate::Exporter`), kalkulatorens
historikk (`calculator::History`, som eksamensstart tømmer), regnearkutklippet
(`sheet::clipboard::Clipboard`), verktøyet i bruk (`session` → `ActiveTool`) og filen dokumentet
hører til (`FileStatus`). `Host` og `Session` kaller metodene deres og rører ikke innholdet.

## Arbeidsflyt og parallelt arbeid

- Orkestratoren fletter worktree-grener til main. Roller og diskbruk står i CLAUDE.md.
- Hver agent arbeider i sin egen worktree på sin egen gren. Oppgaver som går samtidig, deles så de
  i minst mulig grad rører de samme filene.
- Ny funksjonalitet får egne moduler (`skolecas-api/src/<funksjon>.rs` med egen `impl Session` og
  `handles`/`rpc`, `ui/src/components/`, `ui/src/styles/<funksjon>.css`) og egne tester
  (`ui/e2e/<funksjon>.test.mjs`). I delte filer endres bare det oppgaven trenger.
- Kommentarer og overskrifter beskriver innholdet. Ikke merk kode med grennavn, bølger eller
  funn-numre; det står i git-loggen.
- Nye avhengigheter i rotens `[workspace.dependencies]` avklares med orkestratoren.
- Konflikter i `Cargo.lock` løses ved å ta én side og kjøre `cargo build`; konflikter i
  `ui/src/generated/` ved å skrive filene på nytt (se kontrakten under).

## Eksamensmodus

Reglene håndheves i Rust; `docs/eksamensmodus.md` sier hva modusen gjør og ikke gjør.

- **Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07). Koden beholdes for et senere spor med SEB. Ikke slett, ikke slå på uten brukerens beslutning.** Flagget er `contract::EXAM_MODE_ENABLED`; `Host::with_exam` lar testene slå logikken på. Se `docs/eksamensmodus.md`.
- **Hva eksamen tillater** står samlet i `skolecas-api/src/exam_policy.rs`: `ExamRules` (som også
  grensesnittet får, i `ExamStatus`) og vindusreglene i `exam_policy/window.rs`. Tilstanden og
  loggen ligger i `exam.rs`: tilstanden og overgangene i `exam/state.rs`, hendelsene og teksten i
  `exam/record.rs`. Motoren, `src-tauri/src/exam.rs` og grensesnittet spør reglene og
  avgjør ingenting selv; en ny begrensning føres inn der.
- **Ingen kommando som leser en fil, kjører under en eksamen**, og en eksamen kan ikke starte mens en
  filkommando pågår. En ny filkommando føres i tabellen i `files.rs` som lesende eller skrivende;
  en ukjent regnes som lesende.
- **Fritekst fra før eksamen holdes utenfor** (lagrede perspektiver, aksetitler i appvalgene,
  verktøybiblioteket). Ny tekst som lagres utenfor dokumentet, må vurderes på samme måte
  (`Host::exam_hides_stored_text`).
- Dokumentet kan ikke lukkes under en eksamen; forsøket loggføres.

## Kommandoregisteret

`skolecas_expr::commands::COMMANDS` er den **eneste** tabellen over kommandonavn: operasjonen
(`Op`, som også sier hvilken motor som eier den), skrivemåtene med språk, antall argumenter,
parametertypene til konstruksjonsvariantene og signaturene CAS viser ved feil bruk. Den ligger i
expr fordi leksikalanalysen er den laveste som trenger den.

- Leksikalanalysen, CAS, geometrien (plan, rom, lister, vektorer, regresjon, handlinger med mer),
  fordelingene i num, regnearket og opplesningen slår opp der. En motor kobler `Op` til sin egen
  utregning med en uttømmende `match`.
- Deler flere eiere et navn (`Normal`, `Vektor`, `Median` …), sier `PRECEDENCE` hvem som spørres
  først; hver svarer ut fra argumentene, og i geometrien går valget gjennom
  `skolecas_geo::command::reaches`. `skolecas-geo/tests/shared_names.rs` har et tilfelle for hvert
  delt navn. Rekkefølgen motorene får et helt uttrykk i (symbolsk, rom, lister, vektorer, i
  `expression::check` og utregningen) står fortsatt i koden der, siden den også gjelder uttrykk uten
  kommandonavn.
- Foran `(` leses et kommandonavn uten forskjell på store og små bokstaver og får den
  registrerte skrivemåten (`ParseContext::define_command`); finnes flere, vinner den første med stor
  forbokstav, så rekkefølgen i tabellen teller. Geometrien og fordelingene slår deretter opp
  nøyaktig, CAS og regnearket uten forskjell.
- Hjelpetekstene (`skolecas-api/src/commands_help/registry.rs`) skriver navnene selv; testene der
  holder navn, signaturer og antall argumenter i takt med tabellen.
- `skolecas-expr/tests/single_source.rs` feiler hvis en kildefil skriver et norsk eller felles kommandonavn som
  egen streng. Unntakene (ord brukt i en annen betydning) står i testen.

Ny kommando: en rad i `COMMANDS` (og en variant i operasjonen), grenen i motoren, og en oppføring
med hjelpetekst i registeret.

De **innebygde funksjonene** (`sin`, `ln`, `nCr` …) er ikke kommandoer; de står i
`skolecas-expr/src/builtins.rs`. Hvilke som tar eller gir en vinkel (`takes_angle`, `gives_angle`),
leses derfra av evaluatoren og av `skolecas_geo::angles`.

Parseren i expr er delt etter ansvar: `lexer/` (navnekontekst, ord, tall og tekst, tegn, og
reglene for differensiallikninger) og `parser/` (presedenskjernen, operandene, funksjonskallene og
`definition.rs`, der alt som avgjør om noe er en tilordning, står). Regnearket, som må dele
formelteksten selv, bruker tegnklassene i `skolecas_expr::lexical`.

Polynomer med flyttallskoeffisienter ganges ut ett sted, `skolecas_expr::polynomial`: plan i 3D,
linjer, kjeglesnitt og polynomsøk bruker den. Et 3D-uttrykk er et plan bare når det, med
brukerfunksjonene satt inn, ganges ut til første grad i x, y, z; det prøves ikke i enkeltpunkter.
Hvilke likninger som får *typen* plan eller linje, avgjøres av gradreglene i geometriens
`polynomial.rs` (et plan skrives uten potenser og funksjonskall av koordinatene).

Andre ting geometrien har ett sted: hvem som tar et helt uttrykk (`engines.rs`: rom, vektor og liste,
i rekkefølgen i `commands::PRECEDENCE`; den symbolske motoren spørres først, og leser delte navn i
samme rekkefølge), polynomgrad og koeffisienter (`polynomial.rs`), gjennomgangene
av avhengighetsgrafen (`dependencies.rs`) og tilstandsmaskinen klikkverktøyene deler (`picks.rs`:
`Clicks` tar imot valgene, hvert verktøy svarer gjennom `Rules`, og et verktøy i bruk er en
`Session`). Verktøylinja og egne verktøy deler dessuten klikkgangen i planet (`PlaneRules`).
Verktøylinja i planet ligger i `tools/` (hva hvert verktøy tar imot, hva et klikk traff, og hva
valgene blir til). Typesjekk og
utregning av definisjonene går gjennom to uttømmende `match`-er i `compute.rs`, med en modul per
familie under `compute/`.

## Navngitte likninger og skrevne argumenter (inntastingsspråket i planet)

**Navn.** `navn: verdi` tolkes til `Expr::Assign` uten parametre, samme form som `:=` gir; det er
ingen egen AST-variant. Kanonisk tekst bruker kolon når verdien er en likning, ulikhet eller et
logisk uttrykk (`k: x^2 + y^2 = 4`), ellers `=`. Objektet lagrer fortsatt den nakne likningen som
definisjon. At brukeren har valgt navnet (ved inntasting eller navnebytte) står i
`GeoObject::named`; da skriver `definition_expr` navnet foran. I `.skcas` bæres valget av
definisjonsteksten, så formatet er uendret og eldre filer åpnes som før.

**Skrevne argumenter.** Der en 2D-kommando venter et objekt, kan det stå et uttrykk: punkt, tall,
likning, funksjonsuttrykk eller en annen kommando. Da blir definisjonen
`Definition::Inline`: variantnavnet og argumentene slik de ville blitt lagret, med uttrykkene stående
på objektenes plasser. Det lages **ingen skjulte objekter**. For typesjekk og utregning bygges en
kladd av tilstanden (`skolecas_geo::inline`), der hvert uttrykk blir et midlertidig objekt, og de
vanlige reglene brukes der. Dermed:

- angre, sletting og navnebytte behandler objektet som alle andre; foreldrene er de navngitte
  objektene uttrykkene viser til;
- lagring skriver det vanlige verktøynavnet og argumenttekstene, og et argument som ikke er et navn
  på en objektplass gir `Inline` igjen ved lasting;
- skrevne punkter er ikke objekter og kan derfor ikke dras; `PunktPå` på en skrevet kurve kan
  dras langs den;
- en nøstet kommando må stå for én løsning. Den skrives tilbake med alle argumenter, også
  løsningsnummeret, så tolkningen ikke endrer seg når verdiene gjør det.

Målefunksjoner i tall (`2*Avstand((0, 0), A)`) tar de samme argumentene, men ikke inne i
funksjoner, der kladden måtte bygges for hver `x`. Kladden (`State::draft`) deler objekt- og
navnetabellen med tilstanden; de midlertidige objektene og navnene står ved siden av
(`object_table.rs`), så prisen ikke vokser med antall objekter. Tallene måles av
`skolecas-geo/tests/perf.rs`.


## Lister, vektorregning og regresjon

Ingen nye `Definition`- eller `ObjectKind`-varianter: alt er vanlige uttrykk (`Definition::Expression`),
så lagring, angring og navnebytte følger med.

- **Lister** (`skolecas_geo::lists`) virker på leddene som uttrykk, så `{A, B, g}` og kommandoer på den
  følger objektene. Den symbolske motoren bruker de samme reglene eksakt (CAS-rader). `Lengde`, `Sum`,
  `max` og de andre oppsummeringene er listekommandoer bare når argumentet er en liste.
- **Vektorregning** (`vectors`) skrives om til komponentuttrykk med `x(…)`/`y(…)` og regnes ut av den
  felles evaluatoren. Utregnede vektorer tegnes fra origo. Inne i en funksjon (`f(x) = …`) må
  vektorregningen stå i en kommando (`Skalarprodukt(u, v)`), ikke som `u·v`.
- **Regresjon** (`fit`) regnes ut av den symbolske motoren; svaret er funksjonen tilpasset punktene slik
  de står nå. Modellene ligger i `skolecas-num/src/regression/` (`linear_model`, `lm`, `sine`), koblingen
  til uttrykk og egen modell (`RegModell`, lineær i konstantene) i `skolecas-geo/src/fit.rs`.
  `regression/nonlinear.rs` (ekte minste kvadrater, Q14) er skyggekode med tester, ikke koblet inn.
  Kommandonavnene står i `COMMANDS` (`Op::Regression`).
- **Regresjonsvisningen** i CAS-panelet (`Drill` `regression`): x/y-tabell, modelliste med R²,
  stiplet forhåndsvisning og «Bruk modellen». Motorsiden er `skolecas-api/src/regression.rs`
  (`regression_*`), som prøver modellene i en kopi av konstruksjonen; grensesnittet er
  `ui/src/components/RegressionPanel.tsx` og `ui/src/regression.ts`. Valg og det som er åpent:
  [regresjon.md](regresjon.md).
- **Ja/nei-svar** (`ErParallell`, `ErVinkelrett`) er tallet 1 eller 0, vist som sann/usann.
- **`Normal`** står i registeret to ganger og tolkes etter argumentene: med tall er det
  `Normalfordeling`, med geometri `Vinkelrett`. Slike dobbeltnavn må stå i `DISPATCHED` i
  `commands_help/tests.rs`.

## Differensiallikninger og matriser

- `LøsODE` ligger i `skolecas-cas` (`ode/`). Geometrilaget holder `y`, `y'`, `y''`, variabelen og
  kall som `y(0)` utenfor innsettingen av definisjoner.
- `NLøsODE` og `Retningsfelt` er vanlige uttrykk (`skolecas_geo::ode`); numerikken er i
  `skolecas_num::ode`. `Retningsfelt` og `NLøsODE` **uten sluttverdi** har typen kurve og samples
  over utsnittet (`solve_ivp`, polylinjer).
- `NLøsODE(y' = f(x, y); x0, y0, x1)` **med sluttverdi** er et sted (`ObjectKind::Locus`, verdien
  `GeoValue::Locus`), koblet på gjennom `skolecas_geo::paths` (`Source::Ode`, sjekket av
  `ode::ends`) og regnet ut i beregningssteget uavhengig av utsnittet (`solve_path`). Dermed gjelder
  `PunktPå`, dra langs, `Skjæring`, `Verdi(sted, x)` og `Punkter(sted)`. En gammel fil med slik
  definisjon åpnes uendret og får typen sted (stil og egenskaper ligger på objektet).
  - Løseren er den samme adaptive Dormand–Prince 5(4). **Tett utdata:** mellom to skritt legges det
    inn punkter fra kubisk Hermite-interpolasjon (ender og stigninger fra skrittet; stigningen i
    sluttpunktet er siste trinn), så antallet delpunkter i et skritt er det som trengs for at ingen
    korde avviker mer enn 2·10⁻⁵ av kurvens typiske høyde (3·10⁻³ grovt), og kurven får høyst 4000
    punkter (400 grovt). Punktene er ujevnt fordelt, tettest der kurven krummer. Kurven stopper
    ved en singularitet eller når den vokser forbi 10⁸ ganger startskalaen.
  - **Grov og fin:** under en bevegelse (`deferred.active`) regnes en grov løsning (løsere
    toleranse, færre skritt), objektet står i `pending` (`paths::mark_pending` fra
    `State::refresh`), og `catch_up` ved slipp regner den fine ut. Begge er begrenset av antall
    skritt, ikke av klokka, så den fine kurven avhenger bare av innholdet. Skrevet rett inn som
    argument (`Verdi(NLøsODE(…), x)`) regnes den alltid fint.
- Matriser har typen `ObjectKind::Matrix`; verdien regnes eksakt av den symbolske motoren
  (`skolecas_geo::matrices` avgjør typen).
- Tolken leser alltid `dy/dx` og `d^2y/dx^2` som `y'(x)` og `y''(x)` (med mindre `d`, `dy` eller `dx`
  er definert), og i uttrykk med `y'` er `y(0)` etter et komma en betingelse, mens `y (1 - y)` er et
  produkt.
- `ParseContext::read_numbered_names_as_factors` (satt av konstruksjonen) gjør `K0 (…)` til et
  produkt når `K0` ikke er en funksjon.

## Dynamisk geometri: steder, spor, forklaring, farger og perspektiver

- **Geometrisk sted** (`Definition::Locus`, `skolecas_geo::locus`) regnes ut av geometrikjernen og
  lagres som polylinjer i verdien. Samplingen skjer i en kladd med bare det punktet bygger på, med
  grafsøkenes deling slått av. Kurven huskes til noe den bygger på endres (driverens egen verdi teller
  ikke). Under en bevegelse samples den grovt og står i `pending`; slippet gir den fine kurven. Den
  fine kurven begrenses av antall utregninger (færre når kjeden går gjennom den symbolske motoren),
  ikke av klokka, så den avhenger bare av innholdet. Tidsgrensen er en nødbrems som forkaster hele
  kurven; den prøves én gang til, og deretter står stedet udefinert til noe det bygger på endres.
- **Et sted er en bane** (`skolecas_geo::polyline`): alt bygger på verdien `GeoValue::Locus`
  (`Vec<Vec<Point2>>`), ikke på kilden, så andre kilder som gir samme verdi får bane og skjæring med
  det samme. Punkt på stedet (`PunktPå`, dra langs) lagrer parameteren som andel 0 til 1 av samlet
  buelengde over alle grener (går rundt for en lukket gren), så den tåler ny sampling. Skjæringsnummeret
  (`Skjæring(sted, X, n)`, `Definition::Intersection`/`GraphIntersection`) er plasseringen etter `x`
  stigende, så `y`: nr. 1 er punktet lengst til venstre. Stedet kan ikke speiles, roteres osv.
- **Uttrykk som gir et sted** (`skolecas_geo::paths`): `Polylinje(liste)` er et vanlig uttrykk
  (`Definition::Expression`) med typen `ObjectKind::Locus` og verdien `GeoValue::Locus`, regnet ut
  i beregningssteget av foreldrene (ikke av utsnittet). Lagring, angring og navnebytte følger
  uttrykket. Et udefinert punkt i listen deler kurven i grener. En ny kilde (`NLøsODE` med
  sluttverdi er den andre) kobles på med en rad i registeret (`Op::Path`) om kommandoen ikke allerede
  står der, en variant i `paths::Source` og grenene `check`/`lines` der; `engines.rs` spør `paths` for alle uttrykk. Kommandoer som tar et
  sted (`Verdi`, `Punkter`) bruker `paths::check_locus`/`lines`, så navnet på et sted og en kilde
  skrevet rett inn virker likt.
- **`Verdi(sted, x)`** er y ved `x` med rett linje mellom nabopunktene (`polyline::value_at`), og
  regnes som en målefunksjon (også inne i `Følge`). Kurven er en **graf** når hver gren har
  strengt stigende eller strengt synkende x (ingen loddrette stykker) og grenenes x-områder ikke
  overlapper (de kan møtes i ett punkt med samme y). Ellers, og utenfor punktenes x-område, er
  verdien udefinert; inntasting og redigering sier hvorfor (`locus.notGraph`, `locus.noValue`),
  mens åpning av en fil aldri feiler på det. `x` kan ikke bruke funksjonsvariabelen
  (`f(x) = Verdi(s, x)` regnes ikke ut); lag jevne x-verdier med `Følge(Verdi(s, k); 0 <= k <= 4)`.
- **`Punkter(sted)`** er punktene til stedet som liste, alle grener etter hverandre (samme
  kommando som `Punkter(xer, yer)`). I den symbolske motoren står et sted for den samme listen,
  så `RegLin(Punkter(sted))` virker. Punktene fra en numerisk differensiallikning er ujevnt
  fordelt (tette der kurven krummer).
- **Spor** er en egenskap (`Look::trace`, angres og lagres), mens selve sporet ligger i
  `Session` (`skolecas-api/src/trace.rs`) utenfor angreloggen. Det fylles av kallene som flytter noe,
  ikke av tegningen, og lagres bare med «behold i fila».
- **Konstruksjonsforklaringen** (`protocol.rs`) følger `topological_order`. Hvilket steg grafikkfeltet
  viser, er visningstilstand; ny inntasting eller et verktøyklikk viser alt igjen.
- **Dynamisk farge** (`Look::color_rule`) er uttrykk som regnes ut ved tegning, som synlighetsvilkåret
  ikke en avhengighet. `Farge`, `Vis`, `Skjul` og `SettVerdi` endrer objekter og lager ingen nye.
- **Tekster med verdier** (`skolecas_geo::text`): `%navn` og `%Funksjon(…)` i teksten gjør objektene
  til foreldre; tallene formateres i api-laget.
- **Dokumentets `dynamics`-felt** (navngitte perspektiver og beholdte spor) tolkes bare av api-laget.
  Objektenes egne valg (spor, stoppunkt, fargeuttrykk) står i `toolDefinition`. Perspektiver for alle
  dokumenter ligger i `perspectives.json` i datamappen.

## Egendefinerte verktøy og animasjonseksport

- **Verktøyet er en mal** (`skolecas_geo::macros`): inndata som plassholdere og leddene mellom
  inndata og utdata på lagringsformen (variantnavn og tekst, aldri serialisert AST). Inndata må
  skjære alle veier til frie punkter; andre frie objekter (tall, funksjoner) blir konstanter.
- **Bruk lager vanlige objekter.** Mellomleddene settes inn i utdataene som skrevne argumenter
  (`Definition::Inline`), uten skjulte objekter. Lar det seg ikke skrive (sted, tekst eller funksjon
  med mellomledd), eller gir den skrevne formen noe annet enn leddene hver for seg, lages
  mellomleddene som skjulte hjelpeobjekter. Dokumentet avhenger derfor aldri av at verktøyet finnes:
  å slette eller endre et verktøy rører ingen objekter. Ingen ny `Definition`-variant.
- **Kommandoformen** `M = Navn(A, B)` leses av api-laget før parseren; argumentene er objektnavn, og
  kallet må stå alene. Navnet kan ikke være en innebygd kommando. Verktøyene står ikke i
  `commands_help`-registeret; autoforslagene merker dem `tool`.
- **Lagring:** dokumentets verktøy i `customTools` i `.skcas`, appens bibliotek i `tools.json` i
  datamappen, deling som `.skverktøy` (zip med `tools.json`). Dokumentets går foran bibliotekets.
  Verktøyendringer er ikke i angreloggen. Under eksamen er biblioteket skjult og import sperret.
- **Animasjonseksport** (`animate`, `raster`): tegnelisten rasteriseres i Rust med `tiny-skia` (uten
  SIMD) og medfølgende skrifter ([lisenser](lisenser-skrifter.md)); `raster.rs` og `svg.rs` er hver
  sin `Surface` i `shapes.rs`, der mål, punktformer og hvilke deler hvert tegneelement består av
  står ett sted. Motoren kjører én kommando om gangen, så eksporten er en jobb:
  `anim_start` tar et øyeblikksbilde, `anim_step` tegner noen bilder om gangen (framdrift og avbryt),
  `anim_save` skriver GIF eller PNG-zip dit brukeren velger. Spor tegnes ikke i animasjonen.

## Filer, grenser og appdata

- **Gjeldende filformat er 3.2** (`FormatVersion::CURRENT` i `skolecas-doc/src/model.rs`): oppgaver
  (3.0), svar, figurutsnitt og ●/○ per deloppgave (3.1) og valget om CAS-loggen legges ved PDF-en
  (3.2). Filer i 2.x avvises med en lesbar melding.

- **Alt som kan lagres, skal kunne åpnes.** Det brukeren skriver tolkes med `parse`/`parse_with`; tekst
  fra filer med `parse_stored`, som har romsligere grenser (lengde, tegnenheter, nøsting og høyden på
  syntakstreet; lange lister gjør treet bredt, ikke dypt). Før et dokument lagres til fil, tolkes
  alle tekstene på nytt (`document::check_saveable`); går det ikke, blir den gamle fila stående.
  Sikkerhetskopien skrives uten denne kontrollen (den ville kostet for mye hver gang). Kode som
  tolker lagret kanonisk tekst, skal bruke `parse_stored`.
- **Ressursgrenser** (`skolecas-doc/src/limits.rs`) gjelder både ved lesing og lagring.
- **Skriving:** all appdata og alle eksporter går gjennom `skolecas_doc::write_atomic`. En uleselig
  fil i datamappen flyttes til `*.damaged` og meldes til grensesnittet (`app_notices`); lar den seg
  ikke flytte, overskrives den ikke. Kan bare noe av en fil leses, flyttes originalen til side og
  det leselige skrives tilbake.
- En sikkerhetskopi fra forrige kjøring fjernes bare når brukeren har svart (`Host::recover`).
- Dype trær behandles rekursivt, så åpning, lagring og eksport kjøres på en tråd med stor stakk
  (`skolecas-api/src/deep.rs`).
- Ukjente felt fra en nyere underversjon beholdes, også nede i dokumentet (unntakene står i
  `skolecas-api/tests/file_compat.rs` og `preserved.rs`), og brukeren får beskjed.

## Skallet: motorkø, panic og avslutning

- **Hovedtråden venter aldri på motoren.** Den leser eksamensflagget fra `AppState`, prøver låsen
  uten å vente (`rpc::try_lock`), og legger resten i motorens kø (`src-tauri/src/engine.rs`):
  kommandoer, eksamenshendelser (med tidspunktet de skjedde) og automatisk sikkerhetskopi.
- **Panic stopper ikke motoren.** Alt går gjennom `rpc::call_guarded`/`rpc::guarded` (også i
  testserveren) og `rpc::call_file`. Svaret er `enginePanic`, som grensesnittet oversetter.
  `Construction::edit` ruller selv tilbake en endring; i tillegg forkastes åpne grupper
  (transaksjoner og bevegelser går tilbake til der de begynte), påbegynte verktøy og eksporter.
  Kan dokumentet ikke skrives ut etterpå, røres ikke sikkerhetskopien. Tas en panic utenfor vernet,
  rydder neste `rpc::lock`. `test_panic` finnes bare i debug-bygg.
- **Filkommandoer går ikke i køen som jobber** (API-9). Da ville motoren stått stille mens
  filvelgeren er framme. I stedet kjøres de på en egen tråd med motorens stakk, etter at alt som alt
  står i køen er utført, og tar låsen i korte perioder. Byttes dokumentet mens velgeren står, avvises
  lagring og import (`Host::same_document`). Alternativet, å dele hver filkommando i jobber før og
  etter velgeren, er mulig senere, men krever at alle filkommandoene skrives om.
- **Avslutning:** vinduets lukkeknapp og menyvalget går gjennom `exam_policy::window::closing`. «Avslutt» i Dock
  og utlogging på macOS gir ingen Tauri-hendelse (`ExitRequested` uten kode kommer først når siste
  vindu er borte), så `quit_macos.rs` gir app-delegaten `applicationShouldTerminate:`, med samme
  beslutning.

## Søk på grafer

- `Nullpunkt(f)`, `Ekstremalpunkt(f)`, `Skjæring(f, g)` og forslagsknappene gjelder **hele
  tallinja**. CAS eier matematikken (`skolecas_cas::graph_points`, samme kode som kommandoene
  `Nullpunkt`/`Ekstremalpunkt`); geo, skjermleseren og CAS-visningen spør den og regner ikke selv.
  Lar likningen seg ikke løse for hele tallinja (uendelig mange, uløst), søkes det numerisk i
  definisjonsmengden (`f(x) := …, 0 <= x <= 5`) eller, uten domene, i **det synlige utsnittet**
  (`GraphPoints::needs_view`, `skolecas_cas::graph_points_in`, `Construction::set_search_view`),
  og punktene merkes (`ObjectDto::searched`). Utsnittet er ikke en redigering: det gir ingen
  revisjon og ingen angring (som `degrees`), og `set_view_state` svarer `ViewAck::refresh` når
  punkter flyttet seg. Dokumentet lagrer utsnittet i `views.graphics.viewport`, så punkter uten
  eksakt svar og uten domene (`sin(x)`) kan se annerledes ut når filen åpnes med et annet utsnitt.
  Eksakte svar og punkter på funksjoner med domene er uavhengige av utsnittet.
  Har likningen en **generell løsning med heltallsparameter** (`sin(x) = 0`, `cos(x) = 0` for
  topp og bunn), løser CAS den én gang for hele tallinja og svarer med familier
  (`GraphPoints::families`, `PointFamily`: `x(k)` lineær i `k`). Geo husker det svaret (som alle
  svar for hele tallinja) og setter inn heltallene som gir punkter i utsnittet
  (`GraphPoints::in_view`, ingen ny løsning per panorering). Punktene er eksakte, ikke merket
  tilnærmet, og utsnittet velger bare hvilke av dem som vises; høyst `MAX_FAMILY_POINTS` (100)
  punkter, de nærmest midten, og svaret er da uferdig. Et numerisk søk i utsnittet brukes bare
  uten eksakt form (`x + e^x`), eller når en familie ikke er lineær, `f'` også har endelige
  nullpunkter eller knekk (topp/bunn), eller definisjonsmengden gjør medlemmer udefinerte på en
  måte som ikke er en grense på `k` (`tan`).
  Med en lukket definisjonsmengde gir de samme familiene den endelige listen eksakt
  (`f(x) := sin(x), 0 <= x <= 2π` gir `{0, π, 2π}`). En halvåpen definisjonsmengde
  (`x >= 0`) gir familiene med en grense på heltallet (`PointFamily::low/high/except`, funnet av
  `solve::family_limits`: medlemmene prøves, og bare halvlinjer og få unntak godtas), så grafen
  viser eksakte punkter bare der funksjonen er definert. Samme grense står i svaret
  (`x = k·π (k ∈ ℤ, k ≥ 0)`; `Root::conditions`, `Når(…, k >= 0, Heltall(k))`). Unntak fra
  nevnere gir `k ≠ 0`. `Løs(likning, x >= 0)` og `Løs({likning, x > 0}, x)` bruker det samme;
  med grenser på begge sider (`Løs({…, t >= 0, t <= 24}, t)`, også ulikheter) settes
  k-verdiene inn i vinduet (`interval::solve`) og svaret er eksakt. I CAS-visningen gir
  `Nullpunkt(sin(x))` den generelle løsningen på samme form som `Løs`, og `Ekstremalpunkt`,
  `Toppunkt` og `Bunnpunkt` gir `Toppunkt = (π/2 + k·2π, 1) ∨ Bunnpunkt = (3π/2 + k·2π, -1)
  (k ∈ ℤ)`; `Terrassepunkt` har ingen generell form (`cas.infinitelyManyPoints`).
  Svaret har ett tilnærmet-flagg (`GraphPoints::approximate`, `ObjectDto::approximate`).
  Sirkel og kjeglesnitt er geometri og søkes numerisk i geo med samme `roots_in_checked`.
- `Toppunkt(f)`, `Bunnpunkt(f)` og `Terrassepunkt(f)` (CAS, `skolecas-cas/src/analysis.rs`) klassifiserer
  etter fortegnet til `f'`; `Ekstremalpunkt(f)` gir bare topp og bunn i én liste merket med typen
  (`Toppunkt = (-1, 2)`); terrassepunkt er ikke ekstremalpunkt og finnes bare via `Terrassepunkt`. Kjeglesnittets toppunkt heter `KjeglesnittToppunkt`; `Toppunkt(k)` virker
  fortsatt der argumentet er et kjeglesnitt, og lagrede dokumenter bruker variantnavnet `ConicVertex`.
- Kan det numeriske søket ikke se alt (funksjonen svinger tettere enn det kan følge), sier det fra:
  `GraphPoints::complete` (num: `roots_in_checked`, over 1000 røtter er uferdig), `GeoObject::search_incomplete` og `incomplete` i
  DTO-ene.
- Et slikt punkt lagres uten intervall (`Nullpunkt(f, 2)`). Intervallformen
  (`Nullpunkt(f, a, b)`, også for `Ekstremalpunkt`, `Toppunkt`, `Bunnpunkt`, `Terrassepunkt` og
  `Vendepunkt`) er fjernet: definisjonsmengden hører til funksjonen. Skrives den, gir CAS og
  algebrafeltet feilen `cas.intervalRemoved`. Eldre filer med intervallet åpnes uendret
  (`Definition::removed_interval`); objektet har ingen verdi og viser den samme feilen til
  brukeren legger domenet på funksjonen. `Integral`, `NLøs`, `Løs` med intervall og `Sum` har
  fortsatt sine intervaller.

## Tall, vinkler og resultatform

Motoren bestemmer hvordan tall skrives og leses; grensesnittet viser ferdige strenger.

- **Desimaltegnet er punktum** i all inndata og visning. Komma skiller argumenter og listeledd.
  Ser et komma ut som et desimaltegn i tekst som ikke kan leses, svarer parseren «Bruk punktum
  som desimaltegn: 2.5» (`skolecas_expr::decimal_comma`, feilkode `decimalComma`). Tallfelt i
  grensesnittet er tekstfelt som leses av motoren (`number_fields`, `DecimalInput.tsx`).
  Regnearket lagrer tall med komma som tekst og melder fra (`sheet_use_points` gjør dem om).
- **Én formateringsmodul**, `skolecas_expr::format`: avrunding, tierpotens (utenfor
  `10^-7 ≤ |v| < 10^15`), `?` og `∞`. CAS-rader, regneark, tabeller, statistikk, sannsynlighet,
  eksport og opplesning går gjennom den. Ikke formater tall i TypeScript.
- **Resultatlinjer**: `ObjectDto`, `CasRowDto` og `CalcDto` har `result: Vec<ResultLine>` med
  tegnet (`=`, `≈`, `→`, `✓`) og verdien. Eksakt er standard. Regelen for når `≈` står i tillegg
  ligger i `skolecas_api::result` (modulkommentaren) og testes i `tests/numbers.rs`.
- **Desimaltall i en CAS-rad gir desimalsvar** (brukerens valg 2026-12-07: oppgaver med
  desimalkoeffisienter er praktiske oppgaver med målte tall). Står et desimaltall i raden, eller
  i en definisjon raden bruker, skrives svaret med desimaler (`skolecas_cas::decimalize`, kalt i
  `skolecas_api::cas_rows::run`) og får tegnet `≈` når verdien er avrundet. Heltall,
  heltallseksponenter og røtter står som de er; `Deriver(0.5x^2, x)` gir `x`. Definisjonen en rad
  lager lagres i desimalform, så regelen følger den videre. Rader uten desimaltall regnes og
  vises eksakt som før. Motoren regner likevel eksakt inni: et desimaltall er et eksakt tall, og
  flyttall ville gitt falske nullpunkter og feil fortegn i `Ekstremalpunkt` og `Løs`. Bare
  leddene i `Sum` med desimaltall regnes som flyttall (`geo::symbolic::evaluator::series`). Kan
  svaret ikke skrives med desimaler, står det eksakte svaret. Eksponentialfunksjoner med store
  eksponenttall (`e^(-0.368t)`, `e^(-60k)`) er én generator i `mpoly` (`Gens::unit`), ikke et
  polynom av grad 46 eller 60.
- **Regresjon**: statistikkdialogen i regnearket, regresjonsvisningen i CAS, objektet i grafikken og
  forklaringen bruker samme avrundede formel
  (minst fem gjeldende siffer, flere når modellen ellers slutter å passe).
- **Én vinkelenhet per dokument** (`DocSettings::angle_unit`) for CAS med grafikken, 3D,
  Kalkulator, tabeller og regneark. `standard` regner i radianer og viser målte vinkler i grader;
  `radians` viser også vinklene i radianer; `degrees` regner i grader. Den symbolske motoren
  regner alltid i radianer, og oversettingen ligger bare i `skolecas_geo::angles`
  (`radian_form` inn, `read_back` og `decimal` ut).

## Grensesnittets tilstand og kontrakten mot Rust

- **Modultilstand som hører til ett dokument** (utkast, merking, åpne dialoger, valg som ikke
  lagres i Rust) **skal melde seg med `onNewDocument`** (`ui/src/documentScope.ts`), som nullstiller
  den når et annet dokument tar over. Holder modulen endringer i kø, melder den seg også med
  `onPendingEdits`, så de sendes før dokumentet byttes. Tilstand i en komponent trenger ingenting:
  arbeidsflaten bygges opp på nytt.
- **Kontrakten genereres.** `ui/src/generated/` skrives fra Rust og redigeres aldri for hånd. En ny
  rpc-kommando føres i `skolecas_api::contract` (`READ_COMMANDS` eller `WRITE_COMMANDS`, eventuelt
  `SUPERSEDABLE_COMMANDS`/`SUPERSEDABLE_READS`/`SHELL_COMMANDS`), og lesekommandoer får eksempelargumenter i
  `tests/contract/commands.rs`. En ny DTO føres i `TYPES` i `tests/contract/main.rs`; et svar skrives som en type
  med `Serialize`, ikke med `json!`, og et felt med faste verdier som en enum. Skriv filene
  med `UPDATE_TS=1 cargo test -p skolecas-api --test contract`; testen feiler ved drift.
- **Én henting per endring.** `ui_snapshot` gir objektene, dokumenttilstanden og listene som er
  endret (CAS-rader, egne verktøy). Tilstand som alle paneler trenger, legges der framfor som en ny
  henting per revisjon. Grensesnittet sender merkene fra forrige svar (`Known`). `objects` og
  `casRows` kommer som endringer (`kind: "changes"`: nye og endrede elementer, id-ene som er borte
  og rekkefølgen når den er ny; radene etter plass og lengde) når merket stemmer med det motoren
  sendte sist (`Host::sent`) og omfanget er det samme (dokument, oppgave, flate, angre og gjøre
  om). Ellers, og første gang, kommer hele lista (`kind: "all"`). `subtasks` og `tools` sendes
  bare når de er endret. Merkene er tellere for kjøringen, ikke hasher av innholdet, så et tapt
  svar eller et kall uten merker gir hele lista neste gang. Flettingen i grensesnittet står i
  `ui/src/listChanges.ts`; passer endringene ikke, hentes alt på nytt.
- **Bevegelse.** Verdier som dras sendes med `dragSender` og avsluttes med `release` (`state.ts`).
  Henting som ikke trenger å følge hvert bilde (forslag, opplesning, utklipp) abonnerer på
  `calmRevision`, ikke `revision`. `e2e/ytelse.test.mjs` fester hvilke kall et dragsteg gir.
  Draing på 2D-lerretet følger `pointerrawupdate` der nettleseren har den (Chromium, WebView2), så
  steget ikke venter på neste bilde før det sendes. Tegnelistene følger `drawRevision`, som ved en
  ren flytting øker før øyeblikksbildet hentes, så `draw_list` sendes rett etter `ui_snapshot`.
  `state.ts` beholder objektene, radene og oppgavene som er uendret i et nytt øyeblikksbilde (samme
  referanse), så bare det som er endret, regnes ut på nytt i grensesnittet. For endringer gjør
  flettingen det; den dype sammenligningen (`kept`) brukes bare på hele lister og oppgavene.
  Verdiene regnes i motoren: knotten dras med pekerens plass på sporet (`drag_slider`), og en
  animert glider får tiden bildene har tatt (`sweep_slider`; farten og vendingen står i
  `session/slider.rs`). Grensesnittet eier bare bildetakten, også de rolige hoppene.
- **Grafikkvisningene.** `GraphicsView.tsx` og `SpaceView.tsx` setter sammen hver sine moduler i
  `ui/src/graphics/` og `ui/src/space/` (pekere, taster, innhold). Det 2D og 3D gjør likt, står
  ett sted: hjul, klyp og klikkterskel i `canvasGestures.ts`, de felles tastene og hakket et punkt
  flyttes med i `canvasKeys.ts`, hjørneknappene i `ViewCorner.tsx` og `HistoryCorner.tsx`.
- **Rekkefølge mot motoren:** bruk `serial`, `coalescing` eller `newest` fra `ui/src/queue.ts`.
- **Valg som huskes i nettleseren** står i `ui/src/choices.ts`.
