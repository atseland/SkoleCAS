# To flater: 2D og 3D

Status: vedtatt, ikke bygget. Byggeplanen kommer under «Plan» når kartleggingen er ferdig.

## Hvorfor

En rad kan ikke tolkes riktig uten å vite hvilket rom den står i. `y = 2x` er en linje i planet og
et plan i rommet; `(2, 1)` er et punkt i planet, men ikke i rommet. Med én felles CAS-logg må
appen gjette, og en R2-elev som skriver et plan uten z (`x + y = 4`), får feil svar. Med to flater
tolkes hver rad i rommet den er skrevet i.

## Vedtak (brukerens valg 2026-12-10)

- **To flater, 2D og 3D**, hver med sin egen CAS-logg og sine egne objekter. Fanene heter 2D og 3D.
- **Begge starter med grafikkvinduet synlig** og en dragbar skillelinje mellom CAS og grafikken.
- **Begge flatene lagres i samme dokumentfil.** Filformatet kan endres; det finnes ingen eldre
  filer å ta vare på.
- **Omdreiningslegemer visualiseres ikke.** De er en utregning i CAS (volum med integral).
- **3D-fanen vises for alle**, ikke bare som en innstilling for R2 (utforsking på lavere nivå).

## Forslag (agentens, ikke vedtatt)

- **Ingen delte navn mellom flatene.** f i 2D og f i 3D er to ting. Omdreiningslegemer var det
  eneste tilfellet brukeren så for seg som kobler dem, og det tegnes ikke.
- **I 3D tolkes alt som rom:** `y = 2x` og `x = 3` er plan, `z = x^2 + y^2` er en flate uten
  «Mente du», `(2, 1)` gir en feil med «Mente du (2, 1, 0)?», linjer skrives på parameter- eller
  vektorform eller `Linje(A, B)`.
- **I 2D tolkes alt i planet.** Et romuttrykk (z, tre koordinater, `Plan`, `Kule` …) gir knappen
  «Flytt til 3D» under raden, som flytter raden og bytter fane.
- **Det som bare regner** (Løs, Deriver, tall) virker likt i begge.
- **Omdreiningslegeme i 3D, senere om ønsket:** `Flate(…)` finnes alt (`commands.rs:930`), så en
  lærer kan tegne en omdreiningsflate i 3D med f definert der, uten kobling til 2D. En egen
  kommando kan komme senere.

## Plan

Kommer.
