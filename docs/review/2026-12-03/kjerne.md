# Kodegjennomgang: kjernen (expr, num, sheet, space, doc)

Gren `main` (12ff413). Kun lesing; repoet er ikke endret. «Bekreftet (kjørt)» betyr reprodusert med et eget testcrate utenfor repoet mot de ekte cratene (mest via `skolecas_api::Session`). «Bekreftet (kode)» betyr sikkert ut fra lesing/grep, ikke kjørt. «Mistenkt» betyr ikke verifisert. Stier er relative til `crates/`. Ytelsestall er fra debug-bygg (avhengigheter på opt-level 1). Ett fuzz-program ble ved en feil også bygd med `--release` i mitt eget scratch-mål; resultatene brukt her er ikke avhengige av det.

## Kritisk

### KJ-1 Dokumenter lagres uten feil, men kan ikke åpnes igjen
- **Alvorlighet:** kritisk · **Kategori:** feil/robusthet · **Innsats:** S (strakstiltak), M (skikkelig) · **Bekreftet (kjørt)**
- **Sted:** `skolecas-expr/src/parser.rs:8,48` (`MAX_TOKENS = 1000`), `skolecas-geo/src/record.rs:112` (lasting tolker kanonisk tekst på nytt), `skolecas-api/src/sheet.rs:26,154` (`MAX_ELEMENTS = 5000`)
- **Bevis:**
  - «Lag liste» fra 600 regnearkceller: OK, lagres (4221 byte), lasting gir `objektet «liste1» kunne ikke leses: Uttrykket er for langt.` 400 celler går bra.
  - Punktliste fra 180 rader (to kolonner): samme feil.
  - En skrevet funksjon med mange ledd med implisitt multiplikasjon (`f(x) = 2x(x+0)+3x(x+1)+…`, 120 ledd) godtas, men kanonisk tekst får flere tegnenheter (`*`) og filen kan ikke åpnes.
- **Konsekvens:** Ett slikt objekt gjør hele dokumentet ulesbart. `save` erstatter atomisk en tidligere god fil. Autosikkerhetskopien har samme innhold, og `host.rs:93,126` beholder en kopi som ikke lar seg gjenopprette, så den kan bare forkastes (kode, ikke kjørt).
- **Tiltak:** Egen, mye høyere grense for filtekst (grensen skal verne mot inntasting, ikke mot egne filer). Begrens dybde der det trengs i stedet for antall tegnenheter, og pass på at lister/flate sekvenser ikke teller mot dybde. Legg inn rundturssjekk ved lagring (tolk kanonisk tekst før filen skrives) og tester med 5000 elementer. Vurder også å laste resten av dokumentet når ett objekt feiler (se KJ-11).

## Høy

### KJ-2 Eksponential- og logistisk regresjon svikter når x ligger langt fra origo (årstall)
- **Kategori:** numerikk/feil · **Innsats:** M · **Bekreftet (kjørt)**
- **Sted:** `skolecas-num/src/regression.rs:273` (`a: intercept.exp()`), `Curve::to_expr` (86 ff.), logistisk `a: (b*midpoint).exp()`
- **Bevis:** x = 2005…2020, y = 5·1,5^(x−2012): `RegEksp(l)` gir funksjonen **`0*1.5^x`**, f(2012) = «?», R² = NaN, uten feilmelding. Logistisk regresjon på årstall finner riktig kurve (`c=100, b=0.5, midpoint=2012`), men `a = inf`, `to_expr` gir `None`, og brukeren får «Klarte ikke å tilpasse modellen». Avtakende serier (a → ∞) rammes på samme måte (utledet). Med 3 % vekst blir det `7.4e-26*1.03^x`, som virker, men er ubrukelig å lese.
- **Potensregresjon:** samme mønster (`a: intercept.exp()`, `regression.rs:283`), men virker for rimelige data: eksponent 25 på årstall gir riktig f(2012) = 3 med uleselig a = 7,7·10⁻⁸³; først ved ekstrem eksponent (120) blir det `0*x^120` og «?» (kjørt).
- **Tiltak:** Behold sentrert form (`y = a'·b^(x−x0)`, logistisk med `midpoint`) i både `predict` og `to_expr`; returner `NoFit` når a ikke er endelig og ulik 0. Test med årstall.

