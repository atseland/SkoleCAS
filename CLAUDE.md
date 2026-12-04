# SkoleCAS

Les docs/ARCHITECTURE.md først. Backend er Rust (Cargo-workspace i crates/ + src-tauri/); ui/ er kun visning.
Clean room: ikke kopier kode, tekst, ikoner eller ressurser fra GeoGebra.
Roller: orkestrator (hovedøkt) fletter worktrees; `implementer` (Sonnet) koder i worktrees; `reader` (Haiku) gjør store leseoperasjoner; `advisor` (Fable 5.2, medium) gir råd.
Sjekk før commit: cargo fmt --all, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace, pnpm -C ui build.
Endres kommandoer eller DTO-er: skriv `ui/src/generated/` på nytt med `UPDATE_TS=1 cargo test -p skolecas-api --test contract` (rediger aldri filene for hånd).
Endres grensesnittet eller det motoren svarer: kjør også `pnpm -C ui e2e` (ca. 15 min) og `pnpm -C ui e2e:webkit`.

## Pekere
- Kommandonavn står bare i registeret `crates/skolecas-expr/src/commands.rs` (`COMMANDS`).
- Feilmeldinger er koder (`msg!`) med tekster bare i `ui/src/i18n/errors/{nb,nn,en}.json`; `cargo test` feiler på manglende og ubrukte koder.

## Diskplass
Mange worktrees bygger parallelt. Unngå `--release` med mindre oppgaven krever det, og kjør
`cargo clean` i worktreen når arbeidet er committet og ferdig. Orkestratoren kjører maks 3
byggende agenter samtidig og fjerner worktrees etter merge.
