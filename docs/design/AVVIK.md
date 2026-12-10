# Avvik og valg under implementering av designet

**Historikk.** Dette er loggen fra nattkjøringen 2026-12-08 og beskriver ikke dagens
tilstand. Gjeldende designsystem ligger i `system/` og beskriver appen slik den er bygget
(oppdatert 2026-12-11). Flatene (`flater/`), referansebildene og tegneskriptet er fjernet og
finnes i git-historikken. Appens CSS i `ui/src/design/` er eneste kilde for tokens og komponenter.

Logg fra nattkjøringen 2026-12-08. Designet lå da i `flater/` (44 flater) og
`system/` (designsystemet), hentet fra Claude Design.

Merking: **[bruker]** = brukerens valg (designet eller beskjed). **[agent]** =
orkestratorens forslag og avgjørelse under kjøringen; brukeren kan overstyre.

## Avvik

| # | Hva | Avgjørelse | Hvem |
|---|-----|-----------|------|
| A1 | Designet laster fonter fra Google Fonts. Appen kjører offline i Tauri. | Fontene pakkes lokalt (fontsource-pakker / woff2 i repoet). Samme familier. | [agent] |
| A2 | Flatene bruker `lektorseland`-tokens, designsystemet har SkoleCAS-tokenene (norske navn). | Appen bruker SkoleCAS-tokenene fra `ui/src/design/tokens.css` som eneste kilde. | [agent] |
| A3 | Den gamle `skolecas.css` var komponent-CSS-en pluss regler kun for forhåndsvisning (nå fjernet). | Forhåndsvisningsreglene tas ikke med i appen. | [agent] |
| A4 | Designet har «Som systemet / Lyst / Mørkt» i Visning. | Beholder `THEMES` (system, light, dark) uendret. | [bruker], fra designet |
| A5 | Designet sier eksamensmodus er avviklet. ARCHITECTURE.md: «koden beholdes … ikke slett» (brukerens beslutning 2026-12-07). | Fjerner bare inngangene i UI (Arkiv o.l.). Koden bak `EXAM_MODE_ENABLED` blir liggende. | [agent], begge brukervalg respektert |
| A6 | Perspektiver, «Grafikk 2» og sidepaneler er avviklet, men ligger i filformatet (`graphics2`, `perspective`, `panels`). | Fjernes fra UI. Rust-feltene og innlesingen beholdes, så gamle `.skcas` åpnes. Fjerning av feltene er backlog. | [agent] |
| A7 | Designet setter matte i STIX med `.brok`. Appen brukte KaTeX-HTML. | All vist matte settes som MathML (KaTeX lager MathML, nettleseren setter den) i STIX Two Math, standard og uten innstilling. KaTeX-CSS og -skrifter er fjernet. Sans-matte i dysleksimodus er ikke besluttet; STIX Two Math beholdes. | [bruker] 2026-12-08 |
| A8 | Tekststørrelse Normal/Stor/Størst. Appen har `font_size` i px via zoom. | Tre trinn i UI oppå dagens zoom-mekanisme, med mindre CSS-skalering viser seg billig. | [agent] |
| A9 | Repo-CLAUDE.md sier push av `main` etter hver bølge. `origin` er offentlig, og designkildene (inkl. Lektor Seland-profilen) er nye i repoet. Brukeren vil reviewe hele leveransen etterpå. | Ingen push i natt. Alt ligger committet lokalt på `main`. Brukeren avgjør push etter review. | [agent] |
| A10 | Designet har to kurvefarger. Appen har seks objektfarger. | `--obj-3..6` beholder gamle farger; objekter skilles i tillegg med mønster og form, nå på som standard. | [agent] (1F) |
| A11 | Hovedknapp: `--primar` (navy i lyst, grønn i mørkt). Appens `--accent` peker på `matte`. | Som designet; `--accent` brukes for markering, `--primar` bare for hovedknappen. | [agent] (1F) |
| A12 | `prefers-contrast: more` finnes ikke i designet. | Appens høykontrast-overstyringer beholdes, med feilfarge byttet fra rød til mørk rav. | [agent] (1F) |
| A13 | Kodemarkering i editoren har ikke eget token. | `color-mix` av `matte` og `flate`. | [agent] (1F) |
| A14 | Brøker: motoren lager `\frac`, KaTeX stabler dem. Skråstrek kan bare dukke opp der appen viser ren tekst. | Ingen endring i motoren. | [agent] (1F, verifisert i Graf) |
| A15 | Storskjerm finnes i Visning (globalt) og i Python. | Én kilde: global `largeScreen`. `python.large` i gamle innstillinger migreres. | [agent] (1R) |
| A16 | Regneark lagres i filen som `"regneark"`. En eldre app åpner slike filer i Graf. | Akseptert. | [agent] (1R) |
| A17 | Skjuler eleven alle arbeidsområder i Innstillinger, vises CAS igjen. | Minst ett må synes. | [agent] (1R) |
| A18 | Verditabell ligger i designet i «Analyser f ▾». | Midlertidig ikonknapp i Utforsk-hodet til Analyser-menyen er bygget. | [agent] (2S) |
| A19 | Steg for steg i designet bare i Geometri. | Bare i Geometri. 3D har det ikke. | [agent] (2S) |
| A20 | Tekststørrelse Normal/Stor/Størst. | 14, 18 og 22 px (100/129/157 % zoom). | [agent] (2S) |
| A21 | Verktøyene i Geometri og 3D. | Midlertidig verktøypanel (168 px) mellom Utforsk og grafikk til verktøykolonnen er bygget. | [agent] (2S) |
| A22 | Paneler med fast bredde; ingen dragbar delelinje utenom Python («Tilpass oppsett» er avviklet). | Rettet 2026-12-08 [bruker]: dragbar delelinje mellom første panel og grafikken (mus, finger, piltaster; dobbeltklikk/Enter gir standard). Bredden lagres per panel i dokumentet; Steg for steg kan justeres, men lagres ikke [agent]. Under 900 px stables kortene og delelinjen skjules. | [agent] (2S) |
| A23 | Filknappen har synlig navn og status. | Tilgjengelig navn «Arkiv: navn status», bygget av synlig tekst (axe-krav). | [agent] (2S) |
| A24 | «Nylige filer» er ikke tegnet i Arkiv. | Beholdt i Arkiv. | [agent] (2S) |
| A25 | Python-delelinjen står 55/45 i designet. | 50/50 foreløpig: standarden ligger i Rust-DTO-en `PythonSettings`. Backlog. | [agent] (3P) |
| A26 | Python har ingen egen visningsknapp i designet. | Ikonknapp «Valg for Python» beholdt med bare Python-spesifikke valg; resten ligger i toppfeltets Visning. Kopier som bilde og Slett fil i ⋯-menyen. | [agent] (3P) |
| A27 | Lettlest: designet har to `py-lettlest`-farger. | Flere serier får en egen utvidet palett. Søyle-, kake- og flerakse-figurer vises som originalen uten merknad. | [agent] (3P) |
| A28 | Python-skriftstørrelsen følger nå den globale tekststørrelsen og Storskjerm. | `PythonSettings.fontSize`/`fontSizeLarge` brukes ikke lenger av UI. Backlog: fjern fra DTO. | [agent] (3P) |
| A29 | Klikk på en kalkulatorrad setter inn svaret (designet). | Å hente tilbake uttrykket ved klikk er erstattet; pil opp og «Forrige» finnes fortsatt. | [bruker], fra designet |
| A30 | Sannsynlighet: designet viser 3–4 desimaler og y-trinn 0.05. | Tallene kommer fra Rust (6/10 siffer, trinn 0.1). Backlog. Valgt søyle er fylt, de andre omriss, uten skravur. | [agent] (3K) |
| A31 | Kumulativ/Normaltilnærming er knapper i designet. | Veksleknapper (`aria-pressed`) i stedet for avkrysning; fordelingsfanene er segment. | [bruker], fra designet |
| A32 | Kurvenavn ved enden av kurven (f, g) og strektype i Utforsk-merket som speiler tegningen. | Ikke bygget: krever motorendring (navn på kurver, `lineDash` i `ObjectDto`). Backlog. | [agent] (3G) |
| A33 | Verditabell i designet har ekstra valg (vis punktene, Kopier tabellen, Åpne i Regneark). | Ikke bygget i natt. Backlog. Sortering på avhengighet er vist, men deaktivert. | [agent] (3G) |
| A34 | «RAD»-merket står i panelhodet i appen, ikke i designet. | Står igjen. Backlog: flytt til Innstillinger/Regning eller fjern. | [agent] (3G/4R) |
| A35 | Regneark: valgramme. | `blekk`-kant på `matte-flate`, som i flaten (ikke `matte`). Statistikk med SVG-histogram og -boksplott; «Kopier tallene» lagt til. Tall fra Rust har 10 siffer (som A30). | [bruker], fra designet / [agent] (4R) |
| A36 | Innstillinger: Innrykk og Innrykksguider i Python vises i designet. | Ikke vist: finnes ikke i kontrakten. Skriftstørrelse i px vises i tillegg til Normal/Stor/Størst. «Beslektet» i Kommandohjelp er samme kategori. | [agent] (4D) |
| A37 | Små dialoger har ingen lukkekryss i designet. | Som designet. «Lagre …» bare for dokument som aldri er lagret. | [bruker], fra designet |
| A38 | Høyreklikk på objekter: ikoner og hurtigtaster (Gi nytt navn, Dupliser, Egenskaper, Slett). | Menystilen er felles, men objektmenyen i `AlgebraRow` mangler ikoner og hurtigtaster, og Ctrl+D/Ctrl+I/F2 er ikke bundet. Backlog. | [agent] (4D) |
| A39 | Matematisk tastatur. | Over grafikken (fra x = 464, 324 høyt); i Kalkulator dokket i panelet. | [bruker], fra designet |
| A40 | Designet viser ingen verktøykolonne i 3D. | 3D-verktøyene nås via «Verktøy» i korthodet (samme Alle verktøy-vindu) med hjelpepille, så ingen funksjon forsvinner. | [agent] (5) |
| A41 | Geometri: klikk på et kjerneverktøy med varianter. | Velger husket variant og åpner variantmenyen. Hjelpepillen viser «A er valgt. Velg ett punkt til.» etter første valg (motoren sender `selectedNames` og `next`; bare innebygde planverktøy har neste-steg, egne og 3D-verktøy viser navn + vanlig hint). Løst 2026-12-08. | [agent] (5) |
| A42 | 3D: designets tegning (trinnvis gjennomsiktighet, radialt kulefyll, stiplede skjulte kanter). | Bygget 2026-12-08 i to runder: trinnvis gjennomsiktighet, radialt kulefyll, stiplede skjulte kanter, ingen ytre boks, glisnere nett (10/9 linjer), blekk-akser med få merker, kursive STIX-navn med lapp, gulv som tones ut. Avvik [agent]: aksetall også negative (−4, −2); navn på flater står ved nettets høyeste hjørne; kameraet er uendret; ingen kollisjonshåndtering for etiketter. | [agent] (5/6a) |
| A43 | Steg for steg: definisjoner med matte kuttes med … ved 640 px. | Akseptert i natt. Backlog. | [agent] (5) |
| A44 | «Lag nytt verktøy» og «Administrer verktøy». | Koblet ut 2026-12-08 [bruker] med `CUSTOM_TOOLS_ENABLED = false` i `ui/src/flags.ts`. Koden, Rust-delen og filformatfeltet ligger igjen; flagget står i UI, ikke i Rust-kontrakten [agent]. | [agent] (5) |
| A45 | Standardstil for nye objekter. | Etter designet: frie punkter `blekk` fylt prikk, avhengige `blekk-dempet`; kurve 1 `matte` heltrukket, 2 `fysikk` stiplet 10 7, 3 punktert, 4 strekpunkt; mangekanter `matte` med svak fyll; kule `fysikk`; kurvenavn ved kurven på (A32 løst). Lagrede dokumenter tolkes som før, men stiplede objekter får 10 7. Vektorer beholder lilla. SVG/PNG-eksport bruker fortsatt systemfont. | [agent] (6a) |
| A46 | Gi nytt navn på Mac med ↩ (designet). | Ikke bundet: Enter åpner definisjonen for redigering, som e2e og vanlig bruk bygger på. F2/Søk+2 på Windows og Chromebook. | [agent] (6b) |
| A47 | «RAD»-merket finnes ikke i designet. | Vises bare når Grader er valgt («Grader»); A34 løst. | [agent] (6b) |
| A48 | ≈ på en CAS-rad (review). | ≈ legger desimalformen i en ny rad i stedet for å regne raden om, så operasjon, svar og `$n`-referanser står. Knappen er en handling, ikke en av/på-bryter. | [agent] (review) |
| A49 | Verditabell uten funksjon (review). | Analyser-menyen vises på alle gyldige rader, og Verditabell ligger alltid der, så punkttabellen kan åpnes uten funksjon. Tall, tekst og punkter får dermed også en Analyser-knapp. | [agent] (review) |
| A50 | Storskjerm utenfor Python (review). | Visning lovet større tekst og tykkere streker overalt. Storskjerm gir nå +4 px tekst i hele appen og 1,5 ganger tykkere streker i grafikken. Python får i tillegg sin egen kodestørrelse (26 px), så koden blir ekstra stor der. Rettet 2026-12-08 [bruker]: Pythons egen kodestørrelse er fjernet. Toppfeltet velger normal, kompakt eller to linjer etter faktisk plass (ikke px-bruddpunkter), så det virker med webview-zoom; én linje med Storskjerm + Stor tekst på 1280/1440-vindu. Ikke verifisert i Tauri-appen. | [agent] (review) |
| A51 | Kurvestil ved sletting, kopi og ulikheter (review). | Neste kurve får første ledige par av farge og strek; innskrevne kjeglesnitt og kopier følger samme tur. Redefineres et objekt til en ulikhet, settes streken til automatisk, også om brukeren hadde valgt en selv (filformatet skiller ikke auto fra valgt). | [agent] (review) |
| A52 | Lettlest i Python (review). | Log-akser, snudde akser og punktsett over 3000 punkter vises som originalfiguren; punktsett tynnes aldri. | [agent] (review) |
| A53 | Slett for CAS-rader med feil (review). | Slett ligger fortsatt under Flere. Der Flere ikke vises (rad med feil eller uferdig redigering), står en egen Slett-knapp på raden. | [agent] (review) |

