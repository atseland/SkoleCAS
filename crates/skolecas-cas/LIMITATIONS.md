# Kjente begrensninger i skolecas-cas

Prinsippet er at et galt svar er mye verre enn «kan ikke løse». Der motoren ikke kan stå for
svaret, gir den en feilmelding eller et desimalsvar merket som tilnærming (`exact: false`).

## Tilfeller som avvises med feilmelding

| Eksempel | Hvorfor |
|---|---|
| `Løs(sin(x)/x = 0)`, `Løs(sin(5x)/sin(x) = 0)`, `Løs(sin(6x)/cos(x) = 0)` | Periodisk løsningsfamilie med unntak kan ikke skrives som ett uttrykk. |
| `Løs(tan(x) = 2sin(x))` og andre trigonometriske likninger uten kjent metode | Uendelig mange løsninger; en liste med de 20 nærmeste ville sett komplett ut. |
| `NLøs(sin(x) = 0)` uten intervall | Samme grunn. Bruk `NLøs(likning, x, a, b)`. |
| `Løs(x^2 = cot(x + 3))`, `NLøs(x = e^(-x) + cot(x))` | Én rot ved hver pol gir uendelig mange. Lenger ute ligger de tettere inntil polene enn søket kan se. Bruk `NLøs` med intervall. |
| `NLøs(x^2 = -1)`, `Nullpunkt(e^x - 2x)`, `NLøs(e^x = 2x, x, 0, 5)`, `Nullpunkt(e^x - 2x, 0, 5)` | Et søk som ikke finner noe, beviser ikke at det ikke finnes løsninger. Meldingen oppgir intervallet. Tom løsningsmengde gis bare når de symbolske metodene viser det (`Nullpunkt(x^2 + 1, -3, 3)`). |
| `Løs(sin(1/x) = 0)` | Løsningene hoper seg opp mot 0. |
| Trigonometriske ulikheter uten intervall (`Løs(sin(x) > 0)`) | Periodiske løsningsmengder av intervaller støttes ikke. Oppgi et intervall: `Løs(sin(x) > 0, x, 0, 2π)`. |
| `Løs(sin(x) = a, x, 0, 2π)`, `Løs(x = x, x, 0, 1)`, intervaller med over 1000 løsninger, og ulikheter der nullpunktene eller definisjonsmengden ikke finnes eksakt (`Løs(max(x, 0) > 0, x, -1, 1)`) | På et intervall må alle løsninger kunne telles opp sikkert. Parametre må settes inn som tall først. |
| `Invers`, `Rang`, `Trappeform` og `Løs` av matriser med bokstaver eller irrasjonale tall | Et pivotelement kunne vært null. `Determinant` med bokstaver støttes opp til 6×6; `+`, `−`, produkt og potens går alltid. |
| `Løs(A x = b, x)` der `A` er singulær og systemet har uendelig mange løsninger | Matriselikningen har ingen entydig løsning. `Løs([[…]])` med totalmatrisen viser dem. Matriser kan høyst være 20×20. |
| `Taylor(ln(x), x, 0, 3)`, `Taylor(sqrt(x), x, 0, 1)`, `Taylor(abs(x), x, 0, 1)`, `Taylor(sin(x)/x, x, 0, 2)`, funksjoner med sprang | Funksjonen må være definert og deriverbar i en omegn av utviklingspunktet, kontrollert på uttrykket slik det er skrevet (også hevbare hull avvises). Orden høyst 20. |
| Ulikheter med `floor`, `ceil`, `round`, `sign`, `mod`, `If` | Løsningsmengden har sprang som ikke finnes av fortegnsskjemaet. |
| `Løs((x - 10^20)(x - 10^20 - 1) < 0)` | Delepunktene er samme flyttall, så fortegnet mellom dem kan ikke etterprøves. Likningen løses eksakt. |
| `Løs(floor(x) = 2)` | Hele intervaller er løsninger. |
| `Nullpunkt(root(abs(x) - x, 3), -5.5, 6.25)`, `NLøs(abs(x) = x, x, -5, 5)` | Funksjonen er null på et helt intervall, så nullpunktene kan ikke listes opp. Meldingen oppgir et slikt stykke. |
| `Løs(sqrt(sin(x)) = a, x)`, `Løs(floor(x) = a, x)` og andre parameterlikninger der betingelsene ikke kan stilles opp eller ikke består kontrollen | Et svar uten riktige betingelser ville vært galt for noen parameterverdier. |
| `Løs(x^2 = a, x, a > 1)` og andre antakelser enn fortegn (`> 0`, `>= 0`, `< 0`, `<= 0`, `!= 0`), antakelser på systemer og ulikheter, `Løs(sin(x) = 0, x, x > 0)` | Antakelsen kan ikke brukes. |
| `Delbrøk(1/(x^3 - 2))`, `Delbrøk(1/(x - a))` | Delbrøkoppspalting støtter bare brøktall som koeffisienter og faktorer av grad 1 og 2. |
| `Sum(1/k, k, 1, n)`, `Sum(k·2^k, k, 1, n)`, `Produkt(k, k, 1, n)` | Lukkede former finnes bare for polynomer og geometriske rekker, og ikke for produkter. |
| `Sum(2^k, k, 0, ∞)`, `GeometriskSum(1, -1, ∞)`, andre uendelige rekker enn geometriske | Rekken konvergerer ikke, eller det finnes ingen lukket form. Med bokstav som kvotient gis summen med vilkåret `\|r\| < 1`. |
| Summer uten lukket form og produkter med over 100 000 ledd, produkter som går ut av flyttallenes område, og numeriske summer der leddene nuller nesten ut hverandre | Vakt mot heng og upålitelige desimaltall. |
| `Løs((-2)^x = -9)` | Negativt grunntall gir ingen reell eksponentialfunksjon. Finner det numeriske søket røtter (`(-2)^x = 4`), gis de som tilnærming. |
| `Løs(x = sqrt(-4))`, `Løs(sqrt(ln(1/2))^2 = x)` | Inndata inneholder tall som ikke er reelle. |
| `KLøs(e^x = -1)` og andre ikke-rasjonale likninger | `KLøs` støtter bare polynom- og rasjonale likninger. |
| `Grense(x sin(x), inf)`, `Grense(sin(2πx), inf)` | Ingen grense. |
| `Grense((cos x)^(1/x^2), 0)` (sann verdi `e^(-1/2)`) | Utslokning i flyttall; symbolsk metode for `1^∞` mangler. |
| `Grense((2^x + 3^x)^(1/x), inf)` (sann verdi 3) | Overløp før verdiene har stabilisert seg. |
| `Grense(sin(ln(x))/10^6, inf)`, `Grense(ln(x) - x^(1/20) + sin(x), inf)` og andre sakte forløp som vekstrangeringen ikke dekker | Mot `±∞` rangeres logaritmer, potenser og eksponentialfunksjoner symbolsk. Ellers må stikkprøvene vise tydelig konvergens (relativt til størrelsen på verdiene), og for sakte forløp må prøver helt ut til `10^200` stemme. |
| `Grense(1/sqrt(x), x, -inf)`, `Grense(asin(x), inf)` | Funksjonen er ikke definert når variabelen går den veien. |
| Faktorisering av heltall over 200 biter, eller med to svært store primfaktorer | Et sammensatt tall skal aldri vises som primfaktor. |
| `Numerisk(1 - cos(10^-9))` | Leddene nuller ut hverandre; bare uttrykk med tall, røtter, π og e regnes med høy presisjon. |
| `Numerisk(10^400)`, `Numerisk(1/10^400)` | Utenfor flyttallenes område. |
| `Numerisk(sin(10^23))`, `Numerisk(sin(10^6 π + 1/3))`, `Integral(cot(e^30) x, x, 3, 7)` | Argumentet til en trigonometrisk funksjon er over `10^6` og ikke et eksakt flyttall, så desimalene ville vært meningsløse. `abs` av slike står uregnet, og integralet av en konstant (`Integral(cot(e^30), x, 3, 7)`) gis eksakt. |
| `Faktoriser(x^105 - 1)` | Faktorisering stopper ved grad 100. |
| `Deriver(f, x, 25)`, `Sum(k, k, 1, 10^13)` | Høyst orden 20, og summegrenser høyst `10^12` i tallverdi. |
| Uttrykk dypere enn 600 nivåer eller med over 20 000 noder | Vakt mot stakkoverløp. |
| Beregninger over arbeidsbudsjettet (ca. 4 s), f.eks. `Utvid((x+y+z+w)^100)` | Vakt mot heng og minnebruk. Tunge oppgaver nær grensen (`Løs((x+1)^100 = 2)`) kan gå på en rask maskin og avvises på en treg eller i debug-bygg. |
| Polynomlikninger av høy grad uten kjent metode, der røttene ikke kan bevises eksakt og det numeriske søket heller ikke finner noen | Hver numerisk polynomrot (opp til grad 40) må gi eksakt fortegnsskifte, og antallet må stemme med Sturms setning. |
| `KLøs` av høyere grad uten eksakt metode, når de komplekse tilnærmingene ikke består kontrollen (gjelder bl.a. grad over 40) | Samme grunn. |
| `Nullpunkt(sin(x), 0, 100000)`, `NLøs` med intervall og over 1000 røtter | En avkortet liste ville sett komplett ut. |
| `Tangent` i et punkt der det opprinnelige uttrykket ikke er definert (`Tangent(2, (x^2-4)/(x-2))`) | Det finnes ingen tangent der. |
| Bestemte integraler der integranden er udefinert i en del av intervallet | Integralet finnes ikke selv om en antiderivert kan settes inn i endepunktene. |
| Sterkt svingende numeriske integraler som ikke konvergerer | Kvadraturen krever relativ feil under `1e-8`. |
| `Integral(e^(-x^2), x, -inf, inf)` | Integraler over uendelige intervaller finnes bare gjennom en antiderivert med eksakte grenser; numerisk integrasjon støtter dem ikke. Bare når antideriverten går mot `±∞`, meldes integralet som divergent. |
| `Integral(e^(-e^(10 (x - 7.123456)^2 + sin(x))*10^6), x, -900, 1000)` | De stasjonære punktene kan ikke finnes, og oppdelingene ser bare null: en smal topp kunne blitt oversett. |
| `Integral(e^(-10^12 (atan(x) - 1)^2 - 1), x, -900, 1000)`, `Integral(1/sqrt(abs(x - sqrt(2))), x, 0, 3)` | Kvadraturen når ikke feilkravet (avrundingsstøy, eller en integrerbar singularitet inne i intervallet). Meldingen sier at integralet ikke kunne regnes ut nøyaktig nok. «Divergerer» meldes bare når integranden vokser minst som `1/\|x − c\|` mot et punkt, eller en antiderivert går mot `±∞`; en divergens med verdier utenfor flyttallene (`e^(1/x)`) får derfor også den første meldingen. |

