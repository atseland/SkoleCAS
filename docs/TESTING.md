# Testregime for SkoleCAS

**Status (oppdatert 2026-12-10):** delvis innført; resten er forslag. Gjeldende regler for testkjøring står i `CLAUDE.md` under «Tester», og de går foran dette dokumentet der de er uenige. Åpne punkter står også i [gjenstar.md](gjenstar.md) (V3, V4, B12, B13).

**Innført og sjekket i repoet 2026-12-09:**
- e2e-vakta i `.claude/hooks/agent-guard.sh`: hele suiten og `--på-nytt` krever `# godkjent-av-bruker`, og e2e startet direkte med `node` nektes. Sperren mot samme fil på samme kode (2026-12-08) er erstattet av køens lagrede resultat (2026-12-09).
- `cargo nextest run -p <crate>` og `cargo test --doc -p <crate>` for berørt crate (brukerens valg 2026-12-08, `CLAUDE.md`).
- T2: fem e2e-filer samtidig, og testserveren bygges én gang per kjøring (`ui/e2e/global-setup.mjs`, brukerens valg 2026-12-08). Full kjøring er ikke målt på nytt.
- Køen og det lagrede resultatet: `pnpm e2e`-skriptene går gjennom `maskin/bin/testkjor.py`; samme kode og kommando gir det lagrede resultatet (brukerens valg 2026-12-09).
- Trace ved feil i `ui/e2e/harness.mjs`, og `a11y` delt i `a11y` og `a11y-axe`.
- `pnpm -C ui e2e:app`: røyktest mot den ekte Tauri-appen (WKWebView) i `ui/e2e-app/smoke.test.mjs`, med featuren `e2e-webdriver` (bare debug-bygg). Dette erstatter ikke røyktesten som er foreslått under L4. `ui/e2e-app` kjøres også i en Windows 11-VM på hermes ([windows-test.md](windows-test.md)).

**G3-hooken (bygget 2026-12-11):** `.githooks/pre-push`, se avsnitt 3.

**Fortsatt forslag, ikke bygget:** LP lokalt, fasitfilene (Q4 utsatt), den vanlige røyktesten per område i Chromium og WebKit, T1 (tabell fra sti til e2e-filer), T3 (én testbinær per crate), LU (Vitest) og FLYTT NED-gjennomgangen. Tallene i avsnitt 6 er målt før T2 og e2e:app, bortsett fra det som er merket «Målt 2026-12-08».

Forslaget er gjennomgått mot koden av to andre modeller samme dag (GPT-6.2 Astra og Gemini 4 Neon), og funnene er ført inn.

Dokumentet er skrevet for agenter som skal gå gjennom testene som finnes, og for agenter som skriver nye.

## Valg og hvem som tok dem

| Valg | Tatt av | Status |
|---|---|---|
| Full e2e kjøres bare når brukeren ber om det. Ingen nattlig kjøring. | brukeren | bestemt |
| Agentene kjører bare testene som er berørt av endringen. | brukeren | bestemt (`CLAUDE.md`) |
| Samme kode og kommando gir det lagrede resultatet fra køen; hele suiten og `--på-nytt` krever `# godkjent-av-bruker`. | brukeren (2026-12-08, endret 2026-12-09) | bestemt, bygget (`agent-guard.sh`, `testkjor.py`) |
| GIAC eller SymPy kan brukes som fasit for matematisk riktighet. GIAC er antatt raskest. | brukeren | bestemt |
| G3 (før push) håndheves med en hook. | brukeren | bestemt, bygget (`.githooks/pre-push`) |
| I hooken betyr LU de tre filene uten nettleser, og røyktesten betyr `e2e:app` og eksamenstesten i `shell.test.mjs`, til laget per område finnes. LP kjøres ikke, for det finnes ikke lokalt. | agenten (2026-12-11) | forslag, bygget |
| Appen skal støtte Windows og macOS ved lansering (Q7). | brukeren | bestemt |
| Tester på Windows/WebView2 mangler og er et hull (H4). | brukeren | bestemt |
| Windows-appen testes i GitHub Actions hvis kjøringen kommer i gang med en gang, ellers finnes en annen løsning (Q8). | brukeren | bestemt, bygget: Actions bygger appen, VM-en på hermes kjører `ui/e2e-app` ([windows-test.md](windows-test.md)) |
| Røyktesten kjøres i både Chromium (WebView2) og WebKit (WKWebView) lokalt. | agenten | forslag |
| Om fasitsvarene lagres som filer eller GIAC kjøres i testene (Q4). | brukeren | utsatt. Agentens forslag står under L2. |
| Måling av faktiske tider før regimet innføres. | brukeren | ikke nå. e2e-tid per fil er likevel målt utenom Python, se avsnitt 6. |
| T1: en tabell fra endrede stier til e2e-filer avgjør hva «berørt» betyr. | agenten | forslag |
| T2: flere e2e-filer samtidig (forslaget var to; innført som fem, avsnitt 3). | agenten foreslo, brukeren valgte 2026-12-08 | innført; stabilitet under last målt bare én gang (Q9) |
| T3: én integrasjonstest-binær per crate. | agenten | forslag, måles først |
| LU: rene UI-funksjoner testes med Vitest uten nettleser. | agenten | forslag |
| Lag, merkelapper, budsjetter og prosessen under. | agenten | forslag |

