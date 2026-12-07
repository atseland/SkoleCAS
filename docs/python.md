# Python-delappen

Python-delappen er SkolePy flyttet inn i SkoleCAS (fra SkolePy `0449431`). Kjøringen (Pyodide i en
Web Worker, delt minne for input() og Stopp) er beskrevet i [python-kjoring.md](python-kjoring.md);
denne fila sier hvordan delappen henger sammen med resten av SkoleCAS.

> Kontraktene under er orkestratorens forslag fra integreringen (2026-12-07), ikke brukerens
> beslutninger. Det brukeren har bestemt, står i oppdraget: delappen `python`, lagring i `.skcas`,
> «Send til grafikk» med punktliste og `Polylinje`, ny Rust-kommando med typet DTO.

## Hvor filene ligger (UI, bølge 1)

| Hva | Hvor |
| --- | --- |
| Kjøringen: runner, worker, protokoll, delt minne, `skolepy*.py` | `ui/src/python/` |
| Panelet og delkomponentene | `ui/src/components/Python*.tsx` |
| Editorens forslag, sjekk, feilforklaring, hjelp, modulnavn, visningsvalg | `ui/src/components/python*.ts` (`pythonHelp.json`, `pythonMembers.json`) |
| Skjermleserkanal, resultatmodell, figurtekst, arkbilde, turtle-tegning | `ui/src/python/{announcer,consoleModel,figureText,sheetImage,turtleScene}.ts` |
| Stil (bare SkoleCAS' fargevariabler, pluss `--wait`, `--syn-*` m.fl. definert i fila for lyst og mørkt tema) | `ui/src/styles/python.css`, lastes med panelet |
| Språktekster | `python.*`-nøklene i `ui/src/i18n/{nb,nn,en}.json`, og `panel.python`, `app.python` |
| Pyodide og pakkene | hentes av `ui/scripts/fetch-pyodide.mjs` til et delt mellomlager; `ui/public/pyodide` er en symlenke dit (gitignorert) |
| Modulnavnene editoren foreslår | `ui/scripts/module-members.mjs` (`pnpm -C ui members`) skriver `pythonMembers.json` |
| Tester | `ui/e2e/python-*.test.mjs` med `python-harness.mjs` |
| Lisenser | [lisenser-python.md](lisenser-python.md) |
| Kjøring og grensesnitt, forslag og prototype | [python-kjoring.md](python-kjoring.md), [python-ui-forslag.md](python-ui-forslag.md), [python-spike-tauri.md](python-spike-tauri.md) |

### Valg tatt i UI-porten (UI-agentens forslag, ikke brukerens beslutninger)

- **Alt lagring og filvelging går gjennom `ui/src/python/store.ts`**: `loadPython`, `savePython`
  (samlet med `coalescing`), `openFile`, `exportFile`, `saveBytes`, `copyImage` og
  `recall`/`remember` for visningsvalg. Kommandoene under finnes ikke i `generated/` ennå; til de
  gjør det, ligger filene i minnet (nullstilt av `onNewDocument`), filvelger og nedlasting går
  gjennom nettleseren, og visningsvalgene huskes i `localStorage` under `skolecas.python.*` som
  resten av valgene i grensesnittet (`choices.ts`). Kode og filer havner aldri i `localStorage`.
  Når Rust-siden er der, byttes innmaten i `store.ts`; panelet og innstillingene er uendret.
- **Programmet heter `main.py`** i fanen og i dokumentet (SkolePy kalte det `program.py`); andre
  filer kan ikke hete `main.py`.
- **Delappen Python viser Python-panelet alene.** Panelet har to felter (kode og resultat) og
  stables over hverandre når det er smalt. Grafikk og andre paneler legges til i perspektivmodus
  (sjekket: Python + Utforsk + Grafikk i 1280 px). «Send til grafikk» kan gjøre Grafikk til en del av
  oppsettet senere. Panelet ligger ikke i sidefeltet (`SIDE_PANELS`), så det erstatter ingen andre.
- **Panelet bygges opp på nytt når delappen forlates og åpnes igjen**: Python startes på nytt (noen
  sekunder), og resultatfeltet er tomt; koden og filene hentes fra `store.ts`.
- **Pyodide-lasting av pakker er som i SkolePy**: numpy, matplotlib og scipy lastes når koden
  importerer dem. Bakgrunnslasting er ikke gjort.
- **Pyodide i `dist`:** `vite build` kopierer innholdet i symlenka (ikke lenka selv) inn i
  `dist/pyodide`, så Tauri-bygget (`frontendDist: ../ui/dist`) får filene med. Målt: 41 MB i
  mellomlageret, 44 MB (`du`) i `dist`.
- **Delappraden har sju knapper**, så topplinjen bryter app-velgeren til en egen linje under
  1240 px (var 1140 px; `layout-ux.css`).

## Kontrakter

Det som er bygget (Rust, bølge 1). Typene står i `ui/src/generated/dto.ts` og
`ui/src/generated/contract.ts`; de skrives fra Rust.

### Filformat (`skolecas-doc`)

- `Document::python: Option<PythonProgram>`; `PythonProgram { files: Vec<PythonFile { name, text }> }`.
  `None` når dokumentet ikke har Python; gamle filer har ingen `python`-felt og åpnes som før.
- I `.skcas` (zip) ligger hver fil som en egen oppføring under `python/`: programmet er
  `python/main.py`, de andre filene `python/<navn>` (flat mappe). `document.json` har bare navnene
  og rekkefølgen: `"python": { "files": ["main.py", "data.csv"] }`. En fil i listen uten oppføring i
  arkivet (lagret av en eldre app som ikke kjente `python/`) går ut av listen ved åpning.
- Navn: høyst 40 tegn (bokstaver, sifre, `_`, `-`, mellomrom) før punktumet, så en av `.py`, `.csv`,
  `.txt`, `.tsv`, `.json`, `.dat` (som SkolePy). Dermed ingen `/`, `\` eller `..`. Ikke to navn som
  er like uavhengig av store og små bokstaver.
- Grenser (`limits.rs`): høyst 20 filer, hver høyst 1 MiB UTF-8. Samme sjekk ved lagring, åpning og
  redigering. Feilkoder: `file.tooManyPythonFiles`, `file.pythonBadName`, `file.pythonDuplicate`,
  `file.pythonNotText` og `file.entryTooLarge`.
- Formatversjonen er **1.1** (var 1.0): en eldre app som åpner filen får meldingen om nyere
  underversjon i stedet for å lagre og stille miste `python/`-oppføringene.
- `SubApp::Python` (serde-navn `python`, app-id `python`) i `Layout::sub_app`. En app som ikke
  kjenner varianten, leser den som standard (Graf) (`lenient` i `model.rs`); den feiler ikke.

### Kommandoer (`skolecas-api/src/python.rs`)

| Kommando | Type | Inn | Ut |
| --- | --- | --- | --- |
| `python_files` | les | – | `PythonFiles { files: PythonFile[] }`, `PythonFile { name, text }` (tom liste uten Python) |
| `python_set_files` | skriv | `{ files: PythonFile[] }` | `{}` |
| `python_open_file` | fil, leser | `{ purpose: "program" \| "data" }` | `PythonOpened { cancelled, name, text }` |
| `python_export_file` | fil, skriver | `{ name, text }` | `Done { done }` |
| `python_save_bytes` | fil, skriver | `{ name, base64 }` | `Done { done }` |
| `python_to_graphics` | skriv | `PythonSeries` (under) | `PythonSent` (ikke bygd ennå) |

- `python_set_files` er ikke en redigering i angreloggen, men gjør dokumentet ulagret og kommer med
  i sikkerhetskopien. Grensesnittet sender hele settet, samlet med `coalescing`. Et sett som bare er
  `main.py` uten tekst regnes som ingen Python og gjør ikke dokumentet ulagret. Ved feil
  (`file.*`-koden over) endres ingenting.
- `python_files` hentes på nytt når dokumentet byttes (`onNewDocument`). «Nytt» og eksamensstart gir
  et dokument uten Python.
- `python_open_file`: `purpose: "data"` krever et navn som kan brukes i dokumentet; `"program"` tar
  teksten uansett navn (grensesnittet legger den inn som `main.py`). Filer over 1 MiB eller som ikke
  er UTF-8 avvises; et byte-order-merke fjernes. Avbrutt velger gir `cancelled: true`.
- `python_export_file`: navnet er forslaget i lagredialogen og må være et gyldig Python-filnavn.
- `python_save_bytes`: navnet er et vanlig filnavn (ingen mappe, ikke skjult, høyst 100 tegn),
  innholdet høyst 32 MiB; filtypen i dialogen følger endelsen (`png`, `svg`, `gif` …).
- Eksamen: `python_open_file` leser og avvises (`exam.noOpening`); de to andre skriver og virker.
  `FileChooser` har `open_python_path`/`save_python_path` (standard: `open_path`/`save_path`).
- Visningsvalgene (`pythonSettings.ts`) ligger i appinnstillingene: `AppSettings.python:
  PythonSettings { completion, completionKeywords, liveCheck, wrap, large, layout, verbosity,
  fontSize, fontSizeLarge, split }`. `layout`: `auto | side | stacked`; `verbosity`: `all | summary
  | status`; størrelsene er en av `PYTHON_FONT_SIZES` (12 til 32), `split` mellom
  `PYTHON_SPLIT_MIN` og `PYTHON_SPLIT_MAX` (25 til 75). Ugyldige verdier blir standard (15, 24, 50).

### Send til grafikk (ikke bygd ennå)

`PythonSeries { series: [{ name, kind: "line" | "points", points: [[x, y], …] }], view?: { xmin,
xmax, ymin, ymax } }`. Hver serie blir en punktliste; `line` får i tillegg `Polylinje(liste)`. Alt i
ett angresteg (`construction.transaction`, som `stats_to_graphics`). `PythonSent { ids, thinned:
[{ name, from, to }] }` sier hvilke serier som ble tynnet ut.

## Eierskap per bølge

| Bølge | Agent | Filer |
| --- | --- | --- |
| 1 | UI-port | `ui/src/python/`, `ui/src/components/Python*`, `ui/src/components/python*`, `ui/src/styles/python.css`, `ui/src/i18n/{nb,nn,en}.json` (`python.*`), `ui/scripts/`, `ui/e2e/python-*.test.mjs`, `ui/package.json`, `ui/src/layout.ts`, `ui/src/components/Workspace.tsx` |
| 1 | Rust doc/api | `crates/skolecas-doc/`, `crates/skolecas-api/src/{python.rs,settings.rs,files.rs,rpc.rs,contract.rs,host.rs,backup.rs,exam*}`, `crates/skolecas-api/tests/`, `ui/src/generated/` |
| 1 | M1 | `crates/skolecas-geo/` (sted som bane og skjæring) |
