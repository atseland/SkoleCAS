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
| B5 | Verifisere Windows-bygget: kjør `python-selftest.yml` på Windows og test for hånd på en ekte PC (UI, filvelger, skalering). | F23a i samme fil; H4 og Q8 i [TESTING.md](TESTING.md) | [kode] Selvtesten er kjørt tre ganger på `windows-latest` 2026-12-09 (23 sjekker; to grønne, én med feil, se E24). Workflowen lagrer nå debug-appen som artefakten `skolecas-app-windows-debug` (grenen `windows-bygg`). Prøvd for hånd i Windows 11-VM-en på hermes: appen starter, CAS regner, ≟ vises, 3D tegnes. `ui/e2e-app` er grønn i VM-en 2026-12-10, to løyper på rad (WebView2, WebGL 2 uten GPU), og B9-testene `oppgaver` og `pdf` likeså. Oppsett og drift: [windows-test.md](windows-test.md). Gjenstår: filvelger, skalering, ekte PC og B1. |
| B6 | G3: hook som kjører alle Rust-tester, LP, LU og røyktesten før push av `main`. | G3 i [TESTING.md](TESTING.md) (tabellen «Valg», avsnitt 3) | [kode] Ikke bygget: `.claude/hooks/` har bare `agent-guard.sh`, og ingen git-hook finnes. |
| B7 | Ubestemt integral med skjøting av delt forskrift. Til da gir det en melding. | B2 (F18) i [inntasting.md:57](inntasting.md) | [docs] Ikke sjekket i koden. |
| B9 | Rester etter oppgaver, deloppgaver, besvarelse og PDF (B9 er bygget, se «Lukket ved rydding»). | [besvarelse.md](besvarelse.md) | [kode] Ikke sjekket: eksport i eksamensmodus i appen (modusen er av), WebGL (skjermen var låst), U3/U4/U7/U11 fra fase 4-reviewen i appen. Åpent: figur for 3D-rader, regneark og Python i besvarelsen, bedre tilpasning når en deloppgave bare har grafer, fanene kan ikke flyttes i grensesnittet (`task_move` finnes), samlet ressursgrense for besvarelsesfigurer (fase 3 R8), kvadratisk sidedeling for svært lange logger (fase 4 U5), et merke kan holde frie punkter i live når en annen rad slettes (`drop_unused_points`, fase 2, ikke testet). Kjente begrensninger: (1) den første PDF-utskriften i en økt i WKWebView blir blank, årsak ukjent; `export_pdf` sjekker sider og skrift og skriver ut på nytt. (2) På macOS leser pdftotext og pdfjs variablene i CAS-radene feil (`A` som `!`, `x` som `$`); PDF-en ser riktig ut, men søk og kopiering av matten gir feil tegn. Quartz bygger inn to utsnitt av STIX Two Math, og bare det ene har ToUnicode. Ikke rettet. |

## Må tas stilling til (V)

Punkter der noe venter på brukerens valg. Orkestratoren skal ikke avgjøre dem selv.

