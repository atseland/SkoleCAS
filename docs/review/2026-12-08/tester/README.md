# Gjennomgang av alle testene, 2026-12-08

Bestilt av brukeren: Haiku-agenter lister alle testene, deretter går Opus 5.5 (medium) gjennom dem og finner svakheter og endringer som minsker testbyrden uten konsekvenser. Ingenting er endret eller kjørt. Alt som fjernes, godkjennes av brukeren.

## Filer
- `inventar.tsv`: alle 1743 testene (1374 Rust, 369 e2e-testkall), én rad per test med «sjekker» og flagg. Skjelettet (fil, linje, navn) er laget maskinelt og er komplett. «sjekker» og flaggene er skrevet av Haiku og kan være feil. Flere flagg er motbevist i rapportene.
- Én rapport per område. Hvert område dekker alle lag (Rust i `src`, Rust i `tests`, e2e), så duplikater på tvers av lag kunne finnes:
  - `A1-cas.md` (413 tester)
  - `A2-tall-uttrykk-data.md` (390): uttrykk, tall, regneark, sannsynlighet
  - `B-geometri.md` (461): geometri, 3D, grafikk
  - `D-python.md` (150 + 9 orakeltester som hører til A1)
  - `E-skall.md` (329): skall, filer, innstillinger, språk, universell utforming, eksamen

## Tall

| Område | SLETT | SLÅ SAMMEN | FLYTT NED | RETT | BEHOLD | Uten konsekvens | Trenger beslutning |
|---|---|---|---|---|---|---|---|
| A1 CAS | 0 | 3 | 3 | 17 | 390 | 11 | 8 |
| A2 tall og data | 9 | 3 | 10 | 8 | 360 | 6 | 23 |
| B geometri | 8 | 0 | 9 | 13 | 431 | 13 | 13 |
| D Python | 1 | 5 | 12 | 10 | 131 | 6 | 14 |
| E skall | 1 | 4 | 1 | 7 | 316 | 6 | 7 |
| **Sum** | **19** | **15** | **35** | **55** | **1628** | **42** | **65** |

«Uten konsekvens» og «Trenger beslutning» teller tabellrader. En rad kan gjelde flere tester.

## Hovedfunn
1. **Lite er utdatert.** Skall-området fant ingenting. CAS fant fem e2e-påstander som sjekker at noe er borte, men det finnes ikke lenger i `ui/src`, så de kan ikke feile. Geometri fant tre tester som hoppes over.
2. **Det vanligste funnet er unøyaktige tester (RETT, 55):** navn som lover mer enn testen sjekker, påstander som bare sjekker en delstreng, og faste ventinger.
3. **Flere tester kan bli grønne uten å ha sjekket noe:**
   - Ti korpustester i `crates/skolecas-cas/tests/adversarial.rs` godtar avslag uten grense (kontrollert: `finish()` sjekker bare `wrong`).
   - `crates/skolecas-api/tests/numbers.rs:425` hopper over modeller med `continue` når dialogen ikke svarer `ok` (kontrollert).
   - `eval.rs:528` har samme mønster (ikke kontrollert).
   - Eksamenstestene hoppes over med en fast tekst (`ui/e2e/exam-off.mjs`), ikke ut fra `EXAM_MODE_ENABLED`, så de blir fortsatt hoppet over hvis modusen slås på (kontrollert).
4. **Tunge kontroller kjøres aldri:**
   - `slow-tests.yml` er slått av på GitHub, så full fuzz, `perf` i `skolecas-space` og plottidene i `skolecas-num` kjøres ikke.
   - Tidsmålingene i `skolecas-geo/tests/perf.rs` står ikke i noen arbeidsflyt.
   - `python-selftest.yml` er aldri kjørt.
5. **Det er lite e2e-tid å hente ved å rydde i testene:**
   - Geometri anslår 19 s uten konsekvens, eller 45 s med beslutningene.
   - `ode.test.mjs` (10 s) kan gå helt.
   - Trykkflatetesten i `a11y` kan bruke axe-kjøringens tilstander i stedet for å bygge ti nye (anslag 15–25 av 177 s).
   - `python-help.test.mjs` kjører 84 hjelpeeksempler i nettleseren, ikke målt.
6. **Tid kan spares i oppsettet:**
   - `pnpm e2e`, `shard.mjs` og `webkit.mjs` bygger testserveren på nytt for hver fil.
   - Faste ventinger finnes i Python-testene (blant annet 4 s i `python-packages` og ca. 4 s i `python-members`).
7. **Mangler:**
   - Grensen på 50 serier i «Send til grafikk» har ingen Rust-test.
   - Grenen `whole` i `animate/job.rs` har ingen test.

## Hvor grundig
- **Python, skall og geometri:** alle testene i området er lest.
- **CAS:** alle e2e-testene og de flaggede Rust-testene er lest. Mange Rust-filer uten flagg er bare skummet, og de står listet i rapporten.
- **Tall og data:** omtrent 70 av 341 Rust-tester er lest i koden. Resten er vurdert som BEHOLD ut fra navn og søk.
- **Kontrollert av orkestratoren i koden:**
  - linregress-duplikatet, `python-members:43` og konsollsjekken i `python-runtime` (Python)
  - `.cas-side-extra` (finnes bare i testene)
  - avslagene i `adversarial.rs`
  - `continue` i `numbers.rs`
  - `EXAM_SKIP`
  - retningsfelt-testen i `ode.test.mjs` mot `ode.rs:273`

  Resten er rapportert av agentene og merket [kode] eller [docs] i rapportene.
- Alle tidsanslag utenom tallene per fil i `ui/e2e/shard.mjs` er gjetninger. Python-filene er ikke målt.
