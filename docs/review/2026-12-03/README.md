# Full gjennomgang av SkoleCAS – 3. desember 2026

Status per funn etter fiksbølgene: se [STATUS.md](STATUS.md).

Sju Sonnet-reviewere (middels innsats) gikk gjennom `main` (12ff413) parallelt, kun lesende.
Delrapportene i denne mappen har alle detaljer, bevis og fil:linje:

| Rapport | Område | Funn (krit/høy/mid/lav) |
|---|---|---|
| [cas.md](cas.md) | skolecas-cas | 1 / 3 / 7 / 8 |
| [geo.md](geo.md) | skolecas-geo | 1 / 4 / 8 / 6 |
| [api.md](api.md) | skolecas-api + src-tauri | 0 / 4 / 11 / 7 |
| [kjerne.md](kjerne.md) | expr, num, sheet, space, doc | 1 / 4 / 12 / 10 |
| [frontend.md](frontend.md) | ui/src (kodekvalitet) | 0 / 2 / 9 / 6 |
| [uiux.md](uiux.md) | UI/UX, hodeløs nettleser, [skjermbilder](skjermbilder/) | 2 / 6 / 12 / 5 |
| [tverrgaende.md](tverrgaende.md) | duplisering på tvers, tester, avhengigheter | 1 / 1 / 6 / 9 |
| **Sum** | | **6 / 24 / 65 / 51 ≈ 146** |

Orkestratoren har selv reprodusert TV-1 (`series(…)` → `s*e*r*i*e*s(…)`, `inverse(x)` → `i*n*v*e*r*s*e*x`),
KJ-1 (en liste med 600 tall avvises med «Uttrykket er for langt.»), og kontrollert i koden at
API-1 (ingen `catch_unwind` rundt motorkommandoene) og CAS-1 (`cot`/`root` mangler i
`solve.rs`-betingelsene) stemmer.

## Hovedbildet

Appen er bred og stort sett ryddig: ingen parallelle evaluatorer eller objektmodeller, ingen
skriving utenfor valgte stier, ingen sykliske avhengigheter, three.js og lyttere ryddes, axe gir 0 brudd.
Gjelden kommer av at mange agenter bygde parallelt: **samme konsept er løst flere steder, og
kopiene har glidd fra hverandre.** De fleste alvorlige feil er symptomer på noen få slike
rotårsaker.

## Rotårsaker (temaer) og funnene de forklarer

### A. Kommandonavn holdes i 8–10+ håndsynkede tabeller
Lexerens `COMMAND_WORDS`, CAS-tabellen, geo `specs!`, lists/fit/vectors, num, sheet, hjelperegisteret
(2425 linjer), opplesning, TypeScript.
- **TV-1 (kritisk):** små kommandonavn (`series`, `inverse`, `percent`, `transpose` …, 22 stk.) blir bokstavprodukter med status «ok», og kan opprette objekter.
- **GEO-1 (kritisk):** objekt med kommandonavn (`Snitt`, `Element` …) gjør dokumentet uleselig.
- **GEO-4/GEO-6 (høy):** redigering og inntasting tolker kommandoer ulikt; navnet i `N = Nullpunkt(f)` kastes.
- **GEO-5, TV-4, TV-7, UX-19:** ulike regler for store/små bokstaver, `median(` virker bare i regnearket, `løs(x^2=4)` blir en liste.

**Tiltak:** én deklarativ navnetabell (navn, aliaser, aritet, motor) i det laveste laget, som lexer, motorer,
register og UI leser; test som sender alle navn gjennom parseren; reserverte navn kan ikke brukes som objektnavn.

### B. Tall: innlesing, avrunding og visning finnes mange steder
- **UX-2 (kritisk):** desimalkomma avvises i Graf/CAS/Kalkulator, men godtas i Sannsynlighet/Regneark.
- **UX-6/UX-7 (høy):** standard «Eksakt» gir kjempebrøker (`1000·1.03^10`), regresjon gir `1.9899999999999998x`.
- **TV-3, KJ-15, API-10, FE-5:** regnearket ignorerer dokumentets avrunding; ulike grenser for tierpotens; resultatform (=, ≈, →) avgjøres i TypeScript og spriker (utskrift viser alltid ≈).