## 1. Prinsipp

1. Hver risiko testes på det laveste laget som kan fange den, og bare der. Er samme oppførsel testet på to lag, skal grunnen stå i testen.
2. Samme kode testes én gang. Utdata sendes til en fil og leses derfra.
3. Testingen blir raskere ved å flytte og velge tester, aldri ved å svekke dem. Reglene som hindrer det står i avsnitt 4.

Bakgrunn: full e2e ble kjørt 130–160 ganger på to døgn, ofte to til fire ganger på samme kode. Problemet var gjentatte kjøringer, ikke først og fremst at suiten er treg.

## 2. Lag

| Lag | Hører hjemme | Hører ikke hjemme | Budsjett (forslag) |
|---|---|---|---|
| L1 Rust-enhet | rene funksjoner, parser, feilkoder, lagrede filer, tidsavbrudd | I/O, UI | ms per test |
| L2 Fasit og egenskaper | matematisk riktighet mot GIAC/SymPy | koblingen til UI | sekunder per crate |
| L3 Kontrakt | DTO-er, generert TS, kommandoregister, i18n-koder | logikk | sekunder |
| LP Python uten UI | kjøring, sandkasse, pakker, filer i Python-delen | visning i UI | sekunder |
| LU UI-logikk uten nettleser | rene funksjoner i `ui/src` (tekst- og formelbehandling, tilstand) | layout, KaTeX-gjengivelse, canvas, fokus | sekunder i alt |
| L4 e2e | brukerflyt og kobling, ett eksempel per flyt | matematisk riktighet utover ett eksempel | hele suiten under 5 min |

### L1 Rust-enhet
- **Parser:** `parse(print(x)) == x`, desimalkomma og implisitt multiplikasjon. En fuzz-test sjekker at parseren aldri krasjer.
- **Lagrede filer:** et sett gamle dokumentfiler i repoet skal alltid kunne åpnes og gi samme innhold. En ny filversjon legger til en fil i settet, den fjerner ingen.
- **Heng:** tunge eller patologiske uttrykk gir svar eller en tidsavbruddsfeil innen fast tid.
- **Feilkoder:** `msg!`-sjekken som finnes i dag.

### L2 Fasit og egenskaper
- **Fasittabeller:** input og forventet svar per kommando. Hver kommando i `COMMANDS` har minst én rad, og en test feiler hvis den mangler.
- **Tabell framfor mange testfunksjoner:** ett nytt tilfelle er én ny rad, ikke en ny `#[test]` eller en ny e2e-test. `crates/skolecas-cas/tests/corpus/` er et slikt sett i dag og kan bygges ut.
- **Sammenligning med GIAC/SymPy:** svaret skal være matematisk likt, ikke ha lik tekst. Det betyr at differansen forenkles til 0, eller at verdiene er like i tilfeldige punkter. GeoGebra bruker GIAC, så vi sammenligner aldri hvordan svaret skrives (clean room).
- **Egenskapstester:** regler som gjelder for alle input. En løsning satt inn i likningen gjør den sann, den deriverte av et integral gir uttrykket tilbake, og like uttrykk har samme verdi i tilfeldige punkter.
- **Avvik fra fasiten:** når vi og fasiten er uenige, føres tilfellet i en liste over kjente avvik med begrunnelse. Det skal ikke slettes stille.
- **Q4, agentens forslag:** fasitsvarene lages på forhånd av et skript som kjører SymPy eller GIAC, og lagres som filer i repoet. Testene leser filene og trenger ikke fasitverktøyet installert. Skriptet kjøres på nytt når tabellen får nye rader. Ikke bestemt.

### L3 Kontrakt
- I en gate kjøres `cargo test -p skolecas-api --test contract` uten `UPDATE_TS`. Da feiler testen når `ui/src/generated/` ikke stemmer med Rust. Med `UPDATE_TS=1` skrives filene på nytt uten sammenligning, så den varianten er bare for å oppdatere dem.
- Kommandoregisteret og feilkodene på nb, nn og en skal være komplette.

