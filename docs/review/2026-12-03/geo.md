# Kodegjennomgang: crates/skolecas-geo

Gren `main` (12ff413). Kun lesing; repoet er ikke endret. `cargo test -p skolecas-geo` er grønt.
Funn merket **bekreftet** er gjenskapt med en liten testcrate utenfor repoet (via det offentlige API-et til
`Construction`), eller er entydige fra koden når det står «bekreftet (kodelesing)». **Mistenkt** er ikke gjenskapt.
Kjernen ble lest bredt, men ikke hver linje: `conic/define.rs`, `conic/sample.rs`, `space/command.rs`,
`space/scene.rs`, `shapes.rs`, `primitives.rs`, `naming.rs`, `angles.rs`, `look.rs` og `style.rs` er bare skummet.

Låste kontrakter: jeg fant **ingen egen flyttallsevaluator** (`Env`-implementasjonene `GeoEnv`, `graph::Closure`
og `angles::Degrees` utvider `eval_f64`), ingen skjult andre objektlager, og nesten ingen `unwrap`/`panic` utenfor
tester (to `expect` i `naming.rs`, én `unreachable!` i `symbolic.rs:609`; ingen nås av brukerinput).

---

## Kritisk

### GEO-1 — Et objekt med et kommandonavn gjør dokumentet uleselig og låser avhengige objekter
- **Alvorlighet:** kritisk · **Kategori:** feil · **Bekreftet** · **Innsats:** S–M
- **Sted:** `lists.rs:164` (`claims`), `fit.rs:56` (`claims`), `distributions.rs:48` (`claims`), `construction.rs:700` (`insert_at`) / `:874` (`rename`) (ingen sjekk), `record.rs:77` (`import_with`, parserkontekst med alle navn), `naming.rs:75` (`is_valid_name`)
- **Bevis:**
  1. `l = {1,5,9}`, `m = Snitt(l)`, `Snitt = 3` → godtas. Deretter: `l = {2,4,6}` feiler («Snitt» er et tall …), og `export` → `import` gir `objektet «m» kunne ikke leses: ukjent navn «Snitt»`.
  2. Samme med `Element = 2` etter `Element(l, 2)`, `Sorter = 2` etter `Sorter(l)`, `Binomisk = 3` etter `2 Binomisk(10, 0.5, 3)`.
  3. Via navnebytte: `k = 3`, gi `k` navnet `Snitt` → `Ok`, men fila kan ikke lastes.
  4. `Sum(x) = 2x` etter `m = Sum(l)`: fila lastes, men `l` kan ikke lenger redigeres.
- **Delvis reservasjon finnes alt:** `Median`, `Avstand` og `Vis` avvises som navn. `naming.rs:75` `is_valid_name` reserverer krok-, tegne-, handlings-, rom-, kurve-, ODE- og innebygde funksjonsnavn, men ikke liste-, regresjons- og fordelingsnavnene over.
- **Årsak:** «brukerens navn går foran» avgjøres på nytt ved hver utregning, men eksisterende objekter får verken nye foreldre eller ny tolkning. Ved lasting er navnet kjent fra start, så den lagrede teksten tolkes annerledes. `api/document.rs:343` avviser hele dokumentet ved første feil.
- **Tiltak:** Utvid reservasjonen i `is_valid_name` til liste-, regresjons- og fordelingsnavnene (enklest), eller avvis i `insert_at`/`rename` når et eksisterende objekt kaller navnet som kommando. Vurder tolerant lasting av gamle filer. Legg til rundtur-test (export→import) for hvert registernavn.

## Høy

### GEO-2 — Symbolsk hukommelse gir gammelt svar for `Forklaringsgrad`
- **Alvorlighet:** høy · **Kategori:** feil · **Bekreftet** · **Innsats:** S
- **Sted:** `memo.rs:53` (`key`), `memo.rs:28` (`names`), `symbolic.rs:599` (`Evaluator::regression`, leser `lookup.definition(f)`), `symbolic.rs:964` (`StateLookup::definition`)
- **Bevis:** `A=(1,1+d)`, `B=(2,2-2d)`, `C=(3,3+d)`, `l={A,B,C}`, `f(x)=RegLin(l)`, `r = Forklaringsgrad(f) + 0*Sum(1/k^2, k, 1, 400)` (tillegget gjør bare at svaret koster > 200 µs og huskes). Regresjonslinjen er `y = x` for alle `d`. Etter `d = 2, 3, 0.5, 4` viser `r` fortsatt **0,25**; fasit er 0,077 / 0,036 / 0,571 / 0,020 (`regression_r_squared` gir riktig).
- **Årsak:** Nøkkelen bygges av `binding(name)`, mens `Forklaringsgrad(f)` også leser `definition(f)` og dermed dataene `l`, som ikke er med. Modulkommentaren lover at nøkkelen dekker alt motoren kan slå opp. Uten tillegget slår feilen inn når regresjonen selv koster nok (mange punkter / treg maskin), altså ikke-deterministisk.
- **Tiltak:** La `memo::names` følge `lookup.definition(name)` (ta teksten med i nøkkelen og gå videre i navnene der), og utvid memo-testen med dette tilfellet.

