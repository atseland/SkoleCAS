Kode: ui/src/components/Komponist.tsx, ui/src/components/CasComposer.tsx, ui/src/design/components.css

# Inntasting

Inntastingsfeltet nederst i paneler, med den runde sendeknappen inne i feltet (som i chatteapper). Det samme mønsteret brukes i CAS-panelet (2D og 3D), kalkulatoren og når et Python-program venter på svar.

- Bruk `.komponist` (nederst i panelet, med `linje` over) med en `.etikett` over feltet: «Rad 5», «Regnestykke». I Python står etiketten bare for skjermleser. I CAS står «Ny deloppgave *d*)» (Alt+D) til høyre på samme linje (`.etikettrad`).
- `.inntasting` har inndata i `mono` og eventuelle ikonknapper (Matematisk tastatur, Kommandohjelp) foran `.sendknapp`.
- `.sendknapp` er en 44px sirkel i `primar` med ↑. Navnet sier hva som skjer og hvilken tast som gjør det samme: «Regn ut (Enter)», «Send svaret (Enter)». Den er den eneste hovedknappen i visningen.
- Fokus på feltet gir 3px `fokus`-ring rundt hele `.inntasting`.
- Feil: `.er-feil` gir 2px `penn`-kant og `aria-invalid`. Meldingen står over feltet som et feilkort, med ikon og en forklaring i elevens ord.
- Over feltet i CAS står også neste-steg-knappene for det som er skrevet.
- Forslag mens du skriver vises som en liste rett over feltet (`role="listbox"`).