**Tiltak:** én modul for tallformatering i Rust (api/format) som alle bruker; én regel for desimalkomma (beslutning trengs, se under).

### C. Vinkelenhet finnes i flere uavhengige varianter
- **UX-5 (høy):** Kalkulatorens «Grader» gjelder ikke Graf/CAS; ingen indikator.
- **API-11, GEO-14, UX-24:** gradlogikk i api; foreldede verdier når en gruppe avbrytes; uforståelig innstillingstekst.

**Tiltak:** én dokumentinnstilling, synlig i alle del-apper.

### D. Filer og appdata: datatap og robusthet
- **KJ-1 (kritisk):** dokumenter med lange lister/uttrykk lagres uten feil, men kan ikke åpnes (grense på 1000 tegnenheter).
- **KJ-4 (høy):** `.skcas` med tomt objektnavn får lastingen til å henge og spise minne. **KJ-10:** liten fil kan bruke gigabyte.
- **TV-2/API-8 (høy):** innstillinger, perspektiver og verktøybibliotek skrives ikke atomisk; skadet fil nullstilles stille og overskrives.
- **KJ-11, API-20, KJ-26, KJ-27:** svak versjonering, lagring forkaster ubesvart sikkerhetskopi, CSV-formelinjeksjon.

**Tiltak:** samme grenser ved lagring som ved åpning (eller ingen tokengrense for lagret tekst); validering og
ressursgrenser ved lasting; `write_atomic` + `.damaged`-kopi + varsel for all appdata.

### E. Matematisk korrekthet
- **CAS-1 (kritisk):** manglende definisjonsbetingelser for `cot`, `root` (`sec`, `csc`): `Integral(cot(x), x, -1, 1) = 0`, falske løsninger.
- **CAS-2/3/4 (høy):** grenser mot ±∞ med galt svar/fortegn; toleransesammenslåing fjerner ekte løsninger.
- **CAS-5/6/12/13, CAS-11:** trig av store tall, smale topper i integrasjon, `x·∞ − x·∞ = 0`, parameterkollisjon, `is_equal` gir falske «like».
- **KJ-2/KJ-3 (høy):** regresjon på årstall (eksponentiell/logistisk svikter, polynom unøyaktig) – sentralt i skolematte.
- **KJ-5 (høy):** `nCr(200,2)`, `gcd`, `lcm`, `If` med flere grener gir «?». **CAS-8:** to implementasjoner av kombinatorikk (`nCr(-5,2) = 23`).
- **KJ-6/7/8/12, GEO-2/9/10, UX-3:** `n!=` leses som «ulik», gamma i grenseområder, NaN som sant, gammel `Forklaringsgrad` fra hurtigbuffer, `Nullpunkt(f)` utelater røtter utenfor [−20, 20] uten beskjed.

### F. Skallet: motortråd, samtidighet og eksamen
- **API-1 (høy):** panic i en kommando dreper motortråden; appen er død til omstart, og e2e kan ikke se det.
- **API-2 (høy):** hovedtråden blokkerer på vertslåsen ved hver vindushendelse; `try_lock`-vernet ved lukking virker ikke.
- **API-3/4/6/7, API-22, TV-13 (høy/middels):** eksamensmodus kan omgås via åpen filvelger, tapt fokus logges ikke, logg kan gå tapt, «Avslutt» fra Dock går utenom sperren; reglene er spredt.
- **API-9, API-21, TV-10:** filkommandoer utenom motorkøen; animasjon overlever dokumentbytte; skallet har ingen tester og ingen CI.

### G. Frontend: tilstand og logikk som hører hjemme i Rust
- **FE-1 (høy):** innliming i regnearket leser kildecellene slik de er *nå* (også fra et annet dokument).
- **FE-2 (høy):** dokumentbundet UI-tilstand (CAS-utkast m.m.) overlever Nytt/Åpne.
- **FE-3/FE-4:** gamle farger etter temabytte; Ctrl/Cmd+Z i tekstfelt angrer i dokumentet.
- **FE-6–FE-11, TV-8, TV-9:** vifte av rpc-kall per revisjon, kommandobygging i TS, håndspeilede DTO-er,
  ti hjemmelagde køer, gudkomponenter, preferanser lagret på fire måter.