### KJ-3 Polynomregresjon gir unøyaktig funksjon fordi koeffisientene ganges ut
- **Kategori:** numerikk · **Innsats:** M · **Bekreftet (kjørt)**
- **Sted:** `skolecas-num/src/regression.rs:236–265` og `to_expr`
- **Bevis:** Grad 4 på x = 2005…2020: `predict(2012)` = 100,00000000000003, men funksjonen brukeren får (`0.01*x^4 - 80.48*x^3 + … + 163878746691`) gir **f(2012) = 99,64** og f(2020) = 204,60 mot 204,96. `to_expr` selv gir 100,000061 i f(2012), så resten av avviket oppstår etterpå, trolig i `geo/fit.rs:141` (`tidy`, som omformer desimalkoeffisientene via `symbolic::number`) (mistenkt årsak; avviket er kjørt). `Polynomial` har allerede en stabil sentrert/skalert form, men den går tapt i `to_expr`. Grad opptil 12 er tillatt.
- **Tiltak:** `to_expr` bør skrive `Σ c_k·(x−x0)^k` når |x0| er stor i forhold til spredningen; ikke rund koeffisienter før evaluering.

### KJ-4 Fil med tomt objektnavn henger motoren og spiser minne
- **Kategori:** sikkerhet/robusthet · **Innsats:** S · **Bekreftet (kjørt)**
- **Sted:** `skolecas-geo/src/record.rs:83` (alle navn legges i `ParseContext` før validering), `skolecas-expr/src/lexer.rs:41,403` (`split_word`)
- **Bevis:** `ParseContext::define_variable("")` + `parse_with("qq")` går i evig løkke (drept av alarm). Et ellers gyldig dokument med `name: ""`, `definition: "qq + 1"` får `load_document` til aldri å returnere; RSS 175 MB etter 3 s og voksende. Tomt navn matcher alltid som «lengste kjente navn» med lengde 0.
- **Tiltak:** Ignorer tomme navn i `define_*` og krev `len > 0` i `split_word`; valider alle navn i `import_with` før konteksten bygges. Test.

### KJ-5 Innebygde funksjoner som parseren godtar, men evaluatoren ikke kan regne
- **Kategori:** feil · **Innsats:** M · **Bekreftet (kjørt)**
- **Sted:** `skolecas-expr/src/builtins.rs:22–29` mot `eval.rs:150–232`; `eval.rs:214` (`nCr`/`nPr` via gamma), `eval.rs:258`
- **Bevis:**
  - `nCr(200,2)` og `nCr(1000,3)` gir NaN (∞/∞) og vises som «?»; riktig svar er 19900. `nPr(200,2)` likeså. CAS-raden bare ekkoer `nCr(200, 2)`.
  - `gcd(12,8)`/`lcm(4,6)`: «?» i algebrafeltet, ekko i CAS (eksakt modus), selv om `cas/src/node.rs:845` har regler for `gcd`.
  - `If(b1,v1,b2,v2,ellers)` tegnes av LaTeX som `cases` (`latex.rs`), men `eval_f64` gir `Arity`; `a = If(2<1,1,3>1,2,3)` vises som «?».
  - `eval_f64` kan ikke `sum`/`product`; det løses utenfor evaluatoren (`geo/symbolic.rs:130`).
- **Tiltak:** Regn `nCr`/`nPr` multiplikativt (ev. via `ln_gamma` for store tall), legg `gcd`/`lcm` og flergrenet `If` i evaluatoren, og lag en test som går gjennom hele `ELEMENTARY + OTHER` og krever evaluering.

## Middels

### KJ-6 `n!=…` leses som «ulik»
- **Kategori:** feil (parser-tvetydighet) · **Innsats:** S · **Bekreftet (kjørt)**
- **Sted:** `skolecas-expr/src/lexer.rs:683`
- **Bevis:** `5!=120` blir `a: 5 != 120` med verdien 1. `5! = 120` (med mellomrom) gir `NotNumeric`/feil. En elev som kontrollerer fakultet får «sant» av feil grunn (`3!=7` er også «sant»).
- **Tiltak:** Etter tall/`)`/navn uten mellomrom: gi en tydelig melding om tvetydigheten, eller les som fakultet + `=` og krev `≠`/`<>` eller mellomrom før `!=`.

