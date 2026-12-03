# Kjente begrensninger i skolecas-cas

Prinsippet er at et galt svar er mye verre enn «kan ikke løse». Der motoren ikke kan stå for
svaret, gir den en feilmelding eller et desimalsvar merket som tilnærming (`exact: false`).

## Tilfeller som avvises med feilmelding

| Eksempel | Hvorfor |
|---|---|
| `Løs(sin(x)/x = 0)`, `Løs(sin(5x)/sin(x) = 0)`, `Løs(sin(6x)/cos(x) = 0)` | Periodisk løsningsfamilie med unntak kan ikke skrives som ett uttrykk. |
| `Løs(tan(x) = 2sin(x))` og andre trigonometriske likninger uten kjent metode | Uendelig mange løsninger; en liste med de 20 nærmeste ville sett komplett ut. |
| `NLøs(sin(x) = 0)` uten intervall | Samme grunn. Bruk `NLøs(likning, x, a, b)`. |
| `NLøs(x^2 = -1)`, `Nullpunkt(e^x - 2x)` og andre uten løsning som bare kan søkes numerisk | Et søk som ikke finner noe, beviser ikke at det ikke finnes løsninger. |
| `Løs(sin(1/x) = 0)` | Løsningene hoper seg opp mot 0. |
| Trigonometriske ulikheter (`sin(x) > 0`) | Ikke støttet ennå. |
| Ulikheter med `floor`, `ceil`, `round`, `sign`, `mod`, `If` | Løsningsmengden har sprang som ikke finnes av fortegnsskjemaet. |
| `Løs(floor(x) = 2)` | Hele intervaller er løsninger. |
| `Løs(sqrt(x) = a)`, `Løs(abs(x) = a)`, `Løs(sqrt(x + a) = x)`, `Løs(v = sqrt(2gh), h)` | Svaret gjelder bare for noen verdier av parameteren, og betingelsen kan ikke uttrykkes i et svar. |
| `Løs((-2)^x = -9)` | Negativt grunntall gir ingen reell eksponentialfunksjon. Finner det numeriske søket røtter (`(-2)^x = 4`), gis de som tilnærming. |
| `Løs(x = sqrt(-4))`, `Løs(sqrt(ln(1/2))^2 = x)` | Inndata inneholder tall som ikke er reelle. |
| `KLøs(e^x = -1)` og andre ikke-rasjonale likninger | `KLøs` støtter bare polynom- og rasjonale likninger. |
| `Grense(x sin(x), inf)`, `Grense(sin(2πx), inf)` | Ingen grense. |
| `Grense((cos x)^(1/x^2), 0)` (sann verdi `e^(-1/2)`) | Utslokning i flyttall; symbolsk metode for `1^∞` mangler. |
| `Grense((2^x + 3^x)^(1/x), inf)` (sann verdi 3) | Overløp før verdiene har stabilisert seg. |
| Sakte konvergerende grenser og sakte divergens som ingen symbolsk regel dekker | Det numeriske anslaget krever tydelig konvergens. |
| Faktorisering av heltall over 200 biter, eller med to svært store primfaktorer | Et sammensatt tall skal aldri vises som primfaktor. |
| `Numerisk(1 - cos(10^-9))` | Leddene nuller ut hverandre; bare uttrykk med tall, røtter, π og e regnes med høy presisjon. |
| `Numerisk(10^400)`, `Numerisk(1/10^400)` | Utenfor flyttallenes område. |
| Uttrykk dypere enn 600 nivåer eller med over 20 000 noder | Vakt mot stakkoverløp. |
| Beregninger over arbeidsbudsjettet (ca. 4 s), f.eks. `Utvid((x+y+z+w)^100)` | Vakt mot heng og minnebruk. Tunge oppgaver nær grensen (`Løs((x+1)^100 = 2)`) kan gå på en rask maskin og avvises på en treg eller i debug-bygg. |
| Polynomlikninger av høy grad uten kjent metode, der røttene ikke kan bevises eksakt og det numeriske søket heller ikke finner noen | Hver numerisk polynomrot (opp til grad 40) må gi eksakt fortegnsskifte, og antallet må stemme med Sturms setning. |
| `KLøs` av høyere grad uten eksakt metode, når de komplekse tilnærmingene ikke består kontrollen (gjelder bl.a. grad over 40) | Samme grunn. |
| `Nullpunkt(sin(x), 0, 100000)`, `NLøs` med intervall og over 1000 røtter | En avkortet liste ville sett komplett ut. |
| `Tangent` i et punkt der det opprinnelige uttrykket ikke er definert (`Tangent(2, (x^2-4)/(x-2))`) | Det finnes ingen tangent der. |
| Bestemte integraler der integranden er udefinert i en del av intervallet | Integralet finnes ikke selv om en antiderivert kan settes inn i endepunktene. |
| Sterkt svingende numeriske integraler som ikke konvergerer | Kvadraturen krever relativ feil under `1e-8`. |