## Differensiallikninger (`LøsODE`)

Støttet: `y' = g(x)`; lineære likninger av første orden; separable likninger der `y`-siden er et
andregradsuttrykk (også den logistiske), `(a y + b)^n` med `n` lik −1, 1/2, 2 eller 3, eller
`e^(k y)`; lineære likninger av andre orden med konstante koeffisienter, med høyreside satt sammen
av polynomer, eksponentialfunksjoner, sinus og cosinus (og `y'' = f(x)`). Hvert svar settes inn i
likningen i tallpunkter før det gis.

Avvises med feilmelding:

| Eksempel | Hvorfor |
|---|---|
| `LøsODE(y' = x + y^2)`, `LøsODE(y' = cos(y))`, `LøsODE(y' = y (1 - y)(2 - y))`, `LøsODE(y' = y^4)` | Verken lineær eller en separabel form som støttes. Bruk `NLøsODE`. |
| `LøsODE(y'' + x y = 0)`, `LøsODE(y'' + y = tan(x))`, systemer og høyere orden | Ingen støttet metode. |
| `LøsODE(y'' + k^2 y = 0)`, `LøsODE(y' = y^2 - a)` | Løsningsformen avhenger av fortegnet til bokstavene. |
| `LøsODE(y' + y = ln(x))` | Integrerende faktor gir et integral motoren ikke finner. |
| `LøsODE(y'' + y = 0, y(0) = 0, y(π) = 0)`, `LøsODE(y' = sqrt(y), y(0) = 0)` | Betingelsene gir ingen entydig løsning. |
| Andre orden med bare én betingelse | Oppgi to eller ingen. |

