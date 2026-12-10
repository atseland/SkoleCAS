# Regresjon i CAS-flaten

Status: bestemt av brukeren 2026-12-10, ikke bygget. Erstatter det åpne punktet V6 i gjenstar.md
(F5 i review/2026-12-08/laererinnspill-backlog.md). Drøftet i T3-tråden «Avklaring om regresjon» og
i orkestratortråden samme dag.

## Målet
Regresjon brukes i mange fag på vgs (P-matte, fysikk, R, S). Eleven skal kunne skrive inn måledata,
se punktene i grafikkfeltet som finnes, prøve modeller og få en funksjon å regne videre med, uten en
egen flate med egen graf og uten å måtte kunne kommandonavn. Lærere i P-matte og fysikk 1 har klaget
på at y = kx og y = k/x krever kommandoer eller en potensmodell med negativ eksponent.

## Bestemt av brukeren (2026-12-10)
- **CAS eier objektene.** Visningen der eleven skriver inn verdier, lager lister som CAS-objekter
  (rader). Modellen blir en vanlig rad som bygger på datalisten. Ingen egen lagring i visningen.
- **U1 Egen visning i CAS-panelet**, som Verditabell og Steg for steg (`drill` i `ui/src/layout.ts`):
  den tar plassen til loggen, grafikkfeltet blir stående og viser punkter og modeller.
- **Flyten (hovedveien, inngang A):** «Regresjon» i CAS-hodet åpner visningen med tom x/y-tabell.
  Første verdi lager raden `data := {(x, y)}`, nye punkter legges i samme rad og tegnes med en gang.
  To kolonner kan limes inn. Grafen zoomer til dataene. Markert rad i tabellen markerer punktet, og
  omvendt. Modellen eleven peker på, vises stiplet over punktene (forhåndsvisning, ikke et objekt).
  «Bruk modellen» skriver `g(x) := …` som bygger på `data`, så modellen følger med når et tall rettes.
- **Q7** Måledata er låst i grafikken; de rettes i tabellen (ikke ved å dra punkter).
- **Q8** Innganger i første versjon: A (knapp i CAS-hodet) og B («Regresjon …» i «Neste steg» under
  en listerad). C (meny på punkter i grafikken) venter.
- **Q9** Navn: `data`, `data_2` … for data; modellen får neste ledige funksjonsnavn (`f`, `g`, `h`)
  slik CAS navngir i dag. Eleven kan gi nytt navn som vanlig.
- **Q10 og Q12** Alle modellene i én versjon, også harmonisk:
  proporsjonal y = kx, lineær ax + b, omvendt proporsjonal y = k/x, polynom grad 2–7 (velger for
  grad), potens a·x^b, eksponentiell a·b^x og a·e^(kx) (valg mellom formene), logaritmisk a + b·ln x,
  logistisk, harmonisk a·sin(bx + c) + d, og egen modell.
- **Q11** Egen modell er bare lineær tilpasning inntil videre: eleven skriver ledd med konstanter
  (f.eks. `a·x² + b·ln(x) + c`), og konstantene løses direkte med minste kvadrater. Ingen glidere og
  ingen iterativ tilpasning av egne modeller.
- **Q13** R² regnes likt for alle modeller (sentrert: 1 − SSE/Σ(y − ȳ)²), så modellene kan
  sammenlignes. Den kan bli lav eller negativ og vises som tall. Modeller uten konstantledd merkes
  (y = kx «gjennom origo»).
- **Q14** Eksponentiell og potens regnes som i dag (via logaritmer), slik fasiter trolig er laget.
  Ekte minste kvadrater bygges også, som skyggekode: testet, men ikke koblet til grensesnittet eller
  kommandoene, til vi tester mot ekte oppgaver.

## Agentens forslag (godtatt eller ikke motsagt 2026-12-10)
- «Bruk modellen» legger til raden og lar visningen stå, så eleven kan prøve en modell til
  (`h(x) := RegLin(data)`). Tilbakepilen lukker.
- Avbrudd: dataraden blir stående uten modell; tom tabell lager ingen rad.
- «+ Nytt» gir et nytt datasett (`data_2`) med egen farge.
- Harmonisk får et automatisk startestimat (frekvens fra dataene, så et lineært steg, så iterasjon)
  og en tydelig melding når den ikke finner en løsning. Krever minst 4 punkter.

## Åpent
- Q6: hva som skjer med statistikkdialogen i regnearket (`SheetStatsDialog.tsx`).
- Inngang C (punkter i grafikken).
- Om ekte minste kvadrater skal bli standard eller et valg (Q14), etter test mot ekte oppgaver.

## Clean room
GeoGebras offentlige manual er lest for atferd (hvilke modeller, datakrav, R²), ikke kildekode.
Ingen tekst, kode eller ikoner er kopiert. Flyt, oppsett og tekster er våre egne. Metodene (minste
kvadrater gjennom origo, frekvensestimat for sinus, Levenberg–Marquardt) er fra vanlig
numerikklitteratur.
