# Python-kjøringen og grensesnittet

Python-delappen i SkoleCAS er et Python-miljø for matematikk i skolen (Trinket-stil): eleven
skriver kode, trykker Kjør og ser utskrift, plott og feil. Alt virker uten nett. Hvordan delappen
henger sammen med dokumentet, lagringen og resten av SkoleCAS, står i [python.md](python.md);
lisensene i [lisenser-python.md](lisenser-python.md). Teksten her kommer fra SkolePy (`0449431`),
som ikke vedlikeholdes som eget repo lenger.

## Stack

- **Python:** Pyodide 314 (CPython 3.14) i en Web Worker. Pakkene numpy, matplotlib og scipy
  følger med appen; pandas er utsatt.
- **Grensesnitt:** SolidJS, Vite og TypeScript som resten av SkoleCAS.
- **Editor:** CodeMirror 6 med Python-syntaks, navneforslag uten kodemaler og sanntidssjekk med
  Ruff (WASM, lastes først når sjekken trengs).
- **Test:** `ui/e2e/python-*.test.mjs` med SkoleCAS' harness (`python-harness.mjs`), i Chromium; `python-runtime` også i WebKit (`E2E_BROWSER=webkit`).

## Python-kjøringen (`ui/src/python/`)

Kjøringen startes først når Python-panelet vises (`Workspace` laster panelet først da); den
startes aldri i bakgrunnen mens en annen delapp står framme.

```
hovedtråd                                   worker
PythonRunner ── postMessage (init, run) ──▶  worker.ts ── Pyodide ── _skolepy.py
             ◀── output, figure, input, done ─┘
             ══ delt minne: input-svar og avbrudd (Atomics) ══
```

- **Hver kjøring** får et nytt navnerom (`_skolepy.run`). Moduler blir lastet, så neste kjøring er rask.
- **Utskrift** strømmer fra workeren ved hver skriving. Resultatfeltet samler hendelsene og tegner
  høyst én gang per bilde, og holder de siste 200 000 tegnene.
- **input()** venter med `Atomics.wait` i workeren; svaret skrives i delt minne fra hovedtråden.
- **Stopp** skriver SIGINT i Pyodides avbruddsbuffer, så Python får `KeyboardInterrupt` uten å
  starte på nytt. Pyodide leser og nuller bufferet uten atomiske operasjoner, så et signal som
  kommer midt imellom, går tapt (4 av 15 forsøk i WebKit); derfor skrives signalet på nytt hvert
  100 ms til kjøringen er ferdig. Venter programmet på input(), avbrytes ventingen. Svarer ikke
  Python innen 2 s (for eksempel inne i en lang numpy-beregning), startes workeren på nytt.
- **Plott:** en egen matplotlib-backend (`_skolepy_mpl.py`) sender PNG (dobbel oppløsning) ved hver
  `show()`, og resten når koden er ferdig. Hver figur får også en språknøytral beskrivelse (type,
  titler, akser), som blir alt-tekst på elevens språk. Plott og tekst vises i den rekkefølgen de kom.
- **Turtle:** Pyodide har ikke tkinter, så `turtle` er vår egen modul (`skolepy_turtle.py`, skrevet
  som `turtle.py` først i `sys.path`) med de funksjonene elevene bruker. Den tegner ikke selv, men
  sender kommandoene i porsjoner (første med en gang, så hvert 50. ms eller 400. kommando, og før
  input()). `turtleScene.ts` animerer dem på et lerret i resultatfeltet i farten fra speed(); speed(0),
  tracer(0), redusert bevegelse og «Vis ferdig» tegner med en gang. Ukjente farger gir
  `TurtleGraphicsError` som i standardmodulen; tastatur og mus (onkey, onclick) er ikke med.
- **Filer:** elevens andre filer (egne moduler og data som .csv og .txt) skrives til arbeidsmappen
  `/home/pyodide/skolepy` før hver kjøring, og programmet kjører der. Egne moduler fjernes fra
  `sys.modules` før hver kjøring, så endringer gjelder. Filer programmet lager eller endrer, sendes
  tilbake: tekstfiler opp til 1 MB blir faner, andre (for eksempel `savefig("graf.png")`) kan lastes
  ned.
- **Feil:** tracebacken viser bare linjer fra elevens kode (hovedprogrammet og egne moduler), og
  linjen markeres i riktig fil i editoren. Feil som først kommer når en figur tegnes, blir vanlige
  feilkort.
- **Pakker** lastes først når koden importerer dem (`find_imports`). Pakker som ikke er med, gir en
  vanlig `ModuleNotFoundError`; låsefila inneholder bare pakkene som følger med.

## Grensesnittet (`ui/src/components/`)

Bygget etter [python-ui-forslag.md](python-ui-forslag.md). Panelkomponentene ligger i
`ui/src/components/Python*.tsx` og `python*.ts`; hjelpefiler uten tilhørighet til én komponent
(`announcer.ts`, `consoleModel.ts`, `figureText.ts`, `sheetImage.ts`, `turtleScene.ts`) ligger i
`ui/src/python/`:

- **`PythonPanel`** setter sammen delene og eier tilstanden: Gjør klar ◌, Klar ○, Kjører ◐,
  Venter på svar ▸, Ferdig ✓, Feil ! og Stoppet ■ (`data-phase` på panelet).
