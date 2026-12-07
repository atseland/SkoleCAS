# Gap-analyse: SkoleCAS mot Giac på skoleoppgaver (2026-12-06)

Spørsmålet: hvor mange oppgaver fra lærebøker og eksamener i 1T, R1, R2, S1 og S2 klarer CAS-radene i
SkoleCAS, sammenlignet med Giac og fasit? Svaret er tenkt som backlog for motoren.

## Kort svar

759 delspørsmål ble kjørt gjennom `cas_eval`. Dette er etter manuell gjennomgang av alle saker som ikke ble
regnet som like:

| Kurs | Saker | Riktig | Mangler i motoren | Herav bare desimalsvar |
|---|---|---|---|---|
| 1T | 133 | 132 | 1 | 0 |
| R1 | 134 | 118 | 16 | 1 |
| R2 | 190 | 145 | 45 | 10 |
| S1 | 142 | 137 | 5 | 5 |
| S2 | 160 | 146 | 14 | 3 |
| Sum | 759 | 678 (89 %) | 81 (11 %) | 19 |

- 1T er i praksis dekket. R2 har de fleste hullene, mest vektorer og eksakte integraler.
- Tre saker ga et stille feil svar (`{}` uten feilmelding). Det er det alvorligste funnet, se G1.
- I 17 saker var SkoleCAS og Giac enige, mens fasit sa noe annet. Det er stort sett feil eller avrunding i
  fasit. Disse er talt som riktige.

## Metode

- **Utvalg:** cirka 10 oppgaver per kapittel fra lærebøkene (Aschehoug for 1T, R1 og R2, Sinus for S1 og
  S2), og alle del 2-oppgaver fra de fire nyeste eksamenene per kurs. Del 1 er tatt med der svaret kan
  sjekkes. Figuroppgaver, bevis og drøfting er hoppet over.
- **Oversetting:** KI-agenter skrev hver oppgave som CAS-rader slik en elev ville skrevet dem, pluss den
  samme utregningen i Giac. Oppgavetekst og saker ligger lokalt utenfor dette repoet, fordi de er
  opphavsrettslig beskyttet. Eksemplene under er omskrevet og verifisert på nytt.
- **Kjøring:** `crates/skolecas-api/examples/gap_runner.rs` kjører hver sak i en ny økt, med 10 s
  tidsgrense. Giac 2.0.0 (conda-forge) er brukt lokalt som testverktøy. Giac er ikke en del av bygget, og
  kildekoden er ikke lest (clean room).
- **Sammenligning:**
  - Svar er sammenlignet numerisk i to faste punkter per variabel.
  - Ubestemte integraler er sammenlignet etter derivasjon.
  - Ulikheter og intervaller er sammenlignet som sannhetsverdier over et rutenett.
  - Avrunding i fasit er tålt per siffer. Regresjon har 0,5 % relativ toleranse.
  - Et desimalsvar der det finnes et eksakt svar, regnes som «bare desimalsvar». Unntak: input med
    desimaltall og regresjon.

### Begrensninger
- Sammenligningen ser ikke om et svar er forenklet. `Forenkle` som ikke slår sammen logaritmer, teller
  derfor som riktig.
- Reglene ble justert underveis på de samme dataene.
- Syntaksfunn viser hvordan agentene skrev, ikke hvordan elever skriver.
- Når motoren svarer feil, kan oversettelsen også være feil. Alle saker som ikke ble regnet som like, er
  gjennomgått for hånd. Saker merket «lik» er bare stikkprøvd.
- Fasiten for eksamenene er KI-laget (eksamenssett.no) og har feil i noen saker.

## Funn, sortert etter alvor og hyppighet

Antall er saker i utvalget. Eksemplene er verifisert med `gap_runner` 2026-12-06.

### G1 Stille feil: `Løs` med betingelser i mengde gir `{}` (3 saker)
Når en trigonometrisk likning får intervallet som betingelser, kommer det tom løsningsmengde uten
melding. Det samme skjedde med en likning i `ln(x)` med en betingelse som `x >= sqrt(e)`.
- `Løs({cos(x) = 1/2, x > 0, x < 2pi}, x)` gir `{}`. Det skal være π/3 og 5π/3.
- `Løs(cos(x) = 1/2, 0, 2pi)` gir riktig svar, så det er betingelsesformen som svikter.
- Polynom, `e^x` og `ln(x)` med enkle betingelser virker.
- I tillegg gir `Løs(likning, x, 0 < x < pi)` feilen `cas.assumptionForm`. Det er en vanlig måte å skrive
  det på.