## Svar som kan være ufullstendige eller unøyaktige

Disse gjelder tilnærmede svar (`exact: false`). De er sjeldne, men kan ikke utelukkes:

* **Numerisk rotsøk** dekker `[-10^6, 10^6]` (tett i `[-100, 100]`). Røtter utenfor oppdages bare
  når funksjonen skifter fortegn i utvalgte fjerne punkter. To røtter tettere enn prøveavstanden
  (0,01) uten pol, definisjonskant eller derivert nullpunkt i nærheten kan overses, det samme kan
  en dobbeltrot som ikke gir fortegnsskifte.
* **Røtter svært nær en pol eller definisjonskant** (avstand rundt `10^-10`) har færre riktige
  sifre enn de 12 som vises; innsetting kan da gi stort avvik.
* **`NLøs` med intervall** øker oppløsningen til antall røtter står stille. Svært tette røtter kan
  likevel gå tapt.
* **Polynomer over grad 40** løses med det numeriske søket uten kontroll av antall røtter.
* **Funksjonsdrøfting**: nullpunkter, ekstremal- og vendepunkter bygger på de samme søkene.
  Ekstremalpunkter i endepunktet av definisjonsmengden tas ikke med.
* **`Numerisk` med delvis utslokning** viser færre sifre enn bedt om (`Numerisk(1 - cos(0.0001))`
  gir `0.000000005`).
* **Numeriske grenser** (6 sifre) er anslag fra stikkprøver, ikke bevis. En funksjon som først
  endrer seg langt ute (f.eks. et ledd som `x/10^12`) kan lure anslaget.
* **Numerisk integrasjon** kan overse en svært smal topp langt fra 0 og fra tierpotensene.

## Definisjonsmengder

* `Forenkle` utvider av og til definisjonsmengden, som i andre CAS: `x/x → 1`,
  `sqrt(x)^2 → x`, `e^(ln x) → x`. Likningsløser, ulikheter og bestemte integraler bruker
  betingelsene fra det opprinnelige uttrykket.
* `Løs` kan svare «alle reelle tall» for identiteter; det betyr alle tall der uttrykket er
  definert.
* Parametersvar er generiske: `Løs(a x = 1, x)` gir `1/a` uten å nevne `a ≠ 0`, `ln(a)` forutsetter
  `a > 0`, og `Løs(sin(x) = a)` forutsetter `-1 ≤ a ≤ 1`. Lineære systemer med parametre
  forutsetter at determinanten ikke er null.

## Mangler

* Faktorisering finner ikke alle faktorer av grad 3 eller høyere uten rasjonale røtter
  (`(x^3+x+1)(x^3-x+1)` står uendret). Svaret er likt inndata, men ikke fullt faktorisert.
* Det finnes ingen egen kommando for sum eller delbrøkoppspalting.
* Antiderivasjon mangler bl.a. `sqrt(x^2+1)`, `sin(ln x)` og `x·|x|`.
* Dype uttrykk (inntil 600 nivåer) regnes på en egen tråd med stor stakk. Enkelte operasjoner
  på slike, f.eks. integrasjon av hundrevis av nøstede funksjoner, kan ta inntil ca. 10 s i
  debug-bygg før de gir opp.
* Utenfor denne craten: `skolecas_expr::parse` leser `factorial(5)` som produktet
  `f·a·c·t·o·r·i·a·l·5`; fakultet må skrives `5!`.
* Verdier utregnet i flyttall utenfor motoren (`skolecas_expr::eval_f64`) kan miste presisjon ved
  utslokning, f.eks. i den eksakte roten `10^7 - 3·sqrt(11111111111111)`. `Numerisk` regner slike
  med høy presisjon.