### GEO-3 — `Expr::Matrix` glemmes av de håndskrevne tregjennomgangene
- **Alvorlighet:** høy · **Kategori:** feil / duplisering · **Bekreftet** (navnebytte og radinnsetting) · **Innsats:** S–M
- **Sted:** `expression.rs:638` (`rename_references`, `_ => {}`), `sheet.rs:462` (`shift_references`), `macros.rs:237` (`substitute`, `other => other.clone()`), `macros.rs:220` (`nodes`)
- **Bevis:** `a = 2`, `M = [[a,1],[0,1]]`: navnebytte `a → q` feiler med `UnknownName("a")` — `a` kan aldri få nytt navn. `M = [[A1,1],[0,1]]` + sett inn rad øverst: `M` viser fortsatt `A1` (nå tom) og blir udefinert. Egne verktøy med matriseledd bytter trolig ikke plassholdere (mistenkt, samme kodemønster). `Interval` mangler også.
- **Duplisering:** minst fem egne rekursjoner over `Expr` i crate-en; `lists.rs:367` `replace` og `symbolic.rs:178` `rewrite` er identiske funksjoner.
- **Tiltak:** Én mutabel/immutabel besøker (helst `children_mut`/`map_children` i `skolecas-expr`), og fjern `_`-grenene slik at nye AST-varianter gir kompileringsfeil.

### GEO-4 — Redigering og inntasting tolker kommandoer ulikt
- **Alvorlighet:** høy · **Kategori:** feil / duplisering · **Bekreftet** · **Innsats:** M
- **Sted:** `input.rs:324` `input_command` vs `input.rs:409` `edit_input`, `command.rs:656` `takes` (to separate kopier av samme fordeling; `edit_input` mangler `graph_command`, `inline_graph_command`, `input_action`, `space::split`); brukt fra `api/session.rs:398` og `api/props.rs:163`
- **Bevis:** Rediger punktet `P` til `P = Nullpunkt(f)` → `Ok`, men objektet blir stille en **liste** (CAS-tolkning), mens samme inntasting lager punkter. `Q = Skjæring(f, g)` og `Q = Skjæring(f, g, 1)` ved redigering gir feilen «Skjæring forventer to objekter som kan skjære hverandre», selv om inntasting av `Skjæring(f, g)` virker. Redigering til `Vis(P)`/`Farge(P,"rød")` gir den misvisende feilen `Cycle`.
- **Tiltak:** Én `classify(expr) -> Intent`-funksjon som både `input` og `edit_input` bruker; `edit_input` velger så «første/valgte løsning» eller gir tydelig feil. Tabelldrevet test: input(x) og edit_input(x) gir samme type.

### GEO-5 — Kommandonavn klassifiseres i over ti registre med håndholdte prioritetskjeder
- **Alvorlighet:** høy · **Kategori:** struktur / duplisering · **Bekreftet (kodelesing)** · **Innsats:** L
- **Sted:** `command.rs:656` (`takes`) og `SPECS` i samme fil, `construction.rs:1232` (`command_head`), `lists.rs:96`, `fit.rs:51`, `symbolic.rs:99` (`family`), `matrices.rs:9`, `space/command.rs` `TABLE`, `expression.rs` `HOOKS`/`CURVE`/`TEXT`, `lists.rs` `NAMES`, `vectors.rs` `FUNCTIONS`, `fit.rs` `NAMES`, `symbolic.rs` `SERIES` + `family()` (strengmatch på CAS-navn), `matrices.rs` strenglister, `ode.rs`, `actions.rs` `ACTIONS`, `distributions.rs`
- **Bevis:** Kjeden «er kommando og ikke distributions/shapes/vectors/space» står tre ganger (`command::takes`, `input_command`, `edit_input`) i ulik rekkefølge. `command_head` (`construction.rs`, slutten) har enda en liste. Rekkefølgen `symbolic → space → lists → vectors → …` ligger implisitt i `expression::check`, `walk`, `compute::expression_value`, `GeoEnv::call_expr`, `free_names`. GEO-1, GEO-4 og GEO-9 er følger av dette.
- **Tiltak:** Ett register: navn → {domene, arity/typepredikat, check, eval, binder variabler}, med én `resolve(state, name, args)` som alle bruker. Kan gjøres trinnvis (start med `resolve`, la tabellene ligge).