### G2 Vektorer som tupler i CAS (28 saker, størst i R1 og R2)
`(a, b)` og `(a, b, c)` fungerer delvis:
- `abs((3, 4) - (1, 1))` og `abs((2a, 1 - a))` virker i 2D.
- Alt i 3D gir `cas.notPoint`, også i `Lengde`, `Skalarprodukt` og `×`. Eksempler:
  `(1, 2, 3) × (4, 0, -1)`, `abs((1, 2, 2))`, `Skalarprodukt((1, 2, 3), (2, -1, 1))`.
  `u := (1, 2, 2)` fulgt av `Lengde(u)` gir samme feil.
- Vektorer inni `Løs`, `Ekstremalpunkt` og `Deriver` feiler også i 2D: `Løs(abs((t, 2t - 1)) = 5, t)`,
  `Løs(Avstand((1, 1), (4, t)) = 5, t)` og `Deriver((t^2, sin(t), 3t), t)`.
- Fartsvektor fra en parameterkurve, `v(t) := Deriver(r(t), t)` og så `Lengde(v(2))`, blir stående
  uregnet.
- Lineærkombinasjon med ukjente koeffisienter, som `Løs(a (1, 2) + b (3, 1) = (5, 5), {a, b})`, feiler.
- `Vektor(A, B)` og `Areal(Mangekant(A, B, C))` med 3D-punkter blir stående uregnet.

Typiske oppgaver: lengde av en romvektor, vinkel mellom vektorer, areal og volum via kryssprodukt, fart for
parameterkurver og avstand som funksjon av en parameter. Dette er kjernestoff i R1 kap. 6–7 og R2 kap. 5,
og en stor del av del 2 på eksamen.

### G3 Eksakte svar kommer som desimaltall (19 saker)
Svaret er riktig, men kommer som desimaltall der boka vil ha et eksakt svar.
- **Integral av `abs(...)`** (6 saker): `Integral(abs(x^2 - 4x + 3), x, 0, 3)` gir `2.6667` (eksakt 8/3).
- **Integraler som gir π** (5 saker):
  - `Integral(sqrt(4 - x^2), x, -2, 2)` gir `6.2832` (eksakt 2π).
  - Volumintegraler gir en desimalbrøk ganger π:
    `pi Integral((3 + sqrt(1 - x^2))^2 - (3 - sqrt(1 - x^2))^2, x, -1, 1)` gir
    `37699111843*π/2000000000` (eksakt 6π²). Den formen er verre enn et rent desimaltall.
- **`ln(x)/sqrt(x)` med grenser** (1 sak): `Integral(ln(x)/sqrt(x), x, 1, 9)` gir `5.1833`
  (eksakt 12 ln 3 − 8).
- **Ekstremalpunkt** (2 saker): `Ekstremalpunkt(x sqrt(2 - ln(x)), 1, 5)` gir `(4.4817, 3.1690)`
  (eksakt x = e^(3/2)).
- **Hypergeometrisk i eksakt modus** (5 saker): gir desimaltall. Det er greit for sannsynligheter, så lav
  prioritet.

### G4 Rekursive følger (8 saker, R2 og S2)
- `a(1) := 2` gir `parse.walrusLeft`. Elever skriver ofte startverdien slik.
- Med `hvis` blir svaret stående uregnet. `a(n) := hvis(n = 1, 2, 3 a(n-1) - 1)` fulgt av `a(6)` gir
  `a(6)`.
- `Sum(a(k), k, 1, 30)` blir skrevet ut som `a(1) + a(2) + …` uten å regnes.

### G5 Logistiske modeller med store tall og desimaler (7 saker)
Noen kombinasjoner av store koeffisienter (millioner) og desimaler i eksponenten gir `cas.tooLarge` eller
`cas.cannotDifferentiate`. Det gjelder `Deriver`, `S'(t)`, `Løs`, `Vendepunkt` og `Sum`.
- `f(t) := 500.5/(1 + 0.3 e^(-0.4t))` fulgt av `Sum(f(t), t, 1, 40)` gir `cas.tooLarge` etter 4 s.
- Andre tall går fint, for eksempel `Vendepunkt(50000/(1 + 300 e^(-0.09 t)))`. Feilen avhenger altså av
  størrelsen på mellomresultatene.
- `Løs(2000000/(1 + 1999 e^(-40 k)) = 1000000, k)` gir riktig svar, men bruker 3 s.

Dette er typiske eksamensoppgaver i R1 og S2 del 2.