Merk:

* Konstante løsninger konstanten ikke gir, står som egne ledd i svaret (`y' = y^2` gir
  `{y = -1/(C_1 + x), y = 0}`). Når koeffisienten foran `y'` har andre nullpunkter enn `y = 0`
  (`(y - 1) y' = y - 1`), kan en konstant løsning mangle.
* En løsning med startverdi gjelder på det største intervallet rundt startpunktet der formelen er
  definert og deriverbar (`y' = y^2, y(0) = 1` gir `-1/(x - 1)`, gyldig for `x < 1`). Intervallet
  oppgis ikke.
* Bokstaver i likningen forutsettes å gi det generiske tilfellet (`y' = k y (1 - y/M)` forutsetter
  `k ≠ 0` og `M ≠ 0`).
* Uten `x` eller `t` i likningen er variabelen `x`; skriv `dN/dt` eller `N'(t)` for en annen.
* Tolken leser `dy/dx` (to forskjellige enkeltbokstaver) som `y'(x)` overalt, med mindre `d`,
  `dy` eller `dx` er definerte navn. `dv/dt` er altså en derivert, ikke en brøk av produkter.
* I Utforsk er en løsning uten frie konstanter en funksjon som tegnes; en generell løsning
  vises som en liste og tegnes ikke.

