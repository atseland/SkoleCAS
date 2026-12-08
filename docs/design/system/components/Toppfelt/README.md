# Toppfelt

Toppfeltet er appens eneste navigasjon. Det har logomerket, filknappen (dokumentnavn og status, åpner Arkiv), de åtte arbeidsområdene som hovedfaner, Angre og Gjør om, og Visning-menyen.

- Høyden er `toppfelt` (64px). Feltet ligger rett på `papir`, uten kant og uten skygge.
- Hovedfanene er `.fane.hovedfane` med `role="tab"` i en `role="tablist"` med navnet «Arbeidsområde». Rekkefølgen er fast: CAS, Graf, Geometri, 3D, Regneark, Python, Sannsynlighet, Kalkulator. Faner som er skjult i Innstillinger, tas ut, men rekkefølgen endres aldri.
- Valgt fane: `aria-selected="true"`, `matte-flate` og `matte`-kant (1,5px inset), fet tekst.
- Filknappen (`.filknapp`) har `aria-haspopup="menu"` og et navn med både dokument og status: «Arkiv: Uten navn, Ikke lagret».
- Ikonknappene har `title` med hurtigtasten for plattformen.
- Ikke legg flere knapper her. Nye funksjoner hører hjemme i et arbeidsområde, i Arkiv eller i Visning.
