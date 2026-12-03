# UI/UX-gjennomgang av SkoleCAS (main, 12ff413)

Metode: hodeløs Chromium mot ekte `Session` via `ui/e2e/harness.mjs` og eksisterende `ui/dist`; vindu 1280×800, 1200×780, 1024×700, 800×600 og 720×480. Ingen filer i repoet er endret, og den ekte appen er ikke startet. Skript ligger i `/private/tmp/claude-501/-Users-mainframe-ATSeland-SkoleCAS/b069478a-1ec0-4d4d-9cd5-cd6bd4567026/scratchpad/review/uxwork/`.

`a11y.test.mjs` (axe m.m.) ble kjørt: 62 av 62 bestått.

Ikke prøvd: WebKit/WKWebView og VoiceOver, faktisk utskrift, kjøring av animasjonseksport, å fullføre et eget verktøy, og store dokumenter (så ventetidsindikatorer er ikke vurdert; ingen merkbare ventetider i oppgavene over).

Antall: kritisk 2, høy 6, middels 12, lav 5

## Funn

### UX-1 · kritisk · layout

**Hvor:** Alle del-apper · ui/src/components/Header.tsx, ui/src/styles.css (.topbar/.apps)

Toppmenyen brekker i vindusbredder ca. 722–1099 px. Ved 800 og 900 px overlapper alle app-navnene hverandre til uleselig tekst («GrafGeoBDtrCASSan»), og «Kalkulator» treffes ikke av et klikk midt på knappen ved 800 px. Ved 1000–1024 px klippes Geometri, Sannsynlighet og Kalkulator. Tauri tillater vinduer ned til 720 px. Ved 720 og 1100+ ser det riktig ut, så a11y-testene (640/320 px) fanger det ikke.

**Bevis:**
- skjermbilder/s800-graf.png
- skjermbilder/s800-sanns.png
- skjermbilder/s1024-graf.png
- skjermbilder/s720-min.png

**Tiltak (S):** Ikke la app-knappene krympe (flex-shrink: 0). Flytt app-velgeren til egen rad under ca. 1100 px (som ved 720), eller samle språk/tema/perspektiver i en meny. Legg inn e2e-sjekk for 800, 900 og 1024 px.

### UX-2 · kritisk · inkonsistens

**Hvor:** Graf, CAS, Kalkulator (inntasting) mot Sannsynlighet og Regneark

Desimalkomma, som er standard i norsk skole, avvises: «2,5*4» (Kalkulator), «2x+5,5=10» (CAS) og «f(x)=x^2,5» / «K(x)=100*1,03^x» (Graf) gir bare «Uventet «,».». Sannsynlighet (p = 0,3) og Regneark (2,1) godtar derimot komma, men viser punktum. Skjermlesermeldingene sier «0,98» mens skjermen viser «0.98». Det finnes ingen innstilling for desimaltegn.

**Bevis:**
- skjermbilder/kalk-komma.png
- skjermbilder/cas-komma.png
- skjermbilder/sanns-komma.png
- skjermbilder/regneark-data.png

**Tiltak (L):** Bestem én regel for hele appen. Anbefalt: godta komma mellom sifre der det er entydig (argumentskille med «, » eller «;»), eller i det minste gi en feilmelding som sier «Bruk punktum som desimaltegn: 2.5» med knapp for å rette. Tilby visning med desimalkomma i Innstillinger.

### UX-3 · høy · virker ikke

**Hvor:** Graf · algebrafeltet (Nullpunkt / forslagsknappene), ui/src/components/AlgebraRow.tsx

Nullpunktsøk er avgrenset uten at eleven får vite det. For f(x)=(x−20)(x−30) gir innskrevet «Nullpunkt(f)» bare A=(20, 0); x=30 utelates stille fordi søket går fra −20 til 20. Forslagsknappen «Nullpunkter» søker derimot bare i synlig utsnitt (objektet lagres med vindusgrensene) og lager ingenting for den samme funksjonen. Samme handling gir altså to ulike svar. Meldingen «Fant ingen nye punkter i utsnittet» sier ikke hva man skal gjøre.

**Bevis:**
- skjermbilder/graf-utenfor.png
- skjermbilder/nullpunkter-ingen.png
- skjermbilder/graf-punkter.png

**Tiltak (M):** Finn alle røtter eksakt for polynomer, uansett utsnitt. Ellers: bruk samme intervall for knapp og kommando, vis intervallet i resultatet, og si «Fant ingen nullpunkter mellom x=−6,8 og 6,8. Zoom ut eller skriv Nullpunkt(f, fra, til)».