| Kode | Punkt | Kilde | Merk |
|---|---|---|---|
| V1 | Funksjoner som er fjernet fordi de bare fantes i Utforsk, uten at brukeren har vedtatt det: forklaring under raden for tom mengde og komplekse løsninger, feilen «Ukjent funksjon «Q»», formelen under tittelen i Egenskaper, `.clip-mark`, merknaden om CAS-definisjoner, prikken med form og fokusrammen i 3D, forslagstesten i `ytelse.test.mjs`. | [en-flate-backlog.md:27](review/2026-12-09/en-flate-backlog.md) | [docs] Behold fjerningen eller bygg tilbake, ett valg per punkt. |
| V2 | Agentenes UX-valg i én flate: Ctrl/Cmd+Skift+mellomrom merker rad (U11); en graf med navn definert under raden gir feil i stedet for «Lag glidere» (M1); linjestykke med fast lengde skrives `Linjestykke(A, PunktIAvstand(A, 3, 0))` (M7); «Integral …» settes inn ved markøren (U6); Egenskaper er alltid en dialog, også i 3D; punktmerke etter tur uten palettfarge (Q9, U10). | [en-flate-backlog.md:36](review/2026-12-09/en-flate-backlog.md) | [docs] Merket «ikke tatt stilling til». |
| V3 | Testgjennomgangen 2026-12-08: 19 SLETT, 15 SLÅ SAMMEN (brukeren må godkjenne), 35 FLYTT NED, 55 RETT, 65 rader «trenger beslutning». | [tester/README.md](review/2026-12-08/tester/README.md) | [docs] Ikke utført. SLETT og SLÅ SAMMEN godkjennes av brukeren (TESTING.md avsnitt 5). |
| V4 | Resten av testforslagene i TESTING.md: Q4 (fasit som filer eller GIAC i testene; utsatt), Q9 (to e2e-filer samtidig; i praksis innført som fem filer, se toppen av TESTING.md, men stabiliteten er ikke målt), Q10 (er lenking stor del av `cargo test`; ikke målt), T1 (tabell fra sti til e2e-filer), T3 (én testbinær per crate), LU (Vitest uten jsdom), røyktest i Chromium og WebKit. | [TESTING.md](TESTING.md) avsnitt 1–8 | [docs] Alle er forslag, ingen er vedtatt av brukeren utenom det som står «bestemt». |
| V5 | H3: en rad som feilet fordi et navn manglet, vises ikke av seg selv når den blir gyldig (se også E2). Krever et lagret «ønsket vist» per rad, altså endring i filformatet. | H3 i en-flate-backlog.md og [en-flate.md](en-flate.md) | [docs] Filformat, så brukeren må velge. |
| V6 | Regresjon i CAS-flaten: det som står åpent etter at visningen er bygget (2026-12-10). | [regresjon.md](regresjon.md) «Åpent» | [kode] Bygget: modellene, visningen i CAS-panelet, inngang A og B. Åpent for brukeren: statistikkdialogen i regnearket (Q6), inngang C fra punkter i grafikken, om ekte minste kvadrater skal bli standard eller et valg (Q14). Ikke bygget: markering fra punktet i grafikken til raden i tabellen (bare tabell → graf), og «Forkast utkastet» i tabellen (brukerens valg 2026-12-10, polish-runden). |
| V7 | Skjæring kurve–plan i 3D: brukeren vil ha bedre forklaring før avgjørelse. Agentens forslag: trolig utenfor læreplanen. | F25a i samme fil | [docs] Åpen. |
| V8 | Endepunkter i `Toppunkt`, `Bunnpunkt` og `Ekstremalpunkt`: alle, bare globale, eller aldri? Åpen/lukket definisjonsmengde. I dag tas endepunktene i `(f, a, b)` med som lukket intervall. Og: skal desimalregelen (V1 i gap-giac) gjelde i algebrafeltet og kalkulatoren? | [gap-giac.md:191](review/2026-12-06/gap-giac.md) | [docs] Algebrafeltet finnes ikke lenger (Utforsk er fjernet), så siste spørsmål gjelder nå bare kalkulatoren og CAS-raden. Sjekk at det fortsatt er et spørsmål. |
| V9 | Verdien av `Ekstremalpunkt` og buelengde: O3 (terrassepunkt er ikke ekstremalpunkt) og O4 (eksakt buelengde krever forenkling før integrasjon) er ført som «ikke bygget». | gap-giac.md:185–189 | [docs] Ikke sjekket om de er vedtatt eller bare notert. |
| V11 | Innstillinger (aksenavn, akser av/på, rutenett, avrunding) er ikke med i angreloggen: Cmd+Z angrer dem ikke. Å ta dem med endrer kontrakten «én angrehistorikk» for alle innstillinger. | Rapport fra F4-arbeidet 2026-12-09 | [kode] `Session::undo` går bare gjennom `Construction`; `set_settings` øker bare `frame_revision`. |
| V13 | Om-visningen (V12) viser bare tredjepartslisensene som har en fil i `docs/lisenser/`: skriftene i eksporterte bilder og Python-delen. Webskriftene (STIX Two, OpenDyslexic), KaTeX, three.js, Solid, Tauri og Rust-cratene har ingen lisensfil der. Skal de med, og hvor mye (alle avhengigheter eller bare det som bakes inn)? [forslag] fra agenten som bygde V12. | Brief for V12 (bare skrifter og Python) | [kode] `ui/dist/assets` har `stix-two-*` og `OpenDyslexic-*` etter `pnpm build`; `docs/lisenser/` har ingen fil for dem (2026-12-10). |
| V14 | Versjonsnummeret står tre steder: `Cargo.toml` (workspace), `src-tauri/tauri.conf.json` og `ui/package.json`, alle `0.1.0`. Om-visningen leser `ui/package.json`. Ingenting holder dem like. [forslag] | Arbeidet med V12 | [kode] Sjekket 2026-12-10. |
| V17 | Rydding i appens CSS etter én flate: døde regler (`.objekt`, `ui/src/styles/utforsk.css`, `.varsel` i `components.css`, som bare forhåndsvisningen bruker) og knapper med egne klasser ved siden av `.tekstknapp`. Varsel-forhåndsvisningen tegner fortsatt `.varsel`, ikke appens `.toast`. [forslag] | Designsystem-oppdateringen 2026-12-11 | [kode] Ikke rettet; ingen oppførsel endres. |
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
| E10 | F16: kubikkveksten i `cas_rows` og grafpunktene i `draw_list` er rettet (ny CAS-rad 3,9 MB → 295 kB, bytte til CAS-fila 14,6 MB → 267 kB sammen med rettingen av doble hentinger). Igjen: (a) den store fila sender 3,7 MB øyeblikksbilde per drasteg der under 1 kB er endret, og `cas_rows` tar 135 ms rett etter en endring mot 35 ms ellers (årsak ikke undersøkt); (b) dra i 100 objekter er 33 ms per steg, mest ventetid i hovedtråden, ikke data; (c) `sync_where` vokser med kvadratet av radene den berører (ikke målt). Forslag K1–K3 krever endring i kontrakten. | [ytelse.md](ytelse.md) («Datamengden mellom motor og grensesnitt (11. desember 2026)», flaskehals 4) | [målt] 2026-12-11. K1–K3 er [forslag]. |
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
| E25 | Skjermleserteksten for valgt objekt i 2D («valgt: …») oppdateres ikke når objektets tekst endres mens det er valgt: strengen bygges én gang i `<Show>`-barnet (`ui/src/components/GraphicsView.tsx:225`). Fantes på `main` (Solid 1.x). | [fase2.md](review/2026-12-11/solid2-grunnlag/fase2.md) (dev-advarsel) | [kode] Ikke gjenskapt i appen. |

