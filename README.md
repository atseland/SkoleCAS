# SkoleCAS

Desktop-app for matematikk i skolen: CAS med grafikk og geometri i én flate, 3D, regneark,
sannsynlighet og Python, med oppgaver, besvarelse og PDF-eksport.
Backend i Rust (Tauri 2), grensesnitt i SolidJS. Se [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Forutsetninger

- Rust 1.92 eller nyere
- Node 20.19+ eller 22.12+, og pnpm
- Tauri CLI: `cargo install tauri-cli --version ^2 --locked`
- Systempakkene Tauri krever for din plattform (på macOS: Xcode Command Line Tools)

## Utvikling

```sh
pnpm -C ui install
cargo tauri dev        # starter Vite og appen
cargo tauri build      # lager installasjonspakke
```

I utviklingsbygg kan dokumentet fylles ved oppstart, med inntastinger skilt med `;`:

```sh
SKOLECAS_SEED='f(x)=a x^2+b;A=(2,0)' cargo tauri dev
```

![SkoleCAS (eldre skjermbilde, fra før én flate)](docs/screenshots/app-final.png)

`pnpm -C ui dev` viser grensesnittet i en vanlig nettleser, men uten motoren (alle kommandoer
feiler, siden de går gjennom Tauri).

## Sjekker før commit

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run -p <crate> && cargo test --doc -p <crate>   # de berørte cratene
pnpm -C ui build       # typesjekk og produksjonsbygg
pnpm -C ui e2e:files e2e/<område>.test.mjs   # nettlesertester mot den ekte motoren
pnpm -C ui e2e:app     # den ekte appen (WKWebView) med WebDriver, bare debug-bygg
```

E2e-skriptene bygger grensesnittet og testserveren (`crates/skolecas-api/examples/e2e_server.rs`)
og kjører filene i `ui/e2e/` i en hodeløs Chromium, fem om gangen, gjennom en kø for hele maskinen
(`pnpm -C ui e2e` kjører alle). Hvilke tester som kjøres når: [CLAUDE.md](CLAUDE.md) og
[docs/TESTING.md](docs/TESTING.md). Nettleseren installeres én gang med
`pnpm -C ui exec playwright-core install chromium` (eller pek `CHROME_PATH` på en). Testene sender
aldri inndata til skrivebordet. `node ui/e2e/screenshot.mjs` lager et nytt skjermbilde til samme fil
som det over.

Appen bygger inn `ui/dist` når den kompileres. På en fersk utsjekk lager `src-tauri/build.rs` en tom
mappe, så Rust-sjekkene virker uten frontenden. Skal du kjøre appen uten Tauri CLI, må du bygge
frontenden først og slå på `custom-protocol`:

```sh
pnpm -C ui build
cargo run -p skolecas-app --features custom-protocol
```

## Oppbygning

| Mappe | Innhold |
| --- | --- |
| `crates/skolecas-expr` | lexer, parser, AST, utskrift som tekst og LaTeX (grammatikken er beskrevet i `src/lib.rs`) |
| `crates/skolecas-cas` | symbolsk motor (CAS) |
| `crates/skolecas-num` | numerikk: sampling, implisitte kurver, nullpunkter, statistikk |
| `crates/skolecas-geo` | objektmodellen: alle objekter, avhengigheter, verktøy og angrelogg |
| `crates/skolecas-doc` | dokumentmodell og filformatet `.skcas` |
| `crates/skolecas-sheet` | regneark: celler, formler, CSV |
| `crates/skolecas-space` | 3D: flater, kurver og 3D-geometri med tegnelister |
| `crates/skolecas-api` | DTO-er, `Session`, filer og tegnelister |
| `src-tauri` | Tauri-appen |
| `ui` | grensesnittet; `src/api.ts` speiler DTO-ene |

`skolecas-api` bruker den symbolske motoren (`skolecas-cas`) direkte, blant annet i
`cas_engine.rs`. Tauri-appen og testserveren kaller samme kommandotolk
(`crates/skolecas-api/src/rpc.rs`).

Ikonet lages fra `src-tauri/app-icon.svg` (sirkel, Windows og resten) med
`cargo tauri icon src-tauri/app-icon.svg -o src-tauri/icons` (mobilikonene kan slettes).
macOS bruker en avrundet firkant: kjør `cargo tauri icon src-tauri/app-icon-macos.svg -o <tmp>`
etterpå og kopier bare `icon.icns` inn i `src-tauri/icons/`.

## Lisens

SkoleCAS av Lektor Seland. Koden er lisensiert under Apache License 2.0, se [LICENSE](LICENSE).
Kopier og videreutviklinger skal krediteres med «Basert på SkoleCAS» og lenke til dette repoet, og
kan ikke bruke navnet SkoleCAS eller appikonet, se [NOTICE](NOTICE) og [TRADEMARK.md](TRADEMARK.md).
Versjoner som er hentet før 2026-12-10, er under MIT. Skriftene som følger med har egne lisenser, se [docs/lisenser-skrifter.md](docs/lisenser-skrifter.md) og [docs/lisenser-python.md](docs/lisenser-python.md).
