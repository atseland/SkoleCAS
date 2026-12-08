# Inntasting

Inntastingsfeltet nederst i paneler, med den runde sendeknappen inne i feltet (som i chatteapper). Det samme mønsteret brukes i Utforsk, CAS, 3D, kalkulatoren og når et Python-program venter på svar.

- Bruk `.komponist` (nederst i panelet, med `linje` over) med en `.etikett` over feltet: «Ny inntasting», «Rad 5», «Regnestykke». I Python står etiketten bare for skjermleser.
- `.inntasting` har inndata i `mono` og eventuelle ikonknapper (Matematisk tastatur, Kommandohjelp) foran `.sendknapp`.
- `.sendknapp` er en 44px sirkel i `primar` med ↑. Navnet sier hva som skjer og hvilken tast som gjør det samme: «Legg til (Enter)», «Regn ut (Enter)», «Send svaret (Enter)». Den er den eneste hovedknappen i visningen.
- Fokus på feltet gir 3px `fokus`-ring rundt hele `.inntasting`.
- Feil: `.er-feil` gir 2px `penn`-kant og `aria-invalid`. Meldingen står over feltet i `fysikk-flate`, med ikon og en forklaring i elevens ord.
- Forslag mens du skriver vises som en liste rett over feltet (`role="listbox"`).
