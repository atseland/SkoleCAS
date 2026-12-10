# Gjenstår: alt vi må gjøre eller ta stilling til

Én liste over åpne punkter, laget 2026-12-09 etter bestilling fra brukeren. Kildefilene beholdes og er
sannhet for detaljene; denne filen peker dit og kopierer ikke lange notater.

## Slik holdes lista ved like
- Et punkt fjernes når det er **bygget og sjekket i koden**, i samme commit som bygger det. Flytt det til
  «Lukket ved rydding» nederst med commit eller filbevis, og fjern det neste gang lista ryddes.
- Nytt åpent punkt, ny feil eller nytt valg som venter på brukeren: legg det inn her i samme commit som
  det oppstår, med lenke til kilden.
- Oppdater kilden også (backlog-filen punktet kommer fra), men ikke kopier teksten hit.
- Kodene her (B1, V1, E1, S1, P1 …) gjelder bare denne filen. Kildens egen kode står i kolonnen «Kilde»
  (F4, A9, V5 …), fordi kildene bruker samme bokstaver om andre ting (V1–V6 i `en-flate.md` er historiske).
- Merking: **[kode]** = sjekket i koden 2026-12-09 (fil og linje oppgitt der det går). **[docs]** = står i
  et dokument, ikke sjekket i koden. **[forslag]** = agentens forslag, ikke vedtatt av brukeren.
- Kun brukerens valg er «bestemt». Alt agentene har valgt eller foreslått, står som forslag eller under
  «Må tas stilling til».

## Bestemt av brukeren, ikke bygget (B)

