# Oppgaver og besvarelse

Status: bestemt, fase 1–4 flettet inn i main (2026-12-10). Skissen av hele grensesnittet (godtatt av
brukeren) er fjernet 2026-12-11, fordi toppfeltet i den fortsatt viste Graf og Geometri. Den ligger i
git-historien: `git show f060d70d:docs/design/besvarelse/hele-ui.html`. Appen og
[designsystemet](design/system/README.md) er nå fasit. Eldre skisse:
[design/besvarelse/skisse.html](design/besvarelse/skisse.html).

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
- I norsk er skriving selve faget, med oppbygging og rettskriving
  ([NOR01-08](https://www.udir.no/lk20/nor01-08/om-faget/grunnleggende-ferdigheter?lang=nob)). Likevel
  får elevene stavekontroll på eksamen; for grunnskolen gjelder det også i sikker nettleser fra
  våren 2027 (nyhet fra Statsforvalteren i Agder, oktober 2026, lenke ikke lagret).
  Grensen på eksamen går ved KI som lager innhold i svaret.
- Følger: automatisk oppsett er greit; svarteksten er elevens egen (ingen forslag, ingen KI, Q7);
  besvarelsen viser det CAS faktisk gjorde, og loggen kan legges ved (Q8).
- Ikke lest: vurderingskriteriene i eksamensveiledningen og hjelpemiddelmodellen for matematikk i
  2027. Den siste avgjør om SkoleCAS er tillatt på eksamen, og er den største risikoen.

## Agentens forslag P1–P6 (2026-12-10)
Bygger på en kartlegging av koden (lest, ikke kjørt). P1–P4 er godtatt av brukeren 2026-12-10
(P3 etter skissen `design/besvarelse/p3-merker.html`); P5 og P6 er ikke vedtatt.
- **Python-fanene fjernes (brukerens idé, agentens forslag godtatt 2026-12-10).** Hver oppgave har
  én Python-fil. Fanene var laget for en frittstående Python-app. Å importere en `.py`-fil
  erstatter innholdet i oppgavens fil. Flere egne moduler som importerer hverandre, og datafiler ved
  siden av programmet, forsvinner.
- **P1 Én `Session` per oppgave (godtatt).** `Host` får en liste med `Session` og hvilken som er aktiv. Hver
  oppgave er det et dokument er i dag: 2D og 3D med CAS-logg og angrehistorikk, regneark, Python,
  sannsynlighet og dynamikk, og egne navn. Angrehistorikken ligger i `Construction` per flate, så
  bytte med `load_document` ville mistet den; en liste beholder alt. Felles for alle oppgaver blir
  det `Host` har i dag (kalkulatorhistorikk, appvalg, verktøybibliotek, perspektiver) og toppteksten.
  `customTools` og `layout` følger oppgaven i første omgang, fordi de ligger i dokumentet i dag.
- **P2 Filformat 3.0 (godtatt).** `document.json` får topptekst og en liste med oppgaver. Ny major
  gjør at et eldre bygg avviser filen med beskjed (`NewerVersion`). Brukeren: ingen gamle filer
  finnes, og bakoverkompatibilitet er ikke viktig. Derfor ingen migrering: en 2.x-fil avvises som
  for gammel (`file.formatTooOld`), og testfilen `auto_sliders.skcas` skrives på nytt.
- **P3 Merket er en rad med bare `b)`.** Den tolkes ikke som uttrykk (i dag gir den feilen
  `parse.unmatched`) og lagres som vanlig inndata, så merket trenger ikke noe nytt felt. Rader før
  første merke står øverst uten bokstav. Samme bokstav i 2D og 3D er samme deloppgave: 2D-radene
  først, så 3D-radene merket «3D» (K12). Samme bokstav to ganger i samme logg gir en melding på
  den andre raden, og radene samles under deloppgaven i rekkefølge.
- **P4 Svarteksten hører til bokstaven, ikke til en rad.** Lagres per oppgave som `answers` (bokstav
  til tekst). Den slettes aldri av seg selv: forsvinner merket, vises teksten som «Svar uten
  deloppgave (b)» til eleven sletter den. Å miste elevens tekst på eksamen er den verste feilen her.
  Godtatt av brukeren som vern mot feilklikk: angre hjelper bare rett etterpå, mens et slettet
  merke ofte oppdages etter mer arbeid, og da tar angre det arbeidet med seg.
- **P5 Lagring av elevens valg (A3; orkestratorens forslag, ikke vedtatt av brukeren; bygget i
  fase 3).** ●/○ blir et felt på CAS-raden: tomt betyr automatisk (feil
  er ute, resten inne), ellers elevens valg. Utsnittet per deloppgave lagres per oppgave (bokstav
  til utsnitt); tomt betyr tilpasset objektene.
- **P6 <kbd>Alt</kbd>+<kbd>D</kbd> (K13)** matches på `event.code` (`KeyD`), siden ⌥D gir `∂` som
  `event.key` på Mac. Ingen endring fra det du valgte.

## Grensesnittet (agentens forslag U1–U6, godtatt av brukeren 2026-12-10)
- **U1** Oppgavefanene ligger i en egen rad under toppfeltet. Arbeidsområdene (CAS, Python …) bytter
  innenfor oppgaven som er valgt.
- **U2** «Besvarelse» i toppfeltet åpner besvarelsen som panel til høyre, i alle arbeidsområder.
- **U3** «Arbeid / Forhåndsvis PDF» og «Eksporter PDF …» (hovedhandlingen) ligger på faneraden.
- **U4** Kandidatnummer, fag og dato (K11) fylles inn i forhåndsvisningen.
- **U5** «Ny deloppgave d)» med hurtigtasten står over inntastingsfeltet i CAS.
- **U6** «Juster» på hver figur åpner flytting og zoom av utsnittet (A3).

## Faser (forslag)
Fase 1–4 rører de samme filene (`host.rs`, `session/`, `model.rs`, `file.rs`, `cas_rows.rs`, `dto.rs`)
og tas etter hverandre med én implementer. Bare fase 0 kan gå samtidig. Hver fase: kontrakten skrives
på nytt der DTO-ene endres, de berørte e2e-filene kjøres, Codex-review før fletting, og «ferdig» er
sjekket i den ekte appen.
- **Fase 0: PDF-sjekk.** Én side med en CAS-rad i matteskrift, én SVG-figur og æøå, lagret som PDF
  uten utskriftsdialogen, på macOS og Windows (hermes-VM-en). Hva Tauri 2.13 og webviewene tilbyr
  (eller PDF laget i Rust) slås opp i dokumentasjonen, ikke fra hukommelsen. Ferdig når filen ser
  riktig ut på begge. Avgjør hvordan fase 4 bygges.
- **Fase 1: Oppgavefaner (P1, P2, Python-fanene ut).** Ferdig når to oppgaver i appen har hver sin `f`, sitt regneark,
  sin Python og sin angrehistorikk; lagre og åpne gir det samme tilbake; sikkerhetskopien tar med
  alle oppgavene.
- **Fase 2: Merker (P3, P6).** `b)` vises som overskrift i CAS-loggen, <kbd>Alt</kbd>+<kbd>D</kbd> setter
  inn neste, og dobbelt merke gir melding. Bygget 2026-12-10 (grenen `t3/cas-subtask-markers`): regelen for merket,
  grupperingen og neste bokstav står i `skolecas-api/src/subtasks.rs`; `Session::subtasks` gir
  grupperingen til fase 3 (også i `ui_snapshot` som `subtasks`). Agentens valg: merket teller som
  rad i nummereringen (som i skissene, så `$n` er uendret); neste bokstav er den etter den høyeste
  som er brukt i 2D og 3D (som `p3-merker.html`; den fjernede helskissen teller bokstavene, som gir en bokstav
  to ganger etter `a), c)`), og etter `z)` vises ikke knappen; store bokstaver (`B)`) godtas og
  leses som små; en rad som skrives om til et merke, gir slipp på objektet sitt. Etter review
  (agentens forslag, ikke vedtatt av brukeren): bygger andre objekter på det, står det skjult, og
  merket holder på det, så raden tar det igjen når den skrives tilbake til samme navn; motoren
  velger bokstav og rad for nytt merke (`cas_add_subtask`), og Alt+D etter `z)` gir en melding.
- **Fase 3: Besvarelsespanelet (K3–K5, K8–K10, K12, A3, P4, P5).** Nytt panel ved siden av CAS.
  Rader per deloppgave, ●/○, svarfelt, «Mangler svar» og prikk på fanen. Figuren per deloppgave
  bruker avhengighetene i geometrimotoren (`lineage`, i dag `pub(crate)`) og `export_svg` med
  utsnitt; eleven kan flytte og zoome utsnittet.
  Bygget 2026-12-10 på grenen `t3/besvarelsespanel-b9-fase3` (filformat 3.1: `answers`, `figures`
  per oppgave og `included` per CAS-rad; se ARCHITECTURE.md «Besvarelsen»). Agentens valg, ikke
  vedtatt av brukeren:
  - Svaret er nøklet på bokstaven (P4 bokstavelig). Flyttes merket, følger svaret med; får merket
    ny bokstav (b → c), blir b-svaret «Svar uten deloppgave (b)» og c står uten svar. Et svar med
    bare mellomrom regnes som manglende. «Slett» på et svar uten merke kan angres fra beskjeden.
  - Rader uten bokstav står først uten overskrift og uten svarfelt (oppdraget; skissen har
    overskriften «Før første deloppgave»). De får figur som de andre.
  - ●/○: et klikk som gir det regelen ville gitt, lagrer «ingen valg», så regelen gjelder igjen.
    Valget står når raden skrives om, og når raden flyttes til 3D. Det angres på radens flate: et
    valg på en 3D-rad angres i 3D, også når panelet står i 2D (orkestratorens valg etter review,
    som angre per flate ellers i appen).
  - Figuren tar bare med 2D-rader som er med (●), og objekter som vises i grafikken og kan tegnes
    (ikke tall og glidere). 3D-rader får ingen figur: det finnes ingen SVG-vei for 3D.
  - Det tilpassede utsnittet rammer inn punktene, endene og hjørnene til objektene, ellipser og
    buer helt, med 15 % luft (minst 4 enheter). Et lagret utsnitt som ikke kan tegnes, gir det
    tilpassede. Grafer og linjer har ingen ende, så en deloppgave med bare dem får utsnittet
    fra grafikken, og en graf med nullpunkter kan få bunnpunktet utenfor; «Juster» retter det.
  - «Juster» er en dialog med figuren forstørret: dra, rull, piltaster, −/+, «Tilpass», «Avbryt»
    og «Ferdig». «Tilpass» lagrer «ingen valg».
  - Om panelet er åpent, huskes i nettleseren (`choices.ts`), ikke i dokumentet.
  - Prikken på fanen har teksten «Mangler svar: …» som beskrivelse, så fanens navn er uendret.
  - Etter review: en fil med et svar under noe annet enn en bokstav a–z, eller et svar over
    grensen, avvises ved åpning med melding (teksten kuttes eller kastes ikke). Et utsnitt under
    en ugyldig nøkkel droppes. Svarfeltet tar ikke imot tekst mens et bytte av oppgave eller
    dokument pågår. «Angre» etter «Slett» trekkes når noe nytt er skrevet for bokstaven.
- **Fase 4: PDF (K6, K7, K11).** Forhåndsvisning, eksport, topptekst og CAS-loggen som valgfritt
  vedlegg. Eksporten ligger i skallet (`src-tauri`), ikke i `files.rs` (se fase 0).
  Bygget 2026-12-10 på grenen `t3/besvarelse-pdf-eksport` (filformat 3.2: `header` og
  `cas_log_attached` i dokumentet; se ARCHITECTURE.md «Besvarelsen»). Agentens valg, ikke vedtatt
  av brukeren:
  - Utskriften (`src-tauri/src/pdf.rs`) ligger i skallet, men `export_pdf` er en rad i tabellen i
    `skolecas-api/src/files.rs` (skriver, som «Lagre»): dialogen, eksamensreglene
    (`FileCommand::begin`, dialogen logges gjennom `Watched`) og skrivingen
    (`appdata::write`) er de samme som for andre filer. I eksamensmodus er eksporten tillatt som
    lagring; utskriftspanelet vises aldri. Motoren sjekker at revisjonen er den grensesnittet la ut
    sidene for, før og etter utskriften (`delivery.outdated`).
  - Grensesnittet deler selv i A4-sider (`components/DeliveryPages.tsx`), ikke `@page`-marger:
    toppteksten står i hver side, og forhåndsvisningen er de samme sidene som skrives ut. Rader
    deles mellom sider (figuren står på den første), lange svar deles på ord, en overskrift
    flyttes med det som følger, og det som ikke får plass, krympes (aldri klippes).
  - Toppteksten: «Kandidat 1234 · Fag» til venstre, «dato · side n» til høyre, på alle sider også
    vedlegget; tomme felt hoppes over. Maks 100 tegn per felt (`file.headerTooLong`).
  - Svar uten deloppgave tas med og merkes (oppdraget, ikke skissen). Rader før første merke står
    uten overskrift. Figuren er 264×208 px.
  - Forhåndsvisningen dekker arbeidsområdet (som skjules med `visibility`, så det beholder
    tilstanden); valget «Arbeid / Forhåndsvis PDF» står i oppgaveraden.
  - Kopien som skrives ut, legges inn mens eksporten pågår (`height: 0` på skjermen). Den første
    eksporten i en økt ga tomme sider i WKWebView og de neste innholdet; en enkel side som lå inne
    lenge før utskriften, ble riktig også første gang. Årsaken er ikke funnet (docs/gjenstar.md).
    Eksporten må ikke vente på `requestAnimationFrame`: den kommer ikke når webviewen er skjult.
  - «Skriv ut …» viser også merket som overskrift, med nummeret beholdt.
- Etter Codex-review (rettingsrunde 1, 2026-12-10; orkestratorens triage, agentens løsninger):
  - Motoren sjekker PDF-en før den skrives (`files.rs` `check_pdf`, med `lopdf`): like mange sider
    som grensesnittet la ut, og minst én skrift på hver side. Feiler sjekken, skrives den ut én
    gang til; feiler den igjen, skrives ingen fil (`export.pdfIncomplete`). Dette erstatter
    oppvarmingen i skallet, så den blanke første utskriften fanges av samme sjekk.
  - Eksporten skriver bare til `.pdf` (endelsen legges til når den mangler, andre avvises) og aldri
    over det åpne dokumentet (stiene sammenlignes etter `canonicalize`).
  - Utskriftsjobben (`pdf.rs` `Job`) eier en egen midlertidig fil og svaret til den er ferdig eller
    feilet; går ventetiden (120 s) ut, svarer eksporten med feil, mens jobben rydder selv når
    webviewen svarer. En ny eksport avvises mens en jobb pågår. Avsluttes appen midt i, ryddes
    den midlertidige fila ved neste eksport. macOS før 11 får `export.pdfOldSystem`.
  - `delivery_*` og `export_pdf` godtar alle oppgavene i dokumentet (også en slettet som kan
    angres), men ikke id-er fra et dokument som er byttet ut (`rpc.rs`).
  - Grensesnittet: animasjoner stoppes før eksporten; hurtigtastene for angre og verktøy virker
    ikke i forhåndsvisningen, og arbeidsflaten bak er `inert`; toppteksten tar ikke imot tekst
    mens dokumentet byttes. En rad som er for bred, legges under figuren og krympes så langt det
    trengs. Vedlegget og svarradene viser feilmeldinger og merknader (nye punkter) som i CAS.
    Figuren har navnet «Figur til a)».