## Ramme for natten

- Tilbakerullingspunkt: tag `for-redesign` (commit før første kodeendring).
- **Ferdig når:** alle 44 flater er bygget eller har et begrunnet avvik her, berørte tester er grønne, og hver bølge har skjermbilder av appen ved siden av referansen.
- **Stopp når:** en bølge ikke konvergerer etter to rettingsrunder, eller disk under 20 GB.
- **Prioritet hvis natten tar slutt:** 1) fundament og toppfelt, 2) Graf/Utforsk og CAS, 3) Python, Kalkulator, Sannsynlighet, 4) dialoger og Innstillinger, 5) Regneark, 3D, 6) Geometriens verktøykolonne (største nybygg).

## Bølger

| Bølge | Spor | Status |
|---|---|---|
| 1 | F: tokens, fonter, basisstil. R: Rust/kontrakt (8 arbeidsområder, nye innstillinger) | flettet (e981f8b, bcf9b2f) |
| 2 | Skall: toppfelt, Visning, Arkiv, faste oppsett, panelhode, harness | flettet (ca89835) |
| 3 | P: Python. G: Graf/Utforsk og CAS. K: Kalkulator og Sannsynlighet | flettet |
| 4 | R: Regneark. D: Innstillinger, Kommandohjelp, dialoger, høyreklikk, Lag nytt verktøy | flettet (52d3e2b) |
| 5 | Geometri (verktøykolonne, varianter, Alle verktøy, hjelpepille, Steg for steg) og 3D | flettet (e7c3846) |
| 6 | a: standardstil for objekter (Rust + tegning). b: objektmeny, hurtigtaster, vinkelmerke | flettet (1f99f64) |
| Review | Codex, tre moduler: 28 funn, 26 unike, alle rettet (P7 delvis: aksetype lagt til i figurbeskrivelsen). 12 har egen test (S1–S3, S6, P1–P3, R1–R5), resten er bare bygget og typesjekket | flettet (ccda77d, a77a964, 091bb51, dbc9098) |

