# GeoGebra Calculator Suite – funksjonsstudie (clean room)

Status: **delvis observert**. Skjermbildet ble lest via macOS-tilgjengelighetstreet og skjermbilder av appen
i starttilstand. Interaksjon med appens nettinnhold (klikk på app-velger, faner, tastatur, meny) lot seg
ikke gjøre med de tilgjengelige verktøyene: knappene i nettinnholdet eksponeres ikke som tilgjengelige
elementer, og AX-trykk ga ingen synlig effekt. Det meste under er derfor merket **(fra offentlig kunnskap)**
og bør verifiseres manuelt før det brukes som spesifikasjon. Ingen kode, ressurser, ikoner eller strenger
er lest eller kopiert; beskrivelsene er egne formuleringer.

Observasjonsdato: 2026-12-03. Versjon av appen er ikke lest.

---

## 1. App-velger og delappene

**Observert (startbilde):**
- Øverst: hamburgermeny (venstre), GeoGebra-logo med tittel "Calculator Suite", en nedtrekksknapp med
  gjeldende delapp (startet på **Graphing**), deleknapp, lilla **Assign**-knapp og **Sign in**-lenke til høyre.
- Nedtrekket er knappen midt i headeren. Ved trykk (AX) skjedde ingen synlig endring, så innholdet i
  listen er ikke verifisert.
- Venstre vertikal sidepanel-bar med fire ikonknapper: **Algebra**, **Tools**, **Table**, **Spreadsheet**.
  Det er én aktiv (uthevet lilla) – i startbildet *Spreadsheet*. Dette er en bryter for hvilke paneler som
  vises i venstre del, ikke for å bytte delapp.
- Grafikkvinduet er til høyre. Venstre og høyre del er adskilt med et dra-håndtak (vertikal stolpe).

**(fra offentlig kunnskap)** Delappene i Suite er: Graphing (graf + algebra), Geometry, 3D Graphing,
CAS, Probability og Scientific Calculator. Hver delapp har sitt eget oppsett og sitt eget sett med verktøy.
Bytte skjer via nedtrekket; hver delapp har et forhåndsvalgt oppsett, og brukeren kan ikke fritt sette
sammen paneler slik som i Classic.

**Forskjell delapp vs. Classic:** Suite skjuler kompleksitet pr. delapp (ett lerret, få paneler), mens Classic
lar flere visninger ligge side om side.

## 2. Algebrapanel

**Observert:** Algebrapanelet var ikke synlig i startbildet (Regneark var åpent). Panelet er én ikonknapp
i venstre sidebar. Inntastingsrader og forslag kunne ikke leses fra AX-treet.

**(fra offentlig kunnskap)**
- Inntasting i rader: én rad per uttrykk, ny rad med Enter. Uttrykk som `y = x^2` tegnes direkte.
- **Forslag (autosuggest)** mens man skriver, og en egen kategori for **spesielle punkter** (nullpunkter,
  skjæringer, topp/bunnpunkt, bøyningspunkt) som kan velges.
- **Output-veksling eksakt / desimal**: samme uttrykk kan vises med brøk/rot/π eller som desimaltall.
- **Glidere opprettes automatisk** når et uttrykk har ukjente parametre (f.eks. `a x + b`); de vises
  som skyveknapper med egne innstillinger (intervall, steg, animasjon).
- **Feilmeldinger** vises som en rad med tekst under/ved inntastingen; syntaksfeil markeres og forslag til
  rettelse vises når det er mulig.
- Trykk på en rad gir et aktivt felt; sletting og sortering skjer via høyreklikk/rad-meny.

## 3. Verditabell, statistikk og regresjon

**Observert:** Fanen **Table** (sidebar) finnes og gir en egen panel-visning. Regneark (Spreadsheet) er
åpent i startbildet med et rutenett A–F, rad 1–21, og en formatlinje over: fyllfarge, skriftfarge, fet,
kursiv, justering, Σ (sum), diagram, statistikk-/tabellikon og "+" (legg til).

**(fra offentlig kunnskap)**
- Verditabell: velg funksjon(er), start/steg, og se tabellen; kolonnene kan redigeres.
- Regneark: vanlige celler, formler, formatering og diagram fra utvalg. Σ setter inn sumformel.
- Statistikk/regresjon: fra et regneark-utvalg kan man lage punkter og en regresjonskurve med én handling.

## 4. Matematisk tastatur

**Observert:** Ikke åpnet. Ingen tastatur-element ble funnet i AX-treet eller på startbildet.

**(fra offentlig kunnskap)** Tastaturet er et skjermtastatur med faner/grupper (tall og operatorer,
funksjoner, greske bokstaver, relasjonstegn og ofte en egen fane for CAS-/spesialsymboler). Det åpnes når
inntastingsfeltet har fokus. Innsetting skjer med markør i feltet, og brøk, rot og potens har egne knapper.

## 5. Verktøypanel per delapp

**Observert:** Fanen **Tools** i venstre sidebar. Ingen innhold lest.

**(fra offentlig kunnskap)** Verktøylisten er tilpasset delappen: i Graphing finnes punkt, linje, glidere og
skjæring; i Geometry konstruksjonsverktøy; i 3D egne flater og volum; i CAS og Sannsynlighet verktøy som
hører til den delappen. Verktøylisten er enklere enn Classic sin fulle verktøylinje.