### G6 Trigonometri på intervall (4 saker)
- `Løs(3 cos(x) = tan(x), 0, 6)` gir `cas.veryManySolutions`, selv om intervallet er begrenset.
- Trigonometriske ulikheter gir `cas.trigInequality`, for eksempel
  `Løs({20 + 10 sin(0.5t) > 25, t >= 0, t <= 12}, t)`.
- En likning med parameter inni en trigonometrisk funksjon gir `veryManySolutions` der fasit vil ha den
  generelle løsningen.
- `RegSin` mangler. Giac har den heller ikke.

### G7 Rekker og summer (5 saker)
- `Rekke(1/(n*3^n), n, 1, ∞)` gir `cas.noClosedForm`. Giac gir ln(3/2).
- `Løs(Rekke(2 x^k, k, 0, ∞) = 4, x)` gir `cas.notRelation`. En rekke inni `Løs` virker ikke.
- `Sum(ln((i+1)/i), i, 1, n)` blir ikke forkortet til ln(n+1).

### G8 Integraler (3 saker)
- `Integral(ln(x)/sqrt(x), x)` gir `cas.cannotIntegrate` (delvis integrasjon).
- `Deriver(Integral(cos(t^2), t, 0, x), x)` gir `cas.cannotIntegrate`. Analysens fundamentalteorem brukes
  ikke. Svaret skal være cos(x²).

### G9 Sannsynlighet (3 saker)
- `Sum(x Hypergeometrisk(12, 5, 4, x), x, 0, 4)` blir skrevet ut som en sum uten å regnes.
- `NLøs(Normal(0.2, 0.01, x) = 0.9, x, 0, 1)` gir `cas.eval`.

### G10 Småting (1 sak + syntaks)
- `2^40 > 3^25` blir ikke sant eller usant, men to tall med `>` mellom.
- Syntaks agentene snublet i. Disse er rettet i sakene og teller ikke over. Verifisert:
  - Tall ved siden av tall uten `*`, som `5 2^n`, gir `parse.missingOperator`.
  - `Faktoriser(x^2 - 3)` faktoriserer ikke over irrasjonale tall. Boka vil ha (x − √3)(x + √3).
  - `Grense(1/x, x, 0, 1)` gir `cas.usage`. Ensidig grense finnes ikke i denne formen.
- Meldt av agentene, ikke verifisert på nytt:
  - `p (x)` med mellomrom leses som funksjonskall.
  - `AC` leses som A·C.
  - `i` som summeindeks leses som imaginær enhet.
  - `f = RegPot(...)` kan ikke kalles, men `f(x) := RegPot(...)` kan.
  - `Invers` finnes bare for matriser.

## Ikke motorfeil (fra gjennomgangen)
- `Ekstremalpunkt` gir både minimum og maksimum, mens fasit spør etter ett (4 saker). Svaret er riktig.
- `Grense` som ikke eksisterer, gir `cas.noLimit`. Det er riktig, fasit sier «eksisterer ikke».
- Én sak der agenten glemte gradmodus, og én sak der sammenligningen bommet. Begge svarene var riktige.
- Fasit var feil i rundt 15 saker, i bøkene og i de KI-lagde eksamensløsningene. Typisk er det avrunding,
  ombyttede deloppgaver eller fortegnsfeil.

## Forslag til prioritering (forslag, ikke besluttet)
1. G1: stille feil er verst for elever. Det er trolig en avgrenset rettelse.
2. G2: vektorer i CAS. Det er den største klyngen og kjernestoff i R1 og R2.
3. G3: eksakte integraler (abs, π-former) og eksakt ekstremalpunkt.
4. G4 og G5: rekursive følger og logistiske modeller. Begge er vanlige i del 2 på eksamen.
5. G6–G9 etter behov.

Sakene kan gjøres om til en lokal regresjonsserie, men de må ligge utenfor dette repoet på grunn av
opphavsretten.

## Beslutninger og status (oppdatert 2026-12-07)

Gap-settet etter rettingene: 725 av 759 riktige (før: 671).

Gjort og flettet: G1, G2, G3 (unntatt O4), G4/V2, G5/V1, G8, V3, V4, V7, og `×` som bare vektorprodukt.

Brukerens beslutninger:
- `×` er alltid vektorproduktet av to romvektorer. Det er ikke definert i planet, og det er aldri gange eller
  skalarprodukt. `·` er gange og skalarprodukt.
- V1: rader med desimaltall gir desimalsvar (praktiske oppgaver med målte tall).
- V2: rekursive følger skrives i bokas form, `a(n) := …, a(1) = …, n >= k`, eller med én startverdi per rad.
  Godkjent for lansering, kan revideres senere.
