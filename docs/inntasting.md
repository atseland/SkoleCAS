# Inntasting og delt forskrift

Design for skrivemåten eleven taster, og for funksjoner med delt forskrift. Status 2026-12-07: avgjort, ikke bygd.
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

Ute av omfanget: A8 (samme navn for listekommando, regnearkfunksjon og rekke: `Sum`, `Produkt`, `Min`, `Maks`, `Snitt`, `Median`) tas i egen runde **(bruker)**.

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

## Rekkefølge (forslag)
Delte filer har én eier per bølge (CLAUDE.md). Parseren og `Expr` er delt av alt, så de bygges først av én agent.
1. **Bølge 1, én agent:**
   - parser og AST: `;`-grupper i kall og definisjoner, `Piece`, `Liste(…)`, `Matrise(…)`, kontroll av overlapp
   - lagring i `Binding`/`Definition`, visning med klamme
   - hjelpetekster og eksempler skrives om
   - kommandoer som får ny argumentform: `Løs`/`NLøs` uten intervall og startverdi, `Sum`/`Produkt`/`Følge` med `;`, regresjon
2. **Bølge 2, parallelt:**
   - **A.** Delt forskrift i CAS-kommandoene: evaluering, Grense, Løs og punktkommandoer, Deriver, bestemt Integral, løfting.
   - **B.** Delt forskrift i grafen og algebrafeltet: tegning, ringer, punktsøk.
   - **C.** Likningssett: `når a ≠ −1`-betingelser (L5) og visning med klamme (L2).
