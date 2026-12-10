Kode: ui/src/components/PythonErrorCard.tsx, ui/src/components/InputError.tsx, ui/src/design/components.css

# Feilkort

Forklarer en feil med elevens ord og gir en vei videre.

- `.feilkort` har `fysikk-flate`, `radius-l` og `role="alert"`. Ikonet er `penn`. Rødt brukes aldri.
- Overskriften sier hva som gikk galt. Teksten under foreslår en løsning («Mente du **radius**?»).
- Én eller to handlinger som `.tekstknapp.kant` (rett feilen, gå til linjen). Koden gjentas ikke, editoren markerer allerede linjen.
- Den tekniske meldingen ligger sammenfoldet nederst: «Vis feilmeldingen fra Python».