## Middels

### GEO-6 — Navnet i `N = Nullpunkt(f)` kastes
- **Kategori:** feil · **Bekreftet** · **Innsats:** S · **Sted:** `input.rs:324` `input_command` (`return self.graph_command(kind, &ids)` — `name` brukes ikke)
- **Bevis:** `N = Nullpunkt(f)` lager `A`, `B`; `S = Skjæring(f,g)` lager `C`, `D`; `T = Ekstremalpunkt(f)` lager `E`. Derimot gir `U = Skjæring(f, y = 2)` (inline-veien) `U`, `F`. Er `N` navnet på et eksisterende objekt, redefineres det heller ikke.
- **Tiltak:** Send navnet til `graph_points` (første punkt får det), og håndter eksisterende navn som i den vanlige veien.

### GEO-7 — Innsetting/sletting av rader flytter ikke referanser i vilkår, farger og tekster
- **Kategori:** feil / robusthet · **Bekreftet** (vilkår og tekst) · **Innsats:** S–M · **Sted:** `sheet.rs:521` `shift_sheet` (bare `definition.expr_mut()`), `sheet.rs:462` `shift_references` (`Expr::Text` → `_`)
- **Bevis:** Punkt med vilkår `A1 > 0` (A1 = 7); sett inn rad øverst → vilkåret er fortsatt `A1 > 0`, punktet forsvinner. `Tekst("verdi %A1", …)` peker fortsatt på `A1`, mens `Q = (A1, 0)` korrekt blir `(A2, 0)`. `color_rule` går samme vei (kodelesing). `rename` (`construction.rs:874`) behandler derimot vilkår og farge.
- **Tiltak:** Én funksjon `for_each_expr_mut(object)` (definisjon, vilkår, fargekanaler, tekstmal) brukt av både `rename` og `shift_sheet`.

### GEO-8 — Skrevne argumenter gir O(n·m) per omregning
- **Kategori:** ytelse · **Bekreftet (målt, optimaliserte avhengigheter)** · **Innsats:** M · **Sted:** `inline.rs:177` `build`, `inline.rs:102` `add_temporary` (kloner hele `State`, og `Arc::make_mut(&mut scratch.names)` kopierer hele navnetabellen), samme i `check_argument`/`argument_value`
- **Bevis:** Dra ett punkt med n avhengige linjer, tid per steg: navngitte argumenter 28 µs (100) / 55 µs (200); `Linje(A, (i, 1))` 0,41 ms (100) / 1,3 ms (200) / **5,2 ms (400)** — før sampling og tegneliste. Egne verktøy produserer nettopp `Inline`-utdata. Arkitekturen nevner kopien, men navnetabellkopien kommer i tillegg.
- **Tiltak:** Lagbasert kladd (overlay med midlertidige objekter/navn over `&State`), eller kopier bare forfedrene (slik `locus::Plan::scratch` gjør) og slå sammen navnene lat.

### GEO-9 — `Element(l, n)` med variabel indeks får feil statisk type
- **Kategori:** feil · **Bekreftet** · **Innsats:** M · **Sted:** `lists.rs:727` `item_kind` / `lists.rs:780` `static_kind` (ikke-konstant `n` → «felles type», ellers `Number`)
- **Bevis:** `l = {A, 7}`, `n = 2`, `w = Element(l, n)`, så `n = 1`: `kind = Number`, `value = Point(1,2)`. Typer analyseres bare ved opprettelse/omdefinering. **Mistenkt (ikke gjenskapt):** `reanalyze` (`construction.rs:264`, kalt i `:865` og `:916`) ser på `effective_expr` før omregning, så avhengige objekter kan få type ut fra foreldede verdier.
- **Tiltak:** Avvis blandede lister med variabel indeks, eller gjør verdien `Undefined` når typen ikke stemmer med `object.kind`.

