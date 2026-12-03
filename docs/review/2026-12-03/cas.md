# Kodegjennomgang: crates/skolecas-cas

**Metode.** Kildekoden er lest i hovedsak i sin helhet (`ode.rs`, `condition.rs`, `matrix.rs`, `mpoly.rs`, `upoly.rs`, `interval.rs` og `verify.rs` bare delvis). «Bekreftet» betyr reprodusert med et probeprogram utenfor repoet (debug-bygg, `parse` → `eval_command`/`simplify`/`is_equal`), eller for strukturfunn verifisert direkte i koden. `cargo test -p skolecas-cas --locked` er grønt (1 ignorert fuzz-test). Ingen panikk ble provosert frem. Ingen filer i repoet er endret. Appen går inn via `eval_command`/`simplify` (`skolecas-geo/src/symbolic.rs:539`, `skolecas-api/src/cas_engine.rs:121-131`); geo setter inn definisjoner først, så probene gjelder motoren, ikke hele UI-veien.

Filstier er relative til `crates/skolecas-cas/`.

---

## Kritisk

### CAS-1 · feil · bekreftet (`cot`, `root`); mistenkt (`sec`, `csc`) · definisjonsbetingelser mangler i likninger og integraler
**Sted:** `src/solve.rs:267-325` (`constraints`; har `("tan", [a])` på l. 310, men ikke `cot`, `sec`, `csc`, `root`). Sml. `src/condition.rs:240-300` (`domain`), som *har* `cot|csc`.

```
Integral(cot(x), x, -1, 1)        => 0                    (divergerer)
Løs(x*cot(x) = 0)                 => x = 0 ∨ x = π/2 + k·π   (x = 0 er ikke definert)
Løs(x*cot(x) = 0, x, -1, 1)       => {x = 0}              (riktig: ingen løsning; 0 er udefinert)
Løs((x+1)*root(x, 2) = 0)         => {x = -1, x = 0}      (root(-1,2) er ikke definert)
Løs((x+1)*root(x, 4) = 0)         => {x = -1, x = 0}
Løs(sin(x)*cot(x) = 0)            => x = k·π ∨ x = π/2 + k·π   (hele k·π-familien er udefinert)
Løs({root(x,4)*(x+1) = 0, y = x}) => {{x = -1, y = -1}, {x = 0, y = 0}}
Nullpunkt((x+1)*root(x, 2))       => {x = 0}              (riktig – se under)
```
`sec`/`csc` mangler i samme tabell, men probene ga bare feilmeldinger, ikke gale svar. `Nullpunkt` uten intervall virker for `root` fordi `analysis.rs:25` kaller `solve::equation` på uttrykket *etter* konvertering (`root` → `x^(1/2)`). `Løs` bruker uttrykket slik det er skrevet. Samme inndata gir altså ulikt svar. `Løs(root(x,2) < 2)` feiler dessuten, mens `Løs(sqrt(x) < 2)` virker. LIMITATIONS.md:110-111 lover at likninger og bestemte integraler bruker betingelsene fra det opprinnelige uttrykket.

**Tiltak:** Legg til `cot`/`sec`/`csc`/`root` i `constraints`. Bedre: ha én tabell «funksjon → betingelse» som både `constraints` (Expr) og `condition::domain` (Node) bruker. Tabelltest over alle innebygde funksjoner. **Innsats:** S (lapp) / M (samle).

## Høy

### CAS-2 · feil · bekreftet · Grense mot ±∞ gir eksakt svar der funksjonen ikke finnes
**Sted:** `src/calculus.rs:185` (`at_infinity`), brukt fra `limit` (l. 445).
```
Grense(1/sqrt(x), x, -∞)      => 0
Grense(1/x^(1/2), x, -∞)      => 0
Grense(e^(1/sqrt(x)), x, -∞)  => 1
```
`sqrt(x)` er ikke reell for negative `x`. `at_infinity` setter sammen grenser av delene uten å sjekke definisjonsmengden (`Node::Pow` med `base = -∞`, negativ eksponent → 0).
**Tiltak:** Kontroller definisjonsbetingelsene langt ute i retningen før symbolske regler brukes (gjenbruk `condition::domain`). **Innsats:** S–M.

