Kode: ui/src/components/AnswerPanel.tsx, ui/src/components/AdjustFigure.tsx, ui/src/styles/answers.css, ui/src/answers.ts

# Besvarelse

Panelet til høyre for arbeidsområdet (`section.answer-panel`) som setter sammen svaret på den valgte oppgaven. Eleven slår det på og av med «Besvarelse» i toppfeltet. Motoren regner ut alt (`answer_view`); panelet viser det og sender elevens valg. Panelet står ved siden av alle arbeidsområdene, er `min(400px, 42%)` bredt og har `linje`-kant til venstre.

- **Hode** (`.answer-head`): «Besvarelse» og en status (`.answer-status`): «Alle deloppgaver har svar» eller «Mangler svar: a), c)». Statusen står bare når oppgaven har deloppgaver.
- **Seksjon per deloppgave** (`.answer-section`, overskrift `b)`): radene fra CAS-loggen, figuren og svarfeltet. Rader uten merke samles i en første seksjon uten bokstav. En seksjon uten svar får merknaden «Mangler svar» (`.answer-missing`).
- **Rader** (`.answer-row`): radnummer i parentes (`.answer-nr`, med merket «3D» i `.tag3d` for rader fra 3D), inndata og svar (`.answer-math`), og en knapp til høyre (`.answer-toggle`, `aria-pressed`) som tar raden med (●) eller ut (○) av besvarelsen. En rad som er tatt ut, dempes (`.off`). En rad med feil viser «feil i raden» (`.answer-failed`) og blir ikke med i PDF-en.
- **Figur** (`.answer-figure`): bildet av grafikken for deloppgaven, med knappen «Juster» som åpner en dialog der figuren flyttes (dra) og zoomes (rull eller knapper), med «Tilpass» og «Ferdig».
- **Svarfelt** (`.answer-field`): en tekstboks per bokstav, «Skriv svaret ditt her …». Det som skrives, lagres av motoren. Avviser motoren det, står feilen under feltet (`.answer-error`, `role="alert"`).
- **Svar uten deloppgave** (`.answer-orphan`, `role="note"`): finnes svaret til en bokstav som ikke lenger har noe merke i loggen, vises det med «Slett». Slettingen kan angres fra beskjeden etterpå.
- **Tom tilstand:** «Ingen deloppgaver ennå. Skriv a) i CAS.»
- Mens «Forhåndsvis PDF» er på, er panelet `inert`.
- Se Deloppgavemerke for hvordan bokstavene lages og Levering for hva som kommer med i PDF-en.