### LP Python uten UI
En tredjedel av e2e-filene gjelder Python. Logikk i Python-delen skal testes uten å starte appen. Gjennomgangen avklarer hvordan, og om `python-selftest` allerede dekker noe av det. Det er ikke sjekket.

### LU UI-logikk uten nettleser (forslag)
- **I dag:** tre filer i `ui/e2e/` kjører uten motor og nettleser. `queue.test.mjs` importerer `ui/src/queue.ts` direkte, og `shared-ui` og `i18n-text` leser kildefilene som tekst. Resten av UI-logikken testes gjennom nettleseren.
- **Hvorfor `node --test` ikke rekker:** Node leser ikke `.tsx`, og heller ikke `.ts`-filer som importerer andre filer uten filendelse (`from "../api"`), slik koden i `ui/src` gjør. `queue.ts` virker fordi den ikke importerer noe lokalt. Kontrollert 2026-12-08 på `graphics/pointer.ts` og `components/Formula.tsx`.
- **Forslag:** Vitest uten jsdom, som bruker Vite-oppsettet som finnes og leser både `.tsx` og importer uten filendelse. Eksempler på kandidater: fortegnsregelen i `Formula.tsx` og flyttingen av utkast i `CasPanel.tsx`.
- Laget innføres når gjennomgangen (avsnitt 5) finner e2e-tester som bare sjekker slik logikk. Det bygges ikke på forhånd, fordi en ekstra testkjører koster i regler, hooks og agentenes kontekst.
- Komponenttester i et simulert nettlesermiljø (jsdom med Solid Testing Library) og Vitests nettlesermodus tas bare inn når et konkret behov er vist. jsdom viser ikke layout, KaTeX-gjengivelse eller canvas, så slike sjekker blir i L4.

### L4 e2e
- Én test per brukerflyt. Den viser at motor og UI henger sammen, ikke at matematikken er riktig.
- **Slik er den bygget i dag:** 55 filer i `ui/e2e/` (2026-12-10). Playwright brukes som bibliotek under `node --test`. De fleste filene starter sin egen testserver på en ledig port, sin egen arbeidsmappe og sin egen nettleser, og hver test får en ny nettleserkontekst (`ui/e2e/harness.mjs`). Python-filene gjenbruker til dels konteksten (`python-harness.mjs`). Oppsettet venter på tilstand, ikke på tid. Unntak som skal rettes: faste ventinger i `python-ui`, `python-members`, `python-view`, `python-sandbox` og `python-packages` (opptil 4 s), og én pause på 50 ms i `a11y`.
- **Røyktest:** én kort test per område (cas, numbers, geometry, sheet, probability, python, settings, files). Hele settet bør ta under 2 min.
- **Faste e2e-tester som alltid er med i røyktesten:**
  - eksamensmodus: så lenge den er avskrudd (brukerens valg 2026-12-07, `EXAM_MODE_ENABLED` i `crates/skolecas-api/src/contract.rs`), brukes testen i `shell.test.mjs` som sjekker at menyvalget er borte og at motoren avviser start. Testen av aktiv eksamen i `settings.test.mjs` hoppes over nå og teller ikke. Når modusen slås på, byttes den inn igjen.
  - a11y-sjekkene for skjermene som endres
  - En røyktest som hoppes over, regnes som feilet. Røykkjøringen skal vise at hver obligatorisk test faktisk besto.
- **T2, flere filer samtidig (innført 2026-12-08, brukerens valg):** `pnpm e2e` og `pnpm e2e:files <filer>` kjører fem filer samtidig (`--test-concurrency=5`; `E2E_CONCURRENCY` overstyrer i `shard.mjs`, CI bruker 2; WebKit og stress går fortsatt én om gangen). Før: én om gangen. Serverne har egen port og arbeidsmappe. Målt på 10 filer (82 tester): 452 s én om gangen, 177 s med 3 samtidig, 114 s med 5 samtidig, alle bestått, og tiden per fil var uendret. Taket er den lengste fila. Én kjøring med parallelle filer teller som én e2e-kjøring (brukerens valg, `CLAUDE.md`). Testserveren bygges én gang per kjøring (`ui/e2e/global-setup.mjs` setter `E2E_SERVER_BIN`). Stabilitet under last er bare prøvd én gang per nivå.
  - **Trace ved feil (2026-12-08, oppgave godkjent av brukeren; standard på er agentens valg etter målingen):** `harness.mjs` tar opp hver test med Playwrights tracing (skjermbilder og DOM-øyeblikksbilder) og lagrer opptaket bare når testen feiler, i `ui/e2e-traces/<fil>-<testnavn>.zip` (ikke i git). Stien skrives i testutdataene (`trace: …`). Åpne det med `pnpm -C ui exec playwright-core show-trace <zip>`. `E2E_TRACE=0` slår det av. Ekstra tid: se «Målt 2026-12-08» i avsnitt 6.
  - **Fra review 2026-12-08:** skjermbildene i `/tmp` og byggingen av testserveren per fil er rettet (sjekket 2026-12-10: `cas.test.mjs` skriver ikke til `/tmp`, serveren bygges i `global-setup.mjs`). Ikke kontrollert: om to kalde bygg kan ødelegge hverandres Pyodide-cache (`ui/scripts/fetch-pyodide.mjs`).