### UX-4 · høy · tilbakemelding

**Hvor:** Geometri · ui/src/components/ToolsPanel.tsx

Veiledningen for valgt verktøy («Klikk to punkter eller et linjestykke», «Klikk hjørnene og avslutt på det første») ligger nederst i verktøylisten, med målt y ≈ 2098 px i et 800 px høyt vindu. Eleven ser den aldri. I grafikkfeltet står bare «Verktøy: Mangekant».

**Bevis:**
- skjermbilder/geo-verktoy-valgt.png
- skjermbilder/geo-trekant.png

**Tiltak (S):** Vis hjelpeteksten i grafikkfeltet sammen med verktøynavnet (eller fast festet nederst i panelet), med framdrift («2 punkter valgt») og en Avbryt-knapp. Vurder sammenleggbare verktøygrupper.

### UX-5 · høy · inkonsistens

**Hvor:** Kalkulator (ui/src/components/CalculatorPanel.tsx) mot Innstillinger → Regning

To uavhengige vinkelinnstillinger. Etter å ha valgt «Grader» i Kalkulator gir sin(30)=½ der, men «p = sin(30)» i Graf gir −0,988, og Innstillinger viser fortsatt «Standard (radianer i uttrykk)». Graf, CAS og 3D viser ingen indikator for vinkelenhet.

**Bevis:**
- skjermbilder/kalk-grader.png
- skjermbilder/kalk-innst-vinkel.png

**Tiltak (M):** Én vinkelenhet per dokument, vist og byttbar samme sted i alle del-apper (f.eks. merke «RAD/GRAD» ved inntastingen). Kalkulatorens bryter skal endre den samme.

### UX-6 · høy · flyt

**Hvor:** Kalkulator

Standardvisningen «Eksakt» gir svar elever ikke kan bruke: 1000·1.03^10 = 134391637934412192049/100000000000000000. I radianer gir sin(30) bare «= sin(30)» uten tallverdi.

**Bevis:**
- skjermbilder/kalk.png
- skjermbilder/kalk-desimal.png

**Tiltak (S):** Vis desimaltall under det eksakte svaret når de er ulike (≈ 1343,92), eller velg desimal som standard når inndata inneholder desimaltall.

### UX-7 · høy · tekst

**Hvor:** Regneark → Regresjon → «Kopier til grafikk» (ui/src/components/SheetStatsDialog.tsx), Algebra, Forklaring

Dialogen viser y = 1.99x + 0.05, men objektet blir f(x) = 1.9899999999999998x + 0.0500000000000016. Forklaringspanelet viser i tillegg en kjempebrøk (9949999999999999x/5000000000000000 + …). Algebraradene kuttes midt i uttrykket. Punktene blir hetende «liste1 = {(A1,B1), …}», og utsnittet tilpasses ikke dataene (bare 2 av 5 punkter synlige). Kopieringen gir ingen kvittering.

**Bevis:**
- skjermbilder/regresjon.png
- skjermbilder/regresjon-algebra.png
- skjermbilder/forklaring.png
- skjermbilder/regresjon-kopiert.png

**Tiltak (M):** Rund koeffisientene etter dokumentets avrunding i all visning (behold full presisjon internt), zoom til dataene, gi punktlisten et forståelig navn, bekreft med melding, og la lange rader brytes eller rulles.

### UX-8 · høy · tekst

**Hvor:** Alle inntastingsfelt når språket er nynorsk eller engelsk

Vanlige feilmeldinger er bokmål uansett språk: «Uttrykket er ikke fullført», «Forventet «)» …», «Uventet «,»», «Ukjent …», ««Midtpunkt» forventer …». I engelsk modus står også plassholderne i autoforslag og kommandohjelp på norsk (<Funksjon>, <Fra>, <Brøk>), eksemplene bruker norske kommandonavn, og «Toppunkt» står i den engelske listen. Motorfeil uten kode er en dokumentert mangel, men dette er de meldingene elever ser oftest. «Unknown function» for Foo er derimot oversatt.

**Bevis:**
- skjermbilder/en-forslag.png
- skjermbilder/en-hjelp.png

**Tiltak (M):** Gi parse- og typefeil feilkoder med parametre og oversett dem i i18n. Oversett plassholdere og eksempler i kommandoregisteret.

### UX-9 · middels · flyt

