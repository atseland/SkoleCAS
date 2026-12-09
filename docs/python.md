# Python-delappen

Python-delappen er SkolePy flyttet inn i SkoleCAS (fra SkolePy `0449431`). Kjøringen (Pyodide i en
Web Worker, delt minne for input() og Stopp) er beskrevet i [python-kjoring.md](python-kjoring.md);
denne fila sier hvordan delappen henger sammen med resten av SkoleCAS.

> Kontraktene under er orkestratorens forslag fra integreringen (2026-12-07), ikke brukerens
> beslutninger. Det brukeren har bestemt, står i oppdraget: delappen `python`, lagring i `.skcas`,
> «Send til grafikk» med punktliste og `Polylinje`, ny Rust-kommando med typet DTO.

## Hvor filene ligger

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

- **Alt lagring og filvelging går gjennom `ui/src/python/store.ts`** og kommandoene under:
  `loadPython`, `savePython` (samlet med `coalescing`, etterfulgt av `refresh()` så topplinjen viser
  «ulagret»), `openFile`, `exportFile`, `saveBytes` (base64), og `copyImage` (utklippstavla, egen
  fordi `canvas.ts` tar et lerret, ikke en PNG-blob). Panelet melder seg med `onPendingEdits`, og
  `save()` i `files.ts` venter nå på køene (`settleEdits` i `documentScope.ts`), så det eleven nettopp
  har skrevet, er med i fila. Visningsvalgene er `AppSettings.python` (`pythonSettings.ts` leser og
  skriver dem gjennom `prefsApi.setAppSettings`, samlet). Ingenting havner i `localStorage`; kode og
  filer bor bare i dokumentet. Rust sjekker filnavn og størrelse; panelet leser opp feilen.
- **Programmet heter `main.py`** i fanen og i dokumentet (SkolePy kalte det `program.py`); andre
  filer kan ikke hete `main.py`.
- **Delappen Python viser Python-panelet alene.** Panelet har to felter (kode og resultat) og
  stables over hverandre når det er smalt. Grafikk og andre paneler legges til i perspektivmodus
  (sjekket: Python + Utforsk + Grafikk i 1280 px). «Send til grafikk» kan gjøre Grafikk til en del av
  oppsettet senere. Panelet hører bare til delappen Python (`PRESETS` i `layout.ts`); det finnes
  ikke noe sidefelt, så det erstatter ingen andre.
- **Panelet bygges opp på nytt når delappen forlates og åpnes igjen**: Python startes på nytt (noen
  sekunder), og resultatfeltet er tomt; koden og filene hentes fra `store.ts`.
- **Pakkene lastes i bakgrunnen** (forslag fra integreringen): kjernen startes fortsatt først når
  Python-fanen åpnes; når den er klar, laster workeren numpy, matplotlib og scipy, én om gangen.
  Kjør virker straks kjernen er klar; importerer koden en pakke som ikke er lastet ennå, venter
  kjøringen på den (statuslinjen og skjermleseren sier «Laster scipy …»). Se python-kjoring.md.
- **Pyodide i `dist`:** `vite build` kopierer innholdet i symlenka (ikke lenka selv) inn i
  `dist/pyodide`, så Tauri-bygget (`frontendDist: ../ui/dist`) får filene med. Settet er
  forhåndskompilert til `.pyc` (python-kjoring.md); størrelsene står der.
- **Delappraden har sju knapper**, så topplinjen bryter app-velgeren til en egen linje under
  1240 px (var 1140 px; `layout-ux.css`).

### F1-hjelpen for Python

- **Kilden er `ui/src/components/pythonHelp.json`** (61 oppføringer, nb/nn/en). Samme fil leses av
  `commands_help/python.rs` (`include_str!`) og av `e2e/python-help.test.mjs`, som kjører hvert
  eksempel i Pyodide. Rediger bare den fila.
- **Python-navnene ligger utenfor registeret** (`ENTRIES`, forslag, `is_registered`, søk i
  kommandonavn): navn sammenlignes uten hensyn til store og små bokstaver, så `sum`, `min`, `max`,
  `abs`, `round`, `sin` og `sqrt` ville kollidert med CAS-kommandoene. Oppføringene vises bare når
  `help_list` får kategorien `python`; id-ene har forstavelsen `python:` (`python:math.sqrt`).
  Testen `python_help_stays_outside_the_registry` vokter regelen.