### CAS-3 · feil · bekreftet · Numerisk grense gir galt fortegn og gale verdier
**Sted:** `src/calculus.rs:303-440` (`approach`, `diverges`; prøver bare opp til `10^9·4,2`).
```
Grense(ln(x) - x^(1/20), x, ∞)   => ∞     (riktig: -∞)
Grense(x^(1/100) - ln(x), x, ∞)  => -∞    (riktig: ∞)
Grense(ln(x)^20/sqrt(x), x, ∞)   => ∞     (riktig: 0)
Grense(ln(x)^100/x, x, ∞)        => ∞     (riktig: 0)
Grense(sin(ln(x))/10^6, x, ∞)    => 0.000000212798   (finnes ikke)
Grense(cos(ln(x))/10^7, x, 0)    => -0.0000000977096 (finnes ikke)
Grense(x - sqrt(x^2 + x), x, ∞)  => -0.499999        (riktig: -0.5; 6 «gjeldende» siffer)
```
LIMITATIONS.md sier to ting: under *avvises med feilmelding* står «sakte divergens som ingen symbolsk regel dekker», mens l. 102–104 advarer om at numeriske anslag kan lures. Den første stemmer ikke, og `∞`/`-∞` fra anslaget vises uten tegn på at det er en tilnærming (`eval_command` gir bare uttrykket). Toleransen `2e-5·max(|v|,1)` (l. 340) er absolutt for små verdier, så alt under ca. 1e-5 «stabiliserer seg».
**Tiltak:** Symbolsk vekstrangering (ln ≪ potens ≪ eksponential) i `at_infinity`; relativ toleranse; avvis når verdiene fortsatt endrer seg monotont i siste dekade; prøv større x eller avvis. **Innsats:** M.

### CAS-4 · feil · bekreftet · Toleransesammenslåing fjerner ekte, eksakte løsninger
**Sted:** `src/solve.rs:1127-1160` (`sort_roots`, l. 1138: `<= 1e-10 * |k|.max(1.0)`), `src/solve.rs:2146-2158` (`system`: `v.abs() > 1e-9`), `src/inequality.rs:33` (`same`).
```
Løs((x - 10^12)*(x - 10^12 - 1) = 0)         => {x = 1000000000000}      (mangler 10^12+1)
Løs((x - 10^(-11))*(x - 2*10^(-11)) = 0)     => {x = 1/100000000000}     (mangler den andre)
Løs(x^2 = 10^(-22))                          => {x = -1/100000000000}    (mangler +10^-11)
Løs((x - 1)*(x - 1 - 10^(-11)) < 0)          => {}                       (ikke tomt)
Løs(x^2 < 10^(-22))                          => {}
Løs({x = 10^(-10), y = 1/x})                 => {}                       (y = 10^10)
```
Svarene presenteres som eksakte. Det numeriske søket slår også sammen tette røtter: `nsolve_interval((x-1)(x-1.0000005), 0, 2)` gir bare `x = 1` (`numeric.rs` `closest`/`dedupe`, 1e-6), men det er dokumentert for tilnærmede svar.
**Tiltak:** Slå bare sammen to *eksakte* røtter når differansen er bevist null (`simplify::is_zero` / `precise`). Bruk toleranse kun mellom numeriske røtter. I `system`: bruk `Constraint::holds` i stedet for egen 1e-9-sjekk. **Innsats:** M.

## Middels

### CAS-5 · feil · bekreftet · `Numerisk` (og `abs`) gir helt gale siffer for trig av store tall
**Sted:** `src/precise.rs:58-95` (ingen `Func`, så `numeric::reliable`/`trusted_digits`, `numeric.rs:780`, stoler på f64), `src/node.rs:930-945` (`abs` velger fortegn ut fra f64 når `|v| > 1e-9`).
```
Numerisk(sin(10^23))        => -0.3240539376   (bc: +0.7011406398…)
Numerisk(sin(10^40))        =>  0.6467845884   (bc: -0.5696334009…)
Numerisk(cos(10^30))        => -0.9999564609   (bc: -0.9959…)
Forenkle(abs(sin(10^40)))   =>  sin(10^40)     (verdien er negativ – abs gir negativt tall)
```
**Tiltak:** Avvis (`unsupported`) når argumentet til en periodisk funksjon er større enn ca. 1e15 og ikke eksakt representerbart; la `abs` stå uevaluert da. **Innsats:** S.

