Kode: ui/src/components/Dialog.tsx, ui/src/styles/dialog.css, ui/src/design/components.css

# Dialog

Modale dialoger for korte oppgaver: gi nytt navn, ny fil, eksporter, send figur, innstillinger og kommandohjelp.

- `.dialog` har `flate`, `radius-xl` og `scrim` bak. Den har `role="dialog"`, `aria-modal="true"` og `aria-labelledby` som peker på tittelen.
- Tittelen (`dialogtittel`) er et spørsmål eller en handling. Under kan en kort `.mat-s`-linje vise hva dialogen gjelder.
- Felt har etikett over og hjelpetekst under.
- `.dialogfot`: hovedknappen nederst til høyre med et verb («Gi nytt navn», «Lagre …»), Avbryt foran. Et tredje valg som «Ikke lagre» står helt til venstre som `.tekstknapp`.
- Teksten i dialogen bruker appens vanlige skrift (`tekst`). Bare matematikk står i `matte`.
- Fokus går til første felt når dialogen åpnes, og tilbake til knappen som åpnet den når den lukkes. Esc lukker.
