# Arbeidsområder og layout

Alle mål gjelder desktop 1440 × 900. Under toppfeltet (`toppfelt`, 64px) ligger arbeidsflaten (`.kropp`): 1404 × 824 px, med `avstand-3` mellom kortene og langs kantene. Breddene på kortene summerer alltid til 1404 minus mellomrommene.

## Toppfeltet

Toppfeltet ligger rett på `papir` og har tre deler fra venstre til høyre:

- **Venstre:** logomerket og «SkoleCAS». Ved siden av står filknappen med dokumentnavn og status («Uten navn», «Ikke lagret»/«Lagret»). Den åpner Arkiv-menyen.
- **Midten:** de åtte arbeidsområdene som hovedfaner (`.fane.hovedfane`, `role="tab"`), i fast rekkefølge: CAS, Graf, Geometri, 3D, Regneark, Python, Sannsynlighet, Kalkulator. Valgt fane har `matte-flate` og `matte`-kant. Faner som er skjult i Innstillinger, forsvinner herfra.
- **Høyre:** Angre, Gjør om og en skillelinje. Så kommer «Visning» som tekstknapp med meny: Lesemodus for dysleksi, Tekststørrelse, Fargetema, Figurer fra Python, Storskjerm og lenken «Flere innstillinger».

**Arkiv-menyen** har disse gruppene:
- Ny, Åpne …, Lagre, Lagre som …
- Eksporter …, Eksporter animasjon …, Skriv ut …
- Egne verktøy: Lag nytt verktøy …, Administrer verktøy …
- Innstillinger …, Hjelp og hurtigtaster …

## Graf

- **Utforsk-panel (440)** og **grafikk (964)**.
- **Panelhodet** viser «Utforsk» og en sorteringsknapp, som velger Rekkefølge, Type eller Avhengighet.
- **Listen** viser objekter (`.objekt`). Hvert objekt har et fargemerke til venstre (vis/skjul), matematikken i midten, og ≈ og ⋯ til høyre. Den valgte raden får knappen «Analyser *f* ▾». Den åpner en meny med Nullpunkter, Topp- og bunnpunkt, Skjæring med …, Derivert, Integral …, Verditabell og Egenskaper ….
- **Nederst** ligger komponisten: etiketten «Ny inntasting», feltet, ikonknappene Matematisk tastatur og Kommandohjelp, og den runde ↑-knappen «Legg til (Enter)». Forslag mens du skriver vises over feltet.
- **Verditabell** og **Egenskaper** åpnes inne i panelet. Panelhodet får da en tilbakepil, «Tilbake til Utforsk».
- **Matematisk tastatur** åpnes over grafikken (fra x = 464 til høyre kant, 324 høyt), aldri over panelet.
- **Grafikken** har visningsknappene nederst til høyre: Innstillinger for grafikken, Akser og rutenett, Startvisning, Zoom inn og Zoom ut.

## CAS

- **CAS-panel (580)** og **grafikk (824)**. Panelhodet har en knapp for å vise eller skjule grafikken. Skjult grafikk gir panelet hele bredden.
- **Radene** (`.casrad`) har nummer til venstre i `mono`. Under nummeret står inndata i `mono` og svaret i `matte`. Til høyre ligger ≈ og øye (vis i grafikken).
- **Den aktive raden** får neste-steg-knapper: Løs = 0, Faktoriser, Integrer og Flere ▾.
- **Komponisten** heter «Rad *n*» og har ↑-knappen «Regn ut (Enter)».

## Geometri

- **Utforsk-panel (440)** med sortering og «Steg for steg», og **grafikk (964)**.
- **Verktøykolonnen** (`verktoykolonne`, 104px) ligger til venstre inne i grafikken:
  - De seks kjerneverktøyene: Flytt, Punkt, Linjestykke ▸, Mangekant ▸, Sirkel ▸ og Vinkel, med hurtigtast 1–6.
  - Under en skillelinje kommer «Sist brukt».
  - Nederst står «Alle verktøy».
- **Hjelpepillen** står øverst og midt i grafikken. Den viser ikonet til aktivt verktøy, «**Verktøy:** hva du gjør nå» og «Avbryt Esc». Den er en `aria-live`-region.
- **Varianter** (▸) åpner en meny ved siden av knappen, med hake på valgt variant.
- **«Alle verktøy»** åpner et vindu (400 × 700) med søk og grupper (Sist brukt, Punkter, Linjer, Konstruksjoner). Hver rad har en knapp for å feste verktøyet i kolonnen.
- **«Steg for steg»** åpnes inne i panelet (640 bredt). Det har avspillingsknapper og en tabell over stegene.