| Kode | Punkt | Kilde | Status |
|---|---|---|---|
| B1 | Tekst som er skrevet inn bevares ved vindusbytte (alt-tab): rest. Bygget og målt i WKWebView på macOS (`0eb1da3`, `ui/src/windowFocus.ts`). Ikke målt i WebView2 på Windows eller WebKitGTK på Linux; løsningen antar at aktivt element er uendret ved `blur` når vinduet mister fokus. Ulagret tekst overlever ikke fanebytte i appen (bevisst, eleven har klikket). | F3 i [laererinnspill-backlog.md](review/2026-12-08/laererinnspill-backlog.md) | [kode] macOS ferdig; Windows kan måles i VM-en på hermes, men for hånd: under en WebDriver-økt emulerer WebView2 fokus (se P5). |
| B2 | Aksenavn rett i grafikken: rest etter 2D. (a) 3D har faste aksenavn uten lagret felt. (b) Notatet sier «eksamensmodus låser aksenavn», men koden låser bare appens standardvalg, ikke dokumentets aksenavn; boksen kan redigeres under eksamen. Uklart om notatet var et krav eller en beskrivelse. | F4 i samme fil | [kode] 2D bygget i `5aa1d41` (`AxisNames.tsx`, tester i `settings.test.mjs` og `ui/e2e-app/aksenavn.test.mjs`). |
| B3 | Faktorisering over irrasjonale tall som egen kommando; vanlig `Faktoriser` uendret. | V5 i [gap-giac.md:182](review/2026-12-06/gap-giac.md) | [kode] Ikke bygget: ingen slik kommando i `COMMANDS` (`crates/skolecas-expr/src/commands.rs`). |
| B4 | Automatisk numerisk reserve i Løs når eksakt svar ikke finnes, med tydelig merke. Avklar om et slikt svar kan brukes videre i senere rader. | F24 i laererinnspill-backlog.md | [docs] Ikke sjekket om Løs har reserven. Numerisk søk finnes for nullpunkter og merker svaret tilnærmet (`crates/skolecas-cas/src/lib.rs:555`, `mark_approximated`), men det er ikke Løs sin reserve. |
| B5 | Verifisere Windows-bygget: kjør `python-selftest.yml` på Windows og test for hånd på en ekte PC (UI, filvelger, skalering). | F23a i samme fil; H4 og Q8 i [TESTING.md](TESTING.md) | [kode] Selvtesten er kjørt tre ganger på `windows-latest` 2026-12-09 (23 sjekker; to grønne, én med feil, se E24). Workflowen lagrer nå debug-appen som artefakten `skolecas-app-windows-debug` (grenen `windows-bygg`). Prøvd for hånd i Windows 11-VM-en på hermes: appen starter, CAS regner, ≟ vises, 3D tegnes. `ui/e2e-app` (16 tester) er grønn i VM-en 2026-12-10, to løyper på rad (WebView2, WebGL 2 uten GPU). Workflowen bygger også debug-appen med WebDriver-pluginen som artefakten `skolecas-app-windows-e2e` (7 dager; den er offentlig nedlastbar fra repoet, men er bare et debug-bygg). Kjør med `sh ui/e2e-app/windows/kjor.sh <run-id>`; skriptet forklarer oppsettet (jobbkø i VM-en som startes med dobbeltklikk på `kjor-jobber.cmd` i Shared, Samba-leases slås av i containeren). Gjenstår: filvelger, skalering, ekte PC og B1. For hånd: last ned artefakten med `gh run download`, `scp` til `hermes:~/.local/share/windows-test/shared` (snarveien «Shared» i VM-en), styr VM-en i nettleseren på `http://100.127.150.34:8006`. VM-en har norsk tastatur, så amerikanske taster fra noVNC blir feil: «+» sendes som `-`, «=» som `Shift+0`. |
| B6 | G3: hook som kjører alle Rust-tester, LP, LU og røyktesten før push av `main`. | G3 i [TESTING.md](TESTING.md) (tabellen «Valg», avsnitt 3) | [kode] Ikke bygget: `.claude/hooks/` har bare `agent-guard.sh`, og ingen git-hook finnes. |
| B7 | Ubestemt integral med skjøting av delt forskrift. Til da gir det en melding. | B2 (F18) i [inntasting.md:57](inntasting.md) | [docs] Ikke sjekket i koden. |
| B9 | Oppgaver som faner med eget innhold, deloppgaver merket i CAS, besvarelse som lages av seg selv med tekstsvar per deloppgave, og PDF-eksport (brukerens valg 2026-12-10). | [besvarelse.md](besvarelse.md) | [kode] Fase 1 (oppgavefaner, filformat 3.0, ett Python-program per oppgave) er flettet inn i main etter Codex-review og én rettingsrunde (2026-12-10). Fanene kan ikke flyttes i grensesnittet (`task_move` finnes i motoren). I den ekte appen (`ui/e2e-app/oppgaver.test.mjs`) er sjekket at hver oppgave har sin egen f, sitt regneark, sitt Python-program og sin angring, og at et dobbeltklikk gir nytt navn. Lagring, åpning, sikkerhetskopi og avvisning av 2.x er sjekket i Rust og i nettleser-e2e (`e2e/tasks.test.mjs`, `e2e/files.test.mjs`), ikke i den ekte appen: den har ingen testkrok for systemets filvelger. Fase 2 (deloppgavemerker `b)` i CAS, Alt+D og «Ny deloppgave», gruppering i motoren, nye faner fortsetter tallet i navnet) er bygget på grenen `t3/cas-subtask-markers` (2026-12-10), ikke flettet inn eller Codex-reviewet. Fase 3 (besvarelsespanelet: svar per deloppgave, ●/○, «mangler svar» med prikk på fanen, figur med «Juster», filformat 3.1) er bygget på grenen `t3/besvarelsespanel-b9-fase3` (2026-12-10), ikke flettet inn eller Codex-reviewet; agentens valg står i besvarelse.md. Åpent etter fase 3: figur for 3D-rader, regneark og Python i besvarelsen (utelatt etter oppdraget), bedre tilpasning når en deloppgave har grafer. Fase 4 (PDF: forhåndsvisning, eksport, topptekst, CAS-loggen som vedlegg, filformat 3.2) er bygget på grenen `t3/besvarelse-pdf-eksport` (2026-12-10), ikke flettet inn eller Codex-reviewet; i den ekte appen på macOS er sjekket A4, tekst med æøå, ingen bilder, lagring og åpning av to oppgaver og avvisning av 2.x (`ui/e2e-app/pdf.test.mjs`). Ikke kjørt: PDF-testen i Windows-VM-en (krever pushet gren), eksport i eksamensmodus i appen (modusen er av, P2). Kjente begrensninger i fase 4: (1) den første PDF-utskriften i en økt i WKWebView blir blank, årsak ukjent; den fanges av sjekken i `export_pdf` og skrives ut på nytt. (2) På macOS kan variablene i CAS-radene ikke hentes ut som tekst: STIX Two Math bygges inn uten ToUnicode, så pdftotext og pdfjs leser `A` som `!` og `x` som `$` (målt 2026-12-10). PDF-en ser riktig ut, men søk og kopiering av matten gir feil tegn. Ikke rettet. |