- **Plattform (H4):** appen skal støtte Windows og macOS. e2e starter motoren bak en testserver og kjører grensesnittet i en hodeløs nettleser, ikke i Tauri. Standard er Chromium, samme motor som WebView2 på Windows. `E2E_BROWSER=webkit` gir WebKit, nærmest WKWebView på macOS (`ui/e2e/harness.mjs`). Begge kan kjøres lokalt på macen.
  - **Forslag:** røyktesten kjøres i både Chromium og WebKit. Det dekker begge nettlesermotorene uten ventetid.
  - **Det dette ikke dekker:** selve Windows-appen, altså Tauri-skallet, WebView2-isolering (COOP/COEP), filstier og dialoger, skrifter og skalering, og Python i appen. `python-selftest.yml` bygger Windows-appen og kjører Python-selvtesten på `windows-latest` (startes for hånd), og `ui/e2e-app` kjøres mot appen i en Windows 11-VM på hermes ([windows-test.md](windows-test.md)). Filvelger, skalering og en ekte PC er ikke prøvd (B5 i [gjenstar.md](gjenstar.md)).
  - **Alternativ hvis Actions er for tregt:** en Windows 11 ARM-VM på macen, eventuelt som self-hosted runner. Raskere å starte, men trenger 4–8 GB av macens 24 GB og må vedlikeholdes.

## 3. Gates

| Gate | Når | Innhold | Håndheving |
|---|---|---|---|
| G1 | commit | `cargo fmt --all`, `cargo check` | forslag: hook |
| G2 | agenten melder ferdig | `cargo nextest run` og `cargo test --doc` for berørt crate, clippy, kontrakt, `pnpm -C ui build`, berørte e2e-filer | agentens ansvar. Samme kode gir det lagrede resultatet fra køen (`testkjor.py`). |
| G3 | før push av `main` | alle Rust-tester (L1–L3), LP, LU og røyktesten; i hooken også fmt, clippy og `pnpm -C ui build` | `.githooks/pre-push` (brukerens valg), se under |
| Full | når brukeren ber om det | alle e2e-filer | `agent-guard.sh` krever `# godkjent-av-bruker` |

**G3-hooken (`.githooks/pre-push`):** slås på per klon med `git config core.hooksPath .githooks` (ikke globalt; det slår av hooks i `.git/hooks`, der det bare ligger eksempelfiler). Den sjekker bare push til `main`; andre grener slipper gjennom. Commiten som pushes må være `HEAD`, og sporede filer må være uendret, fordi hooken tester arbeidstreet (agentens valg). Stegene, billigst først: `cargo fmt --all --check`, `pnpm -C ui build` (Biome, oxlint, tsc), clippy med `-D warnings`, `cargo nextest run --workspace` (kontrakten med, uten `UPDATE_TS`), `cargo test --doc --workspace`, `pnpm -C ui e2e:files` med `queue`, `shared-ui`, `i18n-text` (LU i dag) og `shell` (eksamenstesten), og `pnpm -C ui e2e:app`. e2e går gjennom køen og gir lagret resultat på samme kode, også en lagret feil: den kjøres bare om igjen med ny kode eller `--på-nytt` (brukerens ord). En commit som har bestått, hoppes over (`<git-common-dir>/pre-push/ok-<sha>`, agentens valg); loggene ligger i samme mappe. Ved feil skrives halen av loggen (cargo, pnpm) eller hele køsammendraget (e2e) og stien. Kode 75 betyr at køen er full, ikke en testfeil. LP mangler (B12 i gjenstar), og røyktesten per område er ikke bygget (B13). Målt 2026-12-11 med varm cargo-target i en worktree: 85–151 s uten lagrede testresultater, 42 s med køens lagrede e2e-resultat. Nødutgang: `git push --no-verify`, bare når brukeren sier det.

