SkoleCAS er et CAS-, graf- og Python-verktøy for elever fra 13 til 19 år i norsk skole. Systemet bygger på Lektor Seland-profilen, men er laget for en arbeidsflate eleven sitter i lenge: rolig, tydelig og universelt utformet (WCAG 2.2 AA). Alle flatene er tegnet for desktop i 1440 × 900 og finnes i designfilen «SkoleCAS – nytt design».

## Prinsipper

1. **Én hovedknapp per visning.** Bare den viktigste handlingen får `primar`-fyll: «Kjør main.py», den runde ↑-knappen i inntastingsfeltet, «Regn ut =» i kalkulatoren. Alt annet er `.tekstknapp`, `.tekstknapp.kant` eller `.ikonknapp`. Når et program venter på svar, er Stopp en vanlig knapp (`.kant`), fordi svaret er hovedhandlingen.
2. **Matematikk ser ut som i læreboka.** Vist matematikk settes i `matte` (STIX Two Text) med variabler i kursiv. Brøker er alltid stablet med vannrett brøkstrek (`.brok`), aldri skråstrek. Se «Matematisk notasjon».
3. **Det eleven ser, stemmer med det eleven skriver.** Python-figurer vises som matplotlib tegner dem. Når SkoleCAS tilpasser noe, står det «Tilpasset av SkoleCAS» rett ved.
4. **Aldri farge alene.** Kurver skilles med strektype (heltrukket `matte`, stiplet `fysikk` 10 7) og navn ved kurven. Status har både ikon og ord. Valgt tilstand har både fyll og kant.
5. **Kanter, ikke skygger.** Kort, menyer og dialoger skilles fra bakgrunnen med `linje`-kant og `papir`/`flate`-kontrast. Systemet har ingen skyggetokens.
6. **Ett panel per arbeidsområde.** Toppfeltet bytter arbeidsområde. Inne i et panel går du videre med en rad eller knapp og tilbake med tilbakepilen i panelhodet. Panelet har aldri egne faner.
7. **Inntasting nederst.** I paneler med inntasting ligger feltet nederst, med den runde ↑-knappen inne i feltet (som i chatteapper). Det gjelder Utforsk, CAS, 3D, kalkulatoren og input i Python.
8. **Feil er aldri røde.** Feil vises med `penn` (ikon, bølgestrek, kant) på `fysikk-flate`, alltid med en forklaring i elevens ord og en handling.

## Språk og tekst

- Skriv bokmål, i du-form, med korte setninger. Ingen utropstegn og ingen emoji.
- Knapper starter med et verb og skrives som en vanlig setning: «Kjør main.py», «Gi nytt navn», «Send svaret», «Slå av under Visning».
- Menyvalg som åpner en dialog, slutter med « …»: «Lagre som …», «Egenskaper …».
- Dialogtitler er et spørsmål eller en handling: «Lagre endringene?», «Gi *f* nytt navn», «Send figur 1 til Graf».
- Feilmeldinger forteller hva som skjedde, med elevens ord, og hva eleven kan gjøre. Eksempel: «Python kjenner ikke navnet «raduis»» – «Mente du **radius**? Sjekk stavemåten, og at variabelen er laget før linjen som bruker den.» Den tekniske meldingen ligger bak «Vis feilmeldingen fra Python».
- Hjelpetekst beskriver hva noe gjør, ikke hvor det er: «Stor tekst og tykke streker for tavle og prosjektor.»
- Bruk anførselstegn «slik» rundt knappenavn og navn i tekst.
- Faste navn, skrevet akkurat slik: arbeidsområdene **CAS, Graf, Geometri, 3D, Regneark, Python, Sannsynlighet, Kalkulator**; **Utforsk** (objektpanelet), **Resultat** (Python), **Steg for steg**, **Verditabell**, **Egenskaper**, **Kommandohjelp**, **Visning** (menyen øverst til høyre), **Arkiv** (filmenyen), **Innstillinger**, **Lesemodus for dysleksi**, **Storskjerm**, **Som i Python** og **Lettlest** (figurvisning), **startfil**.

## Farger

- Sett bakgrunnen bak arbeidsflaten i `papir`, og kort, paneler, menyer og dialoger i `flate`.
- Skriv all tekst, matte og ikoner i `blekk`. Hjelpetekst, radnummer, linjenummer, ans-piller og akseverdier i `blekk-dempet`.
- Fyll den ene hovedknappen med `primar` og tekst i `pa-primar`. Mørkt tema bytter automatisk til matte-grønn med mørk tekst.
- Vis valgt tilstand med `matte-flate`-fyll og `matte`-kant (1,5px inset), aldri med mørkt fyll. Det gjelder hovedfaner, segmenter, verktøy, valgte rader og innstillingsnavigasjon.
- Bruk `matte` for den første kurven, fokusringen og nøkkelord i kode, og `fysikk` for den andre kurven (alltid stiplet) og tall/strenger i kode.
- Bruk `fysikk-flate` med `penn` for feil og advarsler.
- Bruk `linje` bare til dekor (skillelinjer, kortkanter). Kanter som må synes (felt, avkrysning, bryterspor) får `kontur`.
- `navy`, `teal` og `rav` er merkefarger for logomerket og omslag. Ikke bruk dem i grensesnittet.
- `py-*`-fargene brukes bare inne i Python-figurer (se «Grafer og figurer»).

Begge tema (`data-theme="light"` og `"dark"`) er fullverdige. Alle tekstpar over holder minst 4,5:1 i begge, og fokusring og kontur minst 3:1.

## Typografi