## Må tas stilling til (V)

Punkter der noe venter på brukerens valg. Orkestratoren skal ikke avgjøre dem selv.

| Kode | Punkt | Kilde | Merk |
|---|---|---|---|
| V1 | Funksjoner som er fjernet fordi de bare fantes i Utforsk, uten at brukeren har vedtatt det: forklaring under raden for tom mengde og komplekse løsninger, feilen «Ukjent funksjon «Q»», formelen under tittelen i Egenskaper, `.clip-mark`, merknaden om CAS-definisjoner, prikken med form og fokusrammen i 3D, forslagstesten i `ytelse.test.mjs`. | [en-flate-backlog.md:27](review/2026-12-09/en-flate-backlog.md) | [docs] Behold fjerningen eller bygg tilbake, ett valg per punkt. |
| V2 | Agentenes UX-valg i én flate: Ctrl/Cmd+Skift+mellomrom merker rad (U11); en graf med navn definert under raden gir feil i stedet for «Lag glidere» (M1); linjestykke med fast lengde skrives `Linjestykke(A, PunktIAvstand(A, 3, 0))` (M7); «Integral …» settes inn ved markøren (U6); Egenskaper er alltid en dialog, også i 3D; punktmerke etter tur uten palettfarge (Q9, U10). | [en-flate-backlog.md:36](review/2026-12-09/en-flate-backlog.md) | [docs] Merket «ikke tatt stilling til». |
| V3 | Testgjennomgangen 2026-12-08: 19 SLETT, 15 SLÅ SAMMEN (brukeren må godkjenne), 35 FLYTT NED, 55 RETT, 65 rader «trenger beslutning». | [tester/README.md](review/2026-12-08/tester/README.md) | [docs] Ikke utført. SLETT og SLÅ SAMMEN godkjennes av brukeren (TESTING.md avsnitt 5). |
| V4 | Resten av testforslagene i TESTING.md: Q4 (fasit som filer eller GIAC i testene; utsatt), Q9 (to e2e-filer samtidig; i praksis innført som fem filer, se toppen av TESTING.md, men stabiliteten er ikke målt), Q10 (er lenking stor del av `cargo test`; ikke målt), T1 (tabell fra sti til e2e-filer), T3 (én testbinær per crate), LU (Vitest uten jsdom), røyktest i Chromium og WebKit. | [TESTING.md](TESTING.md) avsnitt 1–8 | [docs] Alle er forslag, ingen er vedtatt av brukeren utenom det som står «bestemt». |
| V5 | H3: en rad som feilet fordi et navn manglet, vises ikke av seg selv når den blir gyldig (se også E2). Krever et lagret «ønsket vist» per rad, altså endring i filformatet. | H3 i en-flate-backlog.md og [en-flate.md](en-flate.md) | [docs] Filformat, så brukeren må velge. |
| V6 | Regresjon for P-fag: formen er ikke avgjort (ikke nødvendigvis et lag over hele appen). Motor og «legg i grafikk» finnes i regnearkets dialog. | F5 i laererinnspill-backlog.md | [kode] `SheetStatsDialog.tsx` finnes. Valget er åpent. |
| V7 | Skjæring kurve–plan i 3D: brukeren vil ha bedre forklaring før avgjørelse. Agentens forslag: trolig utenfor læreplanen. | F25a i samme fil | [docs] Åpen. |
| V8 | Endepunkter i `Toppunkt`, `Bunnpunkt` og `Ekstremalpunkt`: alle, bare globale, eller aldri? Åpen/lukket definisjonsmengde. I dag tas endepunktene i `(f, a, b)` med som lukket intervall. Og: skal desimalregelen (V1 i gap-giac) gjelde i algebrafeltet og kalkulatoren? | [gap-giac.md:191](review/2026-12-06/gap-giac.md) | [docs] Algebrafeltet finnes ikke lenger (Utforsk er fjernet), så siste spørsmål gjelder nå bare kalkulatoren og CAS-raden. Sjekk at det fortsatt er et spørsmål. |
| V9 | Verdien av `Ekstremalpunkt` og buelengde: O3 (terrassepunkt er ikke ekstremalpunkt) og O4 (eksakt buelengde krever forenkling før integrasjon) er ført som «ikke bygget». | gap-giac.md:185–189 | [docs] Ikke sjekket om de er vedtatt eller bare notert. |
| V11 | Innstillinger (aksenavn, akser av/på, rutenett, avrunding) er ikke med i angreloggen: Cmd+Z angrer dem ikke. Å ta dem med endrer kontrakten «én angrehistorikk» for alle innstillinger. | Rapport fra F4-arbeidet 2026-12-09 | [kode] `Session::undo` går bare gjennom `Construction`; `set_settings` øker bare `frame_revision`. |
| V13 | Om-visningen (V12) viser bare tredjepartslisensene som har en fil i `docs/lisenser/`: skriftene i eksporterte bilder og Python-delen. Webskriftene (STIX Two, OpenDyslexic), KaTeX, three.js, Solid, Tauri og Rust-cratene har ingen lisensfil der. Skal de med, og hvor mye (alle avhengigheter eller bare det som bakes inn)? [forslag] fra agenten som bygde V12. | Brief for V12 (bare skrifter og Python) | [kode] `ui/dist/assets` har `stix-two-*` og `OpenDyslexic-*` etter `pnpm build`; `docs/lisenser/` har ingen fil for dem (2026-12-10). |
| V14 | Versjonsnummeret står tre steder: `Cargo.toml` (workspace), `src-tauri/tauri.conf.json` og `ui/package.json`, alle `0.1.0`. Om-visningen leser `ui/package.json`. Ingenting holder dem like. [forslag] | Arbeidet med V12 | [kode] Sjekket 2026-12-10. |
| V15 | Designsystemet må oppdateres før lansering (brukerens valg 2026-12-10). Hva oppdateringen skal omfatte, er ikke avklart. | Brukeren i chat 2026-12-10; designsystemet ligger i `docs/design/system/`, avvik i [AVVIK.md](design/AVVIK.md) | [docs] Omfang avklares med brukeren. |
| V10 | Navn og ordlyd: «Nye» i «Nye punkter» passer dårlig for punkter fra en annen fane (A1, avvist, men ordlyden skal vurderes). | A1 i [cas-flate-codex-backlog.md](review/2026-12-08/cas-flate-codex-backlog.md) | [docs] Liten, men brukerens ord. |