**Hvor:** CAS · ui/src/components/CasPanel.tsx:124

Ett trykk på Escape sletter hele det som er skrevet i en ny CAS-rad (testet med «x^2-2x-3=0» uten åpen forslagsliste). Det kan ikke angres. Escape brukes ellers til å lukke forslag og avbryte verktøy, så elever trykker den ofte.

**Bevis:**
- skjermbilder/cas-forslag.png

**Tiltak (S):** Ikke tøm en ny rad på Escape (bare tilbakestill redigering av eksisterende rad), eller krev to trykk og tilby angre.

### UX-10 · middels · flyt

**Hvor:** Kalkulator · «Tøm historikken»

Historikken (inkludert ans-verdiene) slettes umiddelbart uten bekreftelse, og knappen ligger tett på visningsvalgene. ⌘Z henter den ikke tilbake, og Kalkulator har ingen Angre-knapp.

**Bevis:**
- skjermbilder/kalk.png
- skjermbilder/kalk-tomt.png
- skjermbilder/kalk-tomt-angre.png

**Tiltak (S):** Vis «Historikken ble tømt – Angre», eller spør først.

### UX-11 · middels · tilbakemelding

**Hvor:** Algebra/Geometri · sletting

Å slette punkt A fra radmenyen fjerner stille sju objekter (A, trekanten, to sider, to midtnormaler og skjæringspunktet D). Ingen melding sier hva som forsvant. Angre virker.

**Bevis:**
- skjermbilder/geo-algebra.png
- skjermbilder/geo-slettet-A.png

**Tiltak (S):** Vis «Slettet A og 6 objekter som bygde på den – Angre».

### UX-12 · middels · inkonsistens

**Hvor:** Algebraradens meny → egenskapsdialogen (ui/src/components/SettingsProperties.tsx)

Menyvalget heter «Innstillinger», men åpner «Egenskaper for …». «Innstillinger …» i Arkiv er noe helt annet. Radmenyen mangler «Gi nytt navn». Tittelen viser rå syntaks («f(x) = 0.5*x^2 - 1.5*x»).

**Bevis:**
- skjermbilder/graf-egenskaper.png
- skjermbilder/innstillinger.png

**Tiltak (S):** Kall menyvalget «Egenskaper …», legg til «Gi nytt navn», og vis formelen satt i tittelen.

### UX-13 · middels · duplisering

**Hvor:** 3D · ui/src/components/SpaceView.tsx og ToolsPanel.tsx

3D har de samme ti verktøyene to steder: en ikonrad uten tekst over figuren og Verktøy-panelet til venstre. Geometri har bare panelet. Gruppene i 3D er også rare («Linje» og «Skjæringspunkt» under «Punkter»). Zoom/rotasjon har andre knapper enn 2D (ingen Hjem-ikon, men «Standard visning»).

**Bevis:**
- skjermbilder/3d-verktoy.png

**Tiltak (M):** Én verktøyflate, lik i Geometri og 3D. Rett gruppene og bruk samme plassering og ikoner for Hjem/zoom.

### UX-14 · middels · duplisering

**Hvor:** Topplinje, Arkiv, sidefelt

Samme funksjon flere steder: språk og tema i topplinjen og i Innstillinger (topplinjen virker straks, dialogen krever «Bruk»); «Lag nytt verktøy»/«Administrer verktøy» i Arkiv og nederst i Verktøy; «Substituer» som CAS-knapp og som verktøy; «Statistikk» og «Regresjonsanalyse» åpner samme dialog; «CAS» er både app og sidepanel; «Tabell» er både verditabell, punktliste og visning i Sannsynlighet; paneler slås av og på både i sidefeltet og under «Perspektiver».

**Bevis:**
- skjermbilder/innstillinger.png
- skjermbilder/arkivmeny.png
- skjermbilder/s1024-mange-paneler.png

**Tiltak (M):** Velg ett hovedsted per funksjon. Slå sammen de to statistikknappene, kall panelet «Verditabell», og forklar forskjellen mellom sidepanel og perspektiv.

### UX-15 · middels · flyt

**Hvor:** Arkiv-menyen · ui/src/components/FileMenu.tsx

Elleve valg i en flat liste uten skillelinjer eller hurtigtaster. Innstillinger, eksamensmodus og egne verktøy ligger mellom filkommandoene, «Eksporter animasjon» ligger langt fra «Eksporter», og nylige filer heter «Åpne «oppg1»» uten egen overskrift. Lagring gir ingen synlig kvittering utover at filnavnet øverst endres.