### GEO-10 — `Tilnærm(M)` på matrise gir udefinert tall
- **Kategori:** feil / duplisering · **Bekreftet** · **Innsats:** S · **Sted:** `matrices.rs:7-25` (`MATRIX_ANSWER`/`REWRITES` kopierer CAS-aliaser; `tilnærm` mangler), jf. `skolecas-cas/src/command.rs` `["numerisk","numeric","tilnærm"]`
- **Bevis:** `Numerisk(M)` → `Matrix`; `Tilnærm(M)` → `Number`, `Undefined`. `symbolic.rs` `family()` har samme drivfare: ukjente aliaser faller stille til `Family::Rewrite`.
- **Tiltak:** La `skolecas-cas` eksportere kommandofamilie/resultattype per navn; fjern strenglistene i geo.

### GEO-11 — Polynomgrad og koeffisientuttrekk finnes i flere varianter
- **Kategori:** duplisering · **Bekreftet** · **Innsats:** M · **Sted:** `expression.rs:294 degree` + `linear_coefficients`, `space.rs:239 is_linear::degree`, `conic/expr.rs:23 degree` + `polynomial`
- **Bevis:** Variantene har allerede skilt lag: `x^1 + z = 1` klassifiseres som `Surface`, `x + z = 1` som `Plane` (rom-kopien mangler `^1`-regelen).
- **Tiltak:** Én `polynomial_degree(expr, vars)` / koeffisientuttrekk (gjerne i `skolecas-expr` eller `cas`).

### GEO-12 — Geometrisk sted avhenger av klokka
- **Kategori:** robusthet · **Mistenkt** (kodelesing) · **Innsats:** M · **Sted:** `locus.rs:45` `FINE.time = 500 ms`, `locus.rs:348` `sample`, `locus.rs:493` `refresh` (returnerer `None` hvis første runde ikke rekker; ellers kuttes forfiningen ved tidsfristen), `refresh`
- **Bevis:** Ved `policy == None` lagres `Memo { fine: true }` selv når `lines == None`, så stedet blir stående `Undefined` til noe det bygger på endres; ved delvis forfining kan angre/lasting gi en annen kurve enn før. `capture_tool` må av samme grunn hoppe over steder i likhetssjekken (`macros.rs:410` `capture_tool`, `:506`).
- **Tiltak:** Begrens på antall utregninger i stedet for tid for den fine kurven; ikke merk mislykket sampling som `fine`.

### GEO-13 — `construction.rs` (1246) og `symbolic.rs` (1300) er blitt samlesekker; `Tool::build` og `compute` er store match-er
- **Kategori:** struktur · **Bekreftet** · **Innsats:** M–L
- **Sted:** `construction.rs:700`, `:874`; `symbolic.rs:599`, `:964`; `tools.rs:605` (`ToolSession::build`); `command.rs:156` (`SHAPE_TAGS`), `:611` (`expected`); `compute.rs:393` (`evaluate`)
- **Bevis:** `construction.rs` har objektmodell, tre varianter av graftraversering, historikk/grupper/gester, CRUD, navnebytte, glidere, draing, parserkontekst. `symbolic.rs` har offentlig `Lookup`, evaluator, serier, regresjon, ODE, `StateLookup`, navneskanning og typeregler. Ny definisjonsvariant må føyes inn i `Definition::{object_parents,expr,expr_mut}`, `analyze`, `try_evaluate`, `command::{SPECS,parts,assemble,expected,SHAPE_TAGS}`, `ToolSession::build`. `command::expected` har `_ => "et kjeglesnitt"` som fallback, og `assemble` sender ukjente tagger til `conic::assemble`. 70/47/37/35 `// --- blokk ---`-markører i hhv. `symbolic.rs`, `expression.rs`, `command.rs`, `construction.rs` er flettestøy fra bølgene.
- **Tiltak:** Del i `history/gesture`, `drag`, `rename`, `graph_order`; `symbolic/{evaluator,state_lookup,scan,kinds}`. La `Spec` bære forventningstekst og konstruktør (da forsvinner `expected` og `SHAPE_TAGS`). Fjern markørene.

## Lav

### GEO-14 — `set_degrees` inne i en gruppe som avbrytes gir foreldede verdier
- **Kategori:** feil · **Bekreftet** på `Construction`-nivå; i appen går `set_degrees` via `api/settings.rs:102` `configure`, og kallene jeg så (`:223` etter `end_gesture`, `:238`, `session.rs:846`, `document.rs:344`) ser ikke ut til å ligge i en gruppe · **Innsats:** S · **Sted:** `construction.rs:607` `cancel_group`, `:591` `end_group`, `modes.rs:81` `sync_mode`
- **Bevis:** `a = sin(90)`; `begin_group; set_degrees(true); cancel_group` → `degrees() == true`, men `a = 0.894` (radianverdien). **Tiltak:** kall `sync_mode()` i `cancel_group` (og `end_group` når revisjonen gjenopprettes).

