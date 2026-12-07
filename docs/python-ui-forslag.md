# UI-forslag for Python-delappen (fra SkolePy)

Designgjennomgang av Claude Fable 5.2 (medium), 3. desember 2026. Gjennomgangen ble bevisst gjort
løsrevet fra dagens design: den kjente bare formålet, målgruppen, rammene og hva kjøremotoren kan.

> Status: forslaget er bygget i `ui/src/components/Python*.tsx`, `python*.ts` og `ui/src/python/` (se python-kjoring.md), og F1-oppslaget og eksamenssperren for innliming er på plass (python.md). Ikke gjort: prøving av skjermleserkanalen med NVDA, JAWS og VoiceOver (ikke sjekket i koden).

## Beslutninger etter gjennomgangen

- **Kjør og Stopp** er to faste knapper. Kjør er deaktivert mens noe kjører (ingen «kjør på nytt»).
- **Kodeskriften** (Atkinson Hyperlegible Mono, OFL) pakkes med appen.
- **Autofullføring:** navneforslag dukker opp av seg selv, men uten støy: etter en pause, fra to
  tegn, aldri i tekst eller kommentarer, Tab velger og Enter gir alltid ny linje, Escape lukker til
  neste ord. Nøkkelord er med inntil videre (én bryter). Aldri kodemaler eller KI-forslag.
  Parentesmarkering, innrykk etter kolon og lukking av parenteser er på.
- **Oppslag** blir en Python-kategori i SkoleCAS' eksisterende kommandohjelp (F1), ikke et eget panel.
- **Snarveier** må sjekkes mot SkoleCAS. Ctrl/⌘ + og − er ikke brukt til skriftstørrelse, fordi
  SkoleCAS bruker dem til å skalere hele appen. F5 brukes ikke (kan laste vinduet på nytt).
  Shift+Enter beholdes ved siden av Ctrl/⌘+Enter.


## Status

