# Ytelse

Mål: ett steg under draing eller med en glider (endring + omregning + tegneliste for et utsnitt på
1200×800) skal holde seg innenfor **16 ms** i motoren.

## Slik måler du

```sh
cargo run --release -p skolecas-api --example bench_interaktiv            # alle scenariene
cargo run --release -p skolecas-api --example bench_interaktiv a c        # utvalgte (a–g)
cargo run --release -p skolecas-api --example bench_dokument              # oppstart, stor fil, minne
```

Målingene går gjennom `rpc::call`, samme kommandotolk som appen, og regner med serialisering til
JSON og oppdatering av vindustittelen. Hver bevegelse har 120 steg med nye verdier, og kjøres så
en gang til over de samme verdiene. Det rapporteres median, p95 og maks:

- **motorsteg**: endringen og tegnelisten (scenen i 3D, utsnittet i regnearket);
- **hele UI-runden**: i tillegg `objects`, `cas_rows` og `document_state`, som grensesnittet henter
  etter hver endring;
- **slipp**: `end_gesture` med ny henting, der utsatte utregninger gjøres.

| Scenario | Innhold |
|---|---|
| a | glider `a`: `f(x)=a x^3-3x`, `Deriver`, `Integral(f,0,a)`, `Løs(f(x)=a)`, `Nullpunkt`, tangent |
| b | draing av fritt punkt i en konstruksjon med 196 objekter |
| c | 10 000 celler som bygger på en glider |
| d | 3D-flate med glider, grov kvalitet |
| e | tillegg: tunge symbolske kommandoer (`NLøs`, `Integral(sin(x^2),0,a)`, femtegradslikning, fjerdederivert, `Ekstremalpunkt` …) |
| f | tillegg: glider ved siden av 4 implisitte kurver og 12 grafer som ikke avhenger av den |
| g | geometriske steder: draing, glider, 196-objekters konstruksjon og et sted gjennom et numerisk grafsøk |

Merk: tidene er veggklokke. Sammenlign bare tall tatt på samme maskin, annenhver gang gammel og ny
utgave.

## Resultater (3. desember 2026)

«Før» er motoren slik den var i `93583bf` (målt med målefilene i `79d7593`). Maskinen hadde høy
last fra andre prosesser (lastsnitt 50–70) under målingen, så tallene er høyere enn på en ledig
maskin. Før og etter ble kjørt annenhver gang, og tabellen viser medianen over fem kjøringer
(tre for stor fil).

### Bildebudsjettet (motorsteg, ms)

| Scenario | Før: median / p95 / maks | Etter: median / p95 / maks | Slipp etter |
|---|---|---|---|
| a, nye verdier | 2,1 / 2,3 / 2,6 | 1,4 / 1,7 / 2,0 | 0,2 |
| a, verdiene sett før | 2,1 / 5,3 / 14,0 | 1,1 / 1,2 / 2,2 | 0,2 |
| b, punkt alt bygger på | 0,3 / 0,4 / 0,5 | 0,3 / 0,3 / 0,6 | 0,7 |
| b, punkt i én gruppe | 0,3 / 0,3 / 0,5 | 0,2 / 0,3 / 0,4 | 0,7 |
| c, nye verdier | 8,7 / 20,9 / 30,3 | 3,7 / 7,8 / 17,1 | 0,7 |
| c, verdiene sett før | 9,7 / 22,8 / 34,7 | 4,1 / 12,3 / 25,6 | 0,6 |
| d, nye verdier | 1,6 / 1,9 / 2,3 | 1,6 / 1,8 / 2,2 | 1,8 |
| d, verdiene sett før | 1,6 / 2,0 / 8,4 | 1,6 / 2,6 / 9,8 | 1,9 |
| e, nye verdier | 58 / 191 / 294 | 4,1 / **20** / 33 | 87 |
| e, verdiene sett før | 59 / 206 / 304 | 4,7 / **26** / 38 | 0,5 |
| f, nye verdier | 111 / 125 / 138 | 2,2 / 3,7 / 81 (første tegning) | 1,2 |
| f, verdiene sett før | 111 / 127 / 142 | 2,3 / 7,5 / 20 | 1,2 |

Scenario a–d lå innenfor budsjettet i median også før; c var over i p95. I c, d og a er enkelte
maksverdier preget av lasten på maskinen.

### Oppstart, stor fil og minne (5000 objekter og 10 000 celler)

