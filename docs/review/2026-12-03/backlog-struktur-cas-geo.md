# Rester fra strukturrunden for cas og geo (4. desember 2026)

Alle fantes på main.

| Funn | Hva som skjer |
|---|---|
| `Curve(t, f'(t), t, t, 0, 1)` og `Surface(u, v, f'(u)·v, …)` | «Ukjent funksjon»: den symbolske motorens gjennomgang kjenner ikke parameterkommandoene. Skriv formen som `r(t) = (…)` i stedet. |
| `Vinkel(u, v)` i CAS der `u` og `v` bare er definert i CAS | Ikke dekket; bare tallpar skrevet rett ut og objekter i dokumentet gir en vinkel. Tallsett i rommet (`(1,0,0)`) er heller ikke dekket. |
| `u + Element({u, 2 u}, 2)` med vektoren `u` | Gir et punkt, ikke en vektor. |
| `Tool::build` og `compute` i geo | Fortsatt store `match`-er. |
| Store funksjoner i cas | `node::func`, `solve::substitution`, `inversion::invert`, `products::mul_depth` og flere er ikke delt. |
| `matrix::linear`, `angle::coefficient`, geo `degree`/`Rules` | Holdt utenfor felles polynomutmultiplisering: de ser på den skrevne formen med vilje. |