## Fase 0: resultat (2026-12-10, agentens anbefaling, godtatt av brukeren samme dag)
Webviewens egen utskrift lager PDF uten dialog: på macOS `WKWebView.printOperationWithPrintInfo:`
med egen `NSPrintInfo` (A4, lagres rett til fil); på Windows `ICoreWebView2_7::PrintToPdf`. Begge
bruker utskrifts-CSS og deler i sider selv. Avgjørende: matten er MathML satt i STIX Two Math av
webviewen, og ingen Rust-vei (typst, krilla/svg2pdf) setter den likt med appen.
- Kjørt på macOS i den ekte appen: 2 A4-sider, sideskift med `break-before: page`, ingen bilder,
  alle skrifter innebygd, æøå og matte kan søkes i. (Rettet i fase 4: variablene i CAS-radene
  kan ikke hentes ut som tekst på macOS, se docs/gjenstar.md.)
- Kjørt på Windows 11 (WebView2, VM-en på hermes, GitHub-kjøring 48568200012): samme resultat, 2
  A4-sider, ingen bilder, alle skrifter innebygd, æøå kan søkes i. Figurteksten ble Segoe UI.
- For fase 4: alt må holde seg innenfor sidebredden (ellers krymper WebKit hele siden); besvarelsen
  trenger et eget utskriftsark (knapper og rullekanter må bort); figurteksten bruker `system-ui`
  (`svg.rs`) og blir ulik på macOS og Windows; macOS trenger en delegate for «ferdig/feilet»;
  Tauri bør låses til minor-versjon når `with_webview` brukes.
- Grenen `t3/investigate-vector-pdf-export` (c17fbd92) er en sjekk og flettes ikke.

## Åpent
- Om regneark og Python skal kunne vises i besvarelsen.
- Hvilke filtyper eksamenssystemet (EPS) tar imot. Udirs liste for gruppeopplasting har pdf, docx og
  ggb; EPS er ikke sjekket.
