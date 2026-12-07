# Kjeglesnitt og 3D

## Kjeglesnitt

### Inntasting

En likning av andre grad i `x` og `y` blir et **kjeglesnitt**: `x^2/9 + y^2/4 = 1`, `y^2 = 4x`,
`x y = 1`, `x = y^2` og generelt `a x^2 + b x y + c y^2 + d x + e y + f = 0` (frie bokstaver blir
glidere; `e` er Eulers tall). Undertypen – sirkel, ellipse, hyperbel, parabel eller utartet (to
linjer, én linje, ett punkt, ingen punkter) – følger verdiene og kan skifte når en glider dras.

Likningen kan få et navn med kolon, `k: x^2/16 + y^2/4 = 1`, og navnet brukes i kommandoer:
`Skjæring(k, y = x/2 + 1)`. Argumenter kan skrives rett inn i alle kommandoer i planet:
`Parabel((1, 4), y = 2)`, `Skjæring(Linje(A, B), Sirkel(C, 2))`.

Eksplisitte grafer som `y = x^2 - 4` er fortsatt **grafer**, med nullpunkter, ekstremalpunkter og
forslag. Kommandoene for brennpunkt, toppunkt, akser og de andre virker likevel på dem.

### Kommandoer

| Norsk | Engelsk | Gir |
|---|---|---|
| `Ellipse(F1, F2, a)`, `Ellipse(F1, F2, P)` | samme | ellipsen med stor halvakse `a`, eller gjennom `P` |
| `Hyperbel(F1, F2, a)`, `Hyperbel(F1, F2, P)` | `Hyperbola` | hyperbelen med halv hovedakse `a`, eller gjennom `P` |
| `Parabel(F, g)` | `Parabola` | parabelen med brennpunkt og styrelinje |
| `Kjeglesnitt(A, B, C, D, E)` | `Conic` | kjeglesnittet gjennom fem punkter |
| `Brennpunkt(k)` | `Focus` | brennpunktene |
| `KjeglesnittToppunkt(k)` (gammel skrivemåte `Toppunkt(k)`) | `Vertex` | toppunktene (ellipse: storaksen først) |
| `Asymptote(k)` | samme | asymptotene til en hyperbel |
| `Styrelinje(k)` | `Directrix` | styrelinjene |
| `Akse(k)` | `Axes`, `Axis` | symmetriaksene |
| `Eksentrisitet(k)` | `Eccentricity` | eksentrisiteten |
| `Sentrum(k)` | `Center` | sentrum |
| `Tangent(P, k)` | samme | tangentene fra `P`, eller tangenten i `P` når den ligger på kurven |
| `Polarlinje(P, k)` | `Polar` | polarlinjen |
| `Skjæring(g, k)`, `Skjæring(k, m)` | `Intersect` | opptil to punkter med en linje, fire mellom to kjeglesnitt |
| `PunktPå(k, t)` | `PointOn` | punkt på kurven, kan dras langs den |

En kommando uten nummer lager de løsningene som finnes; `Brennpunkt(k, 2)` velger én. Linje mot
kjeglesnitt nummereres langs linjen. To kjeglesnitt nummereres etter `x`, så `y`; bytter antallet
mens noe dras, kan et nummerert punkt hoppe til et annet.

Verktøyene Ellipse, Hyperbel, Parabel og Kjeglesnitt gjennom fem punkter ligger i Geometri.

### Visning

Utforsk viser standardformen, med brøker når alle tallene er det (også for dreide kurver med
rasjonale akser: `x y = 1` vises som `(x + y)^2/4 - (x - y)^2/4 = 1`). Menyen på raden bytter til
generell form og tilbake; valget lagres med dokumentet. Kurvene tegnes fra parametriseringen – ikke
sporet i et rutenett – så ellipsen er lukket og hyperbelen har to adskilte grener. Asymptoter
tegnes når de lages med `Asymptote`.

## 3D

### Nøstede kommandoer

Argumenter i rommet kan selv være kommandoer: `Skjæring(Plan(A, B, C), Linje(D, E))`,
`Kule(Midtpunkt(A, B), 2)`, `Volum(Kube(A, B))`, `Avstand(P, Plan(A, B, C))`. De indre objektene
lages ikke som egne objekter, men punktene i dem er foreldre, så alt følger med når de dras.

### Punkt eller vektor

`(1, 2, 3)` er et **punkt**. `Vektor(1, 2, 3)` (og `Vektor((1, 2, 3))`) er **vektoren** fra origo.
Menyen på raden bytter mellom de to («Gjør om til vektor» / «Gjør om til punkt»). Byttet avvises
når noe bygger på objektet slik det er.

### Kameraet

Kameraet lagres med dokumentet (`views.view3d` i `.skcas`): `target` er midten av boksen, og
`distance` er `6,6 ·` halve sidekanten. `cameraSaved` skiller et lagret kamera fra formatets
standardverdier. Å snu på visningen gjør ikke dokumentet ulagret. Nye og eldre dokumenter starter i
utgangsvisningen.

### Eksport og utskrift

Arkiv → Eksporter har «3D-grafikk» som visning: PNG i 1×, 2× eller 4×, valgfritt med
gjennomsiktig bakgrunn, og kopi til utklippstavlen. Bildet bruker det lyse temaets farger og
kameraet slik det står. SVG finnes bare for grafikkvisningene. Utskriftsvisningen tar med
3D-bildet når 3D-panelet er fremme.