### KJ-7 Gamma/potens gir gale tall i grenseområdene
- **Kategori:** numerikk · **Innsats:** S · **Bekreftet (kjørt)**
- **Sted:** `eval.rs:258` (`gamma`), `eval.rs:133`
- **Bevis:** `(-2)!` = **−2,565·10^16** (pol; refleksjonsformelen deler på sin(π·k) ≈ 1e−16) og vises slik i algebrafeltet, mens `(-1)!` gir ∞. `800!` gir NaN i stedet for ∞ (∞·0). `(-8)^(1/11)` = NaN, mens `(-32)^(1/5)` = −2 (bare nevnerne 3,5,7,9).
- **Tiltak:** `gamma`: NaN for ikke-positive heltall, ∞ for x > 171,6. Potens: kjenn igjen rasjonale eksponenter med odde nevner generelt (helst fra det eksakte treet, ikke fra flyttallet), eller dokumenter grensen.

### KJ-8 Udefinert (NaN) regnes som sant eller forsvinner
- **Kategori:** feil · **Innsats:** S · **Bekreftet (kjørt)**
- **Sted:** `eval.rs:107,150–160`, `min`/`max`-grenene
- **Bevis:** `If(0/0, 1, 2)` = 1; `not (0/0)` = 0; `min(1, 0/0)` = 1 og `max(0/0, 1)` = 1. `If(sqrt(x) , …)` utenfor definisjonsmengden tar altså «sann»-grenen. Regnearket har en egen NaN-sjekk bare for øverste `If` (`sheet/functions.rs`, `Scope::top`).
- **Tiltak:** NaN i vilkår/logikk/min/max gir NaN i evaluatoren.

### KJ-9 `==` kan ikke brukes i vilkår
- **Kategori:** feil/struktur · **Innsats:** S · **Bekreftet (kjørt)**
- **Sted:** `skolecas-expr/src/eval.rs:122` (`Expr::Equation` faller i `_ => NotNumeric`); omvei i `sheet/formula.rs` (`comparisons` → `CellEquals`)
- **Bevis:** `a = If(1 == 1, 2, 3)` → «Ugyldig uttrykk: uttrykket gir ikke et tall». `!=`, `<` osv. virker; bare likhet mangler. Regnearket har sin egen likhet med egen toleranse.
- **Tiltak:** La evaluatoren regne `Equation` inne i `If`/logikk (med toleranse) og fjern omskrivingen i regnearket.

### KJ-10 Liten fil kan bruke gigabyte med minne
- **Kategori:** sikkerhet · **Innsats:** S–M · **Bekreftet (kjørt, skalert ned)**
- **Sted:** `skolecas-doc/src/file.rs:25,119` (256 MiB-grense, `Value`-tre → `Document`), `read_file` leser hele filen uten tak
- **Bevis:** 13 kB zip (3 MB JSON med tomme objekter) → 249 MB RSS bare i `from_bytes`; 52 kB → 986 MB. Ekstrapolert gir en fil på rundt 1 MB, innenfor grensen, ~20 GB. `toolfile.rs` har derimot et fornuftig tak på 4 MiB.
- **Tiltak:** Senk taket (f.eks. 16–32 MiB), sett grense på antall objekter/rader/celler, deserialiser direkte til `Document` etter å ha lest bare `format`, og avvis for store filer før `fs::read`.