## Kjente feil elever eller lærere kan treffe (E)

Alle er ikke rettet. Størrelse S/M fra kilden. «Ikke gjenskapt» betyr lest i koden eller beskrevet, ikke sett i appen.

| Kode | Feil | Kilde | Status |
|---|---|---|---|
| E1 | Euler e vises annerledes enn variabelen e (skal være `\mathrm{e}`). | F2 i laererinnspill-backlog.md | [kode] Åpen: `crates/skolecas-expr/src/latex.rs:16` gir fortsatt `"e"`. |
| E2 | En graf som feilet (for eksempel `f(x) := a*x` uten `a`), kommer ikke igjen etter retting før eleven trykker øyet. | A7 i cas-flate-codex-backlog.md; H3 | [docs] Ikke gjenskapt. Henger sammen med V5. |
| E3 | Klikkbart «mente du 2.5» ved desimalkomma mangler. | F12 i laererinnspill-backlog.md | [kode] Åpen: `ui/src/components/InputError.tsx` har bare «Lag glidere»-knappen. Feilen `decimalComma` finnes (`ui/src/i18n/errors/nb.json:4`). |
| E4 | Eksakte koordinater i gradmodus: `A = (cos(60), 0)` måles som 60 radianer. | A5 | [docs] Ikke gjenskapt. Ingen test med `cos(60)` i `crates/skolecas-api`. |
| E5 | Øyeknappen mangler for konstante funksjoner: `Deriver(2x + 3)` gir 2 og kan ikke tegnes. | B4 | [kode] Åpen: `number_only` i `crates/skolecas-api/src/cas_rows.rs:1331` skjuler øyet for alle svar som er et tall. |
| E6 | Skjermleser leser svar med ∨ og ≈ som råtekst: `x ≈ -1.414 ∨ x ≈ 1.414`. | B7 | [docs] `speak_answer` (`crates/skolecas-api/src/a11y/speech.rs:691`) deler på « ∨ » for eksakte svar; om tilnærmede svar med ≈ leses riktig, er ikke sjekket. |
| E7 | `R2` gjennom flere ledd: `g(x) := f(x) + 1` viser verdien satt inn, ikke glidernavnet. | R2 i en-flate-backlog.md | [docs] Kjent avgrensning. |
| E8 | Mønstervalget overstyrer en strek eleven selv har valgt på funksjoner, likninger, kurver og kjeglesnitt. | en-flate-backlog.md | [docs] Kjent. |
| E9 | M14: redigeres en rad til et verktøykall, gir det `tool.inputOnly`. Nye rader virker (`fee6435`). | M14 | [kode] Åpen for redigering: `inputOnly` finnes i `crates/skolecas-api/src/custom_tools.rs`. |
| E10 | F16: eierskapsoppslag (`companions`, `cas_rows.rs:1786`) går gjennom hele loggen per rad og kan vokse kubisk. Ikke målt med 50 rader etter rettingene. | F16 | [kode] Funksjonen finnes; ytelsen er ikke målt. |
| E11 | Fra gjennomgangen i appen: angremeldingen etter sletting dekker sendeknappen og «Alle verktøy» (F4); i 3D bryter «Likning i z» ned på egen linje (F5); strek-merket for f(x) er bare ca. 1,75 px tykt (F6). | en-flate-backlog.md («Fra gjennomgangen») | [docs] Ikke rettet. |
| E12 | Fra Codex-review: `B = A` der A er et punkt spør «Mente du»; `(a == 3)` i parentes leses som definisjon av a; skriver eleven mens «Sjekk i stedet» venter, kan utkastet slettes (`CasController.check`). | en-flate-backlog.md («Fra Codex-review av Q11/Q13») | [docs] Utsatt. |
| E13 | Eldre dokument med over 10 000 objekter uten CAS-rader kan ikke lagres (`file.tooManyRows`). Brukeren har sagt at ingen gamle filer finnes. | F14 | [docs] Ikke rettet; trolig uten konsekvens. |
| E14 | A4: eksakt måling slår opp figurens parametre i CAS-radens navnerom (`t = 1` i figuren og `t := 3` i CAS). | A4 i cas-flate-codex-backlog.md | [docs] Ikke gjenskapt. |
| E15 | A6: `f(2)` på rad 1 og `f(x) := x^2` på rad 2 gir 4, fordi den viste funksjonen ligger i konstruksjonen. | A6 | [docs] Ikke gjenskapt. |
| E16 | A8: skjul `f`, vis igjen etter `g(x) := f(x) + 1`: avvises fordi navnet er tatt. | A8 | [docs] Ikke gjenskapt. |
| E17 | A11: `$1` og `#1` til en sirkelrad gir `Sirkel(A, B)`, ikke likningen. | A11 | [docs] Ikke gjenskapt. |
| E18 | B6: løsningen av et likningssett (`x = 1, y = 2`) kan ikke limes inn igjen. | B6 | [docs] Ikke gjenskapt. |
| E19 | Objekter uten rad i eldre filer får rader nederst, så CAS-rader over dem ser dem som frie symboler. | en-flate-backlog.md | [docs] Følge av Q10 R-b. |
| E20 | Kjente rester i motoren: smal topp utenfor søkepunktene kan overses; `Ekstremalpunkt` med svært flate spisser; nullpunkt nær pol; avrunding i `If`; `Vinkel`/`atan2` for navn bare i CAS. Og avvisninger og mangler i `LIMITATIONS.md` (faktorisering grad ≥ 3 uten rasjonale røtter, matriser i grafikk, antiderivasjon av `sqrt(x^2+1)` m.fl., ukjent bokstav i uendelig rekke). | [STATUS.md:47](review/2026-12-03/STATUS.md), [LIMITATIONS.md](../crates/skolecas-cas/LIMITATIONS.md) | [docs] Dokumenterte begrensninger, låst med tester. |
| E21 | Python-review F3: `navigator.storageBuckets` står ikke på sperrelisten i `ui/src/python/sandbox.ts` (elevkode kan lagre data der). Gjelder SEB-sporet; eksamensmodus er avskrudd. | F3 i [skolepy-delapp-graf-eksport.md](review/2026-12-07/skolepy-delapp-graf-eksport.md) | [kode] Åpen: `storageBuckets` finnes ikke i `ui/src`. |
| E23 | Windows-bygget får Python-pakkene ukompilert (tregere import): `pyodide py-compile` (pyodide-build 0.39.4) krasjer på Windows med `WinError 32` når den sletter et hjul den selv har åpent. Før `a369e07` ble settet halvt kompilert, og contourpy ble nektet lastet («Failed to fetch», feil sjekksum). Nå kompileres en kopi, og feiler det, brukes originalen. Mulig retting: lag Pyodide-settet på Linux/macOS og bruk det i Windows-bygget (det er det samme wasm). | Selvtestkjøring 48348386865 | [kode] Feilen i pyodide-build er sett i loggen, ikke meldt oppstrøms. |
| E24 | Stopp mens Python-pakkene lastes i bakgrunnen kan ødelegge lastingen: `KeyboardInterrupt` midt i utpakkingen av numpy, så `No module named 'packaging.version'` resten av økta. Sett én gang i selvtesten på Windows (ukompilerte pakker, treg runner); neste kjøring på samme kode var grønn. Elever på trege maskiner kan trolig treffe det ved å trykke Stopp de første sekundene. | Selvtestkjøring 48347222587 | [kode] Ikke gjenskapt på macOS. Ikke rettet. |
| E22 | Eksporterte animasjoner, SVG og PNG har ingen tekstlig beskrivelse; egne verktøyfeil finnes bare på bokmål; plassering av gliderfelt og tekstobjekter i grafikken bare med peker; fylling mot høyre i regnearket krever peker. | [universell-utforming.md:97](universell-utforming.md) | [docs] Kjente mangler. |