Bygget: alle tiltakene i den prioriterte listen (§ 7), og deretter Visning, Storskjerm, skillelinje
med piltaster, alt-tekst for plott, Kopier og Lagre per figur, «Kopier som bilde» med «Kjør og
kopier», sanntidssjekk med Ruff (F8 til neste merknad), knappen «Programmet venter på svar» og
innholdet til Python-oppslaget (dialogen er SkoleCAS'). Etter det: navneforslag for
modulmedlemmer (`np.lin…`), turtle i resultatfeltet og flere filer (egne moduler og data) som faner.
Gjenstår: prøve skjermleserkanalen med
NVDA, JAWS og VoiceOver før tallene låses. Eksamensmodus er bygget i integreringen (python.md).

---

## 1. Hovedgrep

1. **Kjøringen er ett ark som leses ovenfra og ned.** Tekst, spørsmål fra `input()`, elevens svar,
   plott og feil ligger i ett felt, i den rekkefølgen de kom. Ingen dialogbokser, ingen egne faner.
   Samme modell tåler senere turtle, CAS-uttrykk og tabeller som nye elementtyper.
2. **Én tilstand og ett neste steg.** Appen er alltid i én av sju tilstander, vist med tekst, form
   og farge på ett fast sted. Det eleven skal gjøre nå, er det tydeligste på skjermen.
3. **Feil peker tilbake til koden.** Feilen sier hva, hvor og hva eleven kan prøve, på norsk. Den
   originale Python-meldingen står alltid ved siden av, fordi eleven skal lære å lese den.
4. **Universell utforming er bygget inn i datamodellen.** Skjermleseren får en egen, dosert kanal;
   den synlige utskriften er ikke en live region. Alt har tastaturvei, og ingen tilstand vises bare
   med farge.
5. **Et arbeidsark, ikke en utviklingsplattform.** Filer, språk og tema hører til SkoleCAS; delappen
   eier bare kode og kjøring.

## 2. Layout og flyt

Kode til venstre og kjøring til høyre, 50/50. Kjørestripen (Kjør, Stopp, status) er toppen av
kjøringsfeltet, der resultatet kommer.

```
┌ SkoleCAS-linje: appvelger · Arkiv · språk · tema ──────────────────────────┐
├──────────────────────────────────┬─────────────────────────────────────────┤
│ kast.py · Lagret            Aa ⋯ │ [▶ Kjør  Ctrl+↵] [■ Stopp]    ✓ Ferdig  │
├──────────────────────────────────╫─────────────────────────────────────────┤
│  1  import numpy as np           ║     Kast nummer 1: 4                    │
│  2  import matplotlib.pyplot as… ║     Kast nummer 2: 6                    │
│  3                               ║     Snitt: 3.52                         │
│  4  kast = np.random.randint(…)  ║                                         │
│  5  print("Snitt:", kast.mean()) ║  ▣  ┌───────────────────────────┐       │
│  6  plt.hist(kast, bins=6)       ║  1  │   (figur 1, hvitt ark)    │       │
│  7  plt.show()                   ║     └───────────────────────────┘       │
│                                  ║     Figur 1 · Kopier · Lagre            │
│ Tab = innrykk · Esc, Tab = videre║  ✓  Ferdig på 0,8 s                     │
└──────────────────────────────────┴─────────────────────────────────────────┘
```

```
├──────────────────────────────────┬─────────────────────────────────────────┤
│ areal.py · Lagret           Aa ⋯ │ [▶ Kjør] [■ Stopp]  ▸ Venter på svar    │
├──────────────────────────────────╫─────────────────────────────────────────┤
│  1  navn = input("Navn: ")       ║     Navn:                               │
│  2  r = float(input("Radius: ")) ║  ▸  Kari                                │
│  3  print(3.14 * r**2)           ║     Radius:                             │
│                                  ║  ▸ ┌──────────────────────────┐ [Svar ↵]│
│                                  ║    └──────────────────────────┘         │
└──────────────────────────────────┴─────────────────────────────────────────┘
```

- **Side ved side** fordi det på 1366 × 768 i eksamensmodus gir rundt 29 kodelinjer, mot 13 stablet.
- **Stables** under omtrent 900 CSS-piksler (og dermed ved 200–400 % zoom), med kjørestripen mellom.
- **Margene** er særpreget: linjenummer i editoren, elementmerker i kjøringen (▸ svar, ▣ figur,
  ! feil, ✓ ferdig).

| Tilstand | Hva som skjer |
|---|---|
| Før | Python lastes i bakgrunnen når delappen vises. Kjør virker også mens det lastes (kjøringen venter). |
| Kjør | Arket tømmes, feilmarkeringen fjernes, fokus blir i editoren. Statusen viser pakkelasting og brukt tid etter 2 s. |
| Under | Utskriften strømmer og feltet følger bunnen. Ruller eleven opp, stopper følgingen, og «Til slutten» dukker opp. |
| `input()` | Svarfeltet kommer i arket etter ledeteksten og får fokus. Enter sender. Tomt svar er lov. |
| Feil | Et feilkort legges sist i arket, og linjen markeres i editoren. Fokus flyttes ikke; Alt+F8 hopper til linjen. |
| Stopp | «Stoppet av deg på linje 12». Ingen traceback og ingen rødfarge. |
| Etter | Arket blir stående. Endres koden, merkes arket «Koden er endret siden denne kjøringen». |

## 3. Komponenter

- **Dokumentlinje:** filnavn, lagringstilstand («Sikkerhetskopiert» eller «Lagret i kast.py»),
  skriftstørrelse. Ny, Åpne og Lagre ligger i SkoleCAS' Arkiv-meny; i eksamensmodus vises Åpne som
  utilgjengelig med begrunnelse.
- **Kjørestripe:** faste knapper med tekst. Statusen har sju tilstander med egen form:
  Gjør klar ◌, Klar ○, Kjører ◐, Venter på svar ▸, Ferdig ✓, Feil !, Stoppet ■.
- **Editor:** linjenummer, innrykk etter kolon, parentesmarkering, aktiv linje. Ingen ligaturer,
  ikke noe minikart. Feillinjen får merke, bakgrunn og understreking. Sanntidssjekk (Ruff) viser
  bare reelle feil, etter 1 s pause, aldri på linjen markøren står i.
- **Kjøringsfelt:** liste av elementer (tekst, svar, figur, feilkort, sluttlinje). Tomt felt sier
  «Trykk Kjør for å se resultatet her». Teksten kan markeres og kopieres.
- **Feilkort:** hva, linjen, hva eleven kan prøve, originalmeldingen, og «Veien til feilen» når
  feilen går gjennom flere funksjoner.
- **Plott:** alltid på hvitt ark, også i mørkt tema; nummer, Kopier og Lagre.
- **Visning:** skriftstørrelse, side ved side eller stablet, linjebryting, sanntidssjekk, opplesing
  av utskrift, Storskjerm. Språk og tema står i SkoleCAS.

## 4. Universell utforming

- **Strømmende utskrift:** det synlige arket er en navngitt region, ikke en live region. En skjult
  `aria-live="polite"`-region får utskriften i porsjoner: 400 ms etter siste skriving, senest etter
  2 s. Over 5 linjer eller 400 tegn leses et sammendrag («37 nye linjer. Siste: …»). Ved slutt:
  «Ferdig. 12 linjer, 1 figur». Tre nivåer: alt, sammendrag (standard), bare status. Prøves med
  NVDA, JAWS og VoiceOver før tallene låses.
- **`input()`:** feltet heter det ledeteksten sier, eller «Svar til programmet». Fokusflyttingen er
  annonseringen. Innlimingssperren i eksamensmodus gjelder også svarfeltet.
- **Feil:** én kort `role="alert"`; kortet er en seksjon med overskrift.
- **Plott:** alt-tekst fra vår egen matplotlib-backend (type, tittel, akser).
- **Tastatur:** Ctrl/⌘+Enter kjører, Ctrl/⌘+. stopper, F6 bytter felt, Alt+F8 går til feillinjen,
  F8 til neste merknad, F1 slår opp. Esc stopper ikke programmet. Tab lager innrykk; Esc og så Tab
  går ut av editoren, og det står synlig.
- **Fokus og tilstand:** knapper som ikke kan brukes, er `aria-disabled` og beholder fokus.
- **Kontrast (utregnet):** fokusfargen mot fylt Kjør-knapp 1,09:1 → dobbel ring (2 px `--surface`
  innerst, 3 px `--focus`); fokus mot `--bar` 2,7:1 → egen farge der; `--line` mot `--surface`
  1,3:1 holder som skillelinje, men ikke som feltkant → ny `--field-line`.
- **Bevegelse og zoom:** ingen myk rulling, ingen spinner ved redusert bevegelse, størrelser i rem.

## 5. Pedagogisk UX

- **Feilmeldinger** i fast rekkefølge: hva, hvor, hva du kan prøve, originalen. Aldri «du har gjort
  feil». Start med de 15–20 vanligste; ukjente feil viser bare originalen.
- **Storskjerm:** en bryter med egen husket skriftstørrelse, tykkere markør og linjebryting.
- **Hjelp uten å skrive koden for eleven:** oppslag med F1 og eksempler som settes inn med et
  bevisst klikk.
- **Stopp som læring:** «Stoppet av deg på linje 12»; etter 30 s et rolig hint ved statusen.

## 6. Visuell retning

- **Typografi:** systemskrift i grensesnittet (14 px), Atkinson Hyperlegible Mono for kode (15 px).
- **Farger:** dagens SkoleCAS-variabler pluss:

| Token | Lyst | Mørkt | Bruk |
|---|---|---|---|
| `--wait` | `#4338ca` | `#a5b4fc` | Venter på svar |
| `--wait-soft` | `#e6e8fb` | `#272c55` | Bakgrunn i svarlinjen |
| `--field-line` | `#6b7789` | `#7d8a9c` | Kant på felt |
| `--syn-keyword` | `#7a3fd0` | `#b9b1fc` | `for`, `if`, `def` |
| `--syn-string` | `#1a6b45` | `#7ddba6` | Tekst |
| `--syn-number` | `#a8480a` | `#feb13d` | Tall |
| `--syn-def` | `#1337a9` | `#7cb7ff` | Navn som defineres |
| `--syn-comment` | `--muted` | `--muted` | Kommentarer, kursiv |

- Bare fem syntaksfarger. «Venter» er indigo fordi oransje er opptatt av eksamensbanneret og fokus.
- Rolig tetthet: 40 px knapper, 12 px luft mellom elementene i arket, samme flate som editoren.
- Få strekikoner på SkoleCAS' rutenett; Kjør og Stopp har alltid tekst; ingen emoji.

## 7. Prioritert liste

| # | Tiltak | Innsats |
|---|---|---|
| 1 | Sju tilstander og kjørestripe med faste Kjør- og Stopp-knapper | Middels |
| 2 | Kjøringen som elementliste, med `input()` i arket og fokusregler | Stor |
| 3 | Egen skjermleserkanal med porsjonert utskrift, og `role="alert"` for feil | Middels |
| 4 | Feilkort med norsk forklaring, originalmelding og hopp til linjen | Middels |
| 5 | Tastatur: snarveier, F6, synlig vei ut av Tab, skillelinje med piltaster | Liten |
| 6 | To kolonner som stables ved smale vinduer og zoom | Middels |
| 7 | Kontrastrettinger | Liten |
| 8 | Skriftstørrelse og Storskjerm | Liten |
| 9 | Alt-tekst for plott | Middels |
| 10 | Nye tokens, kodeskrift som følger med, merking av utdatert ark | Liten |

Deretter: oppslag, sanntidssjekk med Ruff og «Kopier som bilde» (med «Kjør og kopier» når arket er
utdatert).