### KJ-11 Svak bakover-/fremoverkompatibilitet
- **Kategori:** robusthet · **Innsats:** M · **Bekreftet (kjørt)**
- **Sted:** `skolecas-doc/src/file.rs:134` (`migrate`), `model.rs:40` (`CURRENT = 1.0`), `model.rs` (modulkommentaren lover at nyere underversjoner kan åpnes)
- **Bevis:** Fil med `minor: 7` og et ukjent felt åpnes, men feltet er borte etter ny lagring, uten varsel (`format` skrives tilbake til 1.0). `minor` leses aldri, og er ikke økt selv om `dynamics`, `probability` og `customTools` er lagt til. Ukjente enum-valg er tolerante (`lenient`), men ukjent `kind`, ukjent verktøy, ett objekt med feil, `style: null` eller `fontSize: 100000` avviser hele filen.
- **Tiltak:** Bevar ukjente felt (`#[serde(flatten)]`) eller varsle ved nyere `minor`; øk `minor` ved nye felt; last det som kan lastes og rapporter resten.

### KJ-12 Falske nullpunkter der funksjonen underflyter
- **Kategori:** numerikk · **Innsats:** S · **Bekreftet (kjørt, i num)**
- **Sted:** `skolecas-num/src/solve.rs:151–170` (eksakte nuller i prøvepunktene)
- **Bevis:** `roots(exp(-x^2), -100, 100)` → 4 «nullpunkter» (±100, ±63,7); `exp(x)` på [−1000, 10] → 2. Disse brukes av graf-/spesialpunktsøk (`geo/graph.rs:89`) og skjermleserbeskrivelsen (`api/a11y.rs:148`). CAS-kommandoen `Nullpunkt(f, -100, 100)` svarer riktig `{}` fordi den bruker en annen løser (KJ-14). At selve a11y-teksten viser dem ved utzooming er utledet, ikke kjørt.
- **Tiltak:** Krev fortegnsskifte eller en ikke-underflytet nabo før et strekk med eksakt 0 regnes som rot.

### KJ-13 Regneark: områdeavhengigheter er kvadratiske
- **Kategori:** ytelse · **Innsats:** M · **Bekreftet (kjørt)**
- **Sted:** `skolecas-sheet/src/sheet.rs:361,397` (alle kanter materialiseres), `functions.rs` `numbers`
- **Bevis:** Løpende sum `=Sum(A$1:An)`: 4000 rader → 0,40 s og 93 MB per endring av A1; 9999 rader → **4,1 s og 475 MB** per endring. (Lange kjeder og sirkler håndteres derimot fint: 9999-kjede 20 ms, iterativ Tarjan.)
- **Tiltak:** Område som egen node i grafen (eller traverser uten å lagre kantlisten), ev. prefikssummer.

### KJ-14 To uavhengige sett numerikk: num og cas
- **Kategori:** duplisering · **Innsats:** M–L · **Bekreftet (kode + kjørt)**
- **Sted:** `skolecas-num/src/{solve.rs,integrate.rs}` mot `skolecas-cas/src/numeric.rs` (`sampled_roots:414`, `newton`, `bisect`, `kronrod`, `quadrature:708`); i tillegg `geo/graph.rs:221` (egen `intersections`)
- **Bevis:** To nullpunktsøkere med ulik oppførsel (KJ-12), to Gauss–Kronrod. `num::integrate(exp(-x^2), -1e4, 1e4)` gir 4,7·10⁻¹² med `converged: true` (riktig √π); `cas`-utgaven deler rundt origo og svarer 1,7724538509. Arkitekturen sier `expr ← cas ← num`, men `num` avhenger ikke av `cas`, så koden kan ikke deles slik den står.
- **Tiltak:** Slett `num::integrate`/`area_between` (død kode, KJ-19), og velg én rotfinner (flytt til num og la cas avhenge av den, eller omvendt) etter avklaring med orkestrator.

### KJ-15 Tall tolkes og formateres mange steder med ulike regler
- **Kategori:** duplisering/feil · **Innsats:** M · **Bekreftet (kjørt/kode)**
- **Sted:** formatering: `sheet/format.rs:33` (`1.5e20`), `api/format.rs:88,120` (`·10^`), `api/probability.rs:168` (en andre `significant`), `api/grid.rs:64`, `api/a11y.rs:99,104`, `space/scene.rs:173`, `api/svg.rs:65`; tolking: `sheet/sheet.rs` `parse_number`, `sheet/csv.rs` `normalize`, `api/probability.rs:162` (bytter alle komma)
- **Bevis:** Formelen **`=1E3` gir stille 0** (leses som `1*E3`), `=2e3` gir `#NAVN?`, selv om celler godtar `2e3` som tall og arket selv viser `1.5e20`. `api/sheet.rs:107` viser celler med `display_text`, uten dokumentets avrundingsvalg (kode). Desimalkomma: celle `2,5` virker, `=A1*2,5` er syntaksfeil og `=Sum(1,5)` = 6 (dokumentert, men en felle for norske elever). Innskrevet `1 000` blir tekst, mens CSV-import gjør det til tall.
- **Tiltak:** Én felles modul for tall↔tekst (språk, avrunding, eksponent); les eller avvis `1E3` eksplisitt i formler.

