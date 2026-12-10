# Arbeidsområder og layout

Beskrivelsen følger appen slik den er bygget (2026-12-11). Koden er fasit: `ui/src/layout.ts` (hvilke paneler hver fane viser og standardbredder), `ui/src/components/Workspace.tsx` (panelene) og `ui/src/styles/shell.css` (toppfelt og skall). Mål er bare tatt med der de står i koden. Standardbredder kan dras: et panel kan være fra 280 px, og grafikken beholder minst 320 px.

Under toppfeltet (`toppfelt`, 64 px) ligger oppgaveradene (se «Oppgavefaner»), og under dem arbeidsflaten (`.kropp`) med `avstand-3` (12 px) mellom kortene og langs kantene. Besvarelsen (`.answer-panel`) kan stå til høyre for arbeidsflaten i alle arbeidsområder.

## Toppfeltet

Komponent: `Toppfelt`. Toppfeltet ligger rett på `papir` og har tre deler fra venstre til høyre:

- **Venstre:** logomerket og «SkoleCAS». Ved siden av står filknappen med dokumentnavn og status («Uten navn», «Ikke lagret»/«Lagret»). Den åpner Arkiv-menyen.
- **Midten:** de seks arbeidsområdene som hovedfaner (`.fane.hovedfane`, `role="tab"`), i fast rekkefølge: 2D, 3D, Regneark, Python, Sannsynlighet, Kalkulator. Fanen «2D» er CAS-arbeidsområdet (`app.cas`); panelet i den heter CAS-panelet. Valgt fane har `matte-flate` og `matte`-kant. Faner som er skjult i Innstillinger, forsvinner herfra, men fanen som er framme, blir stående.
- **Høyre:** Angre, Gjør om og en skillelinje. Så kommer «Besvarelse» (knapp som viser eller skjuler besvarelsen ved siden av arbeidet), «Visning» med meny og menyknappen ☰ som åpner samme Arkiv-meny som filknappen. «Visning» har Lesemodus for dysleksi, Tekststørrelse, Fargetema, Figurer fra Python, Storskjerm og lenken «Flere innstillinger».
- **Trange vinduer:** toppfeltet velger form etter hva som får plass: normal, kompakt (navnet og «Visning» står bare for skjermleser) og brutt (arbeidsområdene på en egen linje).

**Arkiv-menyen** har disse gruppene:
- Ny, Åpne …, Lagre, Lagre som …
- Nylige filer
- Eksporter …, Eksporter animasjon …, Skriv ut …
- Innstillinger …, Hjelp og hurtigtaster …, Om SkoleCAS

«Egne verktøy» (Lag nytt verktøy, Administrer verktøy) er koblet ut (`CUSTOM_TOOLS_ENABLED` i `ui/src/flags.ts`) og står ikke i menyen.

## Oppgavefaner

Komponent: `Oppgavefaner`. En egen rad rett under toppfeltet, felles for alle arbeidsområder. Hver oppgave har sin egen CAS, grafikk, regneark og sitt eget Python-program.

- **Venstre:** oppgavene som faner (`.fane` i `.task-tabs`), «+» for ny oppgave. Dobbeltklikk eller F2 gir nytt navn, kryss eller Delete sletter. En oppgave med innhold slettes først etter et spørsmål, og slettingen kan angres.
- **Høyre:** segmentet Arbeid / Forhåndsvis PDF og hovedknappen «Eksporter PDF …». Se «Besvarelse og levering» under.
- Fanen får en liten prikk (`.task-missing`) når en deloppgave mangler svar.

Oppgavefanene er ikke panelfaner: panelet har fortsatt aldri egne faner.

## 2D (CAS og grafikk)

Fanen «2D» viser CAS-panelet til venstre og grafikken til høyre. Alt eleven lager, er en rad i CAS-loggen, og loggen eier objektene. Verktøyene i grafikken gir nye rader, og øyet på hver rad viser eller skjuler objektet i grafikken. Det finnes ingen egen Utforsk-liste og ingen egne Graf- eller Geometri-faner.

