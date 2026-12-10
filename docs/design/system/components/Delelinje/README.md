Kode: ui/src/components/Splitter.tsx, ui/src/components/PythonSplitter.tsx, ui/src/design/components.css

# Delelinje

Skillet mellom editor og Resultat i Python. Det kan dras og flyttes med tastatur.

- `.delelinje` er 12px bred, altså det samme som mellomrommet mellom kort. Det har et lite håndtak (`.grep`, 4 × 40px, `kontur`) som blir `blekk` og lengre ved hover og fokus.
- `role="separator"` med `aria-valuenow`, `aria-valuemin`, `aria-valuemax` og en `aria-valuetext` som sier fordelingen med ord. Piltastene flytter, og fordelingen kan være fra 25 til 75 %.
- Dobbeltklikk gir resultatet hele bredden. Valget huskes.
