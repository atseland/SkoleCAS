Kode: ui/src/components/RegressionPanel.tsx, ui/src/regression.ts, ui/src/styles/regression.css, ui/src/components/Workspace.tsx

# Regresjonstabell

Regresjon er en drill-visning i CAS-panelet (`.panel-body.table-panel.regression-panel`), på samme måte som Verditabell og Steg for steg. Den åpnes fra «Regresjon» i panelhodet (2D) eller «Regresjon …» under en rad som er et datasett. Panelhodet får tilbakepilen «Tilbake til CAS», og loggen beholder teksten mens visningen er åpen. Regresjonen tegnes i grafikken i planet. Den er et annet sted enn Statistikk-dialogen i Regneark.

- **Datasett** (`.regression-head`): en nedtrekksliste (`.table-list`) over listene i dokumentet, og «+ Nytt» for et nytt datasett.
- **Måledata** (`.regression-table`): en tabell (`.value-table.points`) med x og y, en rad per punkt, med knapp for å fjerne raden. Eleven kan lime inn data fra et regneark eller en tekst: kolonnene skilles med tabulator eller semikolon. Desimalkomma i innlimt tekst gjøres om til punktum, med beskjeden «Desimalkomma er gjort om til punktum i *n* tall.» Linjer som ikke kan deles i x og y, gir en feil som peker på linjen. Tall skrives med punktum som desimaltegn (brukerens valg 2026-12-10).
- **Modeller** (`fieldset.regression-models`): en rad per modell (`.regression-model`) med navn (`.model-name`), formelen i `matte` og R² (`.model-r2`; «R² ikke definert» når den ikke finnes, og dempet `.stale` når tallene er endret siden sist). Modellene er Proporsjonal, Lineær, Omvendt proporsjonal, Polynom, Potens, Eksponentiell, Logaritmisk, Logistisk, Harmonisk og Egen modell. Den valgte raden har `.chosen`; en modell som ikke kan tilpasses til dataene (`.unavailable`) viser årsaken (`.model-why`).
- **Valg per modell** (`.model-option`): Grad for polynom, og Form (gjennom origo, uten konstantledd). «Egen modell» har et felt (`.model-custom`) med eksempelet «f.eks. a x^2 + b ln(x) + c».
- **«Bruk modellen»** (`.regression-actions`, hovedknapp) legger modellen til som en rad i CAS, og en beskjed sier «Lagt til i CAS: …». Visningen blir stående.