**Endring i en delt crate eller i `ui/src/generated/`** (`skolecas-expr`, `skolecas-api` o.l.): «berørte e2e» kan ikke bety alle filene. Da kjøres L1–L3, røyktesten og i tillegg e2e-filene som bruker akkurat det som ble endret. Eksempler: en endret kommandosignatur i registeret utløser `autocomplete`, og en endret konstant i `generated/` utløser filene som tester den. Røyktesten alene er ikke nok, for den dekker ett eksempel per område. Full e2e bare på forespørsel.

**Bare CSS, tekst eller dokumentasjon:** G1 og `pnpm -C ui build`. Ingen e2e. Dette er det eneste unntaket fra G2.

### Hva «berørt» betyr (T1, forslag)
I dag velger agenten e2e-filer etter skjønn. Ingen verktøy finner dem automatisk, fordi e2e-filene ikke importerer kildekoden de tester. Forslaget er en håndskrevet tabell:
- En fil i `ui/e2e/` med mønstre for stier og hvilke e2e-filer de utløser, f.eks. `ui/src/components/Cas*` → `cas`, `pupil-ux`.
- Et skript leser `git diff` mot `main` og skriver ut filene som skal kjøres. Agenten kjører den listen, verken mer eller mindre.
- Delte filer (kommandoregisteret, `ui/src/generated/`, felles typer, `harness.mjs`) utløser røyktesten og filene som bruker det endrede, ikke hele listen.
- En endret sti som ikke står i tabellen, utløser røyktesten, og skriptet sier fra at tabellen mangler en rad. En ukjent sti skal aldri bety «ingen tester».
- Den som legger til en e2e-fil eller en ny mappe, legger til raden i samme commit.

### Slik kjøres en test
- `pnpm e2e`-skriptene går gjennom `maskin/bin/testkjor.py`: kø for hele maskinen (maks to), bare et sammendrag med feilene i utdataene, og hele loggen i `.git/testkjor/<kode>/`. Samme kode og kommando gir det lagrede resultatet uten ny kjøring (brukerens valg 2026-12-09). `node --test` direkte nektes av vakta.
- Filene nevnes med navn. Globmønstre, mappen `e2e/` og `node --test` uten filnavn regnes som hele suiten og nektes av sperren.
- Feiler én test: rett feilen, kjør den testen alene (`--test-name-pattern`), og kjør deretter filen én gang.
- En test som feiler og så består uten at koden er endret, er ustabil. Den kjøres ikke om igjen til den blir grønn. Den gjenskapes med `pnpm -C ui e2e:stress --file <område> --runs 5` og stopper flettingen til den er rettet (se `CLAUDE.md`). Uten `--file` kjører stresstesten alle filene 20 ganger og krever brukerens ja.
- En avbrutt kjøring lagres ikke, så neste forsøk kjører. En ny kjøring på samme kode (`--på-nytt` til slutt) krever brukerens ja; en ustabil test gjenskapes med stresskommandoen.
- Agenten melder kommandoen og resultatlinjen (antall bestått og feilet) for hver gate. «Alle tester består» uten utdata regnes ikke som bevis.
- Rust: `cargo nextest run -p <crate>` og `cargo test --doc -p <crate>` for den berørte craten, med testnavn som filter mens feilen rettes. Hele workspacet hører til G3.

### Når full e2e er på sin plass
Brukeren ber om det, eller orkestratoren kjører den ved milepæler: før en stor gren (som et rammeverksbytte) flettes, og etter siste merge i en bølge som rører mye av grensesnittet (brukerens valg 2026-12-11, se `CLAUDE.md`). Agentene i worktrees kjører den aldri.

### Kjøre motoren og grensesnittet for hånd
For feilsøking og måling utenom testene.
- Testserveren: `cargo build -p skolecas-api --example e2e_server`, så `target/debug/examples/e2e_server --dist ui/dist --work <tom mappe>`. Den skriver `listening http://127.0.0.1:<port>` på stdout og velger selv en ledig port.
- **Serveren avslutter når standard inn lukkes.** Startet i bakgrunnen med `&` dør den med en gang. Hold stdin åpen med `tail -f /dev/null | <server> … &`, og drep både serveren og `tail` på PID etterpå. `< /dev/zero` får serveren til å gå på full CPU.
- Kommandoene er JSON over HTTP, de samme som `t.rpc` i `ui/e2e/harness.mjs` sender.
- `ui/e2e/harness.mjs` bruker `E2E_SERVER_BIN` (en ferdig bygd server, for eksempel en release-bygd til måling) og `E2E_DIST` (et annet bygg enn `ui/dist`).

