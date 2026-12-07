# Inntasting og delt forskrift

Design for skrivemåten eleven taster, og for funksjoner med delt forskrift. Status 2026-12-07: avgjort; bølge 2A (CAS-kommandoene per bit, løfting, semikolon-form for valg i alle kommandoer) er bygd.
Merket **(bruker)** er brukerens beslutninger. Merket **(forslag)** er orkestratorens forslag til detaljer.

## Prinsipper (bruker)
- Regnemotoren skal ikke gjøre det faglige for eleven. Den fjerner friksjon i inntastingen.
  Kontinuitet i et punkt: eleven definerer f, setter de to ensidige grensene lik hverandre og løser. Det finnes ingen `Kontinuerlig`-kommando.
- **R1.** Vanlige parenteser er de eneste klammene eleven må skrive. `{}` og `[]` er aldri påkrevd.
- **R2.** Komma skiller elementer. Semikolon skiller grupper, både rader (delt forskrift, matrise) og «hva» fra «hvordan» i en kommando.
  Semikolon er påkrevd når flere elementer står foran valgene. Står det bare ett element foran, kan valgene også stå etter komma (`Deriver(f, x)` = `Deriver(f; x)`).
- **R3.** `{…}` godtas, men kreves aldri. Svar viser `{…}` der matematikken bruker det (løsningsmengde).
- Ingen bakoverkompatibilitet: det finnes ingen lagrede filer. Gamle skrivemåter som blir overflødige, fjernes.

## Skrivemåter (bruker)
| Hva | Skrivemåte |
|---|---|
| Likningssett | `Løs(x + y = 2, x − y = 0)` |
| Velge ukjente | `Løs(a x + y = 2, x − y = 0; a, x, y)`. Uten `;` gjetter motoren stille. |
| Søkeintervall | som betingelse i settet: `Løs(sin(x) = 1/2, 0 <= x <= 2π)` (formen `x, a, b` fjernes) |
| NLøs | som Løs. Startverdien fjernes. Området gis som betingelse: `NLøs(sin(x) = 0.5, 6 <= x <= 12)` |
| Delt forskrift | `f(x) := x² − 1, x < −1; 1 − x², −1 <= x < 1; x² − 1, x >= 1` |
| Én bit (definisjonsmengde) | `f(x) := x², 0 <= x < 5` (uendret, én rad) |
| Rekke og sum | `Sum(k²; k, 1, 10)`. `Sum(1, 2, 3)` summerer tallene. Det samme gjelder `Produkt` og `Følge(2n + 1; n, 0, 5)`. |
| Regresjon | punkter `RegLin((0, 1), (1, 3))`, kolonner `RegLin(0, 1, 2; 1, 3, 4)`, grad `RegPoly((0, 1), (1, 3), (2, 9); 2)` |
| Liste som verdi | `l := Liste(1, 2, 3)`. Ingen nakne komma-lister, som også beskytter mot desimalkomma. |
| Matrise | `Matrise(1, 2; 3, 4)` |
| Intervall | som ulikhet `0 <= x < 5`. `[a, b]`, `⟨a, b⟩` og `x ∈ …`/`D_f = …` i definisjonsmengde er fortsatt lov. |
| Regneark | følger Excel som før (`;` = argumentskille). Egen verden. |

