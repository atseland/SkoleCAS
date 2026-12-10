# Testgjennomgang, område E-skall (329 tester)

Lest 2026-12-08 på `main` (5ae198b). Bare lest, ingenting kjørt. Alle funn er [kode] med mindre annet står.

## 1. Sammendrag

- **Antall:** SLÅ SAMMEN 4, RETT 7, SLETT 1, FLYTT NED 1, BEHOLD 316.
- **Sparte e2e-sekunder:** bare filtid er målt (`a11y` 177 s, `layout-ux` 88 s, `settings` 41 s, `app` 47 s, `document-state` 68 s), ikke tid per test. Anslag, ikke målt: E1 sparer 15–25 s av `a11y`, E2 og E5 sparer 2–4 s hver, E9 og E10 2–4 s hver. Til sammen ca. 25–40 s av de målte 421 s i disse filene.
- **Brukerens mistanke om mye utdatert holder ikke for dette området.** Alle velgere, kommandoer og konstanter jeg sjekket finnes i `ui/src` eller `crates/*/src`. De fleste funn er overlapp og svake påstander, ikke døde tester.
- **De fem viktigste:**
  1. E1: `a11y:636` (24 × 24 px) kjører 10 scenarier en gang til bare for å måle størrelser. Målingen kan gjøres i `check()` under axe-kjøringen som allerede bygger de samme tilstandene.
  2. E6: `layout-ux:158` heter «beholde formen», men sammenligner ikke lenger to tilstander. Sammenligningen ble fjernet, og igjen står et øyeblikksbilde av to CSS-verdier.
  3. E3: `settings:61` sjekker gjennom RPC nøyaktig det samme svaret (`4 + 2*sqrt(13)` → `≈ 11.211`) som `answer_form.rs:43`, og «følger dokumentet» sjekkes bare i Rust.
  4. E11: de fire eksamenstestene hoppes over med en fast tekst som ikke leser `EXAM_MODE_ENABLED`. Slås modusen på, hoppes de fortsatt over uten at noen merker det.
  5. U1: `shard.mjs`, `webkit.mjs` og `pnpm e2e` setter ikke `E2E_SERVER_BIN`, så hver testfil kjører `cargo build` på nytt. Harnessen støtter allerede bygg én gang, slik `stress.mjs` gjør.

## 2. Uten konsekvens