## 3D

- **Utforsk-panel (440)** og **3D-kort (964)** med knapper for Ovenfra, Forfra og Fra siden.
- **Visningsknappene** er Startvisning, Roter mot venstre, Roter mot høyre, Zoom inn og Zoom ut.
- Se «Grafer og figurer» for hvordan flater og legemer tegnes.

## Regneark

- **Regneark-panel (680)** og **grafikk (724)**, med knapp for å vise eller skjule grafikken.
- **Statistikk og regresjon** åpnes som dialog. Verdiene står på hver sin rad, aldri med skråstrek mellom (for eksempel «Minste 2» og «Største 9», ikke «2 / 9»).

## Python

- **Editor (766)**, **delelinje (12)** og **Resultat (626)**. Fordelingen er 55/45 som standard og kan justeres (25–75 %). Valget huskes, og dobbeltklikk gir resultatet hele bredden.
- **Editorhodet** har filfaner (main.py med et lite ▶-merke som startfil, hjelp.py, data.csv), «+ Ny fil» og ⋯. Ingen kjørknapp.
- **Editoren** har linjenummer og innrykksguider. Bunnlinjen viser «Esc og så Tab går ut av editoren» (bare når editoren har fokus) og «Linje *n*, kolonne *m*» til høyre.
- **Resultathodet** har fra venstre: «▶ Kjør main.py» (`primar`, blir Stopp under kjøring), statuschip og «Tøm» til høyre. Ordet «Resultat» er bare synlig for skjermleser.
- **Resultatet** viser utskrift i `mono`, figurkort, feilkort, og input med appens vanlige inntastingsfelt og ↑-knapp.
- **Tom tilstand:** et grått terminalikon, «Resultatet kommer her» og hvordan du kjører.

## Sannsynlighet

- **Panel (480)** med segmentet Fordelinger / Hypotesetest, valg av fordeling og en rad per parameter (felt og glider). Under kommer segmentet P(X ≤ b) / P(a ≤ X ≤ b) / P(X ≥ a), formelkortet og «Forventning og spredning» som kan foldes ut.
- **Diagramkort (924)** med «n = 10, p = 0.5», segmentet Graf / Tabell og knappene Kumulativ og Normaltilnærming.

## Kalkulator

Kalkulatoren er ett kort med én kolonne på 900 px midt i. Med talltaster på blir kolonnen 1320 px. Fra toppen:

1. **Toppraden** har Radianer / Grader og Eksakt / Desimaltall. Til høyre står bryteren «Talltaster» og «Tøm historikken».
2. **Historikken** fyller fra bunnen. Hver rad har en ans-pille til venstre (`radnummer` i `blekk-dempet` på en svak tone av `blekk`). Så kommer regnestykket i `matte` 26px og svaret til høyre i `formel-stor`. Eksakte svar har «≈ 0.1172» under. Hele raden er én knapp som setter inn svaret.
3. **Funksjonstastene** er 3 × 10, bare det PC-tastaturet mangler:
   - x², xʸ, √x, ⁿ√x, |x|, 1/x (stablet), ×10ⁿ, %, °, π
   - sin, cos, tan, sin⁻¹, cos⁻¹, tan⁻¹, ln, log, eˣ, e
   - n!, nCr, nPr, ans, ←, →, (, ), Forrige (klokkeikon), Tøm
4. **Talltastene** (valgfritt) står til høyre i samme verktøylinje: 7 8 9 ÷ · ⌫ / 4 5 6 − + (−) / 1 2 3 0 (dobbel bredde) og punktum.
5. **Feltet** ligger nederst med ↑-knappen «Regn ut (Enter)», som i resten av appen.

## Dialoger

- **Modale dialoger** har `scrim` bak og `radius-xl`. Tittelen står øverst til venstre med lukkeknapp til høyre.
- **Feltene** har etikett over og hjelpetekst under.
- **Knappene** står nederst til høyre, med hovedknappen sist og et verb («Gi nytt navn», «Lagre …»). Et valg som «Ikke lagre» står til venstre.
- **Innstillinger** har navigasjon til venstre (Generelt, Regning, Grafikk, Python, Lesing og syn) og innhold til høyre. Nederst står «Bruk også i nye dokumenter», Avbryt og Bruk.
- **Kommandohjelp** har søk og kategori øverst, treff og beslektede kommandoer til venstre, og skrivemåter og eksempler med «Sett inn» til høyre.