## Senere (S)

| Kode | Punkt | Kilde | Hvem sa det |
|---|---|---|---|
| S1 | Lineær tekst og «kopier som tekst» for leselist (str. L). Ikke i første release; må prøves med ekte bruker. | F20a | brukerens valg |
| S2 | macOS App Store (sandkasse, sertifikater). | F23b | brukerens valg, senere release |
| S3 | Avbryt tung beregning; mulig liten spinner etter 1 s. | F21 | brukerens «kanskje» |
| S4 | Flytte og lukke paneler. Trolig løst av annen layout enn GeoGebra. | F6 | brukerens «kanskje» |
| S5 | Skjæring kurve–kurve og kurve–flate i 3D (XL). | F25b | [forslag]: ikke prioritert |
| S6 | Kommandoer og funksjoner fra [gap-analyse.md](gap-analyse.md) avsnitt 4: `Zip`, `Kryssprodukt`, `Re`/`Im`/`Konjugert`/`Arg` og kompleks visning, polynomdivisjon med rest, histogram og boksplott som kommandoer, `ZoomInn`/`ZoomUt`/`Vinduoppsett`, PDF-eksport av grafikken (besvarelsen har PDF, B9), trig-ulikheter uten intervall, dokking av paneler. [kode]: ingen av kommandonavnene står i `commands.rs`. | gap-analyse.md | [forslag] |
| S7 | Pandas i Python. | [python-kjoring.md:12](python-kjoring.md) | utsatt (agent) |
| S8 | Videre utbygging av testregimet: flytte tester ned, fasitfiler, Vitest. Se V4. | TESTING.md | [forslag] |
| S10 | Fjern `minimumReleaseAgeExclude` i `ui/pnpm-workspace.yaml` når pakkene der er over én dag gamle (fra 2026-12-11 ettermiddag UTC). De ble lagt inn for å få siste versjon ved stack-oppdateringen. | stack-oppdatering | agentens forslag |
| S12 | Ekstra kall ved bytte som fantes på main (Codex-review av `t3/dedupe-view-load-requests`): (F3) bytte fra 3D til en CAS-oppgave med et annet lagret utsnitt ber om én `draw_list` med det gamle kameraet før det lagrede (`ui/src/graphics/content.ts`); (F5) bytte mens Steg for steg viser et valgt steg gir et ekstra `ui_snapshot` fra oppryddingen i `ProtocolPanel` (`change(protocolApi.show(null))`). Bare ytelse, ikke feil innhold. | Codex 2026-12-11 | orkestratorens forslag |
| S9 | Bygges ikke: egen konvertering til matematikkpunktskrift bygges ikke (brukerens valg, F20b). Leselist-programvaren konverterer selv. | F20b | brukerens valg: bygges ikke |
| S11 | Solid 2, dev-konsollen: (a) lesinger som er usporet med vilje (`STRICT_READ_UNTRACKED`) kan pakkes i `untrack()`; (b) fokushåndterere som skriver signaler og ikke er merket `ownedWrite` (CalculatorPanel, MathKeyboard, Toasts, CommandHelpDialog, `focusin` i `keyboard.ts` og CompletionLayer) kaster i dev hvis en opprydding gir dem fokus; (c) `HUGE_FAN_OUT` i SheetPanel (3000–5000 celler leser samme memo), til ytelsesarbeidet. Bare dev, prod er uberørt. | [fase2.md](review/2026-12-11/solid2-grunnlag/fase2.md) | [forslag] fra agenten i fase 2 |