### CAS-6 · feil · bekreftet · Numerisk integrasjon gir selvsikkert galt svar for smale topper; misvisende feilmelding
**Sted:** `src/numeric.rs:708-770` (`quadrature`), `src/integrate.rs:755-804`, `src/error.rs:28`.
```
Integral(e^(-100000*(x-0.31234)^2), x, -10000, 10000) => 0.00000000000727442309849  (riktig 0.0056049912)
Integral(e^(-(x-50)^2*10000), x, 0, 1000)             => 0                          (riktig 0.01772…)
Integral(e^(-x^2), x, -∞, ∞)                          => «uegentlig eller divergerer» (konvergerer: √π)
```
Topper er nevnt i LIMITATIONS.md:105 («langt fra 0»), men det første eksemplet ligger ved 0,31.
**Tiltak:** Flere startdelinger / sjekk mot andre inndelinger; ikke returner 0/≈0 uten verifikasjon. For uendelige grenser: variabelbytte, eller egen melding «kan ikke regnes ut». **Innsats:** M.

### CAS-7 · robusthet/ytelse · bekreftet · Heltallsfaktorisering i de kanoniske konstruktørene belaster ikke budsjettet
**Sted:** `src/arith.rs:65-80` (`extract_root`) og `:106-125` (`factor_integer`): prøvedivisjon til 100 000 uten `budget::charge`. Kalles fra `node::pow`/`ln`, altså hver gang et uttrykk bygges på nytt (`map`, `subs`, `simplify`).
```
sum av 50 sqrt(60-sifrede tall)            2,3 s
sum av 100 sqrt(10^60+k)                   5,7 s og fullfører (budsjettet er 4 s)
ln(produkt av fire 9-sifrede primtall)     0,8 s
sum av 50 ln(38-sifrede tall)              TooLarge etter 4,9 s
```
(debug-bygg). Elever skriver sjelden slikt, men tidsgrensen holder ikke.
**Tiltak:** `charge` i løkkene; cache per tall; ikke trekk ut faktorer av tall over N biter. **Innsats:** S.

### CAS-8 · feil (på tvers av crates) · bekreftet · CAS og `eval_f64` har to ulike implementasjoner av kombinatorikk
**Sted:** `src/node.rs:826` (`combinatorics`) mot `crates/skolecas-expr/src/eval.rs`.
```
gcd(0,0)       cas: 0           eval_f64: Err(UnknownFunction("gcd"))   (gcd/lcm står i builtins.rs)
nCr(-5, 2)     cas: uevaluert   eval_f64: Ok(23.0)   (!)
nCr(5, -1)     cas: uevaluert   eval_f64: Ok(0.0)
nCr(1001, 1)   cas: uevaluert   eval_f64: NaN        (svaret er 1001)
```
Funksjoner CAS godtar, kan dermed ikke tegnes/evalueres. `nCr(-5,2) = 23` ser ut som en feil i expr (meld til expr-revieweren).
**Tiltak:** `gcd`/`lcm` i `eval_f64`; én definert definisjonsmengde for `nCr`; felles kontrakttest «eksakt svar == eval_f64». **Innsats:** S.

### CAS-9 · duplisering · bekreftet (kode) · To delbrøkoppspaltinger og fem Gauss-elimineringer
**Sted:** delbrøk: `src/integrate.rs:265-385` (`partial_fractions`) og `src/partial.rs:98-217`. Eliminasjon: `integrate.rs:302` (inline), `partial.rs:41` (`solve_linear`), `matrix.rs:307` (`reduce`), `solve.rs:1860` (`gauss`, på Node), `solve.rs:2377` (`solve_dense`, f64).
Kopiene har glidd fra hverandre: bare `partial.rs` belaster budsjettet og kontrollerer at leddene gir telleren tilbake. (`integrate.rs` mangler i tillegg integrasjonsregel for gjentatte andregradsfaktorer; det løses ikke av deling alene.)
**Tiltak:** Én felles `fn decompose(UPoly, UPoly) -> Vec<(teller, faktor, k)>` og én brøk-eliminasjon (`matrix::reduce`), brukt av begge. **Innsats:** M.

### CAS-10 · duplisering · bekreftet (kode) · Definisjonsmengde- og fortegnslogikk finnes i mange varianter
- Betingelser: `solve.rs:267` (Expr) og `condition.rs:240` (Node) – rotårsaken til CAS-1.
- «Holder betingelsen?»: `solve.rs:241` (`Constraint::holds`), `inequality.rs:351` (`holds`, nesten kopi), `solve.rs:2146` (egen closure, andre toleranser), `analysis.rs:168` (`interior`), `series.rs:233` (`closed`).
- Fortegn: `node.rs:385/401` (`is_positive`/`is_nonneg`) og `condition.rs:153/194` (`positive`/`nonneg`).
- Funksjonslister skrevet ut flere steder: trig (`solve.rs:1222` og `:1237`, `numeric.rs:428`, `angle.rs:26`, `node.rs:885`), sprangfunksjoner (`numeric.rs:437`, `interval.rs:255`, `taylor.rs:22`, `calculus.rs:282`).