- V3: `Toppunkt`, `Bunnpunkt` og `Terrassepunkt` klassifiserer med fortegnet til f'. Funksjonsdrøftingen får
  navnet `Toppunkt`, og kjeglesnittet heter `KjeglesnittToppunkt`.
- V4: sammenligninger uten ukjente gir sann/usann.
- V5: faktorisering over irrasjonale tall skal være en egen kommando. Vanlig `Faktoriser` er uendret.
  Ikke bygget ennå.
- V6: mellomrom er ikke skjult gange. Bare `5x`, `2pi` og lignende.
- V7: `Grense(f, x, a, +/-)` gir ensidig grense. Uten fjerde argument er grensen tosidig.
- O3: `Ekstremalpunkt` gir topp- og bunnpunkter, ikke terrassepunkter, fordi et terrassepunkt ikke er et
  ekstremalpunkt. Ikke bygget ennå.
- O4: kan en buelengde eller et annet integral regnes eksakt, skal svaret være eksakt. Det innebærer at
  uttrykk må forenkles før integrasjon, for eksempel `sqrt(1 + f'(x)^2)` når 1 + f'(x)^2 er et fullstendig
  kvadrat. Ikke bygget ennå.

Åpne avklaringer:
- Endepunkter i `Toppunkt`, `Bunnpunkt` og `Ekstremalpunkt`. Ta dem med alle, bare når de gir global
  største/minste verdi, eller aldri? Hvordan skal åpen og lukket definisjonsmengde skrives? Det er omdiskutert
  i norsk skole. I dag tas endepunktene i `(f, a, b)` med som om intervallet var lukket (forslag fra agenten).
- Skal desimalregelen (V1) også gjelde i algebrafeltet og kalkulatoren?

Gjenstår fra gap-analysen: G6 trigonometri på intervall, G7 kjente rekker, G9 sannsynlighet, V5 og noen
enkeltsaker.

