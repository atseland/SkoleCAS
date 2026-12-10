Kode: ui/src/components/Toasts.tsx, ui/src/toast.ts, ui/src/styles/layout-ux.css

# Varsel

Kort beskjed etter en handling som ikke kan ses direkte, eventuelt med mulighet for å angre. I koden heter det `toast`.

- `.toasts` ligger nederst midt over arbeidsflaten (maks 520px bred) og flytter ikke innholdet. Selve beskjeden er `.toast`: `flate`, `kontur`-kant, `radius-l` og en lukkeknapp (`.ikonknapp`). Området har `role="status"`, så skjermleseren leser opp nytt innhold. Beskjeden har en skygge, som et unntak fra «Kanter, ikke skygger», fordi den ligger over innhold.
- Teksten sier hva som skjedde, også det som fulgte med: «Slettet *A* og ett objekt som bygde på det.»
- «Angre» er en `.tekstknapp.kant` (`.toast-action`), ikke en hovedknapp. Et tilbud om å angre trekkes tilbake når det ikke lenger gjelder (nytt dokument, annen flate eller ny endring).
- **Varighet:** en vanlig beskjed lukkes av seg selv etter 4 s pluss 60 ms per tegn, høyst 15 s. En feilbeskjed (`kind: "error"`, `.error-toast`) får 7 s i stedet for 4 s. En beskjed med knapp («Angre») står til den lukkes, avløses eller trekkes (brukerens valg 2026-12-11). Tiden står stille mens pekeren eller fokus er på beskjeden. En ny beskjed avløser den forrige.
- **Feil som må tas stilling til** (`warnUser`) blir stående til de lukkes (`.toast.error-toast` med `role="alert"`). Opptil fire står under hverandre, og samme tekst vises bare én gang.
- Feilfargen er `penn` på `fysikk-flate` (`--danger` og `--danger-soft` peker på dem), aldri rød.
- `.varsel` i `components.css` brukes ikke av appen (ingen tsx-fil bruker den); den er en rest fra første design og tegner bare `preview.html`. Appens egen stil er `.toast` i `layout-ux.css`.
