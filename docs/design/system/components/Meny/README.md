Kode: ui/src/components/ContextMenu.tsx, ui/src/design/components.css

# Meny

Menyer for Arkiv, høyreklikk og ⋯ på rader, «Flere» under neste steg, tolkningsmerket i CAS og varianter av verktøy.

- `.meny` har `role="menu"` og `.menyvalg` har `role="menuitem"` (`menuitemradio` med `aria-checked` for valg). Valget har ikon først, tekst og eventuell hurtigtast i `.snarvei` til høyre.
- Hurtigtasten skrives for plattformen (`shortcut()` i `ui/src/shortcuts.ts`): `Ctrl+D` på Windows og Chromebook, `⌘D` på Mac.
- Menyvalg som åpner en dialog, slutter med « …». Slett står alltid sist, etter en skillelinje, med navnet på objektet.
- Grupper skilles med `<hr>` og eventuelt en `.merkelapp`.
- Uthevet valg (piltaster eller hover) får `matte-flate`. Esc lukker og gir fokus tilbake til knappen som åpnet menyen.