### KJ-16 Regnearkbroen finnes to ganger med ulik betydning av tom celle
- **Kategori:** duplisering/død kode · **Innsats:** S–M · **Bekreftet (kode)**
- **Sted:** `sheet/env.rs:15` (`SheetEnv`) og `sheet/formula.rs:149` (`parse_expression`) – ingen brukere utenfor craten; `geo/sheet.rs:86–120` (`cell_value`, `define_cells`) brukes i stedet
- **Bevis:** `SheetEnv`: tom celle = 0. `geo::cell_value`: tom celle og feil = NaN. Samme uttrykk betyr ulikt i en formel og i et objekt, og dokumentasjonen i `sheet/lib.rs`/`env.rs` beskriver en vei appen ikke bruker.
- **Tiltak:** Velg én semantikk, flytt den til `sheet`, slett den andre.

### KJ-17 `BindVar` allokerer for hvert funksjonskall under plotting
- **Kategori:** ytelse/duplisering · **Innsats:** S · **Bekreftet (kjørt)**
- **Sted:** `expr/eval.rs:51–57` (`free_symbols()` bygger `BTreeSet<String>` per argument); kopi uten allokering i `space/env.rs:8` (`Bound`)
- **Bevis:** 200 000 evalueringer av `sin(x)+cos(x)+sqrt(abs(x))+exp(-x*x)`: 92 ms med `BindVar`, 36 ms med enkelt miljø (2,5×). `space` har skrevet sin egen variant nettopp for dette; `num/implicit.rs` nøster to `BindVar`.
- **Tiltak:** Flytt `Bound<N>` + `mentions` (uten allokering) til `expr` og la `BindVar` bruke den.

## Lav

### KJ-18 Sannsynlighet i halene (`Discrete::between` er latent: ingen brukere)
- **numerikk · S · Bekreftet (kjørt)** · `num/dist.rs:24,45`
- Gjelder `num`-API-et. `between` kalles ikke utenfor craten (se KJ-19), og appen går rundt den; `inverse_cdf` er prøvd bare direkte mot `num`.
- `Binomial(100,0.5).between(90,100)` = **0** (sum av pmf: 1,5·10⁻¹⁷); `Discrete` mangler `sf`, og `api/probability.rs:422` (`discrete_upper`) har en egen omvei. `inverse_cdf(1−1e−15)` gir 84, der 1−cdf = 2,4·10⁻¹³ (slingringsmonnet 1e−12 dominerer). Normal, t, kjikvadrat og Poisson oppførte seg ellers fint, også med parametre på 10⁹.
- Tiltak: `sf` på `Discrete` via `beta_i`/`gamma_pq` med byttet hale; mindre relativt slingringsmonn nær p = 1.

