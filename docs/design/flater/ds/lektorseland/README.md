Designsystemet for Lektor Seland: verktøy og ressurser i matematikk og fysikk for videregående skole. Det brukes av elever mellom 16 og 19 år og av lærerne deres, og skal fungere for lærere og elever som trenger forutsigbarhet og ro. Bruk det til nettsiden lektorseland.no, til hvert produkt (Matteo, CAS-et, prøvegeneratoren og de som kommer) og til en framtidig læringsportal.

## Prinsipper

1. **Å finne fram kommer først.** Søk og filter står øverst. Alt annet kommer etter.
2. **Rolig.** Ingenting beveger seg av seg selv. Ingen popup-vinduer, karuseller eller nedtellinger. Én primærhandling per visning.
3. **Forutsigbart.** Samme ting ser lik ut og står på samme sted overalt. Bruk komponentene, ikke lag varianter.
4. **Tydelig for alle.** Kontrast, størrelse og språk er satt for å fungere uten tilpasning. Se *Universell utforming*.
5. **Litt menneskelig.** Lektorens hånd, få håndskrevne notater i `penn`, er det eneste som får bryte rutenettet.

## Farger

- Paletten kommer fra logoen: marineblå `navy`, turkis `teal` og rav `rav`. De tre er faste i begge temaer og brukes til logo, store flater og illustrasjoner. `teal` og `rav` er for lyse til tekst på lyse flater.
- Sett siden på `papir` og legg kort, felt og paneler på `flate`. Bruk `blekk` til tekst (logoens marineblå i lyst tema) og `blekk-dempet` til ingresser, beskrivelser og metadata.
- Fagene har hver sin farge **og** hver sin form. Matematikk er `matte` (mørk turkis) med en firkant. Fysikk er `fysikk` (mørk rav) med en sirkel. Vis alltid formen (Fagmerke) der fargen betyr fag, aldri fargen alene.
- Bruk `matte-flate` og `fysikk-flate` til store, rolige felt: elevens meldinger, løsningen, elev- og lærerpanelet. Tekst på dem er `blekk`.
- Bruk `flate-kontrast` (logoens marineblå) til ett mørkt bånd per side, for agentinnhold. Tekst og farger på båndet har egne tokens som slutter på `-pa-kontrast`.
- Primærknapp, valgt brikke og statusen «Kan brukes nå» er fylt med `blekk` og har tekst i `pa-blekk`. Hover på primærknapp er `matte`.
- `linje` skiller innhold. `kontur` er kanten på alt som kan brukes (felt, brikker, sekundærknapper). Ikke bytt om på dem.
- `penn` er forbeholdt Lektorens hånd og agentens markeringer, i rav som haken i logoen. Den har samme verdi som `fysikk`, men betyr penn, ikke fag.
- Ingen gradienter, ingen skygger, ingen ren svart eller ren hvit bakgrunn. Mørkt tema er satt for hvert token. Ikke inverter selv.

## Typografi

- Tre familier og én håndskrift, alle fra Google Fonts:
  - `display` (Figtree, halvfet): overskrifter og navnet. Den ligger nærmest bokstavene i logoen.
  - `tekst` (Atkinson Hyperlegible Next): all løpende tekst, knapper og etiketter. Den er laget for lesbarhet, og tegn som ligner (I, l, 1, O, 0) er lette å skille.
  - `mono` (Atkinson Hyperlegible Mono): fagkoder, tall, formler uten KaTeX og `merkelapp`.
  - `hand` (Caveat): bare stilen `notat`, i `penn`.
  - `dysleksi` (OpenDyslexic): bare i lesemodus for dysleksi. Den byttes inn automatisk, se under.
- Hold deg til skalaen: `tittel-xl` 64, `tittel-l` 44, `tittel-m` 28, `tittel-s` 22, `ingress` 20, `brodtekst` 17, `liten` 15, `fagkode` 16, `merkelapp` 13. Ikke lag mellomstørrelser.
- `tittel-xl` brukes én gang per side og krymper til 40px på mobil (`clamp(2.5rem, 5vw, 4rem)`).
- Overskrifter får `text-wrap: balance`. Løpende tekst holdes under `lesebredde`.
- `merkelapp` skrives alltid med store bokstaver og 0,04em sperring. Den brukes til type («SIMULERING»), avsender («MATTEO») og små overskrifter, aldri til setninger.
- Matematikk settes med KaTeX gjennom komponenten Formel. Uten KaTeX: stilen `formel`, med ekte tegn (′, ², ·, √), aldri `^` eller `*`.

## Lesemodus for dysleksi

