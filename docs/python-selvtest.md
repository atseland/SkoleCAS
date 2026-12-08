# Selvtest av Python-delappen i appen

Appen har en selvtestmodus som kjører de samme sjekkene som SkolePy-prototypen (se
`python-spike-tauri.md`), men i den ekte SkoleCAS-appen, og så akseptscenarioet for «Send til
grafikk» gjennom motoren.

## Hvordan den virker

- `SKOLECAS_SELFTEST=1` slår den på. Appen starter som vanlig med synlig vindu, men
  datamappa (innstillinger, nylige filer, sikkerhetskopi, perspektiver, verktøybibliotek) er
  en ny mappe `skolecas-selftest-<pid>-…` i den midlertidige mappa, som slettes ved avslutning. Brukerens egen datamappe røres ikke.
  Selvtesten gjør dessuten `localStorage.setItem/removeItem/clear` om til ingenting.
- Rust (`src-tauri/src/selftest.rs`) registrerer kommandoene `selftest_config`, `selftest_log` og
  `selftest_report` bare i denne modusen. Grensesnittet (`ui/src/index.tsx`) spør `selftest_config`;
  svarer skallet, lastes `ui/src/selftest/run.ts` med dynamisk import. Ellers lastes den aldri.
- Resultatet skrives til terminalen, én linje per sjekk (`SELFTEST ok|FEIL navn detalj (tid)`), og
  appen avslutter med kode 0 (alt ok), 1 (en sjekk feilet) eller 2 (tidsavbrudd etter 7 minutter).
- `SKOLECAS_SELFTEST_HOLD=<sekunder>` lar vinduet stå igjen etter siste sjekk, til skjermbilde.
- Scenarioet kjører plot og scatter i Python og sender de ekte figurdataene (`FigureData` fra
  `figure`-hendelsen: linjene og punktsettene og aksenes utsnitt) til `python_to_graphics`, samme
  vei som «Send til grafikk»-dialogen.

## Kjøre lokalt (macOS, Linux, Windows)

Med innebygd grensesnitt (som i utgivelsen; her gjelder Tauris egne COOP/COEP-headere):

```sh
pnpm -C ui install && pnpm -C ui build
SKOLECAS_SELFTEST=1 cargo run -p skolecas-app --features custom-protocol
```

Mot Vite-utviklingsserveren (headerne kommer fra `ui/vite.config.ts`):

```sh
pnpm -C ui dev                       # i et eget vindu
SKOLECAS_SELFTEST=1 cargo run -p skolecas-app
```

## Kjøre i GitHub Actions

`.github/workflows/python-selftest.yml`, bare manuell start (`workflow_dispatch`), `windows-latest`
og valgfritt `macos-latest`. Den bygger grensesnittet og appen, kjører selvtesten og laster opp
utskriften som artefakt (`selftest.txt`) og som sammendrag i kjøringen.

## Resultat, macOS (WKWebView), 7. desember 2026 (andre kjøring, med ekte figurdata og .pyc)

Kjørt på nytt med pakker i bakgrunnen, forhåndskompilering og ekte figurdata: 22 sjekker,
0 feil; Pyodide startet på 0,4 s og første import av numpy, matplotlib og scipy tok 47, 487 og
838 ms. Tabellen under er fra første kjøring, bortsett fra scenario-raden.

Innebygd grensesnitt, `cargo run --features custom-protocol`, 22 sjekker, 0 feil. Tidene for
matplotlib og scipy varierer mellom 1,2 og 5,5 s etter hva annet maskinen gjør.

| Sjekk | Resultat |
| --- | --- |
| `crossOriginIsolated` | ja |
| Global `SharedArrayBuffer` | mangler; delt WebAssembly-minne brukes (`shared.ts`) |
| Atomics.wait/notify mellom tråder | virker (`ok:42`, 2 ms) |
| WebAssembly under CSP | virker |
| `fetch` utenfor appen | blokkert |
| IPC til motoren (`ui_snapshot`, `eval_input`) | virker med headerne |
| Pyodide starter | 0,8 s (Python 3.14.2) |
| print, `input()` via delt minne | virker |
| Stopp 10 ganger på rad | alle `KeyboardInterrupt`, høyst 0,1 s |
| numpy / matplotlib / scipy (første import) | 0,3 s / 1,2–3,4 s / 1,7–5,5 s |
| Ruff-sjekken | laster, 0,15 s |
| (a) plot og scatter, figurdataene til `python_to_graphics`, `PunktPå` på `målingLinje`, `RegLin` | figurdata `line:måling:5, points::5` med utsnitt 0,8 til 5,2 og 1,7 til 10,5; laget `måling`, `målingLinje`, `data1`; `PunktPå(målingLinje, 0.5)` = (2,966; 6,121) på linjestykket; `RegLin` = 1,99x + 0,05 (som minstekvadrater) |
| (b) `NLøsODE(y' = y; 0, 1, 2)`, `PunktPå`, `Skjæring` med `x = 1` | sted (`locus`); skjæring (1; 2,718281828) |

Mot Vite (`cargo run` uten `custom-protocol`) ga samme kjøring også 22 av 22 (andre forsøk). I første
forsøk etter at Vite var startet, var `crossOriginIsolated` usann (og dermed ingen delt minne,
`input()` og Stopp feilet). Det lot seg ikke gjenskape; sannsynligvis en side WKWebView hadde
mellomlagret fra før headerne var på plass. Feiler det i utvikling, start appen på nytt.
Windows (WebView2) og Linux er ikke kjørt ennå; det gjør arbeidsflyten.

Skjermbilde av vinduet etter scenarioet (kurven `ode`, punktene Q og S = (1, e), linjen `x = 1`
og regresjonslinjen) ligger i økt-scratch, ikke i repoet.