| id | fil:linje | test | merkelapp | hva er galt | bevis | dekkes fortsatt av |
|---|---|---|---|---|---|---|
| E2 | ui/e2e/a11y.test.mjs:691 | skalerer til 200 % med skriftstørrelsen | SLÅ SAMMEN | Sjekker bare at `style.zoom` blir 2 etter at skriftstørrelsen er satt til 28. `layout-ux:409` går gjennom den samme dialogen med 28 og ser at menyen får plass. `settings:167` sjekker at zoom = skriftstørrelse / 14. Testen viser ikke at noe innhold får plass ved 200 %. | a11y:695–700. layout-ux:410–415 har samme flyt. settings:189–190 sjekker regelen for zoom. | `layout-ux:409` med én ny linje: `assert zoom == 2` etter «Bruk». Regelen sjekkes også av `settings:167`. |
| E3 | ui/e2e/settings.test.mjs:61 | Svar som: Desimal gir desimalsvar i CAS-radene, og valget følger dokumentet | SLÅ SAMMEN | Linje 68–70 kaller motoren gjennom RPC og sjekker samme inndata og svar som Rust. «Følger dokumentet» sjekkes ikke i denne testen. Den eneste UI-delen er at valget i dialogen gir `answerForm = "decimal"`, og den kan ligge i `settings:47`, som åpner samme fane og setter samme avrunding. | `crates/skolecas-api/tests/answer_form.rs:43–46` har `4 + 2*sqrt(13)` → `(Approx, "11.211")`. `answer_form.rs:137` dekker at valget overlever en fil. | `answer_form.rs:43` og `:137`. Dialogdelen flyttes inn i `settings:47`. |
| E4 | ui/e2e/settings.test.mjs:341 | skraverer ulikheter | RETT | Linje 344–354 sjekker område og stiplet kant i tegnelisten. Rust sjekker det samme med de samme inndataene. Bare pikselsjekken på lerretet (355–362) er grensesnitt. | `session/tests/settings.rs:228–253`: `y < 2x + 1` stiplet og `x^2 + y^2 <= 4` heltrukket, begge med `Region` og `rings`. | `session/tests/settings.rs:228`. Pikselsjekken blir stående i e2e. |
| E5 | ui/e2e/settings.test.mjs:365 | tegner tekster og glidere i grafikkfeltet, og glideren kan dras | RETT | Linje 369–370 (`textBox` med `latex` [false, true]) og 377–378 (glider i tegnelisten med «k = 1») er motorsjekker som Rust allerede har. Det som gjelder grensesnittet er `.graphics-texts math`, avkrysningen i Egenskaper og dragingen. | `settings.rs:228–259`: `TextBox { latex: true }` og `Slider { text: "k = 2" }`. | `session/tests/settings.rs:228`. |
| E7 | ui/e2e/settings.test.mjs:73 | regner sin(30) = 0.5 i gradmodus, også i CAS og kalkulatoren | RETT | Linje 78–79 (`cas_eval sin(30)` → `1/2` gjennom RPC) er en ren motorsjekk. Selve gradvalget i dialogen og kalkulatorvisningen er grensesnitt og blir stående. | `session/tests/settings.rs:100,110,130` sjekker `sin(30)` i algebra, CAS (`1/2`) og kalkulator. | `session/tests/settings.rs:100`. |
| E8 | ui/e2e/document-state.test.mjs:435 | flytter et punkt like mange hakk som piltasten trykkes, også når tegningen henger | RETT | Navnet lover «like mange hakk». Påstanden `x > 1.45` er bare en nedre grense, så et punkt som flyttes ett hakk for mye per tastetrykk, består også. Påstanden bør være en likhet. Verdien må leses én gang fra en kjøring, fordi steget er `NUDGE_PX / scale` (`ui/src/canvasKeys.ts:14`) og motoren kan runde av. | document-state:447–448 | Testen selv, med en strengere påstand. |

## 3. Trenger beslutning