## A8: ett navn, én betydning (bruker, 2026-12-07)
Gjelder CAS-raden, algebrafeltet og kalkulatoren. Regnearket beholder Excel-navnene, men regner med den felles koden.
- **A1.** `Sum`/`Produkt` med semikolon er rekke (`Sum(k²; k, 1, 10)`). Uten semikolon summeres elementene (`Sum(1, 2, 3)`, `Sum(l)`).
- **A2.** `Min`, `Maks`, `Snitt`, `Median`, `Standardavvik` og `Varians` tar tall eller liste: `Maks(4, 2, 9)` = `Maks(l)`. Komma skiller alltid elementer (R2), så desimaler skrives med punktum overalt.
- **A3.** Samme betydning uansett store og små bokstaver. `max`, `min`, `sum` og `product` blir alias for kommandoene.
- **A4.** Trekantmedianen heter bare `Medianlinje`/`TriangleMedian`. `Median` er bare statistikk.
- **A5.** `Lengde` er bare geometrisk lengde. Antall elementer heter `Antall`. `Antall`, `Kvartil1` og `Kvartil3` finnes også for lister.
- **A6.** En form som ikke finnes, gir en feilmelding med riktig skrivemåte, aldri et stille uregnet kall. `Maks` er ikke funksjonsmaksimum (det er `Toppunkt`).
- **A7.** Én eier per regning: CAS eier eksakte svar, `skolecas-num` desimalsvar. Regnearket og rekkeutvidelsen i geo kaller den felles koden.
- Delte navn som er samme begrep på ulike objekter (`Tangent`, `Nullpunkt`, `Vektor`, `Avstand` osv.) beholdes.

Status (bygd 2026-12-07, A1–A7): `Sum`, `Produkt`, `Min`, `Maks`, `Snitt`, `Median`, `Kvartil1`/`Kvartil3`, `Varians`, `Standardavvik` (og P-variantene) og `Antall` tar én liste eller flere ledd. Rekken skrives med `;` (`Sum(k²; k, 1, 10)`). Med komma er `Sum` summen av leddene, og `Sum(k^2, k, 1, 10)` gir feilen `error.list.seriesForm` med riktig skrivemåte. Variadiske tall åpner igjen hullet for desimalkomma (`Maks(2,5)` er to tall) til inntastingsrunden har tatt det.

## Delt forskrift: modell K2 (bruker)
Den delte forskriften hører til funksjonsdefinisjonen, som definisjonsmengden fra P1. `Node` i skolecas-cas endres ikke.

- **Lagring (forslag).** `Expr::Assign.domain: Option<Box<Expr>>` erstattes av `pieces: Vec<Piece>`, der `Piece { value: Expr, condition: Option<Expr> }`.
  - Én bit uten betingelse er en vanlig funksjon. Én bit med betingelse er P1.
  - Samme endring gjelder `Binding::Function` (geo) og `cas_engine::Definition` (api).
- **Kontroll ved inntasting (forslag).** Hver betingelse leses med `domain::bounds` til et intervall i parameteren. Intervallene sorteres. Overlapp gir en feil med egen `msg!`-kode. Hull er lov, og hullet ligger da utenfor definisjonsmengden.
- **Kommandoene deler opp per bit (forslag).** Hver kommando som støtter delt forskrift kjører per bit med bitens betingelse (samme vei som `keep_domain`/`restricted_solve` i dag), og slår svarene sammen.
  - `f(a)` velger biten der a ligger. Ligger a utenfor alle biter, gis `fn.outsideDomain`.
  - `Grense(f(x), x, a, −/+)` velger biten som grenser til a fra den siden. Uten side brukes begge sider, og svaret gis bare hvis de er like.
  - `Løs`/`NLøs`/`Nullpunkt`/`Topp`/`Bunn`/`Terrasse`/`Vendepunkt`/`Ekstremalpunkt` regnes per bit og slås sammen.
    Et knekkpunkt kan være topp- eller bunnpunkt når f er definert der (lukket ende hos én bit). Svaret følger samme regel for endepunkter som P1.
  - `Deriver(f)` gir en ny delt forskrift, derivert per bit. Knekkpunktene er ikke med, fordi det er elevens jobb å undersøke dem.
  - Bestemt `Integral` deles ved knekkpunktene. Ubestemt integral med skjøting (F18 B2) er senere arbeid. Til da gis det en melding.
  - Grafen tegner hver bit med fylt eller åpen ring i endene.
  - Et uttrykk der f står inni noe annet (`f(x) + 1`, `2 f(x)`) løftes til en delt forskrift med operasjonen i hver bit. To delte forskrifter i samme uttrykk (`f(x) + g(x)`) deles på felles knekkpunkter.
  - En kommando som ikke støtter delt forskrift ennå, gir en tydelig melding, aldri et stille feil svar.