**Bevis:**
- skjermbilder/arkivmeny.png
- skjermbilder/arkiv-nylige.png
- skjermbilder/lagret.png

**Tiltak (S):** Del i grupper (Fil / Eksport og utskrift / Eksamen / Verktøy / Innstillinger), vis ⌘-snarveier, samle eksport, legg «Nylige» som egen gruppe, vis kort «Lagret».

### UX-16 · middels · layout

**Hvor:** Alle inntastingsfelt · ui/src/components/MathKeyboard.tsx, ui/src/keyboard.ts

Det matematiske tastaturet åpner seg av seg selv ved første fokus, også på en maskin med fysisk tastatur. Det tar ca. 225 px: ved 800×600 vises knapt to algebrarader, og ved flere paneler blir arbeidsflaten svært lav.

**Bevis:**
- skjermbilder/s800-graf.png
- skjermbilder/s1024-mange-paneler.png
- skjermbilder/graf-f.png

**Tiltak (S):** Åpne bare når brukeren ber om det (eller ved berøring), husk valget mellom økter, og lag en lavere variant for små vinduer.

### UX-17 · middels · virker ikke

**Hvor:** Regneark → Statistikk · ui/src/components/SheetStatsDialog.tsx

Med to kolonner (x og y) merket er «Én variabel» forhåndsvalgt med «Hele merkingen», slik at x- og y-verdier blandes (antall 10, gjennomsnitt 4,51 og histogram av begge). Det ser troverdig ut, men er meningsløst. «Regresjonsanalyse» er grå uten forklaring før to kolonner er merket.

**Bevis:**
- skjermbilder/statistikk.png
- skjermbilder/regneark-tomt.png

**Tiltak (S):** Velg Kolonne A som standard (eller vis kolonnene side om side) når merkingen har flere kolonner. Gi deaktivert knapp en forklaring («Merk to kolonner»).

### UX-18 · middels · tilbakemelding

**Hvor:** Meldinger i Graf/Geometri

Feil og beskjeder vises ulikt og blir hengende. «Fant ingen nye punkter i utsnittet» kommer som rosa feilbanner øverst som skyver hele appen ned og står til man lukker det, også etter at man har gjort andre ting. Inntastingsfeil vises inne i algebrapanelet og blir stående etter at feltet er tømt. Feilen gjentar inndata under meldingen uten forslag til retting.

**Bevis:**
- skjermbilder/nullpunkter-ingen.png
- skjermbilder/algebra-cas-kommandoer.png
- skjermbilder/graf-etter-feil.png

**Tiltak (S):** Nøytrale beskjeder som forsvinner av seg selv og ikke flytter innholdet; fjern inntastingsfeil når feltet endres; foreslå nærmeste kommando ved skrivefeil («Mente du Nullpunkt?»).

### UX-19 · middels · tekst

**Hvor:** CAS og algebrafeltets CAS-kommandoer

Resultater uten forklaring: Løs(x^2+1=0) gir bare «{}». Enter på «x^2=4» ekkoer likningen (man må trykke «Løs», som ikke står i hjelpeteksten nederst). «løs(x^2=4)» i algebrafeltet blir objektet «liste1 = løs(x² = 4)».

**Bevis:**
- skjermbilder/cas-flere.png
- skjermbilder/algebra-cas-kommandoer.png

**Tiltak (S):** Skriv «Ingen reelle løsninger» (med tips om KLøs), vis hint «Trykk Løs for å løse likningen» under en ekkoet likning, og navngi løsninger mer forståelig (L eller uten navn).

### UX-20 · middels · inkonsistens

**Hvor:** CAS mot Algebra

Funksjoner fra algebrafeltet kan brukes i CAS (Løs(f(x)=0) virker), men p(x):=x^2 definert i CAS dukker ikke opp i algebrafeltet; der står «Ingen objekter ennå». Koblingen går bare én vei med mindre man huker av «Vis i grafikk», og det forklares ikke.

**Bevis:**
- skjermbilder/cas-flere.png

**Tiltak (M):** Vis CAS-definisjoner i algebrafeltet, eller merk raden tydelig med «Bare i CAS – vis i grafikk».

### UX-21 · lav · layout

**Hvor:** Algebra, CAS, Graf