`NLøsODE` og `Retningsfelt` finnes bare i Utforsk. Den numeriske kurven stopper ved
singulariteter og når den har gått langt utenfor utsnittet; svært stive likninger kan stoppe før
sluttverdien (grensen er 20 000 skritt i hver retning).

## Svar som kan være ufullstendige eller unøyaktige

Disse gjelder tilnærmede svar (`exact: false`). De er sjeldne, men kan ikke utelukkes:

* **Numerisk rotsøk** dekker `[-10^6, 10^6]` (tett i `[-100, 100]`). Røtter utenfor oppdages bare
  når funksjonen skifter fortegn i utvalgte fjerne punkter. To røtter tettere enn prøveavstanden
  (0,01) uten pol, definisjonskant eller derivert nullpunkt i nærheten finnes bare når prøvene
  viser en dump ned mot null (`|f| < 1`) mellom dem, og kan ellers overses. Det samme kan en
  dobbeltrot som ikke gir fortegnsskifte, og en spiss rot i et irrasjonalt punkt som ikke er
  rot i en egen del av uttrykket (`abs(cbrt(x^2 - 2) + x - sqrt(2))`).
* **Verdier nær flyttallsstøyen**: en funksjon som går ned til under `10^-12` i en lukket kant
  av definisjonsmengden (`NLøs(sqrt(x - 1) + 10^(-13) = 0, x, 0, 3)`), eller har en dump under
  `10^-10` som går minst hundre ganger dypere enn nabopunktene (`Nullpunkt((x - 0.3)^2 +
  10^(-18), -1, 1)`), meldes som nullpunkt. Hull (brudd på `≠ 0` eller `> 0`) meldes ikke; en
  ekte rot nærmere en pol eller en åpen kant enn omtrent `10^-12` regnes som del av hullet
  (`NLøs(ln(x - 1) + 28 = 0, x, 0, 3)`).
* **Spisser og knekk**: den deriverte søkes ikke tettere inntil en knekk enn `10^-6`
  (relativt). Et annet ekstremal- eller vendepunkt nærmere enn omtrent `2·10^-6` vises ikke, og
  knekken kan da feilaktig stå i lista (`Ekstremalpunkt((x - 1 - 10^(-7))^2 + abs(x - 1)/10^8,
  0, 3)` har `Bunnpunkt = (1, 10^-14)`). En spiss flatere enn omtrent `abs(x - a)^(1/180)` kan ikke skilles
  fra et sprang og tas ikke med. Et flatt knekkpunkt som bare finnes numerisk, kan mangle når
  den deriverte er avrundingsstøy rundt det (`Ekstremalpunkt(abs(e^x - x - 2)^3, 0, 3)` mangler
  bunnpunktet `(1.14619322062, 0)`).
* **Røtter svært nær en pol eller definisjonskant** (avstand rundt `10^-10`) har færre riktige
  sifre enn de 12 som vises; innsetting kan da gi stort avvik.
* **`NLøs` med intervall** øker oppløsningen til antall røtter står stille. Svært tette røtter kan
  likevel gå tapt.
* **Polynomer over grad 40** løses med det numeriske søket uten kontroll av antall røtter.
* **Funksjonsdrøfting**: nullpunkter, topp-, bunn-, terrasse- og vendepunkter bygger på de samme
  søkene. Topp-, bunn- og terrassepunkter klassifiseres etter fortegnet til `f'` på hver side
  (ikke `f''`, som er null i `x^4` og `x^3`). Med intervall er definisjonsmengden det lukkede
  intervallet: endepunktene er topp- eller bunnpunkter etter hvilken vei `f` går inn i
  intervallet (`Toppunkt(x^2, -1, 2)` gir begge endepunktene), og et stasjonært endepunkt
  rapporteres bare som endepunkt. Et endepunkt der `f` ikke er definert, er åpent og tas ikke
  med, og kanten av den naturlige definisjonsmengden (`sqrt(x)` i 0) gjelder bare når den også
  er et endepunkt av intervallet. Et terrassepunkt krever at `f'` er null der; en knekk eller
  loddrett tangent uten fortegnsskifte er ingen av delene. Eksakte punkter i et intervall
  brukes bare når de svarer ett for ett til det numeriske søket. `Toppunkt(f)` for en graf i
  Utforsk er en liste (ikke punkter på grafen); det er `Ekstremalpunkt(f)` som lager punkter, og
  søket grafen bruker, ser bare på det indre og på topp- og bunnpunkter. `Ekstremalpunkt(f)` gir
  aldri terrassepunkter.