| id | fil:linje | test | merkelapp | hva er galt | hva som tapes | forslag |
|---|---|---|---|---|---|---|
| E1 | ui/e2e/a11y.test.mjs:636 | har trykkflater på minst 24 × 24 piksler | SLÅ SAMMEN | Kjører 10 av axe-scenariene en gang til (seed, omlasting, dialoger) bare for å måle størrelser. Linje 660–662 (`recorded.sizes`) er død kode: `sizes` skrives aldri noe annet sted (`git grep -n sizes ui/e2e/a11y.test.mjs` finner bare disse to linjene). | Ingenting, hvis målingen flyttes inn i `check()` og bare kjøres i lyst tema. Ved bytte til axe-regelen `target-size` (axe-core 4.14.1 har den) kan unntakene for `.sheet-editor`, `.skip-link` og `.panel-splitter` slå ut annerledes. | Flytt `small()` inn i `check()` når temaet er lyst, og samle funnene i et `after`-steg. Behold de egne unntakene. Slett `recorded.sizes`. Anslag: 15–25 s av 177 s, ikke målt per test. |
| E9 | ui/e2e/layout-ux.test.mjs:107 | viser hjelpepillen for valgt verktøy i grafikkfeltet | SLÅ SAMMEN | Overlapper med `layout-ux:190`. Begge velger Mangekant i Geometri ved 800 × 600, sjekker at pillen ligger inne i `.graphics`, klikker to punkter, venter på «2 valgt» og trykker «Avbryt». 190 gjør det også for 4 størrelser på 3 språk. | Det som bare finnes i 107: at statusområdet er tomt før verktøyet velges, at teksten står én gang, at pillen er over vinduskanten, og at «Avbryt» gir verktøyet «Flytt». Det tapes ikke hvis disse fire påstandene flyttes inn i 190. | Flytt de fire påstandene inn i 190 og slett 107. |
| E6 | ui/e2e/layout-ux.test.mjs:158 | lar synlighetsprikken beholde formen | SLETT | Testen het først «lar tilstandene til delelinjen og synlighetsprikken beholde formen» og sammenlignet utseendet før og etter hover (`git show 1c8b52e -- ui/e2e/layout-ux.test.mjs`). Nå leses én tilstand, og den sjekker bare at bredden er `44px` og at `background-clip` er `border-box`. Feltet `color` regnes ut, men brukes ikke. Ingenting sammenlignes, så navnet stemmer ikke. | En låst CSS-verdi for treffflaten på 44 px. At flaten er minst 24 px, dekkes av `a11y:636`. | SLETT, eller RETT ved å sammenligne `look(dot)` med objektet vist og skjult, som testen gjorde før. |
| E10 | ui/e2e/app.test.mjs:233 | lager punkter fra forslagene, og de følger glideren | FLYTT NED | Erstatningen på lavere lag finnes alt. Rust sjekker de samme nullpunktene (−2, 0) og (2, 0), at de følger glideren, og skjæringspunktene. e2e klikker fire forslag i Analyser-menyen og teller objekter. | At de tre andre forslagene (topp- og bunnpunkt, skjæring med y-aksen, skjæring mellom to grafer) kan velges fra menyen. | Behold ett forslag gjennom menyen og antallet objekter. Fjern verdiene og glidersjekken (250–251). Dekkes av `session/tests.rs:438`. Gevinsten er liten. |
| E12 | crates/skolecas-api/src/exam/tests.rs:79 | a_dialog_still_open_when_the_exam_ends_is_timed_up_to_the_end | RETT | `sleep(1100 ms)` i en Rust-test, fordi `dialog_seconds` måles med veggklokken. Linje 62–66 sover også 3 ms tre ganger. `exam_event_at` tar allerede et tidspunkt, så en klokke kan settes inn. | Ingenting. Koden må endres så klokken kan settes inn (`end_exam_at` eller tilsvarende). | Sett inn klokken når eksamenskoden likevel røres. Eksamensmodus er avskrudd, så det haster ikke. |
| E11a | ui/e2e/settings.test.mjs:394 | kjører eksamensmodus med banner, sperrer og logg | RETT | `skip: EXAM_SKIP`. `EXAM_SKIP` i `ui/e2e/exam-off.mjs` er en fast tekst og leser ikke `EXAM_MODE_ENABLED` (`ui/src/generated/contract.ts`). Slås modusen på, hoppes testen fortsatt over uten at noe varsler. Gjelder også scenariet «Dialog eksamen» i `a11y:356`, i lyst og mørkt tema. | Ingenting i dag. Testen er avskrudd etter brukerens valg 2026-12-07. | La `exam-off.mjs` lese flagget fra `ui/src/generated/contract.ts` og hoppe over bare når det er `false`, så testen kommer tilbake av seg selv. |
| E11b | ui/e2e/shell.test.mjs:65 | viser eksamensloggen igjen etter en omstart til den er lukket | RETT | Samme som E11a. | Samme som E11a. | Samme som E11a. |

Vurdert, men ikke foreslått endret:
- **Mørkt tema i axe** (`a11y:352`) kjører alle 22 scenariene på nytt. Kontrastfeil i dialogene i mørkt tema fanges bare her, så jeg anbefaler BEHOLD.
- **Glidere** testes i sju e2e-tester i `app` (45, 58, 88, 103, 121, 129, 145). Logikken er låst i `session/tests.rs:127` og `:147`. e2e-testene dekker hver sin tast eller knapp, så de beholdes. Den eneste overlappen er `t.rpc("undo")` på linje 82 og 160, som Rust også sjekker. Det er billig og ikke verdt en egen endring.
- **Rust-testene i `skolecas-doc` og `skolecas-api/tests/files.rs`** sjekker noen av de samme reglene for filversjoner på to lag (`format.rs:302` og `files.rs:217`, `format.rs:373` og `files.rs:189`). Den nederste sjekker formatet, den øverste meldingene i verten. Annen kode, så de beholdes.
- **Inventarflagg som ikke stemmer:**
  - `files.rs:131` er merket INGEN-ASSERT, men `unwrap()` på en tråd med 2 MB stakk er selve påstanden.
  - `settings.test.mjs:139` er merket NAVN-AVVIK, men tilbakeknappen i Egenskaper heter «Utforsk» (`SettingsProperties.tsx:95`), så navnet stemmer.
  - `session/tests.rs:162` er merket NAVN-AVVIK, men `ok()` krever at `y = 2x + 1` godtas uten glidere.