Plassholdere og innhold kuttes: «Uttrykk, f.eks. f(x) := x^2 eller $», «Skriv inn, f.eks. f(x…», og lange algebrarader klippes uten tegn på at det er mer. Forslagsknappene under en funksjon tar tre–fire linjer ved smalt panel.

**Bevis:**
- skjermbilder/cas-tom.png
- skjermbilder/s800-graf.png
- skjermbilder/regresjon-algebra.png

**Tiltak (S):** Kortere plassholdere, linjebryting/rulling i rader, kompakte forslag.

### UX-22 · lav · tilbakemelding

**Hvor:** Tabell · ui/src/components/TablePanel.tsx

Uten funksjoner vises «Skriv inn en funksjon i algebrafeltet først», men under står Start/Slutt/Steg og en tabell med bare x-verdier. Algebrafeltet er samtidig skjult fordi Tabell erstatter det.

**Bevis:**
- skjermbilder/tabell-tom.png

**Tiltak (S):** Ren tomtilstand med eget felt eller knapp «Gå til Algebra».

### UX-23 · lav · tilbakemelding

**Hvor:** Graf · inntasting

«h(x)=1/0» godtas uten graf og uten forklaring (Kalkulator gir feilmelding for 1/0). Å skrive en ny f(x)=… overskriver den gamle uten beskjed (Angre virker).

**Bevis:**
- skjermbilder/graf-etter-feil.png
- skjermbilder/kalk-delnull.png

**Tiltak (S):** Merk objekter uten definerte verdier («ikke definert»), og meld «f ble endret».

### UX-24 · lav · tekst

**Hvor:** Innstillinger, forslag, Sannsynlighet

«Standard (radianer i uttrykk)» med forklaringen «regner trigonometri i radianer og viser vinkler i grader» er vanskelig å forstå. «Ekstremalpunkter» gir punkter A, B, C uten å si topp- eller bunnpunkt. Fordelingslisten har «Eksponential» og «Uniform» (vanligere: «Eksponentialfordeling», «Uniform fordeling»). Kommandohjelpen starter med Delbrøk, Determinant, e, i, inf og pi framfor det elever oftest trenger.

**Bevis:**
- skjermbilder/kalk-innst-vinkel.png
- skjermbilder/innst-regning.png
- skjermbilder/graf-punkter.png
- skjermbilder/nb-hjelp.png

**Tiltak (S):** Forenkle vinkelvalget, merk toppunkt/bunnpunkt i raden, juster navn, og legg «Mye brukt» øverst i hjelpen (konstanter for seg).

### UX-25 · lav · tilbakemelding

**Hvor:** Sannsynlighet · ui/src/components/ProbabilityDistribution.tsx

Ved ugyldig parameter (p=2) tømmes både graf og grensefelt; glideren står på en verdi som ikke betyr noe. Feilmeldingen er god, men står langt under feltet den gjelder.

**Bevis:**
- skjermbilder/sanns-feil-p.png

**Tiltak (S):** Behold forrige graf nedtonet, behold grensene, og plasser feilen ved feltet.

## Det som fungerer godt

- Hovedoppgavene lar seg løse: f(x)=x²−2x−3 med nullpunkter og bunnpunkt på to klikk, trekant med midtnormaler og skjæringspunkt, likning i CAS med «Løs», binomisk fordeling, lineær regresjon.
- Eksamensmodus har tydelig bekreftelse, spørsmål om ulagrede endringer, synlig banner og oppsummering.
- Lagre-spørsmål ved Ny; Angre dekker sletting i algebra og CAS. Mørkt tema ser ryddig ut, og tabulatorrekkefølgen er logisk med hopplenke.

## Topp 5

1. UX-1: Reparer toppmenyen i vinduer mellom 722 og 1099 px.
2. UX-2: Én regel for desimalkomma, med forståelig hjelp.
3. UX-3: Nullpunkt må ikke utelate svar stille, og knapp og kommando må gi det samme.
4. UX-4: Gjør verktøyveiledningen synlig i grafikkfeltet.
5. UX-5: Én felles vinkelenhet, synlig i alle del-apper.

## Helhetsvurdering

SkoleCAS har bred funksjonalitet, et rolig og konsekvent visuelt uttrykk og et godt grunnlag for universell utforming. Svakhetene ligger i overgangene mellom del-appene: tall og vinkler tolkes ulikt, samme funksjon finnes flere steder, og tilbakemeldinger havner på ulike steder eller utenfor skjermen. For elever veier desimalkomma, toppmenyen på små skjermer, stille ufullstendige svar og rå flyttall tyngst. De fleste tiltakene er små (S/M).