## Brukerens gjennomgang 2026-12-08

Avgjort av brukeren **[bruker]**:
- A9: designkildene pushes til det offentlige repoet.
- A5: eksamenskoden blir liggende som død kode til den trengs igjen.
- A6: gamle filer er ikke relevante; feltene kan fjernes.
- A48, A51, A17, A23, A26, A28, A53: godkjent. A25: 50/50 er ok. A43: avkorting gir mening.
- A2/A3: riktig; designsystemet kan endres under iterasjon.
- A14: alle brøker skrives med vannrett brøkstrek, aldri skrå kompakt visning.
- A33: Verditabell er et pedagogisk verktøy for alternativ representasjon av en funksjon.

Nye oppgaver fra brukeren **[bruker]**:
- A7: runde på mattefont og inndatafont med tanke på universell utforming.
- A20: tekststørrelsen skal kunne stilles inn.
- A24: Nylige filer kan høre hjemme på en startskjerm.
- A27/A52: vurder Lettlest også for søyle-, kake- og fleraksefigurer, log-akser og store punktsett (Python).
- A30: Sannsynlighet viser 5 gjeldende siffer; Regneark 2 desimaler som standard; begge kan settes i Innstillinger.
- A36: innstilling for innrykk i Python, 4 som standard.
- A42: 3D-tegningen etter designet skal implementeres.
- A10–A13: syntaksfarger behandles separat i designsystemet.
- A40: verktøy i 3D er åpent for endring.