### Dev-bygg og prod-bygg
E2e kjører prod-bygget. Der er Solid sine utviklersjekker fjernet, så feil som Solid 2 kaster bare i dev (skriving til et signal under opprydding, skriving i beregningsdelen av en effekt, `onCleanup` på feil sted) blir usynlige for testene. Tre av feilene i Solid 2-byttet ble bare funnet slik (`docs/review/2026-12-11/solid2-grunnlag/fase2.md`).
- Dev-bygg: `NODE_ENV=development pnpm -C ui exec vite build --mode development --minify false --outDir <mappe>`, så e2e-filene mot det med `E2E_DIST=<mappe>`. Harness regner `pageerror` og `console.error` som feil, så Solid sine dev-feil feiler testen; `console.warn` (for eksempel `STRICT_READ_UNTRACKED`, som er brukt med vilje flere steder) gjør det ikke.
- Kjør dette når en endring rører reaktiviteten (effekter, opprydding, `flush()`, stores).

## 4. Regler for nye tester

- En feilretting får en regresjonstest på laveste lag som kan fange feilen.
- e2e bare for nye flyter i UI.
- Ingen venting på tid (`sleep`, faste timeouts). Vent på tilstand.
- Tilfeldige data får fast seed, og seeden skrives ut når testen feiler.
- En test som ikke kan gjenskapes stopper flettingen (se `CLAUDE.md`).

### Regler som hindrer at testingen blir slapp
- **Flytt før du sletter.** En e2e-test med merkelappen FLYTT NED får erstatningen på det lavere laget i samme commit. Commit-meldingen navngir den gamle og den nye testen, og erstatningen skal feile på samme feil. Først da slettes e2e-testen. Sjekker e2e-testen også noe i grensesnittet, f.eks. at svaret vises på riktig rad, blir den delen igjen i e2e.
- **Ingen fjerning uten merkelapp.** En test fjernes bare med merkelappen SLETT, SLÅ SAMMEN eller FLYTT NED fra gjennomgangen. SLETT og SLÅ SAMMEN godkjennes av brukeren (avsnitt 5).
- **En forventet verdi endres ikke for å få grønt.** Når en test feiler, er utgangspunktet at koden er feil. Endres fasiten, står grunnen i commit-meldingen: hva som var galt med den gamle verdien, og hvordan den nye er kontrollert.
- **Ingen masseoppdatering av fasit.** Miljøvariabler og kommandoer som skriver alle forventede verdier på nytt brukes bare for genererte filer (`UPDATE_TS=1` for kontrakten). Matematiske fasitsvar oppdateres rad for rad.
- **Tidsgrenser senkes ikke for fart.** e2e-ventetiden på 30 s står, fordi en kortere grense gir ustabile tester på en travel maskin.
- **Færre kjøringer gir ikke færre sjekker.** G2 og G3 gjelder uansett hvor liten en kodeendring virker. Det eneste unntaket er endringer bare i CSS, tekst eller dokumentasjon (avsnitt 3). Det som spares, er gjentak og tester utenfor det endringen berører.
- **Reglene her kontrolleres i dag bare av review.** Minste mekaniske sjekk (forslag, ikke bygget): et skript som før push lister fjernede testnavn, endrede fasitrader og senkede tidsgrenser i diffen, så de må begrunnes. Om en ny fasit er riktig, krever fortsatt faglig kontroll.

## 5. Gjennomgang av eksisterende tester

### Merkelapper
Hver test får nøyaktig én:
- **BEHOLD:** riktig lag, ingen duplikat, innenfor budsjettet.
- **FLYTT NED:** hører hjemme på et lavere lag, f.eks. en e2e-test som sjekker et matematisk svar og bør bli en L2-rad, eller en som sjekker ren UI-logikk og bør bli en LU-test.
- **SLÅ SAMMEN:** flere tester dekker det samme.
- **SLETT:** tester detaljer i implementasjonen, funksjoner som er borte, eller noe som ikke kan gå galt.
- **RETT:** ustabil, treg eller avhengig av rekkefølge.

### Oversikt per område
`reader` lager én tabell per område i `docs/review/tester-<område>.md`:

| Fil | Test | Lag | Beskytter mot | Tid | Duplikat av | Merkelapp | Begrunnelse |
|---|---|---|---|---|---|---|---|

Funn merkes [kode] eller [docs].