## Uprøvd (P)

Ting som er bygget, men aldri prøvd der de brukes.

| Kode | Punkt | Kilde | Status |
|---|---|---|---|
| P1 | VoiceOver (WKWebView), NVDA og JAWS er ikke prøvd. Sjekklisten i `universell-utforming.md` (linje 141–163) har ingen avkrysning. Navnet på en rad og hva VoiceOver leser først må sjekkes. | [universell-utforming.md](universell-utforming.md), [python-ui-forslag.md](python-ui-forslag.md) | [kode] Alle punktene er `[ ]`. |
| P2 | Eksamensmodus er avskrudd med vilje (`EXAM_MODE_ENABLED = false`, `crates/skolecas-api/src/contract.rs:10`). Vindushåndteringen (fullskjerm, lukking, minimering, «Avslutt» fra Dock, fokus rundt filvelgere) er enhetstestet, men ikke prøvd; prøv på hver plattform før den slås på. | [eksamensmodus.md:112](eksamensmodus.md) | [kode] Bekreftet at modusen er av. |
| P3 | Ytelse over budsjett: p95 20–26 ms under høy last i scenario e; slipp koster opptil 87 ms; første tegning av tunge implisitte kurver; angrelogg med tusenvis av endrede objekter. `objects` følger nå med i `ui_snapshot` (ca. 0,73 kB per objekt). | [ytelse.md](ytelse.md) («Det som gjenstår») | [målt] 2026-12-11: scenario e kan ikke kjøres (`Ekstremalpunkt` gir `cas.usage`, se ytelse.md); resten ikke målt på nytt. |
| P11 | Små doble kall som er igjen etter rettingen av flaskehals 4: oppstart henter `ui_snapshot` to ganger (begge små), og bytte til en CAS-fil henter `a11y_view` to ganger (kilden ikke sporet). | [ytelse.md](ytelse.md) («Retting av doble hentinger») | [målt] 2026-12-11. Ikke rettet. |
| P4 | Ting fra gjennomgangen som ingen har prøvd for hånd: «Lag glidere» som setter rader over, «Gå til rad n», slettemeldingen med angre, 3D med CAS-panelet, størrelsen på mønstermerket ved øyet. | en-flate-backlog.md («Ikke sett i appen») | [docs] Sett bare i skjermbilder fra `gjennomgang.test.mjs`. |
| P5 | Windows-appen (se B5) og macOS i den ekte appen utover `pnpm -C ui e2e:app`-røyktesten. | TESTING.md H4 | [kode] Røyktesten finnes (`ui/e2e-app/smoke.test.mjs`). På Windows er selvtesten, en kort prøve for hånd og `ui/e2e-app` kjørt i VM-en (B5). `vindusbytte.test.mjs` sier ikke noe om B1 i WebView2: testene sender focus/blur selv, og WebDriver-pluginen slår på fokusemulering i WebView2, så et ekte vindusbytte gir ingen focus/blur under en økt (pluginens README). |
| P6 | Skjermbildet `docs/screenshots/3d.png` viser fortsatt Utforsk. Skriptet `ui/e2e/space-screenshot.mjs` er alt oppdatert til CAS-loggen i 3D. Lag bildet på nytt: `pnpm -C ui build`, så `node e2e/space-screenshot.mjs [fil] [light\|dark]` fra `ui/` (starter den hodeløse testserveren, kjører ingen e2e-test; ikke kjørt ved opprydding). | en-flate-backlog.md | [kode] Skriptet finnes og leser `t.show("CAS")`. |
| P8 | Escape lukker dialoger på Windows? I `ui/e2e-app/smoke.test.mjs` («Om SkoleCAS») lukkes ikke dialogen av Escape fra WebDriver i WebView2. Diagnosen: fokus er på lukkeknappen i dialogen, `keydown Escape` kommer fram til dokumentet, men `cancel` kommer aldri. I WKWebView og Chromium lukker den samme testen dialogen. Det er ikke avklart om et ekte tastetrykk lukker den. Prøv for hånd i VM-en (RDP): åpne «Om SkoleCAS», trykk Escape. Virker det ikke, trenger `Dialog.tsx` egen Escape-håndtering. | Windows-kjøring 2026-12-11 | [kode] Testen er rød på Windows. |
| P7 | Ikke undersøkt: om siste CAS-rad kan scrolles opp på tavla, og om en hjelpeboks dekker svaret. | laererinnspill-backlog.md («Allerede løst») | [docs] |
| P10 | Solid 2: Home i «Steg for steg» (til steg 0) lar fokus falle til `body` i stedet for første steg. Sett i dev-bygget; ikke sjekket om det fantes på `main`. Trolig kappløp: `go(0)` returnerer før stegene er hentet på nytt og radene laget igjen (`ui/src/components/ProtocolPanel.tsx`, `keys`). | [fase2.md](review/2026-12-11/solid2-grunnlag/fase2.md) | [kode] Ikke rettet. |
| P9 | Solid 2: mønstrene i 2D (tilgjengelighet) tegnes på nytt når valget endres? Rettet i `41f51012` (`patterned()` flyttet inn i beregningen i `GraphicsView.tsx`), men ikke sett med øynene. | [fase2.md](review/2026-12-11/solid2-grunnlag/fase2.md) | [kode] Rettet, ikke sett i appen. |