- **`tekst`** (Atkinson Hyperlegible Next) for all tekst i grensesnittet: `brodtekst` 17/1.5 er standard, `knappetekst` 16, `etikett` 15 fet, `hjelp` 15.
- **`display`** (Figtree) bare for titler: `paneltittel` 20 fet, `dialogtittel` 24 fet.
- **`mono`** (Atkinson Hyperlegible Mono) for alt eleven skriver: inntastingsfelt, CAS-inndata, Python-kode (`kodelinje` 17/28), hurtigtaster (`hurtigtast` 14) og radnummer.
- **`matte`** (STIX Two Text) bare for vist matematikk og objektnavn. Aldri for vanlig tekst, heller ikke i dialoger.
- Når «Lesemodus for dysleksi» er på, byttes `tekst` til `dysleksi-tekst` (OpenDyslexic, ekstra bokstav-, ord- og linjeavstand). Matte og kode beholder sine skrifter.
- Tekststørrelse Normal / Stor / Størst skalerer alle stiler; layouten skal tåle 200 %.

## Avstand og form

- Arbeidsflaten (`.kropp`) har `avstand-3` (12px) mellom kortene og langs kantene (0 12px 12px).
- Kort og dialoger har `radius-xl`, menyer og feilkort `radius-l`, knapper og felt `radius-m`, små felt og taster `radius-s`. Hovedfaner, statuschip, hjelpepille og sendknappen er `radius-pille`.
- Alt som kan klikkes, er minst `mal-min` (44 × 44px).
- Panel- og korthoder er `panelhode-hoyde` (60px). Toppfeltet er `toppfelt` (64px).

## Tilstander

| Tilstand | Slik ser den ut |
|---|---|
| Hover | Kant i `kontur` (knapper), eller `papir`-fyll (rader og menyvalg) |
| Valgt / trykket | `matte-flate` + `matte`-kant, fet tekst. Brytere: `blekk`-fylt spor |
| Fokus | 3px heltrukken `fokus`-ring, 2px avstand. Alltid synlig ved tastaturbruk |
| Deaktivert | `aria-disabled="true"`, 40–55 % synlighet, beholder plassen og navnet |
| Feil | `penn`-kant (2px) på feltet, melding i `fysikk-flate` under, `aria-invalid` |
| Kjører / venter | `statuschip.kjorer` (`matte-flate`) med tekst, i en `aria-live`-region |

## Ikoner

- Tegn ikoner som innebygd SVG med `viewBox="0 0 24 24"`, `stroke="currentColor"`, strekbredde 2, runde ender og hjørner, uten fyll. Bruk `.ik` (22px) eller `.ik-s` (18px).
- Ikonet er alltid `aria-hidden="true"`. Knappen får navnet sitt fra `aria-label` (ikonknapper) eller synlig tekst.
- Ikonknapper får også `title` med det samme navnet og eventuell hurtigtast: `title="Kjør main.py (Ctrl + Enter)"`.
- Hele ikonsettet ligger under Assets → Ikoner, og geometriverktøyene under Assets → Verktøy.
- Logomerket (Assets → Logo) er et `navy` kvadrat med en `teal` kurve og et `rav` punkt. Det står alltid ved ordet «SkoleCAS» i toppfeltet.

## Tilgjengelighet

- Mål: WCAG 2.2 AA i begge tema og alle tekststørrelser.
- Trykkflater er minst 44 × 44px.
- Alt kan brukes med tastatur:
  - Verktøylister og tastaturer er én tabulatorstopp med piltaster inni (`role="toolbar"`).
  - Delelinjen i Python flyttes med piltastene (`role="separator"`).
  - Fra Python-editoren kommer du ut med Esc og så Tab.
- Status (kjører, ferdig, feil, venter på svar, angre-varsel) står i en `aria-live`-region.
- Matematikk har et uttalt navn for skjermleser: «16 opphøyd i en halv er lik 4, ans1».
- Hver graf og figur har en tekstbeskrivelse laget fra det som er tegnet.
- Kurver skilles med strektype, punktmerker og navn ved kurven, aldri bare farge. Innstillingen «Skill objekter med mønster og form» er på som standard.
- Visning-menyen (og Innstillinger → Lesing og syn) har Lesemodus for dysleksi, Tekststørrelse, Fargetema, Storskjerm og Figurer fra Python.
- Brukeren kan skjule arbeidsområder i toppfeltet (Innstillinger → Generelt) for å få færre valg.

## Avviklet – skal ikke bygges

- Eksamensmodus.
- «Tilpass oppsett». Hver fane er et ferdig oppsett, og grafikken vises eller skjules med en knapp i panelhodet i CAS og Regneark.
- «Grafikk 2» og visninger side om side som eleven setter sammen selv.
- Venstre sidemeny (rail) og faner inne i sidepanelet.
- Skrå brøkstreker i vist matematikk.
- Mac-tegn (⌘) på alle plattformer. Hurtigtaster vises etter plattform.
- Røde feilfarger og mørkt fyll som valgt tilstand.
- Pyntede Python-figurer uten merking.

## Bruke systemet i kode

- Last `tokens.css` og så `components/bundle.css`. Sett `data-theme="light"` eller `"dark"` på roten, og legg appen i `.app`.
- Klassenavnene i komponentkortene er de samme som i designfilen: `.tekstknapp`, `.ikonknapp`, `.inntasting` + `.sendknapp`, `.segment`, `.bryter`, `.meny`/`.menyvalg`, `.dialog` og så videre.
- `components/bundle.js` gir `window.SkoleCAS` med listen over arbeidsområder og `SkoleCAS.snarvei(kommando, plattform)`. Den returnerer hurtigtasten som tekst for Windows, Mac eller Chromebook, og verdien til `aria-keyshortcuts`.
- Skriftene hentes fra Google Fonts (Atkinson Hyperlegible Next og Mono, Figtree, STIX Two Text). OpenDyslexic ligger under `fonts/`.
