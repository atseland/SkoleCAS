Kode: ui/src/components/CalculatorPanel.tsx, ui/src/components/MathKeyboard.tsx, ui/src/styles/calculator.css

# Kalkulatortast

Taster i kalkulatoren og det matematiske tastaturet.

- `.kalk-tast` er minst `kalkulatortast` (56px) høy, med `linje`-kant og `radius-s`. Talltaster (`.tall`) har `flate`, regnearter (`.op`) har `papir` og fet skrift, og tekst- og flyttetaster bruker `.tekst`.
- Funksjonstastene viser bare det PC-tastaturet mangler. Teksten er matematikk (kursiv *x*, stablet 1/*x*), og navnet til skjermleser er uttalt: «i andre», «kvadratrot», «en delt på x».
- Hele tastaturet er én `role="toolbar"`: én tabulatorstopp, og piltastene flytter mellom tastene.
- Regnearter er nøytrale, ikke fargede. Den eneste hovedknappen er ↑ i feltet.