* **Generelle løsninger på grafen**: familier med heltallsparameter (`sin(x) = 0`, `f' = 0`)
  gir eksakte punkter i utsnittet, høyst 100 om gangen (de nærmest midten). Topp og bunn fra
  familier krever at alle nullpunktene til `f'` er familier, lineære i parameteren, og at `f` ikke
  har knekk; ellers (og med halvåpen definisjonsmengde) søkes det numerisk i utsnittet.
  `Ekstremalpunkt(sin(x))` i CAS-visningen har ingen generell form og gir `cas.infinitelyManyPoints`.
* **Nullintervaller** gjenkjennes når et stykke på minst en tusendel av intervallet er null og
  uttrykket forenkles til null der etter at `abs`, `min`, `max` og funksjonene med sprang er
  skrevet ut. Kortere stykker, og stykker der forenklingen ikke strekker til, behandles som før
  (vanligvis «fant ingen løsning»).
* **`Numerisk` med delvis utslokning** viser færre sifre enn bedt om (`Numerisk(1 - cos(0.0001))`
  gir `0.000000005`).
* **Numeriske grenser** (6 sifre) er anslag fra stikkprøver, ikke bevis, også når svaret er `∞`
  eller `-∞`. Går verdiene ut av flyttallenes område før tre tierpotenser er prøvd
  (`Grense((1 + 1/x)^(x^2)/e^x, inf)`, sann verdi `e^(-1/2)`), avvises grensen. En funksjon som først endrer seg langt ute (f.eks. et ledd som `x/10^12`) kan lure
  anslaget.
* **Numerisk integrasjon** deler tett rundt endepunktene og nullpunktene til den deriverte. Når
  de ikke kan finnes (også med `abs`, `min`, `max` og funksjoner med sprang), deles det i stedet
  tett der polynomdelene og andre indre uttrykk (eksponenter, argumenter og grunntall) er null
  eller snur, og to ulike oppdelinger må være enige. Det søkes i høyst 8 indre uttrykk og tas
  med høyst 60 slike punkter. En smal topp som ikke ligger i noe av dem, i en integrand som
  også har annet innhold, kan bli oversett begge ganger uten varsel.

## Definisjonsmengder

* `Forenkle` utvider av og til definisjonsmengden, som i andre CAS: `x/x → 1`,
  `sqrt(x)^2 → x`, `e^(ln x) → x`. Likningsløser, ulikheter, grenser mot `±∞` og bestemte
  integraler bruker betingelsene fra det opprinnelige uttrykket (én tabell for alle funksjoner,
  også `cot`, `sec`, `csc` og `root(x, n)`).
* En irrasjonal eksponent krever `grunntall ≥ 0` (`x^π`), og `> 0` når den er negativ
  (`x^(-π)`), likt i skrevne og forenklede uttrykk.
* `nCr(n, k)` og `nPr(n, k)` er definert for hele tall med `n ≥ 0` (og er `0` når `k < 0` eller
  `k > n`), likt i `Forenkle` og i `eval_f64`. Utenfor står de uregnet, i flyttall `NaN`. Mer enn
  1000 faktorer regnes ikke ut.
* Kjerneregelen gir `0/0` der en radikand er null på et helt stykke: den deriverte av
  `root(abs(x) - x, 3)` er `0` for `x > 0`, men formelen som vises, har ingen verdi der.
* Heltallsparameteren i periodiske løsninger får et navn som ikke står i likningen.
* `Løs` kan svare «alle reelle tall» for identiteter; det betyr alle tall der uttrykket er
  definert.
* `Løs` av én likning med parametre gir betingede svar: `Løs(sqrt(x) = a, x)` gir
  `x = a^2 når a ≥ 0`. Betingelsene utledes av omformingene og definisjonsmengdene og
  kontrolleres med stikkprøver av begge fortegn. En betingelse fjernes bare når den er bevist ut
  fra uttrykket eller antakelsene (`Løs(v = sqrt(2gh), h, v > 0)`).
