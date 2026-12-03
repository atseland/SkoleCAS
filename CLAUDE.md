# SkoleCAS

Les docs/ARCHITECTURE.md først. Backend er Rust (Cargo-workspace i crates/ + src-tauri/); ui/ er kun visning.
Clean room: ikke kopier kode, tekst, ikoner eller ressurser fra GeoGebra.
Roller: orkestrator (hovedøkt) fletter worktrees; `implementer` (Sonnet) koder i worktrees; `reader` (Haiku) gjør store leseoperasjoner; `advisor` (Fable 5.2, medium) gir råd.
Sjekk før commit: cargo fmt --all, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace, pnpm -C ui build.

## Diskplass
Mange worktrees bygger parallelt. Unngå `--release` med mindre oppgaven krever det, og kjør
`cargo clean` i worktreen når arbeidet er committet og ferdig. Orkestratoren kjører maks 3
byggende agenter samtidig og fjerner worktrees etter merge.
