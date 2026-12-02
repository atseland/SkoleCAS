# SkoleCAS – arkitektur

Mål: én desktop-app for matematikk i skolen som tar det beste fra to referanseapper
(GeoGebra Classic 6 og GeoGebra Calculator Suite), med **backend i Rust**.

- Fra *Calculator Suite*: moderne, enkel UI, app-velger (Graf, Geometri, 3D, CAS, Sannsynlighet,
  Kalkulator), forslag i algebrafeltet, matematisk tastatur, verditabell, eksamensmodus.
- Fra *Classic 6*: kraften – flere visninger samtidig (perspektiver), regneark, CAS-visning med
  rader, full verktøylinje for konstruksjon, inntastingsfelt med kommandoer, Grafikk 2, egenskapsdialog.

## Clean room

Vi kopierer **ingen** kode, tekst, ikoner, navn eller ressurser fra referanseappene. Vi bygger fra
funksjonsbeskrivelser (docs/study/) og egen matematikk. Eget navn, egen visuell profil, eget filformat.
Kommandospråket er vårt eget (norsk + engelske aliaser), men skal være kjent for brukere av slike verktøy.

## Stack

- **Tauri 2** desktop-skall. All logikk (parsing, CAS, geometri, numerikk, dokumentmodell, lagring) i Rust.
- **Frontend** (`ui/`): TypeScript + Vite + SolidJS. Kun rendering og input. Tegner grafikk på
  Canvas 2D fra ferdige primitive tegnelister som backend leverer; 3D via WebGL (three.js).
  Matte-visning med KaTeX (LaTeX produseres av Rust).
- Kommunikasjon: Tauri-kommandoer (`invoke`) med serde-JSON-typer definert i `skolecas-api`.

## Cargo-workspace

```
crates/
  skolecas-expr     Lexer, parser, AST, pretty-print (tekst + LaTeX). Ingen avhengigheter til andre crates.
  skolecas-cas      Symbolsk motor: eksakte rasjonale tall (num-bigint/num-rational), forenkle,
                    expand, faktoriser, løs (polynom, lineære systemer, numerisk fallback),
                    derivere, integrere (grunnleggende), grenser, summer.
  skolecas-num      Numerikk: adaptiv funksjonssampling m/ diskontinuiteter, implisitte kurver
                    (marching squares), rotfinning, ekstremalpunkt, regresjon, statistikk,
                    sannsynlighetsfordelinger.
  skolecas-geo      Geometrikjerne: objektgraf (DAG) med avhengigheter, punkter/linjer/segmenter/
                    sirkler/polygoner/kjeglesnitt/vektorer, skjæring, konstruksjonsverktøy,
                    oppdatering ved drag, angre/gjør om.
  skolecas-doc      Dokumentmodell: objekter, visninger, regneark-celler, CAS-rader, innstillinger;
                    lagring i eget format (.skcas = zip med JSON); eksport PNG/SVG.
  skolecas-api      Serde-DTO-er og fasade (`Session`) som frontend-kommandoene kaller.
                    Kobler expr+cas+num+geo+doc. Tegneliste-generering for visningene.
src-tauri/          Tauri-app: tynne #[tauri::command]-wrappere rundt skolecas-api::Session.
ui/                 Frontend.
```

Avhengighetsretning: expr ← cas ← num ← geo ← doc ← api ← src-tauri. (num kan bruke cas for
evaluering; geo bruker num for skjæringer.)

## Kjernekontrakter (stabile – endres kun via orkestrator)

- `skolecas_expr::Expr` – AST (tall, symbol, binær/unær op, funksjonskall, liste, likning, ulikhet, punkt/vektor-tuppel).
- `skolecas_expr::parse(&str) -> Result<Expr, ParseError>` og `to_latex(&Expr) -> String`.
- `skolecas_api::Session` – `eval_input(text) -> InputResult`, `cas_eval(row, text, mode)`,
  `view_draw_list(view_id, viewport) -> DrawList`, `tool_action(...)`, `undo/redo`, `save/load`.
- `DrawList` – liste av primitive (polyline, punkt, tekst, fylt polygon, sirkel) i verdenskoordinater
  med stil; frontend transformerer til skjerm.

## Frontend-struktur

- App-velger (Suite-stil) + "Perspektiver" (Classic-stil, flere paneler side om side, kan dras).
- Paneler: Algebra, Grafikk, Grafikk 2, 3D, CAS, Regneark, Sannsynlighet, Verditabell, Kalkulator.
- Verktøylinje med verktøygrupper, inntastingsfelt med autoforslag, matematisk tastatur.
- Språk: norsk bokmål (standard), nynorsk og engelsk via i18n-filer.

## Kvalitetskrav

`cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace` grønt. CAS har omfattende
enhetstester (tabelldrevne). Frontend: `pnpm -C ui build` og typecheck grønt.

## Arbeidsflyt

Orkestrator (main) fletter worktree-grener. Implementasjon skjer i worktrees av Sonnet-agenter
(rolle `implementer`), store leseoperasjoner av Haiku (rolle `reader`). Råd fra advisor (Fable 5.2).