## Senere (S)

| Kode | Punkt | Kilde | Hvem sa det |
|---|---|---|---|
| S1 | Lineær tekst og «kopier som tekst» for leselist (str. L). Ikke i første release; må prøves med ekte bruker. | F20a | brukerens valg |
| S2 | macOS App Store (sandkasse, sertifikater). | F23b | brukerens valg, senere release |
| S3 | Avbryt tung beregning; mulig liten spinner etter 1 s. | F21 | brukerens «kanskje» |
| S4 | Flytte og lukke paneler. Trolig løst av annen layout enn GeoGebra. | F6 | brukerens «kanskje» |
| S5 | Skjæring kurve–kurve og kurve–flate i 3D (XL). | F25b | [forslag]: ikke prioritert |
| S6 | Kommandoer og funksjoner fra [gap-analyse.md](gap-analyse.md) avsnitt 4: `Zip`, `Kryssprodukt`, `Re`/`Im`/`Konjugert`/`Arg` og kompleks visning, polynomdivisjon med rest, histogram og boksplott som kommandoer, `ZoomInn`/`ZoomUt`/`Vinduoppsett`, PDF-eksport, trig-ulikheter uten intervall, dokking av paneler. [kode]: ingen av kommandonavnene står i `commands.rs`. | gap-analyse.md | [forslag] |
| S7 | Pandas i Python. | [python-kjoring.md:12](python-kjoring.md) | utsatt (agent) |
| S8 | Videre utbygging av testregimet: flytte tester ned, fasitfiler, Vitest. Se V4. | TESTING.md | [forslag] |
| S9 | Bygges ikke: egen konvertering til matematikkpunktskrift bygges ikke (brukerens valg, F20b). Leselist-programvaren konverterer selv. | F20b | brukerens valg: bygges ikke |