## Lukket ved rydding (2026-12-10)

Bygget og sjekket. Fjernes neste gang lista ryddes. (Punktene fra ryddingen 2026-12-09 er fjernet; de står i git-historikken.)

| Punkt | Bevis |
|---|---|
| B10: Biome som formatter for `ui/` (brukerens valg 2026-12-11) | [kode] `ui/biome.json` (bare formatter, TS/JS, linjebredde 100, `src/generated` utenfor), `pnpm -C ui format`, og `pnpm -C ui build` kjører `biome format .` etter `check-design`. Hele `ui/` formatert i én commit etter Solid 2-flettingen; 8 e2e-filer (112/113) og `e2e:app` (24/24) grønne etterpå. |
| B9: oppgaver som faner, deloppgavemerker, besvarelse og PDF-eksport (brukerens valg 2026-12-10) | [kode] Fase 1–4 flettet inn i main etter Codex-review og én rettingsrunde hver: oppgavefaner, deloppgavemerker `b)` med Alt+D, besvarelsespanelet (svar, ●/○, «mangler svar», figur med «Juster») og PDF-eksport med forhåndsvisning, topptekst og CAS-loggen som vedlegg (filformat 3.2). Sjekket i den ekte appen på macOS og i Windows-VM-en (GitHub-kjøring 48627773929, `oppgaver` og `pdf`, 7 av 7). Rester står i B9 over. |
