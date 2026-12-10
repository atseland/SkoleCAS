Kode: ui/src/components/PythonRunStrip.tsx, ui/src/design/components.css

# Statuschip

Liten status ved siden av en handling, for eksempel kjørestatus i Python.

- Hver status har både ikon og ord, aldri bare farge: Klar, Kjører …, Venter på svar, Ferdig på *n* s, Stoppet på linje *n*.
- `.ok` (`matte`-ikon), `.kjorer` (`matte-flate`), `.feil` (`fysikk-flate`, `penn`-ikon) og nøytral.
- Står i en `aria-live="polite"`-region, så endringer leses opp.