Svar på de åpne punktene **[bruker]**:
- A16: tilstanden etter (Regneark som eget arbeidsområde, lagret som «regneark») er riktig.
- A22: brukeren skal kunne tilpasse panelbredden; de faste verdiene er standard.
- A41: hjelpepillen sier hva som er valgt og neste steg («A er valgt. Velg ett punkt til.»), som foreslått.
- A42: implementeres av en Sonnet-agent.
- A44: «Lag nytt verktøy» og «Administrer verktøy» brukes lite; kobles ut, og koden blir liggende død som eksamensmodus.
- A46: Enter = gi nytt navn (Finder) skal ikke kopieres; Enter beholder redigering.
- A49: står som nå; tas i en større diskusjon om siste versjon av UI/UX.
- A50: Pythons ekstra kodestørrelse under Storskjerm fjernes, og toppfeltet holdes på én linje.
- A53 (Q1): Slett er synlig på alle lagrede CAS-rader igjen, som lærerne fikk svar om (i tillegg til under Flere).
- A20 (Q2): tekststørrelsen skal kunne stilles finere: standardtrinn som kan overstyres.
- A33 (Q3): Verditabell er god nok som den er; designets ekstra valg bygges ikke nå.

Avklaringer 2026-12-08, runde 2:
- A10–A13 [bruker]: syntaksfarger i Python følger palett P1 (fagfarger: teal, rav, blått for tall; nøkkelord fete i tekstfarge; kursive kommentarer; feil med bølget understrek).
- A27/A52 [bruker]: Lettlest bytter aldri figurtype (oppgaver etterspør typen). Lettlest beholder matplotlibs visning og tilpasser bare for universell utforming, slik linjefigurene gjør. Log-akser beholder 10ⁿ-merkene. To y-akser og store punktsett: brukeren er usikker; forslag på vurdering [agent]: én figur med fargede akser, og punktsett med samme merker og tynn hvit kant.
- F1 [bruker]: merkelapp (O1) høyrestilt i CAS-raden; O4 (spør ved tvil) vurderes mot forslaget om å velge definisjon med en lenke for å bruke som likning [agent].
- A24 [bruker]: startvalg (S1) foretrekkes, gjerne som modal ved oppstart, med tydelig lukking. Lukkes den, havner eleven i CAS. Om det skal være modal eller noe annet, diskuteres.
- F1 [bruker]: merkelapp høyrestilt i CAS-raden; tvetydige rader (`a = 3`) blir definisjon med mulighet til å bytte til likning. De forklarende tekstlinjene under svaret i CAS-rader fjernes. Byttet ligger i lappen («Definisjon ▾») i stedet for en tekstlinje [agent], siden tekstlinjene skal bort.
- L4 og L5 [bruker]: enig i forslaget (matplotlibs log-akse beholdes; punktsett med samme merker og tynn hvit kant).
- A24 [bruker]: S2 (nylige filer i tomt panel) foretrekkes, men det S3 gir må også finnes. Arkiv-menyen bak filnavnet er ikke intuitiv; egen menyknapp drøftes.
- A24 [bruker]: menyknapp (☰) helt til høyre i toppfeltet, som åpner samme meny som filnavnet. Bygget. I kompakt toppfelt viker pilen ved filnavnet og navnet kortes til 5em, så feltet holder seg på én linje [agent]. Åpne til den større UI/UX-diskusjonen om toppfeltet: filnavnet som tittel og nytt navn, S2, mappenavn, om ikonene er lette å finne, og Visning og ☰ side om side.
- L3 [bruker]: figurer med to y-akser i Lettlest får bare legend-boksen, inne i plottet, ingen navn ved enden av linjene. Aksetitler med samme merke som linjen og mørkere farge er [agent]-forslag.
- Q11 [bruker]: Lettlest-linjefigurer får heller ikke navn ved enden av linjene; bare forklaringsboksen, og bare når Python har `legend()`. Bygget sammen med L1–L5.
- L1–L5 bygget 2026-12-08: søyler (kant, skravur fra serie to, ingen verdier), kake (mønster, hvite skillelinjer), to y-akser (én figur, fargede akser, forklaring inne i plottet), log (10ⁿ beholdt), scatter (alfa fra Python beholdes, samme størrelse med matplotlibs kant, hvit kant bare uten alfa og ≤ 500 punkter). Valg [agent]: plassering hentes fra matplotlibs layout i stedet for et estimat; scatter med fargekart eller ulike farger/størrelser vises som original; over 20 000 punkter (10 000 med alfa) vises originalen.
- A7 [bruker] 2026-12-08: matte vises med MathML og STIX Two Math (KaTeX `output: "mathml"`), som standard, ikke bak en innstilling. Testet i Playwright-WebKit og -Chromium med ekte motorsvar: brøker og røtter blir tydeligere; feil som må rettes: luft ved parenteser i Chromium, luft etter = foran fortegnsminus, vektorpil.
- F1 del 2 bygget 2026-12-08. [bruker]: tolkningen lagres som eget felt i filen (B); `a = 3` er definisjon som standard; ved tvil spør appen (O4). [agent]: tvil = navnet er definert tidligere (i CAS eller som objekt), navnet er x/y/z, eller funksjonen finnes; `x = 2x − 3` er alltid likning; en uklar rad vises som uløst likning til eleven velger; formatversjonen er ikke økt.