* Betingelsene sier når de listede løsningene gjelder, ikke hva som skjer ellers:
  `Løs(a x = 1, x)` gir `1/a når a ≠ 0` uten å si at det ikke finnes løsninger når `a = 0`, og
  `Løs(a x = 0, x)` nevner ikke at alle tall er løsninger da. Enkeltpunkter der to parametre er
  like, kan ha flere løsninger enn betingelsene dekker.
* Betingelsene er ikke alltid de enkleste mulige (`b^2/a^2 når b/a ≥ 0 og a ≠ 0`), noen kan
  følge av de andre, og motstridende antakelser kan gi en løsning med betingelser som aldri holder
  (`Løs(sqrt(a) sqrt(x) = b, x, {x < 0, b > 0})`) i stedet for `{}`.
* En eksponent med bokstaver forutsetter positivt grunntall (`a^x = b` gir `a > 0`). Det
  gjelder også når den ukjente står i grunntallet: `Løs(x^n = a, x)` gir bare `a^(1/n)` når
  `a > 0`, og `Løs(x^n = 16, x)` nevner ikke `-2` for `n = 4`. En antakelse om at den ukjente er
  negativ avvises da, og det samme gjør likninger uten positiv løsning (`Løs(x^n = -4, x)`,
  `Løs(x^n = 0, x)`) i stedet for å svare `{}`.
* Der definisjonsmengden inneholder ukjente funksjoner (`x + g(a) = 0`), er svaret generisk uten
  betingelser. `KLøs`, `Nullpunkt` og lineære systemer med parametre gir fortsatt generiske svar;
  systemene forutsetter at determinanten ikke er null.
* I appen leses en bokstav med tall foran en parentes (`K0 (1 + r/100)^n`) som et produkt når
  navnet ikke er en definert funksjon. Motoren brukt alene (`skolecas_expr::parse`) leser det som
  et kall; `Løs` tolker det da som et produkt når argumentet er en sum, differanse eller brøk uten
  den ukjente, og med den ukjente i argumentet bare for startverdier (`K0`, `N0`) foran en potens
  med bokstaver i eksponenten.
* Summer med bokstaver som grenser forutsetter hele tall der øvre grense er minst én under nedre.
  `Delbrøk` forkorter felles faktorer og kan dermed utvide definisjonsmengden, som `Forenkle`.

## Mangler

* Faktorisering finner ikke alle faktorer av grad 3 eller høyere uten rasjonale røtter
  (`(x^3+x+1)(x^3-x+1)` står uendret). Svaret er likt inndata, men ikke fullt faktorisert.
* Matrisene i Utforsk (`A = [[1, 2], [3, 4]]`) tegnes ikke, kan ikke brukes i funksjoner
  av `x`, og tall hentet ut av en matrise finnes ikke. Punkter og vektorer kan ikke ganges med en
  matrise; skriv en kolonne (`[[1], [2]]`).
* I Utforsk kan ukjente bokstaver i en uendelig rekke bare bli glidere med verdien 1 (knappen
  «Lag glidere» i feilen), og da gir `Rekke(r^k, k, 0, ∞)` «konvergerer ikke». Definer `r` først,
  eller bruk CAS.
* I gradmodus får løsninger gradtegn bare når spørsmålet er en `Løs`- eller `NLøs`-kommando og
  den ukjente selv er en vinkel (også når trigonometrien står i en definert funksjon av én
  variabel).
* I appen setter geometrilaget inn dokumentets definisjoner før motoren får uttrykket: en
  definert løpevariabel i `Produkt`/`PartialFractions` kan komme i veien.
* Antiderivasjon mangler bl.a. `sqrt(x^2+1)`, `sqrt(1-x^2)`, `sin(ln x)`, `x·|x|`, `sin(x)^4`,
  `sin(x)^2 cos(x)^2`, `1/(x^2+1)^2` og `x/(x^4+1)`. Bestemte integraler av slike regnes numerisk.
* Dype uttrykk (inntil 600 nivåer) regnes på en egen tråd med stor stakk. Enkelte operasjoner
  på slike, f.eks. integrasjon av hundrevis av nøstede funksjoner, kan ta inntil ca. 10 s i
  debug-bygg før de gir opp.
* Verdier utregnet i flyttall utenfor motoren (`skolecas_expr::eval_f64`) kan miste presisjon ved
  utslokning, f.eks. i den eksakte roten `10^7 - 3·sqrt(11111111111111)`. `Numerisk` regner slike
  med høy presisjon.
