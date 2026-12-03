# SkoleCAS

Desktop-app for matematikk i skolen: graftegner, geometri, CAS og sannsynlighet.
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

![Grafvisningen](docs/screenshots/wave1.png)

`pnpm -C ui dev` viser grensesnittet i en vanlig nettleser, men uten motoren (alle kommandoer
feiler, siden de går gjennom Tauri).

## Sjekker før commit

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm -C ui build       # typesjekk og produksjonsbygg
```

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
| `crates/skolecas-cas` | symbolsk motor (skall) |
| `crates/skolecas-num` | numerikk (skall) |
| `crates/skolecas-geo` | geometrikjerne (skall) |
| `crates/skolecas-doc` | dokumentmodell (skall) |
| `crates/skolecas-api` | DTO-er, `Session` og tegnelister |
| `src-tauri` | Tauri-appen |
| `ui` | grensesnittet; `src/api.ts` speiler DTO-ene |

Motorcratene kobles på gjennom trait-ene i `crates/skolecas-api/src/seams.rs` (`Cas`, `Sampler`,
`Analyzer`, `Geometry`, `Storage`), samlet i `Engines` og gitt til `Session::with_engines`.

Ikonet lages fra `src-tauri/app-icon.svg` med `cargo tauri icon src-tauri/app-icon.svg -o src-tauri/icons`
(mobilikonene kan slettes).
