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

## Arbeidsmåte for orkestrator og agenter
Fra review av agentenes arbeid 2026-12-04. `.claude/hooks/agent-guard.sh` håndhever disk, antall worktrees, `pkill` og globale installasjoner.
- **Felles kontrakter før parallelle bølger.** Delte filer (register, tabeller, felles typer) har én eier per bølge, eller endres i serie. Ingen «merkede blokker» i delte filer. Etter hver bølge: kort review for duplisering (samme ting løst flere steder), før neste bølge starter.
- **En ustabil test stopper flettingen.** En e2e-feil som ikke kan gjenskapes stopper nye flettinger til den er rettet eller lagt i karantene med begrunnelse. «Kjent ustabil» er ikke en gyldig merge-status.
- **Flettekø.** Agenten fletter inn `main` før den melder ferdig. Ikke start agenter som endrer de samme filene samtidig. Agenter kjører berørte e2e-filer; full e2e og WebKit kjøres én gang på `main` per merge.
- **Maks to rettingsrunder per gren.** Finner review nye blokkere etter runde to: stopp, gjør en rotårsaksanalyse uten kodeendring, og legg valget fram for brukeren (redesign, smalere omfang eller flett inn med kjente begrensninger). Et funn blokkerer bare hvis det er verre enn `main` eller noe en bruker treffer i vanlig bruk. Merk hvert funn «regresjon fra grenen» eller «fantes på main»; resten går i `docs/review/` som backlog.
- **Status uten å bli spurt.** Orkestratoren melder ved hver merge og minst hver halvtime: aktive agenter, hva som blokkerer, ledig disk. Start alt som ikke avhenger av et svar fra brukeren, og si tydelig hva som faktisk venter.
- **Sluttrapport per runde:** gjort / bevisst utelatt / ikke verifisert / hva som bør sjekkes i appen.
- **Commit før lange ventinger** (e2e o.l.), så ingenting står ucommittet hvis økten stopper.
- **Prosesser drepes på PID** eller med full sti til worktreen, aldri `pkill`/`killall` på navn.
- **Kontekst:** les med `Read` og offset/limit, rediger med `Edit`, og send testutdata gjennom `tail`/`grep`. Ikke `cat` hele store filer eller rediger med Python-skript. La `reader` kartlegge først.
- **Repoet har ingen remote.** Alt arbeid finnes bare på denne disken; foreslå for brukeren å sette opp en privat remote.
