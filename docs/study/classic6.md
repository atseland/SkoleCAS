# Funksjonsstudie: GeoGebra Classic 6 (desktop, macOS)

Status: clean room. Kun observert brukergrensesnitt (skjermbilder og tilgjengelighetstre) og offentlig kjent
funksjonssett. Ingen kode, bundles, ressurser, ikoner eller strenger fra appen er lest eller kopiert.
Punkter merket **(fra offentlig kunnskap)** er ikke observert i denne økta.

## 0. Hva som ble observert

- Appen startet og viste startbildet: tom algebrapanel, grafikkvisning med akser og rutenett, verktøylinje
  øverst, matematisk tastatur nederst, og en app-velger (hovedmeny) lagt over grafikken.
- Verktøylinjen har 11 verktøyknapper (gruppene, se seksjon 2). Angre/gjør om og søk ligger til høyre.
- Tilgjengelighetstreet (macOS) er svært tynt for selve innholdet: ca. 119 noder totalt, og skjermens innhold
  (algebra, grafikk, knapper i web-innholdet) gir ikke tekst eller roller. Meny-linjen eksponerer bare
  app-meny («GeoGebra Classic 6») og «Edit». Dette er en observert svakhet for skjermlesere (se seksjon 8).
- Vindusstørrelse ved oppstart: 1024 × 768 punkter. Cramped ved denne størrelsen.
- Utforskningen var begrenset: å klikke med koordinater ga ikke pålitelige treff, og den offisielle
  skjermstyringen (`runtime-ui-walkthrough-record`) fant ikke elementene fordi de mangler navn i tilgjengelig­hets-
  treet. Menyer, verktøy-dialoger, egenskapsdialog, eksport og eksamensmodus er derfor **(fra offentlig kunnskap)**.
- Appen ble avsluttet etter utforskningen.

## 1. Visninger (perspektiver) og kombinasjon

Observert app-velger med disse oppføringene (teksten er beskrevet i egne ord):
- Grafikk (plott av funksjoner, punkter, kurver)
- Geometri (konstruksjon med passer og linjal, kun 2D)
- 3D-grafikk
- CAS (symbolsk regning, rader)
- Regneark (celler og formler)
- Sannsynlighet (fordelinger og sannsynlighetsberegning)
- Det er mulig at listen fortsetter under panelet, siden det er skjult av tastaturet. **(usikker)**

Kombinasjon **(fra offentlig kunnskap)**:
- Et «perspektiv» er et oppsett av flere paneler samtidig: typisk Algebra + Grafikk, eller Algebra + Grafikk +
  Regneark, eller CAS + Grafikk. Paneler kan dras og dokkes, og størrelsen justeres med skillelinjer.
- Grafikk 2 er en ekstra 2D-visning ved siden av hovedgrafikken, med egne akser og zoom.
- Objekter lagt inn i én visning vises i alle relevante visninger (algebra ↔ grafikk ↔ regneark). Det er
  dette som gjør appen til en «sammenkoblet» arbeidsflate.

## 2. Verktøylinje (observert ikonrekke + verktøygrupper)

Ikonene som er observert, fra venstre (en gruppe per ikon; under hver gruppe ligger flere verktøy):

1. **Flytt** (pil) — velge, flytte og markere objekter. Hold/klikk på liten pil for flere valg.
2. **Punkt** (A-ikon med punkt) — nytt punkt, punkt på objekt, skjæringspunkt, midtpunkt **(fra offentlig kunnskap)**.
3. **Linje** (linje gjennom to punkter) — rett linje, stråle, linjestykke, vektor, tilsvarende linjer **(fra offentlig kunnskap)**.
4. **Vinkelrett / parallell / tangent** (ikon med to kryssende linjer) — vinkelrett linje, parallell linje, tangent,
   median, aksedeling **(fra offentlig kunnskap)**.