- Hver side har bryteren Lesemodus på samme sted: i toppfeltet, til høyre for menyen. Den setter `data-lesemodus="dysleksi"` på `<html>` og husker valget.
- I modusen bytter `tekst` og `display` til `dysleksi`, avstanden øker med `dysleksi-bokstavavstand`, `dysleksi-ordavstand`, `dysleksi-linjehoyde` og `dysleksi-avsnitt`, etiketter mister store bokstaver, kursiv blir halvfet og håndskrevne notater skjules.
- Farger, layout, formler og grafer endres ikke. Mono beholder Atkinson Hyperlegible Mono.
- Avstanden gjør mest. Forskning finner jevnt over ingen sikker effekt av egne dysleksiskrifter på lesefart eller nøyaktighet, mens økt avstand mellom bokstaver og ord hjelper. Mange foretrekker likevel skriften. Derfor bytter modusen begge, og avstanden skal aldri tas bort fra den.
- Bygg alt med tokens og komponentene, så tåler oppsettet den bredere skriften. Gi aldri tekst fast høyde eller `white-space: nowrap` uten at den kan brytes.
- Legg inn skriptet fra komponenten Lesemodus i `<head>`, så siden ikke blinker ved lasting.
- OpenDyslexic er lisensiert under SIL Open Font License 1.1. Lisensen ligger i `fonts/OpenDyslexic-OFL.txt` og følger med fontfilene.

## Avstand og layout

- Bruk avstandsskalaen `avstand-1` til `avstand-8` (4, 8, 12, 16, 24, 40, 56, 88). Legg søsken i flex eller grid med `gap`, ikke marger per element.
- Innholdet er høyst `innhold-maks` (1200px) bredt, med `avstand-5` sidemarg (`avstand-4` på mobil).
- Seksjoner skilles med en `linje` øverst og `avstand-8` luft. Ikke bruk bakgrunnsfarger for å skille seksjoner, unntatt det ene mørke båndet.
- Rutenett for kort: `repeat(auto-fill, minmax(min(270px, 100%), 1fr))`. På mobil stables alt i én kolonne. Ingenting skal rulle sidelengs.
- Alt som kan trykkes er minst `mal-min` (44px) høyt. Søkefelt og segmentvalg er `felt-hoyde` (58px), så de står på linje.

## Hjørner, kanter og skygger

- `radius-m` på knapper og felt, `radius-l` på kort og grupper, `radius-xl` på store paneler, `radius-pille` på brikker og status, `radius-s` inne i segmentvalg.
- Kort og paneler har 1px `linje`. Kontroller har 1,5px `kontur`.
- Ingen skygger. Dybde vises med flate og linje.
- Stiplet `kontur` betyr «ikke her ennå»: skjult hint, planlagt produkt, tom tilstand, opplastingssone.

## Ikoner

- Ikonene er tynne strekikoner på 24-rutenett, 2px strek med runde ender, tegnet i `currentColor`. Bruk komponenten Ikon: `sok`, `pil`, `hake`, `pagar`, `venter`, `kamera`, `bok`, `lukk`, `pluss`.
- Ikoner står ved siden av tekst, ikke i stedet for den. Et ikon alene i en knapp må ha `aria-label`.
- Ingen emoji, verken i grensesnitt eller innhold.

## Logo

- Bruk den liggende logoen (`logo-liggende.png`) i toppfeltet og på forsider, og merket alene (`merke.png`) der det er trangt: favikon, appikon, profilbilde. På mørk bakgrunn og i mørkt tema: filene som slutter på `-mork`.
- Logoen står på `papir` eller `flate`, aldri på `matte-flate`, `fysikk-flate` eller bilder. Gi den luft rundt seg minst like stor som høyden på L-en i merket.
- Logoens farger og former skal ikke endres, og den skal ikke settes sammen med annen tekst. Navnet i logoen er tegnet; skriv det ikke på nytt i Figtree ved siden av merket.
- Filene er laget fra et punktbilde. Til trykk og store flater trengs en vektorversjon (SVG eller PDF) fra den som laget logoen.

## Tilstander

- Hover: kanten blir `blekk` (felt, brikker, kort) eller fyllet blir `matte` (primærknapp). Rader får `matte-flate`.
- Valgt eller trykket: fylt med `blekk`, tekst i `pa-blekk`, og `aria-pressed="true"`.
- Fokus: 3px `fokus`-ring, 3px utenfor. På `flate-kontrast`: `fokus-pa-kontrast`. Fokus fjernes aldri.
- Deaktivert finnes ikke. Skjul eller forklar heller hvorfor noe ikke kan brukes.

## Bevegelse

- Ingenting animeres av seg selv, heller ikke «pågår». Endringer skjer med én gang. Hover skifter farge uten overgang.
- Hvis et produkt må animere (en simulering), skal eleven starte det selv, og det må respektere `prefers-reduced-motion`.

## Komponentene

- Komponentene ligger i `window.LektorSeland` og krever React 18. Last inn `components/bundle.css` etter tokens. Den henter Google-skriftene selv. OpenDyslexic ligger som filer i `fonts/` og lastes av tokens.css.
- Formel og Melding bruker KaTeX hvis `window.katex` finnes (KaTeX 0.16.11 fra jsDelivr). Uten KaTeX vises uttrykket som tekst.
- Sett `lang="nb"` på siden og `data-theme="light"` eller `"dark"` på `<html>`.