### KJ-19 Døde API-er
- **død kode · S · Bekreftet (grep i api/geo/cas/src-tauri)**
- **Sted:** `num/src/sample.rs:365`, `integrate.rs:138,144`, `solve.rs:35,327`, `stats.rs:47,130,161`, `special.rs:108,116`, `dist.rs:24` (`Discrete::between`); `sheet/src/env.rs:15`, `formula.rs:149`, `sheet.rs:238`, `csv.rs:116`; `doc/src/file.rs:126,156,170`; `space/src/analytic.rs:75,97,151,224–263`.
- num: `sample_polar`, `integrate`/`Integral`/`area_between`, `intersections`, `derivative`, `mode`, `frequency_table`, `histogram` (bare internt), `erf`/`erfc` (ingen eksterne brukere).
- sheet: `SheetEnv`, `parse_expression`, `points_from_ranges`, `from_csv`.
- doc: `save_with_thumbnail`, `load_thumbnail`, `thumbnail_from_bytes` – miniatyrbilder skrives aldri.
- space: bl.a. `closest_points`, `project_on_plane`, `project_on_line`, `project_line_on_plane`, `reflect_plane`, `reflect_sphere`, `reflect_vector`, `reflect_point_in_line`, `segment_plane`, `sphere_sphere` har ingen brukere i geo/api (kan brukes internt; flere eksporter er da bare unødig offentlige).
- **Tiltak:** Slett det som heller ikke brukes internt eller i tester av verdi; gjør resten `pub(crate)`. Behold miniatyrbilde-API-et bare hvis funksjonen er planlagt.

### KJ-20 Tester som ikke kjøres, og hull i dekningen
- **test · S · Bekreftet (kode)**
- **Dekning mot påstand (stikkprøve, ikke full gjennomgang av testene):** `doc/tests/format.rs:214` (`big_document_round_trips_quickly`) har 10 000 små objekter og går bare gjennom `skolecas-doc`, ikke `geo`-tolkingen, så den fanger ikke KJ-1. `expr/tests/table.rs:259` (`exhaustive_round_trip`) bygger små trær og dekker ikke Leibniz-tilfellet i KJ-23.
- `space/tests/perf.rs:24` er `ignore` i debug, `num/sample.rs:537` er alltid `ignore`; prosjektets sjekkliste kjører `cargo test --workspace` uten `--release` og CLAUDE.md fraråder det. Tidsgrensene verner derfor ingenting.
- Mangler: ingen test for rundtur lagre→laste med store objekter (KJ-1), for at alle innebygde funksjoner kan evalueres (KJ-5), eller regresjon på årstall med eksponential/logistisk (KJ-2; eneste årstallstest er grad 2 på `predict`, ikke `to_expr`).
- **Tiltak:** Kjør tidstestene i et eget (nattlig/manuelt) steg med dokumentert kommando, eller bytt til operasjonstellinger som kan kjøres i debug; legg til testene over.

### KJ-21 Tidsbruk i lexeren vokser kvadratisk; grensen kommer etter lexing
- **ytelse/robusthet · S · Bekreftet (kjørt)** · `lexer.rs:572` (`unknown_calls`), `parser.rs:47–48`
- `y'` + gjentatt `+y(`: 20 kB 39 ms, 100 kB 1,1 s, 400 kB **19,7 s** før «Uttrykket er for langt»; 90 kB gjennom `Session::eval_input` 0,74 s. Tiltak: tak på antall byte før lexing.

### KJ-22 Dype venstrekjeder omgår `MAX_DEPTH`
- **robusthet · S · Bekreftet (kjørt)** · `skolecas-expr/src/parser.rs:10` (`MAX_DEPTH`), `eval.rs`/`text.rs`/`latex.rs` (rekursive)
- `x!!!…` (995) krasjer `eval_f64/to_text/to_latex` på tråder med ≤ 512 kB stakk; `1+1+…` (500 ledd) på ≤ 256 kB. 2 MB går bra, og 10 000 nestede parenteser avvises pent. Risikoen er derfor liten med dagens trådstørrelser, men må tas med hvis grensen i KJ-1 heves: da trengs iterativ behandling eller en ekte dybdegrense på treet.

### KJ-23 Rundtursgarantien i `text.rs` holder ikke for Leibniz med `i`
- **feil · S · Bekreftet (fuzz, 501 000 godtatte innlesninger, én feilklasse)** · `skolecas-expr/src/lexer.rs:520` (`leibniz`)
- `dx/di/sqrtxy` → `x'(i)/sqrt(x*y)`, som tolkes til et annet tre (`i` blir først symbol, siden konstant). Trolig likt for `e`. Tiltak: `leibniz` bør avvise reserverte bokstaver.

