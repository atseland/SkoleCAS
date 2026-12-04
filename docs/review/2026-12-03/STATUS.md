# Status for funnene etter fiksbølgene (4. desember 2026)

Fiksbølgene R1–R6 (Sonnet-agenter i egne worktrees, flettet av orkestratoren) er inne på `main`.
Status er satt ut fra agentenes sluttrapporter og orkestratorens kontroll ved fletting.
**R** = rettet · **D** = delvis · **Å** = åpen (ikke tatt).

| Rapport | Rettet | Delvis | Åpen |
|---|---|---|---|
| api.md | 15 | 4 | 3 |
| geo.md | 13 | 5 | 1 |
| cas.md | 13 | 6 | 0 |
| kjerne.md | 20 | 6 | 1 |
| frontend.md | 12 | 5 | 0 |
| uiux.md | 24 | 1 | 0 |
| tverrgaende.md | 13 | 4 | 0 |
| **Sum** | **110** | **31** | **5** |

## Per funn

**API:** 1 R · 2 R (vindusoppførsel ikke prøvd i appen) · 3 R · 4 D · 5 R · 6 R · 7 R · 8 R · 9 R (vurdert og dokumentert) · 10 R · 11 D · 12 R · 13 R · 14 D · 15 D · 16 Å · 17 Å · 18 Å · 19 R (ingenting dødt) · 20 R · 21 R · 22 R (ikke prøvd i appen)

**GEO:** 1 R · 2 R · 3 R · 4 R · 5 D · 6 R · 7 R · 8 D · 9 R · 10 R · 11 D · 12 R · 13 D · 14 R · 15 R · 16 D · 17 R · 18 R · 19 Å (nye tester er lagt til underveis, men hullene i rapporten er ikke gått systematisk gjennom)

**CAS:** 1 R · 2 R · 3 D · 4 R · 5 R · 6 D · 7 R · 8 R · 9 R · 10 D · 11 R · 12 R · 13 R · 14 D · 15 D · 16 R · 17 R · 18 D · 19 R. I tillegg: `fuzz_full` (20 000 tilfeller) er grønn på `main`.

**KJ:** 1 R · 2 R · 3 R · 4 R · 5 R · 6 R · 7 R · 8 R · 9 R · 10 R · 11 D · 12 R · 13 D · 14 D · 15 D · 16 R · 17 R · 18 R · 19 R · 20 D · 21 R · 22 R · 23 R · 24 D · 25 Å · 26 R · 27 R

**FE:** 1 R · 2 R · 3 R · 4 R · 5 R · 6 R · 7 D · 8 D · 9 R · 10 D · 11 R · 12 R · 13 R · 14 D · 15 D · 16 R · 17 R

**UX:** 1–23 R · 24 D (fordelingsnavn og rekkefølge i kommandohjelpen) · 25 R

**TV:** 1 R · 2 R · 3 R · 4 R · 5 R · 6 R · 7 D · 8 R · 9 R · 10 D (CI skrevet, ikke kjørt – repoet har ingen remote) · 11 R · 12 R · 13 D · 14 R · 15 D · 16 R · 17 R

## Kjente rester (ikke sendt ut på nytt)
- `ans` etter et betinget svar i Kalkulator sier at det ikke finnes noe tidligere svar.
- `R2` som objektnavn: mens objektet finnes, leses nyskrevet `R2(f)` som `R2·f`.
- Spisser utenfor origo (f.eks. `Ekstremalpunkt(abs(x-1)^(1/6), …)`) avslås med «røttene ligger for tett».
- Hull i funksjoner med verdier under 10⁻¹² kan meldes som nullpunkt; formelen i fuzz-frø 3311 (se LIMITATIONS.md).
- KJ-11: bare ukjente felt øverst i `document.json` bevares; underversjonen er ikke økt.
- KJ-13: median, kvartiler, standardavvik, varians, `AntallHvis` og glidende vinduer i regnearket er fortsatt O(n·w).
- API-14: eksamen, animasjon og regneark er ikke skilt ut av `Host`/`Session`. GEO-13: `symbolic.rs` er ikke delt.
- FE-7: glideranimasjon, piksel→verdi, kalkulatorhistorikk, områdetolking og koordinatavrunding ligger fortsatt i TypeScript.
- Ved 800 px dekker verktøyveiledningen i Geometri et hjørne av figuren; komplekse løsninger i hint skrives i inntastingsform (`-2*i`).

## Endret oppførsel som følge av fiksene
- Punktum er desimaltegn overalt; komma gir «Bruk punktum som desimaltegn: 2.5». CSV-eksport bruker komma mellom kolonner og punktum som desimaltegn; komma-tall i CSV-import beholdes som tekst med varsel og knapp.
- Eksakt svar er standard; uhåndterlige svar får i tillegg en ≈-linje (regel i `crates/skolecas-api/src/result.rs`).
- Én vinkelenhet per dokument med RAD/GRAD-merke; Kalkulatorens knapper endrer den.
- Kommandoer skrevet med små bokstaver lagres med registrert skrivemåte (`løs` → `Løs`); kommandonavn kan ikke brukes som objektnavn (eldre filer får nye navn ved lasting).
- `nCr(x, 2)` tegnes bare i heltallene; trigonometri av svært store, ikke-eksakte argumenter avvises; `x!=3` skrevet av brukeren er en feil.
- `Løs`/`NLøs` uten intervall avslår når det finnes uendelig mange løsninger nær poler (f.eks. `cot`-likninger).
- 3D åpner med Verktøy-panelet; mattetastaturet åpner seg selv bare ved berøring/penn.
- Feilmeldinger stables (maks 4), sletting og tømming gir «Angre» i stedet for bekreftelse.
- Farger kan skrives `#rgb` og lagres som `#rrggbb`.
