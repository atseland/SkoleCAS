# To flater: 2D og 3D

Status: bygget 2026-12-10 (bølge 0–2 flettet, e2e i `ui/e2e/to-flater.test.mjs`). Kjente kappløp
som er lagt til side: [review/2026-12-10/to-flater-backlog.md](review/2026-12-10/to-flater-backlog.md).

## Hvorfor

En rad kan ikke tolkes riktig uten å vite hvilket rom den står i. `y = 2x` er en linje i planet og
et plan i rommet; `(2, 1)` er et punkt i planet, men ikke i rommet. Med én felles CAS-logg må
appen gjette, og en R2-elev som skriver et plan uten z (`x + y = 4`), får feil svar. Med to flater
tolkes hver rad i rommet den er skrevet i.

## Vedtak (brukerens valg 2026-12-10)

- **To flater, 2D og 3D**, hver med sin egen CAS-logg og sine egne objekter. Fanene heter 2D og 3D.
- **Begge starter med grafikkvinduet synlig** og en dragbar skillelinje mellom CAS og grafikken.
- **Begge flatene lagres i samme dokumentfil.** Filformatet kan endres; det finnes ingen eldre
  filer å ta vare på.
- **Omdreiningslegemer visualiseres ikke.** De er en utregning i CAS (volum med integral).
- **3D-fanen vises for alle**, ikke bare som en innstilling for R2 (utforsking på lavere nivå).
- **Kryssprodukt og romvektorer bare i 3D** (Q7): en vektor med tre koordinater skrevet i 2D godtas
  ikke, raden får forslaget «Flytt til 3D». Kryssprodukt av to planvektorer er ikke lov.

## Forslag (agentens, ikke vedtatt)

- **Ingen delte navn mellom flatene.** f i 2D og f i 3D er to ting. Omdreiningslegemer var det
  eneste tilfellet brukeren så for seg som kobler dem, og det tegnes ikke.
- **I 3D tolkes alt som rom:** `y = 2x` og `x = 3` er plan, `z = x^2 + y^2` er en flate uten
  «Mente du», `(2, 1)` gir en feil med «Mente du (2, 1, 0)?», linjer skrives på parameter- eller
  vektorform eller `Linje(A, B)`.
- **I 2D tolkes alt i planet.** Et romuttrykk (z, tre koordinater, `Plan`, `Kule` …) gir knappen
  «Flytt til 3D» under raden, som flytter raden og bytter fane.
- **Det som bare regner** (Løs, Deriver, tall) virker likt i begge.
- **Omdreiningslegeme i 3D, senere om ønsket:** `Flate(…)` finnes alt (`commands.rs:930`), så en
  lærer kan tegne en omdreiningsflate i 3D med f definert der, uten kobling til 2D. En egen
  kommando kan komme senere.

## Plan

Merket «agentens forslag» der brukeren ikke har valgt. Brukeren har ikke innvendt mot dem
(2026-12-10), men de er ikke vedtatt.

### Kontrakter (bølge 0, lagt inn på `main`)

- `skolecas_geo::Dimension { Plane, Space }`, fast per `Construction` (`Construction::new_space()`,
  `dimension()`). Angres ikke, lagres ikke i `State`.
- **Per flate** i `Session`: `construction`, `row_memo`, `draw_cache`, `gesture`, `protocol_step`,
  `cas_tool`, `traces`, `active`. **Per dokument:** `file`, `frame`, `preserved`, `defaults`,
  `perspectives`, `tools`, `clipboard`, `language`, `cas`.
- Valgt flate settes med kommandoen `set_surface { surface: "plane" | "space" }` når fanen byttes.
  Andre kommandoer virker på valgt flate, med mindre argumentene har `surface` (`rpc::call`;
  grensesnittet sender det alltid, se `ui/src/transport.ts`). `revision` og `generation` gjelder valgt flate.
- 3D-objekter får id-er fra 2^40, så en id aldri finnes på begge flater.
- Angring per flate (agentens forslag): hver `Construction` har sin egen angrelogg.
- Regneark, Python, statistikk og tabellens «Punkter» hører til 2D (agentens forslag).
- Filformat: `FormatVersion 2.0`, `plane: { objects, cas_rows }` og `space: { objects, cas_rows }`.
  Ingen lesing av eldre filer (Q6).