| Måling | Før | Etter |
|---|---|---|
| `Host::new` og første skjerm av tomt dokument | under 1 ms | under 1 ms |
| åpne `.skcas` (112 KiB) | 18,0 s (11,6 s ved lavere last) | 49 ms |
| toppforbruk av minne under åpning | 900 MiB | 28 MiB |
| første skjerm etter åpning | 37 ms | 26 ms |
| angreloggen etter 200 steg (punktflytting og celleendring) | 1563 MiB | 33 MiB |
| angreloggen etter 100 glidertrekk der 9000 celler endres | 1146 MiB | 52 MiB (ca. 0,5 MiB per steg) |
| angre / gjøre om 200 steg | 225 / 205 ms | 0,4 / 0,1 ms |

| Steg i den store filen (ms, median / p95) | Motorsteg før | Motorsteg etter | UI-runde før (median) | UI-runde etter |
|---|---|---|---|---|
| flytte ett punkt | 11,3 / 23,5 | 5,2 / 14,8 | 39 | 29 |
| skrive én celle | 8,1 / 19,8 | 1,5 / 3,7 | 33 | 25 |
| draing av ett punkt | 10,1 / 20,5 | 5,3 / 17,0 | 38 | 31 |
| glidertrekk der 9000 celler endres | 14,7 / 29,7 | 6,2 / 17,0 | 43 | 32 |

### Geometriske steder (scenario g, ms)

Målt 3. desember 2026 på samme maskin, lastsnitt 7–8.

| Bevegelse | Motorsteg: median / p95 / maks | Slipp (fin kurve) |
|---|---|---|
| to steder, draing av et punkt de bygger på | 0,11 / 0,14 / 0,19 | 1,0 |
| to steder, draing av driveren (kurven regnes ikke ut på nytt) | 0,23 / 0,24 / 0,27 | 0,1 |
| to steder, glider som endrer sirkelen | 0,09 / 0,12 / 0,14 | 0,8 |
| to steder i konstruksjonen med 196 objekter | 0,32 / 0,40 / 0,53 | 1,0 |
| sted gjennom et numerisk ekstremalpunktsøk (verste slag) | 7,5 / 8,4 / 9,1 | 106 |

Under en bevegelse samples stedet grovt med et tak på 6 ms; rekker ikke første runde det, står forrige
kurve til slippet. Den fine samplingen har et tak på 5 s.

## Hva som er gjort

- **Omregning**: bare objektene som bygger på det endrede, sorteres og regnes ut (det var allerede
  slik for utregningen; sorteringen gikk gjennom hele konstruksjonen).
- **Delt tilstand**: objektene ligger bak `Arc`, og et objekt kopieres først når det endres.
  Regnearket deler celleinnhold og avhengighetsgraf mellom kopier.
- **Angreloggen**: et steg deler uendrede objekter med nabostegene, og regnearket lagres som en lapp
  (`SheetPatch`) med endrede celler; for celler der bare verdien er ny, bare verdien.
- **Lasting**: ingen angrelogg eller tilbakerulling per objekt, og navnekonteksten kopieres ikke
  lenger for hver tolkning og hver formel (`ParseContext::over`).
- **Symbolske svar** huskes med nøkkel av definisjonen og alt motoren kan slå opp
  (`skolecas-geo/src/memo.rs`).
- **Utsettelse**: under en interaktiv bevegelse får symbolske utregninger 4 ms per steg. Det som
  ikke får plass, beholder forrige svar, merkes `pending` (dempet i Utforsk) og regnes ut når
  grensesnittet sender `end_gesture`. En animasjon slippes ikke av seg selv, så den sender
  `refresh_pending` en gang i sekundet. Reglene er på i `Host` (appen og testserveren) og av i
  `Session::new`.
- **Grafsøk**: punktene `Nullpunkt`/`Ekstremalpunkt`/skjæring på samme graf deler ett numerisk søk
  per omregning.
- **Tegnecache**: punktene i grafer, kurver og ulikheter regnes bare ut på nytt når utsnittet eller
  noe de leser er endret (`skolecas-api/src/perf.rs`).
- **Kø i skallet**: ligger motoren etter, hoppes en eldre `set_slider`, `drag_slider`, `move_point`, `drag_object`,
  `space_move_point` eller `move_slider` over når en nyere for samme objekt og bevegelse venter; den
  får samme svar. Andre endringer krysses aldri (`src-tauri/src/coalesce.rs`). Grensesnittet sender
  allerede høyst ett slikt kall av gangen per kontroll, så dette er en sikring. På samme måte hoppes
  en eldre `draw_list` over når en nyere for samme visning venter og bare lesinger står imellom
  (`SUPERSEDABLE_READS`), så panorering ikke legger tunge tegninger i kø.
