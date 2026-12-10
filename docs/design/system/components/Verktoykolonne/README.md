Kode: ui/src/components/ToolColumn.tsx, ui/src/components/AllTools.tsx, ui/src/geometryTools.ts, ui/src/styles/geometri.css

# Verktoykolonne

Verktøyene i grafikken som en fast kolonne til venstre i 2D-grafikken (`COLUMN_APPS` i `ui/src/geometryTools.ts`). 3D har ingen kolonne: verktøyene åpnes der fra «Verktøy» i kortets hode, i det samme «Alle verktøy»-vinduet. Det verktøyene lager, blir rader i CAS-loggen.

- Bredden er `verktoykolonne` (104px), med `linje`-kant til høyre. Hver `.stripeknapp` har ikon over navn (`.navn`).
- Seks kjerneverktøy med hurtigtast 1–6: Flytt, Punkt, Linjestykke, Mangekant, Sirkel og Vinkel. Verktøy med varianter har et lite hjørnemerke (`.variantmerke`) og `aria-haspopup="menu"`.
- Under en skillelinje kommer «Sist brukt» (med `.merkelapp`), og nederst «Alle verktøy» (søk, grupper, feste i kolonnen).
- Aktivt verktøy: `aria-pressed="true"`, `matte-flate` og `matte`-kant. Det som skjer nå, står i hjelpepillen.
- Kolonnen er én `role="toolbar"` med `aria-orientation="vertical"`.