- **Visning (forslag).** Klamme med én rad per bit, både i CAS-raden og i algebrafeltet. Semikolon i inndata vises som ny linje.

## Avgjort etter gjennomgangen (bruker)
- U1: valgene står alltid etter semikolon i alle kommandoer (`Deriver(f; x)`, `Integral(f; x, 0, 1)`). Komma foran valgene gir en feilmelding med riktig skrivemåte.
- A8 tas før denne runden (se A8 over).
- Følger (bruker): egen kommando `Følge`, som U1. Eksplisitt `a(n) := Følge(2n + 1; n >= 1)`, rekursiv `a(n) := Følge(2a(n − 1), a(1) = 2; n >= 2)`, endelig `Følge(2n + 1; 1 <= n <= 5)` (vises som ledd), og uten valg n ≥ 1. Uten `Følge` er `a(n) := …, n >= 1` alltid en vanlig funksjon, og gjettingen av følger ut fra formen (F9) er fjernet. `Følge(e, n, a, b)` og den rekursive kommaformen er erstattet (bygd; feil gir `error.parse.sequence*` og `error.list.sequence*`).

## Åpne punkter etter rådgiverens gjennomgang (forslag, venter på brukeren)
- R2 slik den står, tillater valg etter komma når bare ett element står foran (`Deriver(f, x)`), mens U1 sier at valgene alltid står etter `;`. `Løs`/`NLøs` følger U1 (`u1_solve.rs`) og `Sum` gir feil med komma; at alle kommandoer gjør det, er ikke sjekket.
- Biter med parametre (`a x² + 3x − 4, x < −2`) og symbolske knekkpunkter (`x < k`). Overlapp kan bare sjekkes når grensene er tall. Ellers står bitene i den rekkefølgen eleven skrev dem.
- `Grense(f'(x), x, −2, −)` i et knekkpunkt som `Deriver` har tatt ut, må virke (ensidig grense per bit).
- Følger under R2: `a(n) := 2n + 1, n >= 1` er i dag en funksjon med reell definisjonsmengde (F9).
- NLøs med betingelse (`NLøs({x³ − x = 0.2, x >= 0.5, x <= 2})`) virker nå (`u1_solve.rs`); en ensidig grense uten øvre grense gir `cas.numericRange`. Løs med betingelse gir det samme som intervallformen (testet).

## Akseptkontrakt (forslag)
Eksamensoppgavene om kontinuitet i gap-settet skal kunne løses slik eleven gjør det for hånd: definer f, ta ensidige grenser, sett dem lik og løs. Det gjelder r1-eks-2026h-d2-o2a, r1-eks-2025h-d2-o2b-ab, r1-eks-2025h-d2-o2b-ck, r1-eks-2025v-d2-o3 og s1-eks-26h-d2-2. Bare uttrykkene står i testene, aldri oppgavetekst.

## Porter (forslag)
- Bølge 1 inneholder en test som kjører hver kommando i `COMMANDS` på en f med to biter. Den skal enten regne riktig eller gi meldingen om manglende støtte, aldri et stille svar.
- Gap-settet skrives om mekanisk til ny syntaks før bølge 1 flettes inn. Porten er at `vaar_svar` er uendret for hele settet.
- Tester for skrivemåter som fjernes, skrives om, de slettes ikke. Det gjelder F21 og trig på intervall.
- E2e for de berørte filene kjøres på dagens main før parseren endres, som grunnlinje.