### KJ-24 3D: plan gjenkjennes ved stikkprøver
- **numerikk · S · Bekreftet (kjørt)** · `space/input.rs:173` (`affine`)
- `z = max(x, -5000)` og `x+y+z = 1 + exp(-100000(x−0.5)^2)` klassifiseres som plan og tegnes feil. Konstruerte eksempler; tiltak er strukturell linearitetssjekk av uttrykket med stikkprøver som reserve.

### KJ-25 Struktur i parser/lexer
- **struktur · M · Bekreftet (kode)**
- «Er dette en tilordning?» avgjøres fire steder (`parser.rs`: `definition_head`, `named`, `assigns_with_equals`; `text.rs`: `to_text` `plain`). `sheet/scan.rs:70` er en andre, delvis tokenisering (egen `is_greek`, ord- og tallregler som må følge lexeren; `formula.rs` har en etterkontroll for «skjulte referanser»). Domeneregler for ODE (`leibniz`, `unknown_calls`, `numbered_products`) ligger i den generelle lexeren. Tiltak: la expr eksportere tokeniseringen/ordreglene og samle tilordningsregelen i én funksjon.

### KJ-26 Atomisk skriving: symlenker, varighet og restfiler
- **robusthet · S · Mistenkt (ikke kjørt)** · `skolecas-doc/src/file.rs:179` (`write_atomic`)
- En symlenke som mål erstattes trolig av en vanlig fil; mappen `fsync`-es ikke; etterlatte `.skcas-*.tmp` ryddes ikke.
- Tiltak: Løs opp symlenker før `rename`, `fsync` mappen, rydd gamle temp-filer.

### KJ-27 CSV-eksport nøytraliserer ikke formler
- **sikkerhet · S · Mistenkt (ikke kjørt)** · `skolecas-doc/src/export.rs:64` (`export_objects_csv`)
- Felt som starter med `=`/`+`/`@` kan tolkes som formler i regnearkprogrammer.
- Tiltak: Prefiks slike tekstfelt med `'` (uten å ødelegge negative tall).

## Parserprøver fra oppdraget (kjørt, ingen nye funn)
- `x(x+1)` = x·(x+1); `x(2)`, `y(3)`, `e(2)`, `pi(2)` er produkter. I `Session` med `A = (4, 7)` gir `x(A)` 4, `y(A)` 7, `x (A)` også 4, og `d = x(x+1)` blir funksjonen x·(x+1).
- Unært minus og potens: `-2^2` = −4, `(-2)^2` = 4, `-x^2` (x=3) = −9, `-3!` = −6, `2^-2^2` = 0,0625, `2^3^2` = 512.
- Implisitt multiplikasjon: `1/2x` og `1/2(3)` leses venstre mot høyre ((1/2)·x), `6/2(1+2)` = 9, `sin 2x` = sin(2x), `2e` = 2·e. Konsekvent; `1/2x` kan likevel overraske elever, men LaTeX-visningen er ikke vurdert her.
- 10 000 nestede parenteser avvises uten krasj.
- Desimalkomma mot listeseparator: se KJ-15.

## Sjekket uten funn (grep og kodelesing)
- Ingen egen flyttallsevaluator funnet ved siden av `eval_f64` i sheet/space/num; regnearket og 3D utvider via `Env`.
- Statistikk (`mean`, `median`, kvartiler, varians) og regresjon er ikke duplisert: geo/api/sheet kaller `num`.
- Vektormatte: `Vec2` (geo) og `Vec3` (space) overlapper ikke i nevneverdig grad.
- `.skcas` bruker faste oppføringsnavn (ingen sti-traversering); utpakking har tak per oppføring (men se KJ-10).

## Topp 5
1. **KJ-1** (kritisk): lagrede dokumenter med lange lister/uttrykk kan ikke åpnes igjen.
2. **KJ-2** (høy): eksponential-/logistisk regresjon på årstall gir `0*1.5^x` eller feiler.
3. **KJ-3** (høy): polynomregresjon mister presisjon i funksjonen brukeren får.
4. **KJ-4** (høy): `.skcas` med tomt objektnavn henger motoren med voksende minnebruk.
5. **KJ-5** (høy): `nCr(200,2)`, `gcd`, `lcm` og flergrenet `If` gir «?».