- **F1 i Python-editoren** (`PythonEditor.tsx`) åpner hjelpen med bare Python-kategorien, med ordet
  ved markøren som søk. Eksempler er hele programmer (kodeblokk), og «Sett inn» legger dem i editoren:
  på den tomme linjen markøren står på, ellers på en ny linje under. Forslag fra UI-agenten for
  hjelpen (ikke brukerens beslutning): fra andre steder vises ikke Python-kategorien, siden
  eksemplene ikke har noe sted å havne der.
- **Eksamen:** innlimingssperren (`exam.ts`, lyttere på `document` i fangstfasen) dekker også
  CodeMirror-editoren og dra-og-slipp; testet i `e2e/python-help-f1.test.mjs`.

### Sandkassen rundt elevkode
Elevkode kan nå workerens globale objekt via `js`-modulen. Tre lag, alle testet i
`ui/e2e/python-sandbox.test.mjs` og i selvtesten:
- **CSP på workeren:** Tauri setter CSP bare på HTML-svar, så `create_main_window`
  (`src-tauri/src/lib.rs`) lager hovedvinduet i kode (`"create": false` i `tauri.conf.json`) og legger
  konfigurasjonens CSP på alle svar som mangler den. `e2e_server` legger samme CSP på alle svar.
- **`ui/src/python/sandbox.ts`:** etter at Pyodide er lastet og før elevkode kjører, slipper `fetch`
  og `XMLHttpRequest` bare gjennom samme opphav (Pyodide henter pakker derfra), og nettverk
  (WebSocket, EventSource, WebTransport, importScripts, Worker, SharedWorker, BroadcastChannel) og
  varig lagring (indexedDB, caches, navigator.storage, serviceWorker …) fjernes fra workeren.
- Eksamen: start laster siden på nytt, så workeren og alt elevkode la igjen i den forsvinner.

## Kontrakter

Typene står i `ui/src/generated/dto.ts` og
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
| `python_to_graphics` | skriv | `PythonSeries` (under) | `PythonSent` |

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

### Send til grafikk (`python_graphics.rs`)

Inn: `PythonSeries { series: PythonSeriesItem[], view?: Bounds }`, der `PythonSeriesItem { name,
kind: "line" | "points", points: [x, y][] }`. `name` er `label=` fra matplotlib eller tom; `line` er
`plot`, `points` er `scatter`; `view` er plottets `xlim`/`ylim`. Ut: `PythonSent { created, updated,
thinned: { name, from, to }[], ids, view }`. Bygges som `Expr` (ingen tekst limes sammen) og er ett
angresteg (`construction.transaction`, som `stats_to_graphics`); ved feil er ingenting endret.

Valgene under er agentens forslag (2026-12-07), ikke brukerens beslutninger, bortsett fra det
orkestratoren bestemte om ny sending av samme navn.

- **Objekter:** hver serie blir en punktliste; `line` får i tillegg `Polylinje(liste)`.
  Punktlisten er synlig også for `line`.
- **Navn på listen:** `label=` med matte mellom `$` og alt som ikke er bokstav eller siffer fjernet
  (`Måling 1` blir `Måling1`, høyst 30 tegn). Brukes ikke navnet (starter ikke med bokstav, avvist
  av objektmodellen som `sin` eller `x`, eller tomt), blir det `data1`, `data2` … (første ledige,
  som `stats_to_graphics`). Det er alltid nye objekter: serier uten `label=` oppdaterer aldri noe.
- **Navn på polylinjen:** listenavnet + `Linje` (`målingLinje`), med `2`, `3` … når navnet er tatt av
  noe annet.
- **Ny sending av samme navn:** finnes det en punktliste (bare punkter, definert som uttrykk) med
  navnet fra `label=`, defineres den på nytt med de nye punktene i samme angresteg, så det som
  bygger på den (`PunktPå`, regresjon, `Polylinje`) følger med. Mangler polylinjen for en `line`,
  lages den; finnes den, røres den ikke. Er navnet tatt av noe som ikke er en punktliste (tall,
  liste av tall …), brukes neste ledige variant (`navn2`, `navn3` …). Samme navn to ganger i én
  sending gir den andre en variant. `updated` har listenavnene som ble gjenbrukt, `created` har nye
  lister og polylinjer.
