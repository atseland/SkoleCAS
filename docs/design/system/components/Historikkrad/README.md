Kode: ui/src/components/CalculatorPanel.tsx, ui/src/styles/calculator.css, ui/src/design/components.css

# Historikkrad

En rad i kalkulatorhistorikken. Hele raden er én knapp som setter inn svaret i feltet.

- Fra venstre: ans-pillen (`.nr`, 64px, `radnummer` i `blekk-dempet` på en svak tone av `blekk`), regnestykket i `matte` 26px og svaret til høyre i `formel-stor` (32px).
- Eksakte svar får desimaltilnærmingen under i `blekk-dempet` («≈ 0.1172»).
- Brøker er stablet (`.brok`), også i eksponenter.
- Det visuelle innholdet er `aria-hidden`. Knappen har et uttalt navn: «16 opphøyd i en halv er lik 4, ans1. Velg for å sette inn svaret.»
- Siste rad står nederst, rett over funksjonstastene, og får `papir`-bakgrunn.