### Definisjonsmengde (brukerens beslutning, 2026-12-07)
- Definisjonsmengden hører til funksjonen: `f(x) := ..., 0 <= x < 5`. Alle kommandoer (Løs, Ekstremalpunkt, Nullpunkt, graf) regner innenfor den, så falske løsninger fjernes av definisjonen, ikke av metoden. Søkevinduer som lager endepunkter skal ut.
- Endepunkter (A1 a): bare lukkede ender i definisjonsmengden kan være topp- eller bunnpunkt.
- Status [kode]: syntaksen støttes ikke i dag. `f(x):=(5-x)*(200-100*0.8^x), 0<=x<5` blir avvist av parseren (`parse.sequencePart`, kolliderer med følge-syntaksen), men gap_runner viste ingen feil i raden, og `Ekstremalpunkt(f)` gir deretter `{}`, og `Løs(f(x)=16)` med `f(x):=x^2, 0<=x<=3` gir `cas.cannotSolve`.
- Skrivemåter (brukerens beslutning): alle tre godtas: `f(x) = ..., 0 ≤ x < 5`, `x ∈ [0, 5⟩` og `D_f = [0, 5⟩`. Ubegrensede mengder må også gå: `x < a`, `x > a`, `x <= a`, `x >= a`.
- Én eier (brukerens beslutning, «så langt det lar seg gjøre»): CAS-motoren eier matematikken for algebrafelt, CAS og Utforsk. Analytisk der det går. Der det ikke går (erf, Lambert W o.l.), faller den tilbake til numeriske metoder, og svaret merkes som tilnærmet.
- `(f, a, b)` (brukerens beslutning): formen fjernes fra Ekstremalpunkt, Toppunkt, Bunnpunkt, Terrassepunkt, Vendepunkt og Nullpunkt. Feilmeldingen viser hvordan definisjonsmengden legges på funksjonen.
- Graf uten definisjonsmengde og uten analytisk svar (brukerens beslutning): søket bruker det synlige utsnittet, ikke ±20.
- Status 2026-12-07: P1 (definisjonsmengde i funksjonen) og P2 (CAS eier nullpunkt, ekstremalpunkt og skjæring) er flettet inn. Endepunktsakene i gap-settet er skrevet om til definisjonsmengde i funksjonen. 9 av 10 er nå like med fasit; den siste (r1 4.34) svarer riktig, men fasit oppgir bare én koordinat.
- Status etter P3 (335b3b6): `(f, a, b)` er fjernet fra de seks punktkommandoene (`cas.intervalRemoved`), og grafsøk uten domene bruker det synlige utsnittet. Gap-settet: lik 739, hull 13, bare_numerisk 6, feil 3, uavklart 2, ingen 2. De tre «feil» er ikke regresjoner: r1 4.34 og s1 3.194d svarer riktig, men sammenligningen bommer (fasit med én koordinat, Giac feilet), og r2 3.53c `tan(105)` mangler gradmodus i saken.
- F15 (brukerens beslutning): når CAS har en generell løsning (`x = k·π`), viser grafen de eksakte punktene for k-verdiene i utsnittet. Numerisk søk i utsnittet bare for funksjoner uten eksakt form. Neste bølge: F15 + O3, og O4 parallelt.
- Status etter O3, F15 og O4 (efb1ac9): Ekstremalpunkt gir bare topp og bunn; periodiske punkter i grafen er eksakte (k-verdier i utsnittet, maks 100); `sqrt` av fullstendig kvadrat i bestemt integral gir eksakt svar (r2 2.117c = 16911π/1024). Gap-settet: lik 740, hull 13, bare_numerisk 5, feil 3, uavklart 2, ingen 2.
- F16 (brukerens beslutning): `Ekstremalpunkt(sin(x))` i CAS skal gi generell form, som `Nullpunkt`.
- F17 (brukerens beslutning): periodiske løsninger med halvåpen definisjonsmengde løses analytisk; løsningen oppgir begrensningen på k (f.eks. `x = k·π, k ∈ ℤ, k >= 0`).
- F18 (brukerens beslutning, som for hånd): ett nullpunkt gir én formel med absoluttverdi; flere nullpunkter med eksakt form gir delt forskrift med skjøtede konstanter og én C; nullpunkter uten eksakt form eller uendelig mange knekkpunkter gir melding som foreslår bestemt integral. (Giac gir `sign(h)·H` uten skjøting, med advarsel; det gir feil areal over et knekkpunkt.)
- Neste bølge (brukerens beslutning): F16 + F17 + trigonometriske likninger på intervall (én agent), F18 (én agent), uendelige rekker (én agent).
- Status etter bølge 3 (a8083d4): F16, F17, trig på intervall, F18 (B1 og B3) og kjente rekker er flettet inn. Gap-settet: lik 748, hull 5, bare_numerisk 5, uavklart 3, feil 3, ingen 1. Kjente mangler: B2 (delt forskrift) krever stykkevise uttrykk i `Node` (ikke bygd); r2 3.115 mangler løsningen m = 0 (integralet av sin(m·x) regnes via en formel som er udefinert i m = 0).
- F21 (brukerens beslutning): grensene i `Løs(…, x, a, b)` teller som desimaldata. F20 (m = 0) rettes.
- F20 og F21 rettet (714828e): `m = k·π/3 (k ∈ ℤ)` tar med m = 0; desimalgrenser i Løs gir desimalsvar. Kontroll: hull i uttrykk eleven skriver (`x^2/x`, `(x^2-1)/(x-1)`) gir fortsatt ingen falske løsninger.
- Delt forskrift (brukerens beslutning): motoren skal ikke gjøre det faglige for eleven; ingen `Kontinuerlig`-kommando. Det som trengs er bedre inntasting enn nøstede Hvis: definer f med flere biter, så tar eleven ensidige grenser, setter dem lik og løser. Skrivemåte er ikke avgjort; forslag (agentens): `f(x) := {x² − 1, x < −1; 1 − x², −1 <= x < 1; x² − 1, x >= 1}`, samme `uttrykk, betingelse` som P1, overlapp gir feil.
- Delt forskrift (brukerens beslutning): K2, på definisjonsnivå som P1; `Node` uendret; kommandoene deler opp per bit. Skrivemåten `{uttrykk, betingelse; …}` godkjent. Likningssett vurderes i samme runde.
- Inntasting uten krøllparenteser (brukerens beslutning): R1 vanlige parenteser er de eneste klammene eleven må skrive; R2 komma skiller elementer, semikolon skiller grupper/rader; R3 krøllparenteser godtas, men kreves aldri, og vises i svar der matematikken bruker dem. Kartlegging av alle kommandoer for tvetydigheter gjøres før design.
- Inntasting (brukerens beslutninger): semikolon påkrevd når flere elementer står foran valgene; søkeintervall som betingelse; `Liste(…)`; NLøs uten startverdi; ingen bakoverkompatibilitet (ingen lagrede filer); A8 i egen runde. Design: `docs/inntasting.md`.
