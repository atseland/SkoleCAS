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

## Bestemt av brukeren (2026-12-10, runde 2)
Agentens forslag K8–K13 og A3, godkjent samlet av brukeren.
- **Merket (K2, K13).** `b)` alene på en rad starter deloppgave b, og alt til neste merke hører
  til den. <kbd>Alt</kbd>+<kbd>D</kbd> setter inn neste merke.
- **Svarteksten hører til merket (`b)`), ikke til en rad.** Da trengs ingen fast id per CAS-rad.
- **Figuren viser objektene radene i deloppgaven lager, og det de bygger på fra radene over.**
- **●/○ per rad (K8).** Tar en rad inn i eller ut av besvarelsen. Rader med feil er ute fra start.
- **«Mangler svar» (K9).** Oppgaven viser hvilke deloppgaver som mangler tekstsvar, og fanen får en
  prikk. I PDF-en står «(ikke besvart)».
- **To visninger (K10).** «Arbeid» viser CAS og besvarelsen side om side; «Forhåndsvis PDF» viser
  sidene slik de leveres.
- **Topptekst (K11).** Kandidatnummer, fag og dato på hver side.
- **Rader fra 3D (K12)** står under samme deloppgave, merket «3D».
- **Eleven justerer, automatikken foreslår (A3).** Eleven velger hvilke rader som er med (K8),
  utsnittet av figuren per deloppgave og om CAS-loggen er vedlegg (Q8). Automatikken lager
  utgangspunktet.

## Hvorfor dette er innenfor læreplanen (Udir, lest 2026-12-10)
- Digitale ferdigheter i matematikk er å bruke graftegner, regneark, CAS, dynamisk geometri og
  programmering «til å utforske og løse matematiske problemer»
  ([MAT09-02](https://www.udir.no/lk20/mat09-02/om-faget/grunnleggende-ferdigheter?lang=nob), gjelder
  fra 1.8.2026; R, MAT03-02, sier det samme). Oppsett av besvarelsen er ikke nevnt.
- Presentasjon hører til «Å kunne skrive»: «beskrive og forklare … ved hjelp av hensiktsmessige
  representasjoner», og kjerneelementet Representasjon og kommunikasjon. Elevens forklaring og valg
  av representasjon vurderes; derfor A3.
- Norsk tillater stavekontroll på eksamen, også i sikker nettleser fra 2027, selv om skriving er
  selve faget ([NOR01-08](https://www.udir.no/lk20/nor01-08/om-faget/grunnleggende-ferdigheter?lang=nob)).
  Grensen på eksamen går ved KI som lager innhold i svaret.
- Følger: automatisk oppsett er greit; svarteksten er elevens egen (ingen forslag, ingen KI, Q7);
  besvarelsen viser det CAS faktisk gjorde, og loggen kan legges ved (Q8).
- Ikke lest: vurderingskriteriene i eksamensveiledningen og hjelpemiddelmodellen for matematikk i
  2027. Den siste avgjør om SkoleCAS er tillatt på eksamen, og er den største risikoen.

## Åpent
- Hvordan PDF-en lages: utskrift fra webviewen eller i Rust. Avgjøres etter en sjekk av hva Tauri
  støtter på macOS og Windows, og hvilke skrifter vi kan bygge inn.
- Filformatet endres (oppgaver i dokumentet). Gamle filer åpnes som «Oppgave 1».
- Hvor eleven fyller inn kandidatnummer, fag og dato (K11).
- Hva skjer når samme merke står to ganger, eller et merke slettes og svaret står igjen.
- Om regneark og Python skal kunne vises i besvarelsen.
- Hvilke filtyper eksamenssystemet (EPS) tar imot. Udirs liste for gruppeopplasting har pdf, docx og
  ggb; EPS er ikke sjekket.