5. **Mangekant** (trekant med hjørnepunkter) — polygon, regulær mangekant **(fra offentlig kunnskap)**.
6. **Sirkel** (sirkel med sentrum) — sirkel med sentrum og radius, sirkel gjennom tre punkter **(fra offentlig kunnskap)**.
7. **Kjeglesnitt** (sirkel/ellipse med hjørnepunkter) — ellipse, hyperbel, parabel **(fra offentlig kunnskap)**.
8. **Vinkel / mål** (vinkel med punkter) — vinkel, avstand, areal, vinkelmåling **(fra offentlig kunnskap)**.
9. **Speiling** (linje med speilede punkter) — speiling om punkt, linje eller sirkel; rotasjon; translasjon **(fra offentlig kunnskap)**.
10. **Glidebryter** (`a = 2`) — lager en glider for en tallverdi; brukes til animasjon og dynamiske parametre.
11. **Flytt grafikkfelt** (fire piler) — panorere og zoome grafikken uten å endre objekter.

Til høyre i verktøylinjen: **Angre**, **Gjør om**, **Søk** (forstørrelsesglass), og **hovedmeny** (tre streker).
I grafikkvisningens øvre høyre hjørne ligger en liten stil-/visningsknapp. **(sannsynlig)**

Mønster i verktøylinjen (fra offentlig kunnskap): hvert ikon er en gruppe. Et lite hjørnesymbol eller
hold-inn viser flere verktøy. Når et verktøy er valgt, vises en hjelpelinje med hva som må velges neste.

## 3. Inntastingsfelt og kommandoer

### Observert
- Algebrapanelet har en «+»-knapp for ny rad og en inntastingslinje med plassholdertekst (observert).
- Matematisk tastatur kan åpnes/lukkes med en X i høyre hjørne. Faner (observert): 123 (tall/operatorer),
  f(x) (funksjoner og variabler), ABC (bokstaver), #&¬ (symboler og logikk). Tastene inkluderer x, y, z, π, e,
  kvadratrot, eksponent og indeks, brøk, <, >, parenteser, absoluttverdi, komma, tallrad, pilkey, sletting og Enter.

### Kommandokategorier (fra offentlig kunnskap)
Inntasting av f.eks. `f(x) = x^2 - 4` oppretter objekt; kommandoer skrives med parentes og argumenter.

- **Algebra og løsning**: `Løs` / `Solve` (likninger), `Faktoriser` / `Factor`, `Utvid` / `Expand`,
  `Forenkle` / `Simplify`.
- **Analyse**: `Derivert` / `Derivative`, `Integral` (ubestemt og bestemt), `Grense` / `Limit`, `Nullpunkt` / `Root`,
  `Ekstremalpunkt` / `Extremum`, `Vendepunkt`.
- **Geometri**: `Skjæring` / `Intersect`, `Sirkel`, `Mangekant`, `Midtpunkt`, `Vinkel`, `Avstand`, `Areal`,
  `Speil` / `Reflect`, `Roter` / `Rotate`, `Translater` / `Translate`.
- **Regresjon**: lineær, polynom, eksponentiell, logaritmisk, potens (f.eks. `FitLinje`, `FitPoly`, `FitExp`).
- **Følger og summer**: `Følge` / `Sequence`, `Sum`, `Produkt` / `Product`.
- **Statistikk**: gjennomsnitt, median, standardavvik, kvartiler, histogram, boksplott.
- **Sannsynlighet**: `Normal`, `Binomisk` / `Binomial`, `Poisson`, `t-fordeling` og tilhørende sannsynlighet,
  kumulativ og invers verdi (f.eks. `Sannsynlighet`, `Kvantil`).
- **Lister og logikk**: `Liste`, `Hvis` / `If` (betinget verdi), `Sekvens` / `Zip`, `Filter`.
- **Visning**: `Vis` / `ShowLabel`, `Skjul`, `Farge`, `Tekst`, `Vinduoppsett` / `ZoomIn`, `ZoomUt`.

