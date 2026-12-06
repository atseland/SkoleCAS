# SkoleCAS

Les docs/ARCHITECTURE.md først. Backend er Rust (Cargo-workspace i crates/ + src-tauri/); ui/ er kun visning.
Clean room: ikke kopier kode, tekst, ikoner eller ressurser fra GeoGebra.
Roller: orkestrator (hovedøkt) fletter worktrees og gjør små endringer (tekst, oppsett, noen få linjer) selv rett på `main`; `implementer` (Sonnet) tar større arbeid i worktrees; `reader` (Haiku) gjør store leseoperasjoner; `advisor` (Fable 5.2, medium) gir råd.
Sjekk før commit: cargo fmt --all, cargo clippy --workspace --all-targets -- -D warnings, `cargo test` for de berørte cratene, pnpm -C ui build. `cargo test --workspace` kjøres i CI.
Endres kommandoer eller DTO-er: skriv `ui/src/generated/` på nytt med `UPDATE_TS=1 cargo test -p skolecas-api --test contract` (rediger aldri filene for hånd).
Endres grensesnittet eller det motoren svarer: kjør e2e-filene som dekker det du endret (se «Tester» under), ikke hele suiten.

## Tester: hva kjøres når
Full e2e tar ca. 15 min og ble kjørt 130–160 ganger på to døgn, ofte to til fire ganger på samme kode. Det er for mye.
Fra 2026-12-06 er **CI den fulle kontrollen** (Rust på macOS og Linux, hele e2e i Chromium på Linux og WebKit på macOS). Lokalt kjøres bare de berørte testene; samme tester kjøres ikke to ganger.
**Full e2e kjøres aldri lokalt**, heller ikke for å finne ut hvilke tester en bred endring bryter. Det gjør CI på ca. 10 minutter; feil som dukker opp der, rettes med en gang.
- **Agenten i worktreen:** `cargo test` for det berørte cratet, `cargo check --workspace --all-targets` og clippy før den melder ferdig (ikke `cargo test --workspace`; det gjør CI), og de berørte e2e-filene: `pnpm -C ui build && (cd ui && node --test e2e/<område>.test.mjs)`. Velg filene etter område (`cas`, `numbers`, `geometry-dynamics`, `sheet`, `probability`, `settings` osv. i `ui/e2e/`). Endringer bare i CSS, tekst eller dokumentasjon trenger ingen e2e.
- **Etter å ha flettet inn `main` uten konflikter:** kjør de berørte e2e-filene igjen, ikke hele suiten.
- **Orkestratoren:** kjører ikke full e2e lokalt. Etter siste merge i en bølge pushes `main`, og neste bølge startes med en gang; CI følges i bakgrunnen, ikke ventes på. Resultatet sjekkes senest før neste merge.
- **WebKit lokalt (`e2e:webkit` eller `E2E_BROWSER=webkit node --test e2e/<fil>`):** bare for å gjenskape en feil CI har funnet.
- **Rød CI på `main`** stopper nye merger og push til den er rettet. Å kjøre den på nytt er ikke en retting.
- **Maskinen** (Mac mini M5 Pro, 15 kjerner, 24 GB RAM) tåler maks to e2e-kjøringer samtidig i tillegg til tre byggende agenter. Vent heller enn å starte en tredje.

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
- **Flettekø.** Agenten fletter inn `main` før den melder ferdig. Ikke start agenter som endrer de samme filene samtidig. Hvilke tester som kjøres når, står under «Tester».
- **Maks to rettingsrunder per gren.** Finner review nye blokkere etter runde to: stopp, gjør en rotårsaksanalyse uten kodeendring, og legg valget fram for brukeren (redesign, smalere omfang eller flett inn med kjente begrensninger). Et funn blokkerer bare hvis det er verre enn `main` eller noe en bruker treffer i vanlig bruk. Merk hvert funn «regresjon fra grenen» eller «fantes på main»; resten går i `docs/review/` som backlog.
- **Status uten å bli spurt.** Orkestratoren melder ved hver merge og minst hver halvtime: aktive agenter, hva som blokkerer, ledig disk. Start alt som ikke avhenger av et svar fra brukeren, og si tydelig hva som faktisk venter.
- **Sluttrapport per runde:** gjort / bevisst utelatt / ikke verifisert / hva som bør sjekkes i appen. En runde er ikke verifisert før CI er grønn; til da står den under «ikke verifisert».
- **Commit før lange ventinger** (e2e o.l.), så ingenting står ucommittet hvis økten stopper.
- **Prosesser drepes på PID** eller med full sti til worktreen, aldri `pkill`/`killall` på navn.
- **Kontekst:** les med `Read` og offset/limit, rediger med `Edit`, og send testutdata gjennom `tail`/`grep`. Ikke `cat` hele store filer eller rediger med Python-skript. La `reader` kartlegge først.
- **Alt på `main` pushes med en gang** etter hver commit eller merge, så `main` aldri ligger foran `origin/main` (unntak: mens CI er rød, pushes bare rettingen). Agentgrener pushes ikke; de kommer til GitHub gjennom `main` når de er flettet inn.
- **Remote:** `origin` er det offentlige repoet github.com/atseland/SkoleCAS. CI kjører ved push til `main`, men ikke når bare `docs/` og `*.md` er endret (se `.github/workflows/ci.yml`).
