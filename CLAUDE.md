# SkoleCAS

Les docs/ARCHITECTURE.md først. Backend er Rust (Cargo-workspace i crates/ + src-tauri/); ui/ er kun visning.
Clean room: ikke kopier kode, tekst, ikoner eller ressurser fra GeoGebra.
Roller: orkestrator (hovedøkt) fletter worktrees og gjør små endringer (tekst, oppsett, noen få linjer) selv rett på `main`; `implementer` (Sonnet) tar større arbeid i worktrees; `reader` (Haiku) gjør store leseoperasjoner; `advisor` (Fable 5.2, medium) gir råd.
Sjekk før commit: cargo fmt --all, `pnpm -C ui format` (Biome formaterer TS/JS i `ui/`; `pnpm -C ui build` feiler på uformatert kode, brukerens valg 2026-12-11), cargo clippy --workspace --all-targets -- -D warnings, `cargo nextest run -p <crate>` og `cargo test --doc -p <crate>` for de berørte cratene (nextest kjører ikke doc-tester; brukerens valg 2026-12-08), pnpm -C ui build (kjører også `pnpm -C ui lint`: oxlint med Solid 2-regler og typebevisste regler, `ui/.oxlintrc.json`; brukerens valg 2026-12-11). Lint-regler slås bare på som `error`, ikke `warn`; hva som venter, står i gjenstar S13.
Endres kommandoer eller DTO-er: skriv `ui/src/generated/` på nytt med `UPDATE_TS=1 cargo test -p skolecas-api --test contract` (rediger aldri filene for hånd).
Endres grensesnittet eller det motoren svarer: kjør e2e-filene som dekker det du endret (se «Tester» under), ikke hele suiten.

## Tester: hva kjøres når
Testregimet i `docs/TESTING.md` er delvis innført (se «Status» øverst der); resten er forslag. Reglene under gjelder.
E2e kjører fem filer samtidig, og testserveren bygges én gang per kjøring (`ui/e2e/global-setup.mjs`, brukerens valg 2026-12-08). Før det tok full e2e ca. 15 min og ble kjørt altfor ofte på samme kode.
**CI er slått av til lansering** (2026-12-06): `ci.yml` og `slow-tests.yml` ligger i `.github/workflows/`, men er deaktivert på GitHub. `python-selftest.yml` er aktiv, men startes bare for hånd. Lokalt kjøres bare de berørte testene. Full e2e kjøres når brukeren ber om det, eller av orkestratoren ved milepæler (se «Orkestratoren» under).
- **Agenten i worktreen:** `cargo nextest run -p <crate>` og `cargo test --doc -p <crate>` for det berørte cratet, `cargo check --workspace --all-targets` og clippy før den melder ferdig (ikke hele workspacet), og de berørte e2e-filene i én kommando, i forgrunnen og med Bash-timeout 600000: `pnpm -C ui e2e:files e2e/<område>.test.mjs e2e/<annet>.test.mjs` (bygger ui, kjører fem filer samtidig). Kommandoen skriver bare et sammendrag med feilene; hele loggen og sammendraget ligger i `<git-common-dir>/testkjor/` (`maskin/bin/testkjor.py`). Velg filene etter område (`cas`, `numbers`, `geometry-dynamics`, `sheet`, `probability`, `settings` osv. i `ui/e2e/`). Endringer bare i CSS, tekst eller dokumentasjon trenger ingen e2e.
- **Den ekte appen (WKWebView):** `pnpm -C ui e2e:app` bygger en debug-app med featuren `e2e-webdriver` og kjører `ui/e2e-app/smoke.test.mjs` mot den gjennom køen (ca. 10 s varm). Kjør den når endringen gjelder Tauri-laget (`src-tauri/`), 3D/WebGL eller noe som kan oppføre seg annerledes i WKWebView enn i den hodeløse nettleseren. Vakta regner den ikke som hele suiten (brukerens valg 2026-12-09). Featuren er bare for debug-bygg og må aldri med i et bygg som sendes ut (eksamensmodus).
- **Windows (WebView2):** en Windows 11-VM på hermes kjører `ui/e2e-app` med `sh ui/e2e-app/windows/kjor.sh <run-id>`. Appen bygges av `python-selftest.yml` på GitHub, så grenen må være pushet. Oppsett, drift og begrensninger: `docs/windows-test.md`.
- **Før push av `main` (G3):** `.githooks/pre-push` kjører fmt, `pnpm -C ui build`, clippy, alle Rust-tester, LU-filene, eksamenstesten og `e2e:app` (gjennom køen), og stopper pushen ved feil. Slås på per klon med `git config core.hooksPath .githooks`. `git push --no-verify` bare når brukeren sier det. Detaljer: G3 i `docs/TESTING.md`.
- **Etter å ha flettet inn `main` uten konflikter:** kjør de berørte e2e-filene igjen, ikke hele suiten.
- **Orkestratoren:** kan kjøre full e2e uten å spørre ved milepæler: før en stor gren (som et rammeverksbytte) flettes, og etter siste merge i en bølge som rører mye av grensesnittet. Ellers kjøres bare de berørte filene, og agentene i worktrees kjører aldri hele suiten (brukerens valg 2026-12-11; kommandoen merkes `# godkjent-av-bruker`, og `--på-nytt` krever fortsatt brukerens ord). Etter siste merge i en bølge pushes `main`, og neste bølge startes med en gang.
- **Maskinen** (Mac mini M5 Pro, 15 kjerner, 24 GB RAM) tåler maks to e2e-kjøringer samtidig i tillegg til tre byggende agenter. `pnpm e2e`-skriptene går gjennom en kø for hele maskinen som holder dette: en tredje kjøring venter opptil 5 min og avslutter så med kode 75. Kjør da igjen senere, ikke utenom køen. Samme kode og samme kommando gir det lagrede resultatet uten ny kjøring; `--på-nytt` til slutt kjører likevel, men bare når brukeren ber om det (vakta krever `# godkjent-av-bruker`). Én kjøring er én løype gjennom filene, også når filene i den går parallelt (`--test-concurrency`) (brukerens valg 2026-12-08).