Hjelp: kommandohjelp åpnes fra inntastingsfeltet ved å skrive kommandonavn og trykke hjelpeikonet, eller via
online dokumentasjon. **(fra offentlig kunnskap)**

## 4. CAS-visning

### Observert
- CAS-visningen finnes som app i velgeren. Ikke åpnet i denne økta.

### Fra offentlig kunnskap
- Hver rad er en egen beregning med inndata og resultat. Rader kan bli nummerert og refereres til med
  `$1`, `$2` osv. (samme referansemønster i flere rader), og resultat kan substitueres inn i senere rader.
- **Eksakt vs numerisk**: standard er symbolsk (brøk, rot, π). Knapp eller innstilling gir desimal.
  Innstilling for avrunding (desimaler eller signifikante siffer) påvirker begge.
- **Substitusjon**: `Sett inn` / `Substitute` erstatter variabler; eksempel: en uttrykksrad substitueres med verdi
  fra en tidligere rad.
- Grafikk og CAS kan deles: funksjoner definert i CAS kan tegnes i Grafikk.

## 5. Regneark, Sannsynlighet og 3D

### Regneark (fra offentlig kunnskap)
- Celler adresseres som A1, B2 osv. Formler starter med `=`. Relativ og absolutt referanse (`$A$1`).
- Dra for å kopiere formler, eller fyll ned/bort. Kolonner kan defineres som objekter og plottes.
- Valgte celler kan brukes som lister i grafikk- og statistikkommandoer.

### Sannsynlighetskalkulator (fra offentlig kunnskap)
- Eget panel med fordelinger (normal, binomial, poisson m.fl.), skyveknapper for parametre og grafisk fremstilling
  av sannsynlighetsområdet, med tallverdier direkte.

### 3D-grafikk (fra offentlig kunnskap)
- Flytt kamera med museknapp/trackpad, zoom med hjul/klyp.
- Flater og romlige kurver; egne verktøy for plan, kule, kjegle.
- Synkronisert med 2D: objekter kan vises i begge visninger.

## 6. Egenskaper, lag, synlighet, glidere og animasjon (fra offentlig kunnskap)

- **Egenskapsdialog** (høyreklikk → Egenskaper): faner som Grunnleggende, Farge, Stil, Algebra, Avansert og Betingelser.
- **Stil**: linjetykkelse, linjetype, punktform, punktstørrelse, transparens for fylling, etikett-visning.
- **Lag** (layers): objekter kan plasseres på nivåer 0–9 for å styre rekkefølge.
- **Betingelse for synlighet**: et logisk uttrykk (f.eks. `a > 0`) styrer når et objekt vises.
- **Glidere**: nummerverdi med minimum, maksimum og steg. Animasjon kan spille av glideren i sløyfe eller
  én gang, med justerbar hastighet. Glidere er grunnen til at mange undervisningsark er «dynamiske».
- **Dynamisk farge**: farge styrt av tall eller betingelse.

## 7. Fil, eksport, innstillinger og eksamensmodus (fra offentlig kunnskap)

- **Fil**: ny, åpne, lagre (eget format `.ggb`), lagre som, nylige filer, eksport.
- **Eksport**: bilde (PNG, SVG, PDF), kopiere grafikk til utklippstavle, lagre GeoGebra-dokument, dele via lenke.
- **Innstillinger**: språk, avrunding (desimaler / signifikante siffer), vinkelenhet (grader/radianer),
  stil for algebrabeskrivelse (verdi, definisjon, begge), etikettvisning, tastatursnarveier, skrifttype.
- **Eksamensmodus** (Classic 6): låser appen til en eksamensinnstilling, skjuler eller begrenser deling og
  nettlenker, og lar læreren slå av/på innstillinger for å hindre fusk. Detaljer varierer per skolevalg.

## 8. Styrker og svakheter i UX