- **`PythonRunStrip`**: faste Kjør- og Stopp-knapper. Den som ikke kan brukes, er `aria-disabled`.
  «Kopier som bilde» tegner arket på nytt på et lerret (`sheetImage.ts`), alltid lyst og uten
  knapper; er koden endret siden kjøringen, heter knappen «Kjør og kopier». Uten utklippstavle
  lagres bildet som fil.
- **`PythonDocumentBar`**: filnavn, lagringstilstand, skriftstørrelse (gjelder kode og resultat) og
  **`PythonViewMenu`** (Visning): Storskjerm, plassering, linjebryting, sanntidssjekk, navneforslag,
  nøkkelord og hvor mye skjermleseren leser. Valgene ligger i `pythonSettings.ts` og huskes (se python.md).
  Storskjerm har egen husket skriftstørrelse, tykkere markør og bryter alltid linjene.
- **`PythonSplitter`**: skillelinjen side ved side; dras, eller flyttes med piltaster (Home/End til
  ytterpunktene, Enter til midten). Andelen huskes.
- **`PythonEditor`** (CodeMirror 6): fem syntaksfarger, feillinjen med merke i margen, Esc og
  deretter Tab går ut av editoren. Navneforslag fra `pythonCompletion.ts`: etter 200 ms pause, fra
  to tegn, aldri i tekst, kommentarer eller etter tall, Tab velger og Enter gir ny linje,
  Escape lukker til neste ord, høyst seks forslag, nøkkelord bak én bryter, aldri kodemaler.
  Etter punktum kommer forslag bare for importerte moduler (`np.lin` gir `linspace`, også
  undermoduler som `np.random.`): importene leses fra syntakstreet, og navnelistene
  (`pythonMembers.json`, lages med `pnpm members` fra Pyodide) lastes først når de trengs. Navnene
  fra oppslaget (`pythonHelp.json`) står først.
  Sanntidssjekk fra `pythonLint.ts`: Ruff med bare regler for reelle feil (syntaks, ukjente navn,
  break/continue/return på feil sted, `is` mot tall eller tekst), etter 1 s pause og aldri på linjen
  markøren står i. Norsk tekst når feilen er kjent, Ruffs melding alltid i parentes. F8 går til neste
  merknad og leser den opp.
- **`PythonConsole`**: resultatet som én liste av elementer (tekst, svar, figur, feilkort,
  sluttlinje) med merker i margen. Svarfeltet for input() står i arket og heter det ledeteksten sier;
  har eleven rullet opp, viser en knapp at programmet venter på svar. Arket merkes når koden er
  endret etter kjøringen. Figurene har Kopier og Lagre, og alt-tekst fra backenden
  (`figureText.ts`: type, antall kurver/punkter/søyler, titler, forklaring og akser).
- **`PythonFileTabs`**: programmet og de andre filene som faner over editoren (piltaster mellom
  fanene). «Ny fil» lager en tom fil eller henter en fra maskinen (.py, .csv, .txt, .tsv, .json,
  .dat, opptil 1 MB); sletting krever bekreftelse. Hver fil har sin egen editortilstand med
  angrehistorikk; datafiler får ingen Python-farger, forslag eller sanntidssjekk. Filene lagres i
  dokumentet (`ui/src/python/store.ts`, se python.md).
- **`PythonTurtle`**: lerretet for turtle, med alt-tekst (antall streker, fylte figurer, prikker og
  tekst) når tegningen er ferdig, og Kopier og Lagre som for plott.
- **`PythonErrorCard`** og **`pythonErrors.ts`**: norsk tittel og råd for de vanligste feilene,
  Pythons egen melding alltid med, «Gå til linje». Ukjente feil får bare originalmeldingen.
- **`announcer.ts`**: skjermleserkanalen. Resultatfeltet er en navngitt region, ikke en live
  region; utskriften leses i porsjoner (400 ms stillhet, senest 2 s) og oppsummeres over 5 linjer
  eller 400 tegn. Feil går til `role="alert"`.
- **Tastatur**: Ctrl/⌘+Enter og Shift+Enter kjører, Ctrl/⌘+. stopper, F6/Shift+F6 bytter mellom
  editor, kjørestripe og resultat, Alt+F8 går til feillinjen, F8 til neste merknad.
- **`pythonHelp.json`** og **`pythonHelp.ts`**: innholdet til Python-kategorien i SkoleCAS'
  kommandohjelp (F1): 61 oppføringer med hele eksempelprogrammer på nb, nn og en.
  `ui/e2e/python-help.test.mjs` kjører hvert eksempel. F1-hjelpen kobles til kommandohjelpen senere.

## Delt minne

`SharedArrayBuffer` krever et cross-origin-isolert vindu (COOP `same-origin` og COEP
`require-corp`). WKWebView (Tauri på macOS) mangler den globale `SharedArrayBuffer` selv da, men
`new WebAssembly.Memory({ shared: true }).buffer` gir en ekte delt buffer med `Atomics`
(`ui/src/python/shared.ts`). Uten isolering virker kjøringen fortsatt: input() gir en tydelig
`RuntimeError`, og Stopp starter Python på nytt.