- **Tak:** høyst 5 000 punkter per serie (`MAX_POINTS`) og 50 serier per sending. Over taket tynnes
  serien med første og siste punkt beholdt: `line` med største-trekant-i-bøtte (bevarer formen, også
  en enkelt topp), `points` med jevn stride. `thinned` sier navn, antall før og etter; grensesnittet
  bør vise det. Punkter med NaN eller ±∞ hoppes over (før tellingen mot taket).
- **Feil** (ingenting endres): `python.noSeries` (ingen serier), `python.tooManySeries`,
  `python.emptySeries` (serie uten endelige punkter; `number` er plassen, fra 1), og feil fra
  objektmodellen (f.eks. at en omdefinert liste ville gjort noe som bygger på den ugyldig).
- **Utsnitt:** gyldig `view` (endelige tall, min under maks) settes som utsnittet til `graphics`
  og lagres med dokumentet, men er ikke en redigering i angreloggen: å angre fjerner objektene, men
  utsnittet blir stående. Svaret har `view` med det som ble satt (`null` når det manglet eller var
  ugyldig). Grensesnittet eier utsnittet mens det lever, så det må bruke `view` fra svaret
  (ellers overskriver dets neste `set_view_state` det).
- **`Polylinje(data1)`:** sjekket i `tests/python_graphics.rs`: er `data1` definert, leses det som ett
  navn i skrevet tekst (`Polylinje(data1)`, `PunktPå(s, 0.5)` virker). Et flerbokstavsnavn som ikke
  er definert, leses derimot som et produkt (`rekke = {1, 2}` gir «likning må inneholde x eller y»);
  det rammer bare tekst som skrives inn, ikke denne kommandoen, som bygger `Expr::Symbol` direkte.

### «Send til grafikk» i grensesnittet

Valgene under er UI-agentens forslag (2026-12-07), ikke brukerens beslutninger.

- **Dataene:** `skolepy_mpl.py` henter ved `show()` hver linje (`plot`, `Line2D`) og hvert punktsett
  (`scatter`, `PathCollection`) fra alle synlige akser, med `label=` (etiketter som starter med `_`
  regnes som uten navn; `axhline` og `axvline` er ikke serier), og første akses `xlim`/`ylim`. Punkter
  med NaN eller ±∞ og serier uten endelige punkter tas ikke med; tekstakser og datoer hoppes over.
  Alt følger med figuren (`FigureData` i `protocol.ts`, `data` i `figure`-hendelsen og i resultatlisten).
  Figurer uten serier (søyler, kake) har ikke knappen.
- **Dialogen** (`PythonSendDialog.tsx`, SkoleCAS' `Dialog`): én rad per serie med navn, «linje» eller
  «punktsett» og antall punkter, avkryssing (alle på), og «Bruk plottets utsnitt i grafikken» (på).
  Uten navn står `data1`, `data2` … (første som ikke er brukt av et objekt); en liste som finnes fra
  før med samme navn merkes «(oppdateres)». Dette er bare forhåndsvisning (`listName` speiler regelen
  i `python_graphics.rs`); motoren avgjør navnene. Send er avslått uten valgt serie.
- **Sendingen:** `flushView()`, `holdView()`, `python_to_graphics`, `loadView()` og `refresh()`. Slik
  tar grensesnittet i bruk `view` fra motoren (via det lagrede utsnittet, som `GraphicsView` leser
  som `pending`) i stedet for å overskrive det med det gamle ved neste automatiske sending. Svaret
  vises som en beskjed (SkoleCAS' toast): «Laget …», «Oppdaterte …» og «Måling: 12 000 punkter ble til
  5 000». Feil (`python.noSeries`, `python.tooManySeries`, `python.emptySeries` m.fl.) står i dialogen
  med `errorText`; ingenting er endret da.
- **Programmenyen:** «Program» i dokumentlinjen har «Åpne .py …» (`python_open_file`, `program`) og
  «Eksporter som .py …» (`python_export_file`). Arkiv-menyen i appen kjenner ikke Python-filene.
