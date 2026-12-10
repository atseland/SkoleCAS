Kode: ui/src/design/components.css

# Segment

To til fire gjensidig utelukkende valg som byttes med en gang.

- `.segment` med `role="group"` og et navn, og `<button aria-pressed>` inni. Valgt knapp har `matte-flate` og `matte`-kant.
- Bruk segment for innstillinger med få valg (Eksakt / Desimaltall, Graf / Tabell, Normal / Stor / Størst) og for å bytte visning i et kort.
- Mer enn fire valg krever en nedtrekksliste (`.velg`). Valg som gjelder hele arbeidsområder, bruker hovedfaner.