## 6. CAS-delapp, Sannsynlighet og Kalkulator

- **CAS (observert ikke åpnet):** **(fra offentlig kunnskap)** Rader med eksakt symbolsk behandling
  (forenkle, løse, derivere, integrere). Output som eksakt verdi, med mulighet for desimal.
- **Sannsynlighet (fra offentlig kunnskap):** Velg fordeling (normal, binomisk, osv.), sett parametre,
  og se graf og sannsynlighet for et intervall. Det er et eget oppsett med graf og tabell, ikke fritt panel.
- **Kalkulator / Scientific (fra offentlig kunnskap):** Bare inntasting og resultat, ingen grafikk;
  vitenskapelige funksjoner og brøkvisning. Tydelig beregnet for eksamen.

## 7. Meny, lagring, innstillinger, eksamensmodus

**Observert:**
- Native macOS-meny for appen: kun **Quit** og **Quit and Keep Windows** under appnavnet (Electron-standard),
  og en **Edit**-meny med Copy/Cut/Paste og macOS sine Writing Tools og AutoFill. Øvrige menyer (File, View,
  Window, Help) ble ikke lest.
- **Avslutning med ulagrede data:** Ved avslutning vises et ark med teksten at man er i ferd med å lukke
  appen og miste ulagrede data, og tre valg: **Save**, **Don't Save**, **Cancel**. Lagringsvalget finnes
  altså også ved avslutning, ikke bare i menyen.
- Hamburgermenyen (øverst venstre) og innstillingsknappen (tannhjul) i grafikkhjørnet finnes, men innholdet
  ble ikke åpnet.
- Grafikkhjørnet har: angre/gjør om øverst til venstre (gråes ut uten historikk), tannhjul øverst til høyre,
  og nederst til høyre: vis alt/hjem-ikon, zoom inn, zoom ut og fullskjerm. Akser er merket med tall.
- Delingsknapp i headeren og en **Assign**-knapp (klasseromsfunksjon for å dele oppgave med elever).

**(fra offentlig kunnskap)**
- Lagring til GeoGebra-konto eller lokal fil; deling via lenke; eksport til bilde/PDF.
- **Innstillinger:** språk, desimaltegn, vinkelenhet, rutenett/akser, tema.
- **Eksamensmodus:** låser appen for nettilgang og skjuler/deaktiverer deler av verktøyene under eksamen;
  dette er en egen modus som kan slås på og av. Detaljer ikke verifisert.

## 8. UX: styrker og svakheter sammenlignet med en full "classic" app

**Styrker (observert eller tydelig av oppsettet):**
- Rolig og moderne grensesnitt: én header, en sidebar med få ikoner, store lesbare knapper.
- Tydelig app-velger øverst, så man vet alltid hvilken delapp man er i.
- Undo/redo og zoom-kontroller ligger der man forventer dem, i lerretets hjørner.
- Ved avslutning spørres det om ulagrede data, noe som beskytter mot tap.
- Lite å lære før man kommer i gang.

**Svakheter / mangler sammenlignet med Classic (delvis fra offentlig kunnskap):**
- Ingen fri paneloppsett: man kan ikke ha flere visninger side om side slik som i Classic.
- Færre verktøy per delapp og enklere konstruksjon.
- Mindre kontroll over objektegenskaper (egenskapsdialog finnes ikke i samme form).
- Skjermtastatur og forslag er god hjelp, men kommandolinje for raske kommandoer mangler.
- Stor avhengighet av konto/skylagring for deling og Assign; lokal bruk er mindre tydelig.

## Det beste fra Suite som SkoleCAS skal ta med (prioritert)

1. **Tydelig app-velger (delapp) i headeren**, med hver delapp som et forhåndsvalgt oppsett. Enkelt for elever.
2. **Sidebar med få ikoner** for å slå av/på paneler (Algebra, Tools, Table, Spreadsheet), slik at lerretet
   ikke blir overfylt.
3. **Ulagrede data-varsel ved avslutning** med Lagre / Ikke lagre / Avbryt.
4. **Algebrapanel med forslag og spesielle punkter**, og eksakt/desimal-veksling på samme uttrykk.
5. **Automatiske glidere** når et uttrykk har parametre.
6. **Undo/redo og zoom i lerretets hjørner** med konsekvent plassering.
7. **Matematisk tastatur** med faner og grupper som åpnes når inntastingsfeltet har fokus.
8. **Eksamensmodus** som en egen, tydelig modus (verifiser detaljene før implementasjon).
9. **Verktøyliste tilpasset hver delapp** i stedet for én stor verktøylinje.
10. **Eget oppsett for Sannsynlighet og Kalkulator** der det gir mening.

**Ikke overta:** fast delt header med lilla Assign/Sign in-knapper og skylagring som forutsetning for bruk.
Dette er produktets forretningsmodell, ikke et prinsipp for læring. SkoleCAS skal ha lokal lagring
(`.skcas`) som standard.

---

**Åpne spørsmål for verifisering (manuell gjennomgang i appen):** innholdet i app-velgeren, algebrapanelets
forslag og feilmeldinger, tastaturets faner, eksamensmodus og innstillingene. Disse må leses av noen som kan
klikke i nettinnholdet, siden automatisk AX-trykk ikke virket på appens web-innhold.