## Rekkefølge (forslag)
Delte filer har én eier per bølge (CLAUDE.md). Parseren og `Expr` er delt av alt, så de bygges først av én agent.
1. **Bølge 1, én agent, i to steg etter hverandre.** Steg 1a er parser, AST, lagring, visning og porten for kommandoer. Steg 1b er kommandoenes argumentformer, hjelpetekster og gap-sakene.
   - parser og AST: `;`-grupper i kall og definisjoner, `Piece`, `Liste(…)`, `Matrise(…)`, kontroll av overlapp
   - lagring i `Binding`/`Definition`, visning med klamme
   - hjelpetekster og eksempler skrives om
   - kommandoer som får ny argumentform: `Løs`/`NLøs` uten intervall og startverdi, `Sum`/`Produkt`/`Følge` med `;`, regresjon
2. **Bølge 2, parallelt:**
   - **A.** Delt forskrift i CAS-kommandoene: evaluering, Grense, Løs og punktkommandoer, Deriver, bestemt Integral, løfting.
   - **B.** Delt forskrift i grafen og algebrafeltet: tegning, ringer, punktsøk.
   - **C.** Likningssett: `når a ≠ −1`-betingelser (L5) og visning med klamme (L2).

## Likningssett med parameter: casedrøfting (bruker, 2026-12-07, «ja for nå»)
- `Løs` på lineære sett med parametre gir generelt svar og unntakstilfellene i `når`-form: `{x = 2/(a+1), y = 2/(a+1)} når a ≠ −1`, `{} når a = −1`. Nullrader (`0 = a − 2`) gir `{} når a ≠ 2` og løsningen med fri ukjent når a = 2.
- Fri ukjent vises uttrykt ved den andre ukjente (`x = 2 − y`), ikke med ny parameter t.
- Ikke-lineære sett: bare der unntaksverdiene kan finnes eksakt, ellers melding som i dag.
- Bygget i `crates/skolecas-cas/src/solve/cases.rs`: tilfellene danner en oppdeling (`a = 2`, så `a ≠ 2 og b = 1`), frie ukjente er de siste i rekkefølgen etter `;`, maks 24 tilfeller (ellers melding `cas.tooManyCases`). Ikke-lineære sett får unntakstilfeller bare for divisorer med eksakte røtter; ellers står bare betingelsene som før.

### Visning og én likning (bruker, 2026-12-07; utført)
- Svar med flere tilfeller (ulike betingelser, alle med `når`) vises i latex som klamme med én rad per tilfelle (`cases_block` i `skolecas-expr/src/latex.rs`, brukt av `condition.rs`). Teksten (`answer`) har fortsatt én linje. Flere løsninger under samme betingelse (`x = -√a når a ≥ 0, x = √a når a ≥ 0`, hver for seg slik at `Element($1, 2)` er forutsigbar) og unioner (`x = 0, x = √a når a ≥ 0`) er ikke tilfeller og vises som før.
- Produkt og kvotient av røtter vises under én rot når det er en ekvivalens (`sqrt(2)*sqrt(E/m)` som `sqrt(2*E/m)`, `sqrt(p)/sqrt(q)` som `sqrt(p/q)`): alle radikander i telleren er positive konstanter eller oppgitt ≥ 0, i nevneren > 0. Faktorer som ikke er røtter (`2`, `1/3`) blir utenfor. Bare visning (`joined_roots` i `condition.rs`), per løsning.
- Alle verdier er løsning: vises som `x ∈ ℝ` for én ukjent og `x, y ∈ ℝ` for flere (kallet `Alle(x, y)`, `condition::ALL`), også med betingelse og for `Løs(x = x)` og `Løs(x^2 + 1 > 0)`.
- Én likning får full casedrøfting som et sett bare med nøyaktig én parameter, lineær i den ukjente og uten definisjonsbetingelser på den (`Løs(a x = a; x)`; `parametric::linear_cases`, brukerens valg). Med flere parametre (`Løs(p V = n R T; T)`) gis det generelle svaret med betingelser som før. Likningssett drøftes alltid fullt.
- Sum med nøyaktig to ledd der det første er negativt og det andre positivt, skrives med det positive først i svar (`2 − y`); gjort i `convert::to_expr`, ikke i `Node`. Summer med flere ledd beholder rekkefølgen.