**Tiltak:** En `funcs.rs` med én tabell per funksjon (betingelser, periodisk, sprang, derivert) og én `holds`. **Innsats:** M–L.

### CAS-18 · duplisering/struktur · bekreftet · Numerikken finnes to ganger; kontrakten «num bygger på cas» er ikke fulgt
**Sted:** `crates/skolecas-num/Cargo.toml` (ingen avhengighet til cas), `skolecas-num/src/solve.rs:35-300` (derivert, Brent, gyllent snitt, `roots`, `extrema`) og `integrate.rs:100-145` (Gauss–Kronrod 10/21), mot `skolecas-cas/src/numeric.rs` (halvering, egen skanning, gyllent snitt, Newton, Gauss–Kronrod 7/15) og `analysis.rs`. ARCHITECTURE.md: «Numerisk fallback for løsning ligger i cas; num bygger på cas, ikke omvendt.»
Grafen og tilgjengelighetsteksten (`geo/graph.rs:90-207`, `api/a11y.rs:148-169`) bruker num, CAS-kommandoene bruker cas, med ulike toleranser og garantier:
```
sin(1000x) på [0,10]:  num::roots -> 817 røtter uten varsel (sant antall 3184); cas -> «Røttene ligger for tett»
∫e^(-10^4 (x-50)^2), 0..1000:  num -> value 0.0, converged: true (galt); cas -> 0 (galt, CAS-6)
```
**Tiltak:** Velg ett sted for rotsøk og kvadratur (flytt kjernen ned i en felles modul begge kan bruke), og la «avkortet/usikker» være del av resultattypen. Oppdater ARCHITECTURE.md. **Innsats:** L.

## Lav

### CAS-11 · feil · bekreftet (adferd) / død kode · `is_equal` brukes ikke utenfor testene og gir falske «like»
**Sted:** `src/lib.rs:406-440` (`agree_numerically`, faste prøvepunkter i ±307, absolutt slakk 1e-12), `:489` (`is_equal`).
```
is_equal(abs(x+1000), x+1000)      => true
is_equal(max(x,-1000), x)          => true
is_equal(sqrt((x+500)^2), x+500)   => true
is_equal(e^x, e^x + 10^(-20))      => true
```
Ingen kall i api/geo/num/sheet/space/doc/src-tauri; i `src/` bare rekursivt fra seg selv (`lib.rs:506`). Ellers bare `tests/`.
**Tiltak:** Fjern, eller (hvis den skal brukes til svarsjekk) returner «vet ikke» når bare stikkprøver støtter likhet. **Innsats:** S.

### CAS-12 · feil · bekreftet · `x·∞ − x·∞` forenkles til 0
`Forenkle(x*inf - x*inf) => 0` (mens `inf - inf` gir Udefinert). `add` (`src/node.rs:215-240`) kjenner bare igjen ledd der resten er nøyaktig `∞`. Tilsvarende `1^∞ => 1`, `∞^0 => 1`.
**Tiltak:** Behandle ledd som inneholder `Const(Inf)` særskilt. **Innsats:** S.

### CAS-13 · feil · mistenkt årsak, bekreftet symptom · Heltallsparameteren i periodiske løsninger kan kollidere med brukerens bokstaver
**Sted:** `src/solve.rs:971` – velger `k` hvis argumentet inneholder `n`, uten å sjekke om `k` er ledig.
```
Løs(sin(x+n) = 0, x)    => x = -n + k·π
Løs(sin(x+m+k) = 0, x)  => x = -k - m + n·π
Løs(sin(x+n+k) = 0, x)  => «Svaret avhenger av verdien til en parameter …»
```
**Tiltak:** Bruk et internt sentinelnavn og la `mark_periodic` navngi. **Innsats:** S.

### CAS-14 · struktur · bekreftet (kode) · For store filer og funksjoner
`src/solve.rs` er 2395 linjer med minst fem ansvar (typer/`Constraint`, inversjon og polynomløsning, kandidatkontroll og parameterbetingelser, systemer, numerikk). `command::run` er 238 linjer, `node::func` 131, `solve::substitution` 129, `ode::solve` 104.
**Tiltak:** `solve/{mod,invert,polynomial,verify,conditional,system,numeric}.rs`; én funksjon per kommando; `node/{add,mul,pow,func}.rs`. Ren flytting. **Innsats:** M.

