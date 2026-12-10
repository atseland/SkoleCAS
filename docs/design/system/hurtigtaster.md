# Hurtigtaster

Hver kommando har én hurtigtast. Appen finner plattformen selv og viser tasten slik den plattformen skriver den: i menyer (`.snarvei`), verktøytips (`title`) og hjelpetekst (`.tast`). Tasten oppgis også i `aria-keyshortcuts`, med `Control` på Windows og Chromebook og `Meta` på Mac. `shortcut(kommando, plattform)` i `ui/src/shortcuts.ts` gir alle tre, og er kilden til tabellen under.

## Regler

- **Menyer** viser kompakt form: `Ctrl+N`, `Ctrl+Shift+S` og `⌘N`, `⇧⌘S`.
- **Løpende tekst og verktøytips** bruker mellomrom rundt pluss: «Ctrl + Enter», «⌘ + Enter».
- **Mac** bruker tegnene ⌘ ⇧ ⌥ ⌃ ↩ ⌫ i rekkefølgen ⌃⌥⇧⌘. Windows og Chromebook skriver Ctrl, Shift og Alt.
- **Ingen kommando kan bare nås med en F-tast eller Delete.** Chromebook har ikke disse tastene, så der vises Søk+1 (F1), Søk+2 (F2) og Alt+Backspace (Delete).
- **Knapper** viser aldri hurtigtasten inne i knappen, bare i verktøytipset.

## Kommandoer

| Kommando | Windows | Mac | Chromebook |
|---|---|---|---|
| Ny | Ctrl+N | ⌘N | Ctrl+N |
| Åpne … | Ctrl+O | ⌘O | Ctrl+O |
| Lagre | Ctrl+S | ⌘S | Ctrl+S |
| Lagre som … | Ctrl+Shift+S | ⇧⌘S | Ctrl+Shift+S |
| Eksporter … | Ctrl+E | ⌘E | Ctrl+E |
| Skriv ut … | Ctrl+P | ⌘P | Ctrl+P |
| Innstillinger … | Ctrl+, | ⌘, | Ctrl+, |
| Hjelp og hurtigtaster … | F1 | ⇧⌘? | Søk+1 |
| Angre | Ctrl+Z | ⌘Z | Ctrl+Z |
| Gjør om | Ctrl+Y | ⇧⌘Z | Ctrl+Shift+Z |
| Gi nytt navn … | F2 | ↩ | Søk+2 |
| Dupliser | Ctrl+D | ⌘D | Ctrl+D |
| Egenskaper … | Ctrl+I | ⌘I | Ctrl+I |
| Slett | Delete | ⌫ | Alt+Backspace |
| Kjør main.py | Ctrl + Enter | ⌘ + Enter | Ctrl + Enter |
| Stopp programmet | Ctrl + . | ⌘ + . | Ctrl + . |
| Legg til / Regn ut / Send svaret | Enter | Return | Enter |
| Verktøy i grafikken 1–6 | 1–6 | 1–6 | 1–6 |
| Avbryt verktøy, lukk meny | Esc | Esc | Esc |
| Gå ut av Python-editoren | Esc, så Tab | Esc, så Tab | Esc, så Tab |
