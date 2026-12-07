# Python-delappen

Python-delappen er SkolePy flyttet inn i SkoleCAS (fra SkolePy `0449431`). Kjøringen (Pyodide i en
Web Worker, delt minne for input() og Stopp) er beskrevet i [python-kjoring.md](python-kjoring.md);
denne fila sier hvordan delappen henger sammen med resten av SkoleCAS.

> Kontraktene under er orkestratorens forslag fra integreringen (2026-12-07), ikke brukerens
> beslutninger. Det brukeren har bestemt, står i oppdraget: delappen `python`, lagring i `.skcas`,
> «Send til grafikk» med punktliste og `Polylinje`, ny Rust-kommando med typet DTO.

## Kontrakter

### Filformat (`skolecas-doc`)

- `Document::python: Option<PythonProgram>`. `None` når dokumentet ikke har Python; gamle filer har
  ingen `python`-felt og åpnes som før.
- I `.skcas` (zip) ligger hver fil som en egen oppføring under `python/`: programmet er
  `python/main.py`, de andre filene `python/<navn>` (flat mappe, ingen undermapper).
  `document.json` har bare rekkefølgen: `"python": { "files": ["main.py", "data.csv"] }`.
- Navn: som i SkolePy (`.py`, `.csv`, `.txt`, `.tsv`, `.json`, `.dat`), uten `/`, `\` og `..`.
  Hver fil høyst 1 MB tekst (UTF-8); grensene står i `limits.rs`.
- `SubApp::Python` (serde-navn `python`) i `Layout::sub_app`.

### Kommandoer (`skolecas-api/src/python.rs`)

| Kommando | Type | Inn | Ut |
| --- | --- | --- | --- |
| `python_files` | les | – | `PythonFiles { files: [{ name, text }] }` (tom liste uten Python) |
| `python_set_files` | skriv | `{ files: [{ name, text }] }` | `{}` |
| `python_open_file` | fil, leser | `{ purpose: "program" \| "data" }` | `{ cancelled, name, text }` |
| `python_export_file` | fil, skriver | `{ name, text }` | `Done` |
| `python_save_bytes` | fil, skriver | `{ name, base64 }` | `Done` |
| `python_to_graphics` | skriv | `PythonSeries` (under) | `PythonSent` |

- `python_set_files` er ikke en redigering i angreloggen, men gjør dokumentet ulagret og kommer med
  i sikkerhetskopien. Grensesnittet sender hele settet, samlet med `coalescing`.
- `python_files` hentes på nytt når dokumentet byttes (`onNewDocument`).
- Visningsvalgene (`pythonSettings.ts`) ligger i appinnstillingene: `Prefs::python`.

### Send til grafikk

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