- **CAS-panel** (standard 580 px) og **grafikk** (resten). Panelhodet har knappen «Vis grafikken» (`aria-pressed`) som viser eller skjuler grafikken. Skjult grafikk gir panelet hele bredden.
- **Panelhodet** (`.panelhode`) har til høyre vinkelmerket «Grader» (bare når vinkelenheten er grader; et trykk bytter tilbake til radianer), Verditabell, Regresjon og Steg for steg (i 3D bare Steg for steg) og «Vis grafikken».
- **Radene** (`.casrad`) har radnummer og øye til venstre, inndata i `mono` og svaret i `matte` i midten, og Egenskaper og Slett til høyre. En deloppgave vises som et eget merke (`b)`) som overskrift i loggen. Se komponentene CASrad og Deloppgavemerke.
- **Den aktive raden** får neste-steg-knapper: Løs = 0, Faktoriser, Integrer og Flere ▾.
- **Komponisten** heter «Rad *n*» og har ↑-knappen «Regn ut (Enter)». Til høyre over feltet står «Ny deloppgave *d*)» (Alt+D).
- **Drill-visninger:** Verditabell, Regresjon og Steg for steg åpnes inne i CAS-panelet i stedet for loggen. Panelhodet får da en tilbakepil, «Tilbake til CAS». Loggen beholder teksten og valget mens en drill-visning er åpen. Steg for steg gjør panelet bredere (640 px) mens det er åpent.
- **Regresjon** (`Regresjonstabell`) velges fra panelhodet eller fra «Regresjon …» under et datasett. «Bruk modellen» legger modellen til som en rad i CAS, og en beskjed sier hvilken. Visningen blir stående; tilbakepilen lukker den.
- **Verktøykolonnen** (`Verktoykolonne`, 104 px) ligger til venstre inne i grafikken:
  - De seks kjerneverktøyene: Flytt, Punkt, Linjestykke ▸, Mangekant ▸, Sirkel ▸ og Vinkel, med hurtigtast 1–6.
  - Under en skillelinje kommer «Sist brukt».
  - Nederst står «Alle verktøy».
- **Hjelpepillen** (`Hjelpepille`) står øverst og midt i grafikken. Den viser ikonet til aktivt verktøy, «**Verktøy:** hva du gjør nå» og «Avbryt Esc».
- **Varianter** (▸) åpner en meny ved siden av knappen, med hake på valgt variant.
- **«Alle verktøy»** åpner et vindu med søk og grupper (Sist brukt, Punkter, Linjer, Konstruksjoner og flere). Hver rad har en knapp for å feste verktøyet i kolonnen.
- **Matematisk tastatur** åpnes over grafikken, aldri over panelet.
- **Grafikken** har visningsknappene nederst til høyre (`ui/src/components/ViewCorner.tsx`): Innstillinger for grafikken, Akser og rutenett, Startvisning, Zoom inn og Zoom ut.

## 3D

- **CAS-panel** (standard 440 px) og **3D-kort** med eget hode. Loggen eier objektene her også, og romverktøyene gir rader.
- **Kortets hode** (`Panelhode`) har knappen «Verktøy» (åpner «Alle verktøy», uten feste-knapper siden 3D ikke har noen verktøykolonne) og segmentet Standard visning / Ovenfra / Forfra / Fra siden.
- **Hjelpepillen** brukes også i 3D.
- Se «Grafer og figurer» for hvordan flater og legemer tegnes.

## Regneark

- **Regneark-panel** (standard 680 px) og **grafikk**, med knapp i panelhodet for å vise eller skjule grafikken.
- **Statistikk** åpnes som dialog (`SheetStatsDialog`). Verdiene står på hver sin rad, aldri med skråstrek mellom (for eksempel «Minste 2» og «Største 9», ikke «2 / 9»). Regresjonsvisningen i CAS-panelet er et eget og annet sted.

## Python

Hver oppgave har ett Python-program. Det finnes ingen filfaner.

