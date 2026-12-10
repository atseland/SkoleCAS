Kode: ui/src/design/components.css, ui/src/components/Icon.tsx

# Ikonknapp

Kvadratiske knapper med bare ikon (44 × 44px). Ikonene tegnes i `Icon.tsx` eller som `<svg>` i komponenten som bruker dem.

- Navnet ligger i `aria-label`, og det samme står i `title`, med hurtigtast der det finnes en: «Kommandohjelp (F1)».
- Knapper som slås av og på, bruker `aria-pressed`. Trykket gir `matte-flate` med `matte`-kant.
- `.ikonknapp.kant` brukes i lister med flere like knapper. Den som ikke kan brukes, får `aria-disabled="true"`.
- Mindre knapper finnes der de står tett i en rad og ikke er hovedhandling: øyet på CAS-rader (`.cas-eye`, 28 × 24px) og «+» og × i oppgaveraden (32 × 32px). De er et avvik fra 44px som er bygget slik.
- «Bytt mellom eksakt og desimal» på CAS-rader (`.cas-flip`) er en ikonknapp med et lite SVG-ikon.