## 4. Utenom testene

| id | fil | hva | bevis |
|---|---|---|---|
| U1 | ui/e2e/shard.mjs, ui/e2e/webkit.mjs, `ui/package.json` (`e2e`) | Hver testfil kaller `buildServer()`, altså `cargo build`, fordi `E2E_SERVER_BIN` ikke settes. Bare `stress.mjs` bygger én gang (`stress.mjs:52–54`). TESTING.md:85 nevner problemet. Rettingen er liten, fordi harnessen allerede bruker variabelen (`harness.mjs:98`). | `git grep -n E2E_SERVER_BIN ui/e2e` finner bare stress.mjs og harness.mjs. |
| U2 | .github/workflows/ci.yml | Toppen sier «Sjekkene i CLAUDE.md og ende-til-ende-testene», og `on: push` står på. Arbeidsflyten er likevel slått av på GitHub, og det står ikke i fila. Den som leser bare fila, tror den er en aktiv gate. | `gh workflow list --all`: `CI disabled_manually`, `Slow tests disabled_manually`. |
| U3 | ui/e2e/exam-off.mjs | `EXAM_SKIP` er en fast tekst og leser ikke flagget. Se E11. | `exam-off.mjs:4–5` og `ui/src/generated/contract.ts` (via `ui/src/commands.ts:4`). |
| U4 | ui/e2e/shard.mjs | De 15 `python-*`-filene får `UNKNOWN = 30` s hver, så fordelingen i CI er gjettet for dem. Dette er kjent i TESTING.md (avsnitt 6). | `shard.mjs:14–45` |
| U5 | ui/e2e/screenshot.mjs, skjermbilder.mjs, skjermbilder-dialoger.mjs | Faste `waitForTimeout` på 200–500 ms. Dette er skript for skjermbilder, ikke tester, og bildene skrives til en mappe brukeren velger eller til `.skjermbilder/`, som er i .gitignore. Ingen endring trengs. | `skjermbilder-dialoger.mjs:18`, `skjermbilder.mjs:59,74`, `screenshot.mjs:28,33`. `.gitignore:11`. |
| U6 | docs/review/2026-12-03/tverrgaende.md:181 | Sier «Ingen `skip`/`only` i e2e». Det stemmer ikke lenger: fire tilfeller hoppes over (eksamen og `app:88` i WebKit). Dette er et gammelt reviewnotat, ikke en regel. | `git grep -n "skip:" ui/e2e` |
| U7 | ui/e2e/a11y.test.mjs:731 | Den eneste faste ventingen i området (50 ms i en løkke på 1,6 s). Den er bevisst: testen måler en animasjon over tid, og grensen følger hvor lenge målingen faktisk varte. TESTING.md nevner den som et unntak som skal rettes. Jeg anbefaler å beholde den, fordi det som testes, er tid. | a11y:726–735 |

Sjekket og funnet i orden:
- Velgerne `skolecas.patterns` (`choices.ts:21,65`), `CUSTOM_TOOLS_ENABLED`, `.tool-guide-picked`, `.panel-splitter`, `.exam-warning`, `.cas-only` og `.a11y-navigator` finnes i `ui/src`.
- `docs/design/referanse/` (fjernet 2026-12-11, finnes i git-historikken) og `docs/screenshots/app-final.png` finnes.
- KaTeX brukes fortsatt, med MathML-utdata (`Formula.tsx:42`), så kommentarene i `language.test.mjs` om `annotation` stemmer.

## 5. Antall BEHOLD

316
