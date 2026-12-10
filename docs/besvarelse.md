# Oppgaver og besvarelse

Status: bestemt, ikke bygget (2026-12-10). Skisse: [design/besvarelse/skisse.html](design/besvarelse/skisse.html).

## Målet
På eksamen har eleven mange oppgaver. I dag tar eleven skjermbilder fra GeoGebra, limer dem inn i
Word og skriver svaret per deloppgave under bildet («i rad 3 ser vi at …»). SkoleCAS skal la eleven
regne som før, se besvarelsen underveis, skrive det som mangler, og levere alt som én PDF. Brukerens
ord: eleven skal få det de trenger for å svare, ikke et system de må vedlikeholde.

## Bestemt av brukeren (2026-12-10)
- **Oppgaver som faner (Q1, O1).** Hver oppgave har sitt eget innhold: 2D- og 3D-flate med CAS-logg og
  objekter, og navnene er egne per oppgave (`f` i oppgave 3 er ikke `f` i oppgave 5).
- **Regneark og Python hører til hver oppgave (Q2).**
- **PDF først (Q3).** docx kan komme senere.
- **Deloppgaver markeres i CAS, og besvarelsen lages av seg selv.** Eleven markerer a), b), c) i
  CAS-loggen. Besvarelsen viser radene per deloppgave pent formatert, og eleven skriver tekstsvaret
  under hver deloppgave i besvarelsen. Ingen dra og slipp, og ingen celler å holde ved like.
- **Figuren tilpasses objektene i deloppgaven (Q6).**
- **Ingen ferdig svarsetning foreslås (Q7).** Svarfeltet er tomt til eleven skriver.
- **CAS-loggen som vedlegg i PDF-en er et valg (Q8).**

## Forslag fra agenten, ikke vedtatt
- Merket skrives som `b)` alene på en rad, eller med en hurtigtast. Alt etter merket til neste merke
  hører til deloppgaven.
- Svarteksten hører til merket (`b)`), ikke til en rad. Da trengs ingen fast id per CAS-rad.
- Figuren viser objektene radene i deloppgaven lager, og det de bygger på fra radene over.
- Rader med feil er tatt ut av besvarelsen fra start; øyet på en rad tar den ut eller inn.
- Rader i 3D-loggen under samme merke kommer under samme deloppgave.
- Besvarelsen vises i et panel ved siden av arbeidsflaten og i helside, slik PDF-en blir.

## Åpent
- Hvordan PDF-en lages: utskrift fra webviewen eller i Rust. Avgjøres etter en sjekk av hva Tauri
  støtter på macOS og Windows, og hvilke skrifter vi kan bygge inn.
- Filformatet endres (oppgaver i dokumentet). Gamle filer åpnes som «Oppgave 1».
- Hva skjer når samme merke står to ganger, eller et merke slettes og svaret står igjen.
- Om regneark og Python skal kunne vises i besvarelsen.
- Hvilke filtyper eksamenssystemet (EPS) tar imot. Udirs liste for gruppeopplasting har pdf, docx og
  ggb; EPS er ikke sjekket.
