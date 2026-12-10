Kode: ui/src/design/components.css

# Knapp

Tekstknapper i fire vekter. Teksten starter med et verb og skrives som en vanlig setning.

- `.tekstknapp.primar`: den ENE hovedhandlingen i visningen, med `primar`-fyll og `pa-primar`-tekst. I mørkt tema blir den matte-grønn med mørk tekst.
- `.tekstknapp.kant`: valg som hører sammen i en rad, som neste steg i CAS («Løs = 0», «Faktoriser»), «Analyser f ▾» og figurknapper.
- `.tekstknapp`: rolige handlinger i hoder og verktøylinjer («Tøm», «Visning»).
- `.tekstknapp[aria-pressed]`: knapper som slås av og på («Steg for steg»). Trykket gir `matte-flate` med `matte`-kant.
- Deaktivert: `aria-disabled="true"`, ikke `disabled`. Da kan knappen fortsatt få fokus og lese opp navnet.
- Minstehøyde 44px. Ikon først, 22px (eller 18px med `.ik-s`).
- Hurtigtaster står aldri inne i knappen, bare i `title` og `aria-keyshortcuts`.
