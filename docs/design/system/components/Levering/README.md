Kode: ui/src/components/TaskTabs.tsx, ui/src/components/DeliveryPreview.tsx, ui/src/components/DeliveryPages.tsx, ui/src/styles/delivery.css, ui/src/delivery.ts

# Levering og PDF

Besvarelsen slik den leveres: en forhåndsvisning av sidene og eksport til PDF. Innholdet bestemmes av motoren (`delivery_view`); frontend setter det opp på A4-sider og skriver det ut.

- **Inngang:** i oppgaveraden (se Oppgavefaner) velger segmentet Arbeid / Forhåndsvis PDF visningen (`aria-pressed`), og «Eksporter PDF …» er hovedknappen (`.tekstknapp.primar`). Eksporten lager PDF-en med de samme sidene som forhåndsvisningen; en beskjed sier «PDF-en er lagret», og en feil («Kunne ikke lage PDF: …») blir stående til den lukkes.
- **Forhåndsvisning** (`.delivery-preview`) ligger over arbeidet, som står urørt under og ikke tar imot noe (`inert`):
  - **Til venstre** (`.delivery-side`, 260px): «Topptekst» med feltene Kandidatnummer, Fag og Dato (høyst 100 tegn hver), avkrysningen «Legg ved CAS-loggen», en forklaring på hva som ikke kommer med («Rader merket ○ og rader med feil er ikke med. Deloppgaver uten svar får «(ikke besvart)».»), og en liste over deloppgaver som mangler svar per oppgave.
  - **Til høyre** (`.delivery-scroll`): sidene som ruller, hver side en `.d-page`.
- **Sidene** er faste A4-bokser (210 × 297 mm) med egne marger. De er papir: svart på hvitt i begge tema, og de har en lett skygge for å løfte arket fra bakgrunnen (et unntak fra «Kanter, ikke skygger»). Samme regler gir forhåndsvisningen og PDF-en (`.delivery-print`, en skjult kopi som skrives ut).
- **Innhold per side:** topptekst (`.d-meta`: kandidat, fag og dato til venstre, «side *n*» til høyre), oppgavenavn (`.d-task`) som starter på ny side, deloppgavebokstav (`.d-letter`), radene (`.d-row`) med figuren ved siden av (`.d-figure`, eller under når radene er brede), og svaret (`.d-answer`). Deloppgaver uten svar får «(ikke besvart)» (`.d-missing`).
- **Vedlegg:** er «Legg ved CAS-loggen» på, kommer «Vedlegg: CAS-logg» sist, med alle radene per oppgave.
- **Skjermleser:** forhåndsvisningen har navnet «Sidene i PDF-en». Den utskrevne kopien er `aria-hidden`.