### GEO-15 — Egen numerikk i geo, og `R²` regnet to steder med ulik oppførsel
- **Kategori:** duplisering · **Bekreftet (kodelesing)** · **Innsats:** S–M · **Sted:** `conic/solve.rs:23` `real_roots` (polynomrøtter), `conic.rs:469 minimize` (gyllent snitt) hører hjemme i `skolecas-num`; `fit.rs:156` `r_squared` vs `skolecas-num/src/regression.rs:169-182` `fit`
- **Bevis:** Er alle y like, gir `num` 1 ved perfekt tilpasning og ellers NaN (med toleranse), mens `fit::r_squared` regner `1 − res/total` uten vern: NaN ved `0/0`, −∞ når `res > 0`. **Tiltak:** flytt til `num` og bruk én `r_squared(points, predict)`.

### GEO-16 — Tre nesten like klikkverktøy-maskiner
- **Kategori:** duplisering · **Bekreftet (kodelesing)** · **Innsats:** M · **Sted:** `tools.rs:402` `ToolSession` (`forget_deleted` `:533`), `macros.rs:659` `CustomToolSession`, `space/tools.rs:43` `SpaceToolSession` (`forget_deleted` `:96`)
- **Bevis:** hver har egne `forget_deleted`/`alive`, gjentakssjekk, «opprett ventende punkter og bygg som ett steg». **Tiltak:** felles `Picks`-type.

### GEO-17 — Graftraversering skrevet flere ganger
- **Kategori:** duplisering · **Bekreftet (kodelesing)** · **Innsats:** S · **Sted:** `construction.rs:154` `closure` / `:228` `affected` (samme DFS), `:228` / `:167` `topological_order` (samme Kahn); egne forfedresøk i `locus.rs:138` `ancestors`, `macros.rs:380` `tool_ancestors`, `macros.rs:410` `capture_tool`
- `children()` bygges for hele grafen ved hvert dragsteg (målt uproblematisk: 55 µs ved 200 objekter). **Tiltak:** `topo(subset)` + `ancestors(ids)` ett sted.

### GEO-18 — Død kode og småuryddigheter
- **Kategori:** død kode · **Bekreftet (kodelesing)** · **Innsats:** S
- `compute.rs:395` + `locus.rs:472` `evaluate`: `compute::evaluate` kalles bare fra `State::refresh`, som returnerer tidligere for `Locus`, så grenen nås aldri.
- `Deferral::costs` (`defer.rs:37`) ryddes ikke ved sletting (`delete_many` fjerner `pending` og `loci`).
- `add_point3` (`space.rs:389`) og `ToolSession::set_tolerance` (`tools.rs:470`) har ingen kall utenfor definisjonen i arbeidsområdet.

### GEO-19 — Hull i testene
- **Kategori:** test · **Bekreftet** · **Innsats:** S–M
- `memo.rs:108` `the_key_follows_everything_the_engine_can_reach` prøver bare `a` nådd gjennom `f`; dekker ikke `definition()` (GEO-2).
- Ingen rundtur-/navnebyttetester for matriser (GEO-3) eller skygging av kommandonavn (GEO-1); ingen test sammenligner `input` med `edit_input` (GEO-4).
- `actions.rs:321`: `c.parse("Vis = 3").map_or(true, …)` består uansett om det er parsing eller inntasting som avviser, og kontrollerer ikke feilen.
- `capture_tool` (`macros.rs:506`, `:539-543`) sammenligner verdier via `format!("{:?}")` og unntar sted og tekst, så de to typene verifiseres ikke.

---

## Topp 5
1. **GEO-1** (kritisk): objekt/navnebytte til `Snitt`, `Element`, `Sorter`, `Binomisk` … gjør lagret fil uleselig.
2. **GEO-2** (høy): memo-nøkkelen mangler regresjonsdataene; `Forklaringsgrad` viser feil tall.
3. **GEO-3** (høy): `Expr::Matrix` glemmes i navnebytte/radflytting/verktøymaler; variabel i matrise kan ikke omdøpes.
4. **GEO-4** (høy): redigering tolker grafkommandoer annerledes enn inntasting (punkt blir stille til liste).
5. **GEO-5** (høy): over ti kommandoregistre og tre kopier av fordelingskjeden – rotårsaken bak flere av feilene.

Antall: kritisk 1 · høy 4 · middels 8 · lav 6.
