# Ikonknapp

Kvadratiske knapper med bare ikon (44 × 44px).

- Navnet ligger i `aria-label`, og det samme står i `title`, med hurtigtast der det finnes en: «Kommandohjelp (F1)».
- Knapper som slås av og på, bruker `aria-pressed`. Trykket gir `matte-flate` med `matte`-kant.
- `.ikonknapp.kant` brukes i lister med flere like knapper, for eksempel ↑ og ↓ for å flytte. Begge står alltid på hver rad i faste kolonner. Den som ikke kan brukes, får `aria-disabled="true"`.
- `≈` (vis som desimaltall) er en ikonknapp med tegnet i `matte` 24px i stedet for SVG.