### Rekkefølge
1. Mål hvor tiden går. e2e-tid per fil finnes for alt utenom Python (avsnitt 6). Det som mangler er Python-filene, kald bygging i ny worktree og `cargo test` per crate. Utsatt av brukeren.
2. `reader` lager oversikten for ett område. De tyngste e2e-filene først (tabellen i avsnitt 6), fordi de gir mest tid tilbake.
3. Brukeren godkjenner SLETT og SLÅ SAMMEN for området.
4. `implementer` gjør endringene i en worktree og kjører G2.
5. Neste område. Python og CAS tidlig, fordi de trolig har flest e2e-tester som hører hjemme på et lavere lag (antakelse).

### Rust: færre testbinærer (T3, forslag)
- Det finnes ca. 1350 Rust-tester: 950 under `crates/*/tests/` og 404 i `src/`. Testene under `tests/` ligger i 117 filer pluss `contract/main.rs`, altså 118 programmer som lenkes hver for seg, og `cargo test` kjører dem etter hverandre. `skolecas-api` har 40 slike filer, `skolecas-geo` 33 og `skolecas-cas` 25.
- Forslag: én binær per crate (`tests/it/main.rs` med én modul per dagens fil). Testene og filtreringen på navn er som før: `cargo test -p skolecas-api --test it cas_tool_rows`.
- `contract` blir stående som egen binær, fordi kommandoen i `CLAUDE.md` peker på den. `fuzz` i `skolecas-cas` og `perf` i `skolecas-space` beholdes også, eller `.github/workflows/slow-tests.yml` oppdateres.
- CAS-testene deler modulene `common`, `corpus`, `oracle` og `school` og bruker `crate::oracle`. De flyttes til testroten, så stiene fortsatt stemmer. Ingen crate bruker `harness = false`, egne `[[test]]`-oppføringer eller `CARGO_BIN_EXE` (review 2026-12-08).
- Mål først med én kjøring av `cargo test -p skolecas-api --timings` hvor mye av tiden som er lenking. Er det lite, droppes forslaget.

## 6. Tid

### Målt: e2e per fil
Chromium på macen, 2026-12-06, fra tabellen i `ui/e2e/shard.mjs`. Tabellen dekker de 28 filene utenom Python og summerer til 973 s, ca. 16 min når filene kjøres én om gangen. De 15 `python-*`-filene står ikke i tabellen og er ikke målt, så en full kjøring tar lengre enn dette.

| Fil | Sekunder |
|---|---|
| `a11y` | 177 |
| `layout-ux` | 88 |
| `space` | 77 |
| `document-state` | 68 |
| `sheet` | 59 |
| `app` | 47 |
| `geometry-dynamics`, `conics` | 46 hver |
| `lists-vectors` | 44 |
| `settings`, `pupil-ux` | 41 hver |
| `cas` | 39 |
| resten av de målte (16 filer) | under 40 hver |
| `python-*` (15 filer) | ikke målt |

`a11y` alene er 18 % av den målte tiden og bør gjennomgås først, sammen med Python-filene når de er målt.

### Målt 2026-12-08
- e2e per fil har endret seg siden tabellen over: `cas` 101 s (var 39), `a11y` 227 s, `layout-ux` 131 s, `document-state` 87–115 s, `space` 76 s, `sheet` 71 s. De fire Python-filene `python-runtime`, `-sandbox`, `-ui` og `-members` tok 31 s til sammen.
- `pnpm e2e:files` med de 8 tregeste filene vi kjørte (`a11y`, `layout-ux`, `settings`, `document-state` og fire `python-*`, 163 tester): 233 s, mot ca. 564 s én om gangen. Serveren ble bygget én gang. Taket er `a11y` (229 s).
- Tregeste e2e-tester: «tastatur, skjermleser og visning» 114 s, «axe, light» og «axe, dark» 56 s hver (alle i `a11y`), «topplinje uten overlapp» 44 s (`layout-ux`).
- `a11y` delt i to: `a11y` (tastatur, skjermleser, visning) 116 s og `a11y-axe` (axe i lyst og mørkt tema) 116 s, kjørt samtidig med `ytelse` og `python-runtime` og med trace på. Før: 229 s i én fil. Taket for `e2e:files` er nå `layout-ux` (131 s).
- Trace ved feil, `geometry-dynamics` alene, én kjøring hver: 49,5 s med trace, 49,7 s uten (`E2E_TRACE=0`). Forskjellen er innenfor støy, så trace står på som standard. En lagret trace var 0,7–2,6 MB.
- Rust, hele workspacet, bygget på forhånd: `cargo test` 185 s, `cargo nextest run` 76 s (1368 tester) pluss `cargo test --doc` 3 s (5 doc-tester, som nextest ikke kjører). Nextest-tiden er nesten bare én test: `session::tests::deep_chains_do_not_hang` (75 s, debug-bygg; etter at kalltaket stopper utregningen 0,06 s, med tidsgrense 2 s). Nest tregest: `unified symbolic_linear_systems…` 29 s, `adversarial formulas` 23 s.