## Uprøvd (P)

Ting som er bygget, men aldri prøvd der de brukes.

| Kode | Punkt | Kilde | Status |
|---|---|---|---|
| P1 | VoiceOver (WKWebView), NVDA og JAWS er ikke prøvd. Sjekklisten i `universell-utforming.md` (linje 141–163) har ingen avkrysning. Navnet på en rad og hva VoiceOver leser først må sjekkes. | [universell-utforming.md](universell-utforming.md), [python-ui-forslag.md](python-ui-forslag.md) | [kode] Alle punktene er `[ ]`. |
| P2 | Eksamensmodus er avskrudd med vilje (`EXAM_MODE_ENABLED = false`, `crates/skolecas-api/src/contract.rs:10`). Vindushåndteringen (fullskjerm, lukking, minimering, «Avslutt» fra Dock, fokus rundt filvelgere) er enhetstestet, men ikke prøvd; prøv på hver plattform før den slås på. | [eksamensmodus.md:112](eksamensmodus.md) | [kode] Bekreftet at modusen er av. |
| P3 | Ytelse over budsjett: p95 20–26 ms under høy last i scenario e; slipp koster opptil 87 ms; med 5000 objekter er hele UI-runden over 16 ms fordi `objects` svarer med 1,5 MB per endring; første tegning av tunge implisitte kurver; angrelogg med tusenvis av endrede objekter. | [ytelse.md:166](ytelse.md) | [docs] Ikke målt på nytt. |
| P4 | Ting fra gjennomgangen som ingen har prøvd for hånd: «Lag glidere» som setter rader over, «Gå til rad n», slettemeldingen med angre, 3D med CAS-panelet, størrelsen på mønstermerket ved øyet. | en-flate-backlog.md («Ikke sett i appen») | [docs] Sett bare i skjermbilder fra `gjennomgang.test.mjs`. |
| P5 | Windows-appen (se B5) og macOS i den ekte appen utover `pnpm -C ui e2e:app`-røyktesten. | TESTING.md H4 | [kode] Røyktesten finnes (`ui/e2e-app/smoke.test.mjs`). På Windows er selvtesten, en kort prøve for hånd og `ui/e2e-app` kjørt i VM-en (B5). `vindusbytte.test.mjs` sier ikke noe om B1 i WebView2: testene sender focus/blur selv, og WebDriver-pluginen slår på fokusemulering i WebView2, så et ekte vindusbytte gir ingen focus/blur under en økt (pluginens README). |
| P6 | Skjermbildet `docs/screenshots/3d.png` viser fortsatt Utforsk. Skriptet `ui/e2e/space-screenshot.mjs` er alt oppdatert til CAS-loggen i 3D. Lag bildet på nytt: `pnpm -C ui build`, så `node e2e/space-screenshot.mjs [fil] [light\|dark]` fra `ui/` (starter den hodeløse testserveren, kjører ingen e2e-test; ikke kjørt ved opprydding). | en-flate-backlog.md | [kode] Skriptet finnes og leser `t.show("CAS")`. |
| P7 | Ikke undersøkt: om siste CAS-rad kan scrolles opp på tavla, og om en hjelpeboks dekker svaret. | laererinnspill-backlog.md («Allerede løst») | [docs] |

