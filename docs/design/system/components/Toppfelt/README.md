Kode: ui/src/components/Header.tsx, ui/src/components/FileMenu.tsx, ui/src/components/ViewMenu.tsx, ui/src/styles/shell.css

# Toppfelt

Toppfeltet er appens navigasjon mellom arbeidsområder. Det har logomerket, filknappen (dokumentnavn og status, åpner Arkiv), de seks arbeidsområdene som hovedfaner, Angre og Gjør om, «Besvarelse», Visning-menyen og menyknappen ☰. Oppgavefanene ligger i en egen rad rett under (se Oppgavefaner).

- Høyden er `toppfelt` (64px). Feltet ligger rett på `papir`, uten kant og uten skygge.
- Hovedfanene er `.fane.hovedfane` med `role="tab"` i en `role="tablist"` med navnet «Arbeidsområde». Rekkefølgen er fast: 2D, 3D, Regneark, Python, Sannsynlighet, Kalkulator. Fanen «2D» viser CAS-panelet og grafikken. Faner som er skjult i Innstillinger, tas ut, men fanen som er framme, blir stående, og rekkefølgen endres aldri.
- Valgt fane: `aria-selected="true"`, `matte-flate` og `matte`-kant (1,5px inset), fet tekst.
- Filknappen (`.filknapp`) har `aria-haspopup="menu"` og et navn med både dokument og status: «Arkiv: Uten navn, Ikke lagret». Menyknappen ☰ ytterst til høyre åpner den samme menyen.
- «Besvarelse» (`.answer-toggle-panel`, `aria-pressed`) viser eller skjuler besvarelsen ved siden av arbeidet.
- Ikonknappene har `title` med hurtigtasten for plattformen.
- Toppfeltet velger form etter hva som får plass, ikke etter faste bruddpunkter: `data-topbar` er `normal`, `kompakt` (navnet og «Visning» står bare for skjermleser) eller `brutt` (arbeidsområdene på en egen linje).
- Ikke legg flere knapper her. Nye funksjoner hører hjemme i et arbeidsområde, i Arkiv eller i Visning.