### Anslag per scenario (gjetning, ikke målt)

| Scenario | Gates | Anslag |
|---|---|---|
| Bare CSS, tekst eller docs | G1 og ui-build | under 1 min |
| UI-logikk | G2 og 1–2 e2e-filer | 2–4 min |
| Én motor-crate | G2 og 1–2 e2e-filer | 4–8 min |
| Delt crate | G2 med L1–L3 og røyktest | 6–10 min |
| Push av `main` | G3 | 4–7 min (hooken uten LP og røyktest per område: 1,5–2,5 min målt 2026-12-11) |
| Full e2e | | over 16 min i dag (16 min målt uten Python), målet er 5 |

Veien til 5 min er T2 (to filer samtidig) og FLYTT NED i gjennomgangen. Ingen av dem er målt.

Kald bygging i en ny worktree kommer i tillegg og er trolig det som koster mest. En delt build-cache (`CARGO_TARGET_DIR` eller sccache) bør vurderes sammen med målingen.

## 7. Kjente hull

| Hull | Alvor | Dekkes av |
|---|---|---|
| H1 Python mangler et lag uten UI | kritisk | LP |
| H2 Eksamensmodus er ikke en fast gate | kritisk | røyktesten |
| H3 Gamle lagrede filer testes ikke systematisk | kritisk | L1 |
| H4 Den ekte Windows-appen: `ui/e2e-app` kjøres i VM-en på hermes; filvelger, skalering og ekte PC mangler | kritisk (brukeren) | delvis dekket, se L4 og B5 i gjenstar.md |
| H5 Heng og ytelse | middels | L1 |
| H6 Visuell gjengivelse (MathML, grafer) testes av ingen lag | middels | skjermbildeliste ved release (forslag) |
| H7 Universell utforming er ikke en gate | middels | røyktesten |
| H8 Nesten all UI-logikk testes bare gjennom nettleseren | middels | LU |
| H9 Hva som er «berørte e2e» avgjøres av agentens skjønn | middels | T1 |

## 8. Åpne spørsmål

- **Q4:** Lagres fasitsvarene som filer, eller kjøres GIAC i testene? Utsatt av brukeren. Agentens forslag: filer laget på forhånd (L2).
- **Q8:** Besvart 2026-12-10: Actions bygger Windows-appen, og testene kjøres i VM-en på hermes ([windows-test.md](windows-test.md)).
- **Q9:** Tåler e2e to filer samtidig uten ustabile tester (T2)? Avgjøres ved neste fulle kjøring.
- **Q10:** Er lenking en stor del av `cargo test`-tiden (T3)? Avgjøres med én `--timings`-kjøring.

## 9. Verktøy som er vurdert (2026-12-08)

Vurdert av agenten etter et forslag fra ChatGPT og et søk på nett. Ingenting her er bestemt av brukeren.

| Verktøy | Vurdering | Hvorfor |
|---|---|---|
| Vitest uten jsdom | foreslått (LU), når gjennomgangen viser behovet | leser `.tsx` og importer uten filendelse, som `node --test` ikke gjør |
| Tabell fra sti til e2e-filer | foreslått (T1) | ingen verktøy velger e2e-filer fra en endring |
| Én testbinær per crate | foreslått etter måling (T3) | Cargos egne tester ble ca. 3 ganger raskere å bygge slik (matklad, «Delete Cargo Integration Tests») |
| `cargo-nextest` | i bruk (brukerens valg 2026-12-08) | kjører tester parallelt, men kutter ikke bygge- og lenketid. Kjører ikke doctester, så `cargo test --doc` kjøres i tillegg. Installert med `mise`. |
| Overgang til `@playwright/test` | nei | 55 filer må skrives om, og dagens oppsett har allerede én nettleser per fil og ny kontekst per test |
| Gjenbruk av en kjørende utviklingsserver i e2e | nei | testene trenger Rust-testserveren, og en gjenbrukt server kan komme fra feil worktree |
| `vitest --changed`, Playwright `--only-changed` | nei for e2e | følger importer eller endrede testfiler, og e2e-filene importerer ikke kildekoden |
| `cargo-difftests` | nei | krever nightly og er lite brukt |
| Full e2e fra en hook ved slutten av hver økt | nei | strider mot brukerens valg om at full e2e bare kjøres på forespørsel |