- **Kallhukommelse** (2026-12-08, brukerens valg): `GeoEnv` husker verdien av hvert funksjonskall
  inne i et annet kall (nøkkel: funksjon og argumentene som bitmønstre) så lenge miljøet lever, så
  `a_n(x) = a_{n-1}(x) + a_{n-1}(x)` koster n kall og ikke 2^n. Verdier regnet ut mens taket ble
  nådd, huskes ikke, og hvert husket kall har med hvor dypt det gikk, så dybdetaket slår til likt
  med og uten hukommelse. Treff teller ikke mot kalltaket. Delte forskrifter med grenser
  (`p(x) := 7, x > 0; …`) huskes ikke, fordi grensene ikke typesjekkes som kroppen og kan måle et
  objekt med tidsgrense (Codex-review 2026-12-08). Målt med
  `cargo run --release -p skolecas-api --example bench_kjede` (a_0 … a_40, 500×500 px):
  `draw_list` 2,73 s → 0,12 s, `objects()` 26 ms → 0,7 ms, innskriving av de 41 objektene 38 ms →
  5 ms. a_14 … a_40 får nå verdi og tegnes (før: «vet ikke»). `bench_interaktiv a b`, tre
  kjøringer før og etter: motorsteget har samme median (høyst 0,06 ms forskjell) og p95 innen
  støyen; `d` og `f`, én kjøring: samme median.
- **Kalltaket**: når en utregning når taket for dybde eller antall funksjonskall
  (`skolecas-geo/src/expression.rs`), merker `GeoEnv` det. Grafsamplingen stopper da og tegner ikke
  objektet. Sjekken av funksjoner av én variabel (`flow::no_graph`) stopper ved første punkt som
  når taket, i stedet for å prøve alle, og raden får `too_heavy` («For tung å regne ut,
  dobbeltsjekk oppgaven.») i stedet for `no_values`.

## Områder i regnearket og CAS-radene

Formler med områder deler det de leser gjennom en omregning (`skolecas-sheet/src/aggregate.rs`):
radene deles i strekk, summer og kvadratsummer holdes nøyaktige til de rundes av, og median,
kvartiler og `AntallHvis` slås opp i sorterte strekk. Målt 4. desember 2026 med 9999 rader
(`CARGO_PROFILE_DEV_OPT_LEVEL=2`, samme maskin før og etter):

| Formel i hver rad | Før | Etter |
|---|---|---|
| `Median(A$1:An)` | 1,06 s | 26 ms |
| `Q1(A$1:An)` | 1,09 s | 38 ms |
| `Stdav(A$1:An)` / `Varians(A$1:An)` | 0,41 / 0,43 s | 21 / 19 ms |
| `AntallHvis(A$1:An; ">0")` / `x > 0` | 0,35 / 0,93 s | 14 / 14 ms |
| `AntallHvis(A$1:An; x > An)` | 1,88 s | 15 ms |
| `Sum` over de neste 5000 radene | 231 ms | 20 ms |
| `Sum(A$1:An)` | 9 ms | 15 ms |

`AntallHvis` med et sammensatt vilkår (`x > 2 && x < 5`, `sqrt(x) > 1`) prøver fortsatt hvert tall
i hver formel, siden vilkåret kan være hva som helst.

Svarene på CAS-radene huskes per endring (svar, øyeblikksbilde og sikkerhetskopi deler dem), og
den symbolske motoren husker svar til en definisjon den slo opp, endrer seg. Med 100 objekter og
300 rader gikk sikkerhetskopien fra 34 til 0,2 ms.

## Det som gjenstår

- Scenario e er godt innenfor budsjettet i median, men p95 (20–26 ms under høy last) er over. Det
  som ikke kan utsettes (numeriske grafsøk og sampling av kurver som faktisk endres), koster
  fortsatt tid, og slippet koster det de utsatte utregningene koster (opptil 87 ms her).
- Første tegning av tunge implisitte kurver (og hver endring av utsnittet) koster som før.
- I en fil med 5000 objekter er motorsteget godt innenfor, men hele UI-runden er over 16 ms:
  `objects` svarer med 1,5 MB for hver endring. Det krever at grensesnittet bare henter endrede
  objekter.
- CAS-radene regnes ut en gang per endring (ikke ved hver henting), men utsettes ikke.
- Tegnelisten sendes fortsatt som JSON. Den kostet lite nok i målingene til at et eget format ikke
  er innført.
- Angreloggen deler uendrede objekter, men endres tusenvis av objekter i hvert steg, tar hvert
  steg vare på alle de gamle utgavene.
- Verste fall for regnearket (9000 celler endret i hvert av 200 steg) vil gi rundt 100 MiB.
