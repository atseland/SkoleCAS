# Regresjon i CAS-flaten

Status: bestemt av brukeren 2026-12-10, bygget 2026-12-10 (se «Bygget»). Erstatter det åpne punktet V6 i gjenstar.md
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

## Bygget (2026-12-10)
- **Kommandoene** (registeret `crates/skolecas-expr/src/commands.rs`): `RegProp`/`FitProp` (y = kx),
  `RegOmvProp`/`FitInvProp` (y = k/x), `RegEkspE`/`FitExpE` (a·e^(kx)), `RegSin`/`FitSin` (harmonisk)
  og `RegModell`/`FitModel` (egen modell, `RegModell(data; a x^2 + b ln(x) + c)`), i tillegg til de som
  fantes. Modellene regnes i `crates/skolecas-num/src/regression/` og kobles til CAS i
  `crates/skolecas-geo/src/fit.rs`. R² er sentrert for alle modeller (`Forklaringsgrad`/`R2`).
- **Egen modell:** alle navn utenom x er konstanter, også navn som finnes i dokumentet (konstanten
  skygger). Modellen må være lineær i konstantene; ellers feilen `fit.notLinear`.
- **Harmonisk:** frekvenser fra en halv periode over dataene til Nyquist ved median avstand, et lineært
  steg per frekvens, de fire beste videre til Levenberg–Marquardt. Minst 4 punkter; ellers, og når
  ingen sinus passer, en feilmelding.
- **Skyggekode (Q14):** ekte minste kvadrater for eksponentiell (begge formene) og potens ligger i
  `crates/skolecas-num/src/regression/nonlinear.rs` med tester, ikke koblet til kommandoene eller
  grensesnittet.
- **Visningen:** `ui/src/components/RegressionPanel.tsx` og `ui/src/regression.ts`; motorsiden er
  `crates/skolecas-api/src/regression.rs` (`regression_*`). Forsøkene med modellene regnes i en kopi av
  konstruksjonen, så R² og den stiplede grafen er de samme som etter «Bruk modellen».
- **Agentens valg (forslag, ikke vedtatt av brukeren):** komma godtas som desimaltegn i tabellen;
  punktene sendes mens eleven skriver når feltene er rene tall, ellers når feltet forlates; Enter
  etter Tab går til x-kolonnen på neste rad, som i et regneark; halvfylte rader sendes ikke, og blir
  borte ved oppgavebytte og lukking; tømmes tabellen, blir raden `data := {}` stående, så modellene som
  bygger på den, ikke slettes; «Bruk modellen» gir en kort beskjed med raden, siden loggen er skjult
  mens visningen er åpen.
- **Etter review (rettingsrunde 1, agentens forslag, ikke vedtatt av brukeren):** flere enn 1000
  punkter avvises hele med en feilmelding, og utkastet står; konstanter i egen modell settes aldri inn
  fra radene over (`a := 100`); lineariteten sjekkes med spredte prøveverdier og i løsningen selv;
  `RegEkspE` bygges fra helningen; når alle y-verdiene er like, kan modellen brukes og R² vises som
  «ikke definert»; punktlister med talluttrykk (`1/2`) kan åpnes, og uttrykkene står som de er når en
  annen rad rettes; en liste et deloppgavemerke holder skjult, er ikke et datasett; tabellen er stengt
  fra sendingen til et datasettbytte eller en lukking er ferdig, og en avvist skriving stopper
  lagring, bytte og lukking (som besvarelsen); R² og «Bruk modellen» gjelder bare svaret for data og
  valg slik de er nå; en linje i et utklipp som ikke kan deles sikkert i x og y (mellomrom som
  tusenskille), limes ikke inn.

## Åpent
- Desimaltegn: motoren skriver punktum overalt (CAS-svar, R², tabellen når et datasett åpnes på
  nytt), mens eleven kan taste komma. R² i visningen bruker punktum som resten (orkestratorens valg
  2026-12-10, til brukeren bestemmer). Brukerens valg i polish-runden om hele grensesnittet skal vise
  komma; det må i så fall endres globalt, ikke bare her.
- Agentens forslag som brukeren tar i polish-runden (2026-12-10): kommandonavnene (`RegProp`,
  `RegOmvProp`, `RegEkspE`, `RegSin`, `RegModell`), tekstene «gjennom origo» / «uten konstantledd» /
  «Lagt til i CAS: …», zoom ved hver lagring, og markering fra punkt i grafikken til rad i tabellen.
- En avvist skriving stopper lagring, oppgave- og dokumentbytte og tilbakepilen til den er rettet.
  Etter en innliming langt over 1000 rader må radene slettes én og én. Bestemt, ikke bygget: en knapp
  som forkaster hele utkastet i tabellen (brukerens valg 2026-12-10, polish-runden).
- Q6: hva som skjer med statistikkdialogen i regnearket (`SheetStatsDialog.tsx`).
- Inngang C (punkter i grafikken).
- Om ekte minste kvadrater skal bli standard eller et valg (Q14), etter test mot ekte oppgaver.
- Markering fra punktet i grafikken til raden i tabellen. Tabell → graf er bygget (ringen rundt punktet);
  den andre veien krever at punktene i en liste kan velges hver for seg, et nytt mønster.

## Clean room
GeoGebras offentlige manual er lest for atferd (hvilke modeller, datakrav, R²), ikke kildekode.
Ingen tekst, kode eller ikoner er kopiert. Flyt, oppsett og tekster er våre egne. Metodene (minste
kvadrater gjennom origo, frekvensestimat for sinus, Levenberg–Marquardt) er fra vanlig
numerikklitteratur.