- Nytt felt på `CasRowDto`: `offer: Option<RowOfferDto>`, der
  `RowOfferDto = MoveToSpace | Rewrite { text }`. Grensesnittet viser «Flytt til 3D» eller
  «Mente du: <text>». Ny kommando `cas_move_to_space { row }`: fjerner raden i 2D og legger den
  sist i 3D, to angresteg (agentens forslag).
- Nye feilkoder (tekst i `ui/src/i18n/errors/*.json`):
  - `plane.spaceValue`: «Dette er et uttrykk i rommet.» (romuttrykk i 2D, med `MoveToSpace`)
  - `plane.spaceVector`: «En vektor med tre koordinater hører til 3D.» (Q7, med `MoveToSpace`)
  - `space.planePoint`: «Et punkt i rommet har tre koordinater.» (med `Rewrite` til `(x, y, 0)`)
  - `space.planeOnly`: «{command} finnes bare i 2D.» (Sirkel, Parallell, transformasjoner,
    kjeglesnitt o.l.)
  - `cas.crossProduct` finnes alt og dekker kryssprodukt av planvektorer.

### Bølger

| Bølge | Spor | Eier | Avhenger av |
|---|---|---|---|
| 1 | A: tolkning per `Dimension` i geo/space (`space::shaped`, `claims`, `expression::check`, primitives) og feilkodene | `crates/skolecas-geo`, `crates/skolecas-space`, `ui/src/i18n/errors/` | bølge 0 |
| 1 | B: to konstruksjoner i `Session`, `set_surface`, filformat 2.0, kontrakt og `ui/src/generated/`, `api.ts`, `ui/e2e/harness.mjs` | `crates/skolecas-api` (ikke `cas_rows.rs`), `crates/skolecas-doc`, `src-tauri/` | bølge 0 |
| 1 | C: fanen heter «2D», `show("2D")` i e2e | `ui/src/layout.ts`, `ui/e2e/*.test.mjs` | etter B |
| 2 | D: `cas_rows` leser i 3D, `RowOfferDto`, `cas_move_to_space` | `cas_rows.rs`, `dto.rs` | A og B |
| 2 | E: grensesnitt per flate (state, Workspace per flate, utvalg, knappene i CasRow, angring i Header) | `ui/src/` | B, så D |
| 3 | e2e: ny `to-flater.test.mjs`, `e2e-app`, ARCHITECTURE og gjenstar | `ui/e2e/`, `docs/` | D og E |

Hver gren får Codex-review før fletting, maks to rettingsrunder.

### Valg underveis (agentens forslag, 2026-12-10)

- `Dimension` står i `State`, ikke i `Construction`, så angring og kladder beholder rommet.
- **Hvilke rader kan flyttes til 3D** (`can_move` i `cas_rows.rs`): ikke en rad med `$n`, ikke en
  rad som andre rader bruker (med `$n` eller navnet den definerer), og ikke en rad som leser navn
  definert i 2D. Tilbudet gis bare hvis en tom 3D-flate godtar raden, og selve flyttingen regner
  raden i 3D før noe skrives. Følge: en kjede som `A := (1,2,3)`, `B := (4,5,6)`, `Avstand(A, B)`
  skrevet i 2D kan ikke flyttes. Brukerens valg 2026-12-10 (V12): slik skal det være, et sjeldent
  tilfelle når 2D ikke regner romuttrykk; eleven skriver radene i 3D.
- Omskrivingen «Mente du (x, y, 0)?» gis bare når den er prøvd og virker; ikke med radlokale navn.
- I 2D leses x, y og z med verdi (`z := 2`) som verdien, og `z == 2` er en sjekk, ikke et romuttrykk.
- I 3D tegnes en funksjon som gir en trippel (`r(t) := (t, t^2, 3t)`) som romkurve; skalare
  funksjoner tegnes ikke. `Tangent(1, x^2)` og `Nullpunkt(f)` nektes i 3D (2D-objekter).
- Verditabell finnes bare i 2D.
- Utvalget tømmes ved flatebytte; uferdige CAS-utkast huskes per flate.
- Hvert kall fra grensesnittet bærer flaten sin (`surface`), så rekkefølgen mellom køene ikke
  avgjør hvilken flate et kall treffer. `set_surface` gjelder bare visningen.