## Lukket ved rydding (2026-12-09)

Funnet bygget da lista ble laget. Fjernes neste gang lista ryddes.

| Punkt | Bevis |
|---|---|
| A9/B3: tastaturvalg (`a11y_tool_pick`) gir CAS-rad | [kode] `a11y_tool_pick` kaller `pick_in` (`crates/skolecas-api/src/a11y.rs:518`), som i CAS går gjennom `as_cas_row` og `adopt` (`crates/skolecas-api/src/session/tools.rs:76–107`). Testen `cas_every_object.rs:244–255` plukker to punkter med `a11y_tool_pick` og får raden `a := Linjestykke(A, B)`; ett angresteg tar alt. Brukerens notat om at `a11y.rs` mangler `adopt` stemmer, men `adopt` ligger i `pick_in`. |
| A3: raden peker på objektet med id | [kode] Commit `961fb84`; testene i `crates/skolecas-api/tests/cas_tool_rows.rs:126` og `:143` (raden følger objektet ved navnebytte). Filen lagrer fortsatt navn og leser det om til id ved åpning. |
| F1, F7, F19 (likning/definisjon, knappetrykk som kommando, CAS-definisjoner i grafikken) | **Trolig** overtatt av én flate, ikke sett i appen. [kode] for verktøyene: handlinger gir rader med kommandoen som tekst (`cas_all_tools.rs`, `cas_every_object.rs`), øyet per rad og «Vis ved Enter» finnes, og Q11–Q13 skiller definisjon, likning og sjekk. Se [laererinnspill-backlog.md](review/2026-12-08/laererinnspill-backlog.md). |
| Delappene Graf og Geometri, panel `algebra` | [kode] `SubApp` i `crates/skolecas-doc/src/model.rs:446` har ikke `Graf`/`Geometri`; `APPS` i `ui/src/generated/contract.ts:191` har seks delapper; `restoreLayout` (`ui/src/layout.ts:190`) gir gamle `algebra`-paneler til `cas`. |
| V12: Om-visning med `NOTICE`, lisensen og tredjepartslisensene (brukerens valg 2026-12-10, P1/P2) | [kode] Commiten «Om SkoleCAS: NOTICE og lisenser i appen (V12)». `ui/src/components/AboutDialog.tsx` leser `NOTICE`, `LICENSE`, `docs/lisenser-*.md` og `docs/lisenser/`; åpnes fra Arkiv (`FileMenu.tsx`) og appmenyen på macOS (`src-tauri/src/menu.rs`, id `about`). Lenker åpnes av `open_notice_link` (`src-tauri/src/lib.rs`), bare adresser fra `NOTICE` og aldri under eksamen. Test: «viser NOTICE …» i `ui/e2e/settings.test.mjs`. Klikk i den native appmenyen er ikke sett i appen. |