### H. UI/UX-flyt
- **UX-1 (kritisk):** toppmenyen brekker i vinduer ca. 722–1099 px bred.
- **UX-4 (høy):** verktøyveiledningen i Geometri havner utenfor skjermen.
- **UX-9/10/11:** Escape sletter CAS-rad uten angre; Kalkulator-historikk tømmes uten bekreftelse; sletting av punkt fjerner sju objekter uten beskjed.
- **UX-12–18, UX-20–25:** dobbel 3D-verktøylinje, språk/tema to steder med ulik oppførsel, Arkiv-meny uten struktur,
  mattetastatur som åpner seg selv og tar 225 px, misvisende statistikk for to kolonner, feilbannere som blir hengende,
  enveiskobling CAS → algebra.

### I. Dupliserte algoritmer og struktur
- **CAS-18/KJ-14:** rotsøk og integrasjon i både cas og num (mot kontrakten). **CAS-9/10, GEO-11/15/16/17:** to delbrøkoppspaltinger,
  fem Gauss-elimineringer, flere definisjonsmengde- og polynomgradvarianter, tre klikkverktøy-maskiner, R² to steder.
- **GEO-13, CAS-14, API-13/14, KJ-25, TV-11:** samlesekk-filer, prefiks-dispatcher, `Session`/`Host` som gudeobjekter,
  1067 bølgemarkører (`// --- … ---`), ARCHITECTURE.md utdatert.

### J. i18n, tester og avhengigheter
- **TV-6/UX-8 (høy):** motorfeil er bare på bokmål; språk er modellert fem ganger.
- **TV-5, CAS-16, GEO-19, KJ-20, API-15, TV-14/15:** de fleste api-testene kjører uten CAS-motor; hullene sammenfaller med feilene; e2e-hjelpere duplisert.
- **TV-16/17, KJ-19, GEO-18, FE-17, API-19:** ubrukte avhengigheter (`thiserror` i api, `serde` i cas, `num-integer` i expr), død kode og ubrukte i18n-nøkler.

## Forslag til rekkefølge

1. **Kritiske og små (parallelt, 3 agenter):**
   (a) kommandonavn: TV-1, TV-4, GEO-1, GEO-4, GEO-6 + test over alle navn;
   (b) filrobusthet: KJ-1, KJ-4, KJ-10, TV-2/API-8, API-20, KJ-27;
   (c) skall og eksamen: API-1, API-2, API-3/4/6/7, API-22.
2. **Matematisk korrekthet:** CAS-1–6, CAS-12, KJ-2/3/5/6/7/8/12, GEO-2/9/10, UX-3, CAS-8.
3. **UX og visning:** UX-1, UX-2, UX-4, UX-5, UX-6/7, UX-9/10/11, UX-16/17, FE-1–4.
4. **Struktur (når ingen grener er åpne):** felles kommandoregister (A), felles tallformatering (B),
   num/cas-numerikk samlet (I), feil som kode + i18n (J), frontend-preferanser og køer (G),
   fjerne bølgemarkører, oppdatere ARCHITECTURE.md, CI.

## Beslutninger (tatt av brukeren 3.12.2026)
- **Desimaltegn: punktum overalt**, i inndata og visning. Komma er argumentskilletegn. Der et komma ser ut som et
  desimaltegn, skal feilmeldingen si «Bruk punktum som desimaltegn: 2.5».
- **Standard resultatform: eksakt.** Uhåndterlige eksakte svar (store brøker) skal i tillegg vise ≈ desimalverdi.

## Opprinnelige spørsmål
- **Desimalkomma (UX-2):** komma som desimaltegn kolliderer med argumentskilletegn (`f(2,5)`). Alternativer:
  komma som desimaltegn og semikolon mellom argumenter (som i norske regneark), eller punktum overalt med tydelig hjelp.
- **Standard resultatform (UX-6):** eksakt eller desimal som standard i Kalkulator/Graf.