- **Editor**, **delelinje (12 px)** og **Resultat**. Fordelingen er 50/50 som standard og kan justeres fra 25 til 75 %. Valget huskes, og dobbeltklikk gir resultatet hele bredden. I «Valg for Python» kan plasseringen settes til Automatisk, Side ved side eller Over hverandre.
- **Editorhodet** viser programnavnet, knappen «Valg for Python» og ⋯-menyen (åpne et program, eksporter som .py, kopier resultatet som bilde). Ingen kjørknapp.
- **Editoren** er CodeMirror med linjenummer og innrykksguider. Bunnlinjen (`.kodefot`) viser «Esc og så Tab går ut av editoren» (bare når editoren har fokus) og «Linje *n*, kolonne *m*» til høyre.
- **Resultathodet** har fra venstre: «▶ Kjør main.py» (`primar`, blir Stopp under kjøring), statuschip og «Tøm». Ordet «Resultat» er bare synlig for skjermleser.
- **Resultatet** viser utskrift i `mono`, figurkort, feilkort, og input med appens vanlige inntastingsfelt og ↑-knapp.
- **Tom tilstand** (`Tomtilstand`): et grått terminalikon, «Resultatet kommer her» og hvordan du kjører.

## Sannsynlighet

- **Panel** med segmentet Fordelinger / Hypotesetest, valg av fordeling og en rad per parameter (felt og glider). Under kommer valg av intervall (P(X ≤ b), P(a ≤ X ≤ b), P(X ≥ a)), formelkortet og «Forventning og spredning» som kan foldes ut.
- **Diagramkort** med segmentet Graf / Tabell og knappene Kumulativ og Normaltilnærming.

## Kalkulator

Kalkulatoren er ett kort med én kolonne på 900 px midt i (`--kalk-bredde`). Med talltaster på blir kolonnen 1320 px. Fra toppen:

1. **Toppraden** har Radianer / Grader og Eksakt / Desimaltall. Til høyre står bryteren «Talltaster» og «Tøm historikken».
2. **Historikken** fyller fra bunnen. Hver rad har en ans-pille til venstre, regnestykket i `matte` og svaret til høyre. Eksakte svar har desimaltilnærmingen under. Hele raden er én knapp som setter inn svaret.
3. **Funksjonstastene** er bare det PC-tastaturet mangler: x², xʸ, √x, ⁿ√x, |x|, 1/x (stablet), ×10ⁿ, %, °, π, sin, cos, tan, de omvendte, ln, log, eˣ, e, n!, nCr, nPr, ans, piltaster, parenteser, Forrige og Tøm.
4. **Talltastene** (valgfritt) står til høyre i samme verktøylinje.
5. **Feltet** ligger nederst med ↑-knappen «Regn ut (Enter)», som i resten av appen.

## Besvarelse og levering

- **Besvarelsen** (`Besvarelse`) står til høyre for arbeidsområdet når «Besvarelse» i toppfeltet er på. Den viser den valgte oppgaven med én seksjon per deloppgave: radene med ●/○ for å ta dem med eller ut, figuren med «Juster» og svarfeltet.
- **Forhåndsvis PDF** (`Levering og PDF`) legger sidene slik de leveres over arbeidet: toppteksten (kandidatnummer, fag, dato), valget «Legg ved CAS-loggen» og hva som mangler svar til venstre, A4-sidene til høyre. Arbeidet står urørt under og tar ikke imot noe mens forhåndsvisningen er på.
- **Eksporter PDF …** er hovedknappen i oppgaveraden.

## Dialoger

- **Modale dialoger** har `scrim` bak og `radius-xl`. Tittelen står øverst til venstre med lukkeknapp til høyre.
- **Feltene** har etikett over og hjelpetekst under.
- **Knappene** står nederst til høyre, med hovedknappen sist og et verb («Gi nytt navn», «Lagre …»). Et valg som «Ikke lagre» står til venstre.
- **Innstillinger** har navigasjon til venstre (Generelt, Regning, Grafikk, Python, Lesing og syn) og innhold til høyre. Navigasjonen er et eget tilfelle av faner (`role="tab"`) inne i en dialog. Nederst står «Bruk også i nye dokumenter», Avbryt og Bruk.
- **Kommandohjelp** har søk og kategori øverst, treff og beslektede kommandoer til venstre, og skrivemåter og eksempler med «Sett inn» til høyre.
- **Om SkoleCAS** (`Om-dialog`) åpnes fra Arkiv-menyen: versjon, opphav, Apache-lisensen og tredjepartslisenser.
- **PDF-forhåndsvisning** er ikke en dialog, men en visning over arbeidet (se «Besvarelse og levering»).