### CAS-15 · duplisering · bekreftet (kode) · Småkopier
- `UPoly` → `Node`: `integrate.rs:254` (`upoly_node`), `partial.rs:28` (`polynomial_node`), `series.rs:220` (`at`); `UPoly`-konvertering også `integrate.rs:169`, `partial.rs:19`.
- Håndskrevne `Expr`-traverseringer: `series.rs:48` (`replace`), `taylor.rs:87` (`replace`), `angle.rs:29` (`rename`), `angle.rs:92` (`without_degrees`), samt `command.rs:140` (`resolve`), `command.rs:233` (`implicit_products`), `lib.rs:68` (`map_parts`), `approximate`, `inverses_in_degrees`. De dekker ulike varianter (noen hopper over `Matrix`/`Interval`). En `Expr::map_children` i expr fjerner dette.
- `numeric.rs:14` (`raw_value`) og `:35` (`float`) er identiske.
- Midlertidige navn med kontrolltegn (`\u{1}s`, `\u{1}t`, `\u{2}u`, `\u{2}p`, `\u{3}a`) spredt over `lib.rs:362`, `integrate.rs:18`, `taylor.rs:19`, `numeric.rs:134`, `angle.rs:138`, `ode.rs:24-26`. `ode.rs` `P` = `\u{2}p` er samme prefiks som polynom-hjelpenavnene i `numeric.rs:134` (ingen kjent feil, men skjørt). Samle i én modul.

**Innsats:** S–M.

### CAS-16 · test · bekreftet · Hullene i testene sammenfaller med feilene
- Ingen test treffer definisjonsmengden til `cot`/`sec`/`csc`/`root(x,n)` (bare `cot(x) = 1`, `root(x, 4) = 2` i `tests/corpus`, `root(2, 0)` i `properties.rs`).
- Fuzz-generatoren (`tests/fuzz.rs:15-45`) lager ikke `cot`, `root`, svært nære/store røtter. Et utvalg kjøres alltid, men hele runden er `#[ignore]` (`fuzz.rs:302`).
- `is_equal`-testene dekker ikke forskjeller utenfor prøvepunktene (CAS-11).

**Tiltak:** Tabelltester for CAS-1–4; metamorf test «roots(f·g) ⊇ roots(f) innenfor domenet». **Innsats:** S.

### CAS-17 · dokumentasjon · bekreftet · LIMITATIONS.md avviker fra koden
- l. 110-111 (betingelser fra opprinnelig uttrykk) stemmer ikke for `cot`/`sec`/`csc`/`root` (CAS-1).
- «Sakte divergens … avvises» (tabellen øverst) stemmer ikke og strider mot advarselen på l. 102–104 (CAS-3).
- Ikke nevnt: `Numerisk(sin(10^23))` (CAS-5); faktorisering stopper ved grad 100 (`factor.rs:16`; `Faktoriser(x^105 - 1)` → «for stort»); vanlige skoleintegraler som mangler: `sin(x)^4`, `sin²·cos²`, `sqrt(1-x^2)`, `1/(x^2+1)^2`, `x/(x^4+1)`.

**Innsats:** S.

### CAS-19 · feilhåndtering · bekreftet · Misvisende feilmeldinger
`Sum(k, k, 1, 10^13)` → «Grensene må være hele tall» (de er hele, men over 10^12; `series.rs` `bound`). `Deriver(x^2, x, 25)` → «Feil bruk av «Deriver»» uten å nevne maks orden 20 (`command.rs`, `whole(k, 20.0)`).
**Tiltak:** Egne meldinger for grenseverdiene. **Innsats:** S.

---

## Topp 5

1. **CAS-1** – `Integral(cot(x), x, -1, 1) = 0` og falske løsninger for `cot`/`root`: manglende betingelser i `solve::constraints`.
2. **CAS-4** – toleransesammenslåing fjerner ekte eksakte løsninger (`(x-10^12)(x-10^12-1)=0` gir én).
3. **CAS-3** – numeriske grenser gir galt fortegn (`ln(x) - x^(1/20) → ∞`).
4. **CAS-2** – `Grense(1/sqrt(x), x, -∞) = 0`, presentert som eksakt.
5. **CAS-18/CAS-10** – rotsøk/kvadratur finnes i både cas og num (mot arkitekturkontrakten), og definisjonsmengdelogikken i flere varianter som har glidd fra hverandre.