## Pekere
- Alt som er åpent (bestemt men ikke bygget, venter på brukerens valg, kjente feil, senere, uprøvd) står i `docs/gjenstar.md`. Fjern et punkt der når det er bygget og sjekket i koden, og legg nye åpne punkter inn der.
- Kommandonavn står bare i registeret `crates/skolecas-expr/src/commands.rs` (`COMMANDS`).
- Designsystemet i `docs/design/system/` beskriver appen; kilden er `ui/src/design/*.css` og `ui/src/components/Icon.tsx`. Endrer du UI, oppdaterer du komponentens `README.md` der i samme commit. `pnpm -C ui build` kjører `ui/scripts/check-design.mjs` først og feiler på klasser og stier som ikke finnes (brukerens ønske 2026-12-11).
- Feilmeldinger er koder (`msg!`) med tekster bare i `ui/src/i18n/errors/{nb,nn,en}.json`; `cargo test` feiler på manglende og ubrukte koder.

## Diskplass
Mange worktrees bygger parallelt. Unngå `--release` med mindre oppgaven krever det, og kjør
`cargo clean` i worktreen når arbeidet er committet og ferdig. Orkestratoren kjører maks 3
byggende agenter samtidig (vakta teller worktrees, maks 3). Worktrees slettes ikke for hånd:
`~/ATSeland/maskin/bin/rydd-worktrees.sh` fjerner dem som er merget, rene og urørte i 24 timer, hver
natt (`--tørr` viser hva den ville gjort).

## Arbeidsmåte for orkestrator og agenter
Fra review av agentenes arbeid 2026-12-04. `.claude/hooks/agent-guard.sh` håndhever disk, antall worktrees, `pkill`, globale installasjoner og e2e. For e2e nekter vakta hele suiten og `--på-nytt` uten `# godkjent-av-bruker`, og e2e startet direkte med `node`, utenom køen (tekst i anførselstegn, som i grep og sed, telles ikke). Samme kode og kommando gir det lagrede resultatet fra køen (brukerens valg 2026-12-09).
- **Felles kontrakter før parallelle bølger.** Delte filer (register, tabeller, felles typer) har én eier per bølge, eller endres i serie. Ingen «merkede blokker» i delte filer. Etter hver bølge: kort review for duplisering (samme ting løst flere steder), før neste bølge starter.
- **En ustabil test stopper flettingen.** En e2e-feil som ikke kan gjenskapes stopper nye flettinger til den er rettet eller lagt i karantene med begrunnelse. «Kjent ustabil» er ikke en gyldig merge-status.
- **Flettekø.** Agenten fletter inn `main` før den melder ferdig. Ikke start agenter som endrer de samme filene samtidig. Hvilke tester som kjøres når, står under «Tester».
- **Maks to rettingsrunder per gren.** Finner review nye blokkere etter runde to: stopp, gjør en rotårsaksanalyse uten kodeendring, og legg valget fram for brukeren (redesign, smalere omfang eller flett inn med kjente begrensninger). Et funn blokkerer bare hvis det er verre enn `main` eller noe en bruker treffer i vanlig bruk. Merk hvert funn «regresjon fra grenen» eller «fantes på main»; resten går i `docs/review/` som backlog.
- **Status uten å bli spurt.** Orkestratoren melder ved hver merge og minst hver halvtime: aktive agenter, hva som blokkerer, ledig disk. Start alt som ikke avhenger av et svar fra brukeren, og si tydelig hva som faktisk venter.
- **Sluttrapport per runde:** gjort / bevisst utelatt / ikke verifisert / hva som bør sjekkes i appen.
- **Commit før lange ventinger** (e2e o.l.), så ingenting står ucommittet hvis økten stopper.
- **Prosesser drepes på PID** eller med full sti til worktreen, aldri `pkill`/`killall` på navn.
- **Kontekst:** les med `Read` og offset/limit, rediger med `Edit`, og send testutdata gjennom `tail`/`grep`. Ikke `cat` hele store filer eller rediger med Python-skript. La `reader` kartlegge først. Vakta nekter `perl -i`, `sed -i`, `>`, `>>`, `tee` og python/node som skriver til filer i `crates/`, `ui/` og `src-tauri/`; en masseendring som `Edit` ikke klarer, slipper gjennom med `# skriptredigering: <hvorfor>` i kommandoen (brukerens valg 2026-12-09).
- **Remote:** `origin` er det offentlige repoet github.com/atseland/SkoleCAS.