### Styrker (behold)
- Sammenkoblede visninger: én definisjon vises samtidig i algebra, grafikk og regneark. Veldig lærerikt.
- Dra-og-slipp-paneler: brukeren bygger eget oppsett for oppgaven.
- Glidere og animasjon: gjør sammenhenger synlige (parameter → grafikk) med svært lite oppsett.
- Inntastingsfelt med kommandoer: rask for erfarne brukere; alle operasjoner kan skrives som tekst.
- Verktøylinjen har tydelige ikoner for geometri og gir hjelpelinje med neste steg.
- Flerspråklig, velkjent, stor delt bibliotek av ressurser.

### Svakheter (forbedre)
- **Tilgjengelighet**: i observasjonen var web-innholdet nesten usynlig for macOS tilgjengelighetstre (ca. 119
  noder, ingen tekst i innholdet). Skjermlesere kan ikke lese algebra eller verktøy. SkoleCAS må gi roller,
  etiketter og tastaturnavigasjon til alt, ikke bare menyene.
- **Tett skjerm**: ved 1024×768 er algebra, grafikk, tastatur og app-velger samtidig trangt; app-velgeren
  dekker grafikken ved oppstart.
- **Skjulte verktøy**: gruppene må «holdes inne» for å finne verktøy. Nybegynnere finner det vanskelig.
- **Mange inngangsdører**: hovedmeny, verktøylinje, kommandolinje, og tastatur gjør samme ting på ulike måter.
- **Tastatur-overlay** tar mye plass i bunnen og skjuler innhold; bør kunne skjules og huskes.
- **Terminologi**: kommandonavn blander norsk og engelsk; kan forvirre elever. SkoleCAS bør ha norske navn med engelske aliaser.
- **Dokumentasjon** er omfattende, men ligger online; elever uten nett får mindre hjelp.

## 9. Prioritering for SkoleCAS

### Må ha
- Sammenkoblede visninger (algebra ↔ grafikk ↔ CAS/regneark) med samme objektmodell.
- Inntastingsfelt med kommandoer og norske navn + engelske aliaser.
- Verktøylinje med geometriverktøy og hjelpelinje; synlige ikoner, ingen skjulte gjemmesteder for nybegynnere.
- CAS-rader med eksakt/numerisk valg, referanser til forrige rad og substitusjon.
- Glidere med animasjon og synlighetsbetingelser.
- Tilgjengelighet fra start: roller, etiketter og tastaturnavigasjon for alt innhold (bør testes mot macOS
  tilgjengelighetstre og VoiceOver).
- Eksport til PNG/SVG og lagring i eget format.
- Eksamensmodus (låst og begrenset deling).

### Bør ha
- Regneark med formelreferanser og dra-for-å-kopiere.
- Sannsynlighetspanel med fordelingsvisning.
- Egenskapsdialog med faner (grunnleggende, farge, stil, algebra, betingelser).
- Lag (nivåer) for å styre rekkefølge.
- Perspektiver som kan lagres og byttes (f.eks. «oppgave 1» og «oppgave 2»).
- Innstillinger for avrunding, vinkelenhet og språk.

### Kan ha
- 3D-visning med kamera og flater.
- Grafikk 2 (ekstra 2D-visning).
- Dynamisk farge og tekstlige forklaringer i grafikk.
- Regresjon og statistikk-panel med boksplott.
- Delingslenker.

## 10. Kilder og begrensninger

- Observert: skjermbilde av startbildet (`.study/raw/home.png`), tilgjengelighetstre (`.study/raw/full.json`),
  og to forsøk med klikk som ikke traff riktig element (`.study/raw/menu1.png`, `menu2.png`, `cas1.png`).
- Ikke observert: innholdet i hovedmeny, egenskapsdialog, eksport, eksamensmodus, CAS-rader, regneark, 3D,
  sannsynlighetspanel. Alt slikt er merket «(fra offentlig kunnskap)».
- Ingen kode, bundle, ikon eller streng fra appen er lest eller kopiert. Navn på verktøy er omskrevet i egne ord.
