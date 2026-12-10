# Matematisk notasjon

Vist matematikk skal se ut som i læreboka og kunne leses høyt. Det eleven skriver inn, er vanlig tekst i `mono`, med tegnene på tastaturet.

## Skrift og tegn

- Sett vist matematikk i `matte` (`.mat`): STIX Two Math (STIX Two Text som reserve), 21px i lister, 19px i løpende tekst (`.mat-s`), 26–32px i kalkulatoren.
- Skriv variabler og objektnavn i kursiv (`<i>x</i>`, `<i>f</i>`). Funksjons- og kommandonavn står rett: sin, ln, Kule, Nullpunkt.
- Bruk ekte minus (U+2212 −), gangetegn · og ≈ for tilnærminger. I inntasting skriver eleven `-`, `*` og `^`.
- Desimaltegnet er punktum i hele appen (`0.5`, `6.75`). Det er et bevisst valg.
- Eksponenter er `<sup>` (0,66 em) og indekser `<sub>`.

## Brøker

- **Alle brøker i vist matematikk er stablet med vannrett brøkstrek.** Bruk `.brok` med teller og nevner som to `<span>`:
  `<span class="brok"><span>π</span><span>4</span></span>`.
- Skråstrek (/ eller ⁄) brukes aldri i vist matematikk. Det gjelder også eksponenter (16 opphøyd i en stablet halv), tastetekster (1/x vises som 1 over *x*) og formler i 3D-panelet.
- En brøk i eksponent er litt mindre (`sup .brok`), en brøk på en tast enda mindre (`.kalk-tast .brok`).
- Unngå tegn som kan leses som brøk. Ikke bruk skråstrek som skilletegn mellom tall («Minste / største: 2 / 9»). Del heller opp i egne rader.
- Eksempler på inntasting i hjelpetekster bruker helst kommandoer i stedet for skråstrek: «Avstand(A, B)», ikke «AB / 2».

## Uttale for skjermleser

Hver matematisk rad har et navn på norsk som leser hele innholdet:

- «*f* av *x* er lik *x* i andre minus *y* i andre, delt på 8, minus 2»
- «16 opphøyd i en halv er lik 4, ans1. Velg for å sette inn svaret.»

Selve formelen er `aria-hidden`, og navnet ligger på raden eller formelen (`role="img"` og `aria-label`).

## Svar og ans

- Eksakte svar vises først. Desimaltilnærmingen står under med `≈` i `blekk-dempet`.
- Kalkulatorsvar får navnene ans1, ans2 … i en pille til venstre for regnestykket. Pillen er `radnummer` i `blekk-dempet` på en svak tone av `blekk`, med lik bredde på alle radene.
- CAS-rader nummereres 1, 2, 3 … i `blekk-dempet` til venstre.
