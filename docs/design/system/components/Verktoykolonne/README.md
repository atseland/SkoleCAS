# Verktoykolonne

Geometriverktøyene som en fast kolonne til venstre i grafikken.

- Bredden er `verktoykolonne` (104px), med `linje`-kant til høyre. Hver `.stripeknapp` har ikon over navn.
- Seks kjerneverktøy med hurtigtast 1–6: Flytt, Punkt, Linjestykke, Mangekant, Sirkel og Vinkel. Verktøy med varianter har et lite hjørnemerke (`.variantmerke`) og `aria-haspopup="menu"`.
- Under en skillelinje kommer «Sist brukt», og nederst «Alle verktøy» (søk, grupper, feste).
- Aktivt verktøy: `aria-pressed="true"`, `matte-flate` og `matte`-kant. Det som skjer nå, står i hjelpepillen.
- Kolonnen er én `role="toolbar"` med `aria-orientation="vertical"`.
