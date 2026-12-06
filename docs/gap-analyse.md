# Gap-analyse: SkoleCAS mot studiene og læreplanen

Dato: 2026-12-03. Kilder: `docs/study/classic6.md`, `docs/study/calculator-suite.md`, `docs/*.md`,
`crates/skolecas-cas/LIMITATIONS.md`, `crates/skolecas-api/src/commands_help/registry.rs` (146 kommandoer og
funksjoner), `ui/src/layout.ts`, `ui/src/tools.ts`, `ui/e2e/*.test.mjs`. Ingen kode er endret, ingen tester er kjørt.

**Status:** *Finnes* = implementert og dekket av kode eller e2e-test. *Delvis* = noe av funksjonen finnes,
resten mangler. *Mangler* = finnes ikke i registeret eller UI-et. Studienes punkter merket «(fra offentlig
kunnskap)» er ikke verifisert mot appen; de er vurdert ut fra det de beskriver.

## 1. Studiefunksjoner → status

### 1a. Classic 6, prioritering (seksjon 9)

| Funksjon | Status | Bevis |
|---|---|---|
| **Må ha:** sammenkoblede visninger (algebra ↔ grafikk ↔ CAS/regneark) | Finnes | `ui/src/layout.ts` (PRESETS); ARCHITECTURE «Én objektmodell»; e2e `sheet.test.mjs`: «lar celler følge glidere, og objekter følge celler» |
| **Må ha:** inntasting med kommandoer, norske navn + engelske aliaser | Finnes | `registry.rs`, f.eks. `&["Løs", "Solve"]`; e2e `autocomplete.test.mjs` |
| **Må ha:** verktøylinje med geometriverktøy og hjelpelinje | Finnes | `layout.ts` (grupper per delapp); `tools.ts`; 41 `hint.*`-nøkler i `i18n/nb.json` |
| **Må ha:** CAS-rader, eksakt/numerisk, `$n`-referanser, substitusjon | Finnes | e2e `cas.test.mjs`: «regner ut CAS-rader, og $1 følger raden over»; `Substituer`, `Numerisk`; `CasSubstituteDialog.tsx` |
| **Må ha:** glidere med animasjon og synlighetsbetingelser | Finnes | `components/SliderControl.tsx` (spill/pause); e2e «skjuler objekter etter vilkår» |
| **Må ha:** tilgjengelighet fra start (roller, etiketter, tastatur) | Delvis | `docs/universell-utforming.md`; e2e `a11y.test.mjs`. VoiceOver og NVDA/JAWS er ikke prøvd («Kjente mangler») |
| **Må ha:** eksport PNG/SVG og eget format | Finnes | e2e `settings.test.mjs`: «eksporterer SVG … PNG og tekstfiler»; `.skcas` i ARCHITECTURE |
| **Må ha:** eksamensmodus (låst, begrenset deling) | Finnes | `docs/eksamensmodus.md`; e2e `settings.test.mjs`: «kjører eksamensmodus med banner, sperrer og logg» |
| **Bør ha:** regneark med formelreferanser og fylling | Finnes | e2e `sheet.test.mjs`: «skriver, regner ut og fyller formler med relative referanser». Fylling mot høyre krever peker (kjent mangel) |
| **Bør ha:** sannsynlighetspanel med fordelingsvisning | Finnes | `ProbabilityDistribution.tsx`; e2e `probability.test.mjs` |
| **Bør ha:** egenskapsdialog med faner | Delvis | `SettingsProperties.tsx`: fire faner (Grunnleggende, Farge, Stil, Avansert). Ingen egen Algebra-fane |
| **Bør ha:** lag (nivåer) | Finnes | `props.layer` 0–9 i `SettingsProperties.tsx`; `geo/style.rs` (`layer: u8`) |
| **Bør ha:** perspektiver som kan lagres og byttes | Delvis | Paneloppsett lagres med dokumentet (e2e «lagrer utsnitt og paneler med dokumentet»). Navngitte perspektiver som kan byttes mangler |
| **Bør ha:** innstillinger for avrunding, vinkelenhet, språk | Finnes | e2e: «avrunder verdiene som vises», «sin(30) = 0,5 i gradmodus», «husker språk og skriftstørrelse» |
| **Kan ha:** 3D med kamera og flater | Finnes | `docs/kjeglesnitt-og-3d.md`; `ui/e2e/space.test.mjs` |
| **Kan ha:** Grafikk 2 | Finnes | `layout.ts` (`graphics2`); `Workspace.tsx` rendrer `GraphicsView view="graphics2"` |
| **Kan ha:** dynamisk farge | Mangler | Ingen treff i registeret, `props`, `geo/style.rs` eller UI |
| **Kan ha:** tekst i grafikk | Finnes | `components/GraphicsTexts.tsx`; e2e «tegner tekster og glidere i grafikkfeltet» |
| **Kan ha:** regresjon og statistikkpanel med boksplott | Delvis | `SheetStatsDialog.tsx` («Histogram og boksplott», `sheet.stats.plot`). Ikke som algebrakommando |
| **Kan ha:** delingslenker | Mangler | Bevisst utelatt; lokal lagring er prinsippet (ARCHITECTURE) |

### 1b. Classic 6, funksjonsseksjoner

| Funksjon | Status | Bevis |
|---|---|---|
| Delapper: Grafikk, Geometri, 3D, CAS, Regneark, Sannsynlighet | Finnes | `layout.ts` `APPS` (graph, geometry, threeD, cas, probability, calculator) og `PANELS` |
| Perspektiver med flere paneler samtidig, dra/dokke | Delvis | `layout.ts` `togglePanel`, `weight`; ingen dokking, bare sidestilling og størrelse |
| Verktøy: Flytt, Punkt, Linje, Vinkelrett/parallell | Finnes | `layout.ts` (`perpendicular`, `parallel`) |
| Median i trekant, aksedeling | Delvis | Aksedeling = `angleBisector`. Ingen `tool.median` i `i18n` og ingen `Median`-kommando for trekanter (`Median` finnes kun som statistikk) |
| Mangekant og regulær mangekant | Finnes | `polygon`, `regularPolygon` i `layout.ts` |
| Sirkel med tre punkter, sirkel med radius | Finnes | `circle3`, `circleRadius` i `layout.ts` |
| Kjeglesnitt (ellipse, hyperbel, parabel), fem punkter | Finnes | `ellipse`, `hyperbola`, `parabola`, `conic5`; e2e `conics.test.mjs` |
| Vinkel, avstand, areal, stigning | Finnes | `angle`, `distance`, `area`, `slope` i `layout.ts` |
| Speiling, rotasjon, translasjon, skalering | Finnes | `reflect`, `rotate`, `translate`, `dilate`; `Speil`, `Roter`, `Forskyv`, `Skaler` i registeret |
| Glidebryter, flytt grafikkfelt | Finnes | `slider`; `ytelse.test.mjs: bevegelser` |
| Bue, sektor, tekstverktøy som verktøy | Mangler | Ingen `tool.*` for disse i `i18n/nb.json` |
| Angre/gjør om, søk | Finnes | `geo/history.rs`; `Header.tsx` |
| Hjelp til kommando (F1) | Finnes | e2e `autocomplete.test.mjs`: «åpner hjelpen … med F1» |
| CAS: `$n`, eksakt/numerisk, substitusjon, grafikk fra rad | Finnes | e2e `cas.test.mjs`: «viser en rad i grafikken, og den følger raden» |
| Regneark: formler, kopiering, referanser | Finnes | `sheet.test.mjs`; `crates/skolecas-sheet` |
| Sannsynlighet: fordelinger, t-test | Finnes | `probability.test.mjs`: binomisk, normal, t-test |
| Egenskaper: stil, linjetykkelse, punktform | Finnes | `props.tab.style` i `SettingsProperties.tsx` |
| Betingelse for synlighet | Finnes | e2e «skjuler objekter etter vilkår» |
| Eksport bilde (PNG, SVG, PDF) | Delvis | PNG og SVG finnes (`skolecas-api/src/svg.rs`, `skolecas-doc/src/export.rs`). PDF finnes ikke |
| Utskrift | Finnes | `SettingsPrint.tsx`; e2e «viser utskriftsvisningen» |

### 1c. Calculator Suite, «Det beste fra Suite» (seksjon bakerst)

| Funksjon | Status | Bevis |
|---|---|---|
| 1. Tydelig app-velger i headeren | Finnes | `layout.ts` `APPS`; `Header.tsx` |
| 2. Sidebar med få ikoner for paneler | Finnes | `SIDE_PANELS` i `layout.ts` (algebra, tools, table, sheet, cas); `Sidebar.tsx` |
| 3. Ulagrede data-varsel (Lagre / Ikke lagre / Avbryt) | Finnes | `CloseDialog.tsx`; e2e «lagrer fra spørsmålet når vinduet lukkes» |
| 4. Algebrapanel med forslag og spesielle punkter | Delvis | Forslag finnes (`CompletionLayer.tsx`, e2e «foreslår Løs»). Forslag for nullpunkt, skjæring, topp/bunn er ikke verifisert |
| 4b. Eksakt/desimal-veksling | Finnes | `AlgebraRow.tsx` linje 108–112 (`o.exact`, `decimalValue`) |
| 5. Glidere for parametre | Finnes | Lages bare eksplisitt: feilen «a, b er ikke definert.» har knappen «Lag glidere a, b» (`InputError.tsx`); e2e «avviser navn som ikke er definert, og lager glidere bare med knappen» |
| 6. Angre/gjør om og zoom i hjørnene | Finnes | `GraphicsView.tsx` (`ZOOM_STEP`); `graphics.zoomIn` / `graphics.zoomOut` i i18n |
| 7. Matematisk tastatur med faner | Finnes | `MathKeyboard.tsx` |
| 8. Eksamensmodus | Finnes | Se 1a |
| 9. Verktøyliste per delapp | Finnes | `PRESETS` i `layout.ts` |
| 10. Eget oppsett for Sannsynlighet og Kalkulator | Finnes | `PRESETS.probability`, `PRESETS.calculator` |
| Verditabell | Finnes | `TablePanel.tsx`; e2e «lager verditabell for f(x) = x^2» |
| Kalkulator | Finnes | `CalculatorPanel.tsx`; e2e «regner eksakt i kalkulatoren» |
| Statistikk og regresjon fra regneark | Finnes | `stats.rs` (`stats_regression`); e2e «finner R² = 1 for eksakte data» |
| Lokal lagring som standard | Finnes | `.skcas` |

## 2. Kommandoer som mangler i registeret

Verifisert mot `registry.rs` og UI-nøkler. Der noe finnes i motoren uten registerpost, står det i kolonnen.

| Kommando / funksjon | Status | Merknad |
|---|---|---|
| **Liste** (`{…}` som verdi) | Delvis | `Expr::List` finnes i ARCHITECTURE; ingen listekommando i registeret |
| **Element**, **Lengde** på liste | Mangler | `Lengde` finnes kun som segmentlengde (`Geometry`) |
| **Sorter**, **Filter**, **Unik** | Mangler | Ingen treff |
| **Sekvens / Zip** | Mangler | `Følge` finnes, men ingen zip |
| Sum, Produkt, Følge | Finnes | `Lists`-kategorien (`registry.rs`) |
| **Geometrisk sted / Locus** | Mangler | Ingen treff |
| **Spor / Trace** | Mangler | Ingen `tool.trace` og ingen kommando |
| **Konstruksjonsforklaring** | Mangler | Ingen treff |
| **Egendefinerte verktøy (makroer)** | Mangler | Ingen treff utenom `macro_rules!` i `geo/command.rs` |
| **Grafikk 2** | Finnes | Se 1a. Ikke en kommando, men et panel |
| **Dynamiske farger** | Mangler | Ingen treff |
| **Animasjon eksport** (GIF/video) | Mangler | Bare glidernes spill/pause (`SliderControl.tsx`) |
| **Vektorregning 2D** (skalarprodukt, projeksjon, vinkel mellom vektorer) | Delvis | `Vektor` og `Vinkel` finnes. Ingen `Skalarprodukt`, `Projeksjon` eller `Kryssprodukt` i registeret. `Vector.dot` brukes internt |
| **Matriser** | Delvis | `Expr::Matrix` i `skolecas-expr/src/ast.rs`. Ingen `Matrise`, `Determinant`, `Invers` eller matriseproduktet i CAS |
| **Komplekse tall i UI** | Delvis | `i` er en konstant, `KLøs` finnes (`registry.rs`). Ingen `Re`, `Im`, `Konjugert`, `Arg`, og ingen kompleks visning i grafikk |
| **Differensiallikninger / LøsODE** | Mangler | Ingen treff |
| **Rekker / Taylor** | Delvis | `series.rs` gir lukkede former for summer og geometriske rekker. Ingen `Taylor` eller `Rekke` |
| **Trigonometriske likninger i grader** | Delvis | Gradmodus finnes (`calc.degrees`). LIMITATIONS: trig-likninger uten kjent metode avvises. Trig-ulikheter er ikke støttet |
| **Prosent / vekstfaktor** | Mangler | Ingen treff. LIMITATIONS nevner at `r` i `K0(1+r/100)^n` ikke kan isoleres |
| **Regresjon fra algebralister** (`FitLinje`, `FitPoly`, `FitExp` …) | Delvis | Motoren finnes: `skolecas-num/src/regression.rs` (`Fit`, lineær, eksponentiell). Bare via regneark (`stats.rs`). Ingen algebrakommando |
| Median (triangel) | Mangler | Bare statistisk `Median` |
| Polynomdivisjon (rest) | Mangler | Ingen treff. `Delbrøk` finnes |
| Vis / Skjul / Farge / Vinduoppsett / ZoomInn / ZoomUt som kommandoer | Mangler | Finnes som UI-handlinger, ikke som kommandoer |
| Histogram / boksplott som kommando | Mangler | Finnes i regnearkdialogen (`SheetStatsDialog.tsx`) |
| Trig-ulikheter | Mangler | LIMITATIONS: «Ikke støttet ennå» |
| Integral mellom to kurver | Ikke verifisert | Bestemt `Integral` finnes. Areal mellom kurver er ikke sjekket |

**Navnekollisjon (feil å rette):** `Normal` er både alias for `Normalfordeling` (Sannsynlighet) og for
`Normal` (normal/vinkelrett linje, Geometri) i `registry.rs`. Ett av dem må få et annet navn eller en egen
kontekst, ellers blir kommandoen tvetydig.

## 3. Forventninger i norsk matematikk (læreplan)

| Trinn | Behov | Status |
|---|---|---|
| 1T | Likninger, ulikheter, faktorisering, lineære systemer | Finnes. Faktorisering av grad ≥ 3 uten rasjonale røtter er ufullstendig (LIMITATIONS) |
| 1T | Funksjoner og grafer, derivasjon | Finnes |
| 1P | Prosent og vekst | Mangler (se rad over) |
| 1P | Sannsynlighet, kombinatorikk (`nCr`, `nPr`, `Fakultet`) | Finnes |
| R1 | Vektorer i planet, skalarprodukt | Delvis |
| R1 | Trigonometri i grader og likninger | Delvis |
| R2 | Derivasjon, integrasjon, grenser | Finnes |
| R2 | Differensiallikninger | Mangler |
| R2 | Rekker og Taylor-rekker | Delvis |
| R2 | Matriser og komplekse tall | Delvis |
| R2 | Kurver (parameter) | Finnes (`Kurve`) |
| S1 | Statistikk, histogram, boksplott | Delvis (regneark) |
| S1 | Regresjon fra data | Delvis (regneark). Ikke fra algebralister |
| S2 | Normal, binomisk, konfidensintervall, hypotesetest | Finnes (e2e `probability.test.mjs`, t-test og intervall) |
| Del 2 på eksamen | Eksamensmodus, utskrift, eksport | Finnes |

## 4. Top 15 anbefalinger for neste bølge

Størrelse: S = én implementer-økt, M = en til to økter over flere lag, L = flere økter med avhengigheter.

| # | Tiltak | Størrelse | Berører |
|---|---|---|---|
| 1 | Rett navnekollisjonen `Normal` (sannsynlighet vs. geometri) | S | `skolecas-api/commands_help/registry.rs`, `skolecas-geo` |
| 2 | Listefunksjoner: `Element`, `Lengde` (liste), `Sorter`, `Filter`, `Unik`, `Sekvens`/`Zip` | M | `skolecas-expr`, `skolecas-cas`, `skolecas-api` (registry), `skolecas-geo` |
| 3 | Regresjon som algebrakommandoer (`FitLinje`, `FitPoly`, `FitExp`, `FitPot`, `FitLog`) med graf-resultat | S–M | `skolecas-num/regression.rs`, `skolecas-api/stats.rs`, registry, `skolecas-geo` |
| 4 | Prosent og vekst: `Prosent`, `Vekstfaktor`, isolering av `r` i `K0(1+r/100)^n` | S | `skolecas-cas/solve.rs`, registry |
| 5 | Trig-likninger i grader med periodisk løsning (`x = … + k·360°`) og enkle trig-ulikheter | M–L | `skolecas-cas` (`solve.rs`, `inequality.rs`), LIMITATIONS |
| 6 | Matriser: `Matrise`, `Determinant`, `Invers`, matriseprodukt, Gauss-reduksjon | M | `skolecas-expr` (`Expr::Matrix`), `skolecas-cas`, `skolecas-api` |
| 7 | Vektorregning 2D: `Skalarprodukt`, `Projeksjon`, vinkel mellom vektorer | S | `skolecas-geo/angles.rs`, registry |
| 8 | Taylor og rekker: `Taylor`, `Rekke`, bruk av `series.rs` | M | `skolecas-cas` (`calculus.rs`, `series.rs`) |
| 9 | Geometrisk sted (`Locus`) og Spor (`Trace`) med animasjon | L | `skolecas-geo`, `skolecas-api/draw.rs`, `ui/components/GraphicsView.tsx` |
| 10 | Konstruksjonsforklaring (liste over steg, eksporterbar) | M | `skolecas-geo/construction.rs`, `skolecas-api`, ny UI-panel |
| 11 | Differensiallikninger: `LøsODE` (separable og lineære analytisk, RK4 numerisk) | L | `skolecas-cas`, `skolecas-num`, registry |
| 12 | Dynamisk farge og synlighetskommandoer (`Farge`, `Vis`, `Skjul`) | M | `skolecas-geo/style.rs`, `skolecas-api/props.rs`, `SettingsProperties.tsx` |
| 13 | Manglende verktøy i verktøylinjen: median i trekant, bue og sektor, tekstverktøy | S–M | `skolecas-geo/tools.rs`, `ui/src/tools.ts`, `layout.ts`, i18n |
| 14 | Egendefinerte verktøy (makroer) med lagring i `.skcas` | L | `skolecas-geo`, `skolecas-doc`, `ui/components/ToolsPanel.tsx` |
| 15 | Navngitte perspektiver som kan lagres og byttes, og animasjonseksport (GIF) | M | `ui/src/layout.ts`, `skolecas-doc`, `skolecas-api/export.rs` |

## 5. Begrensninger i denne analysen

- Ingen av testene er kjørt. Statusene bygger på navn i e2e-filer, registeret og kildekoden, ikke på kjøring.
- Studienes punkter merket «(fra offentlig kunnskap)» er ikke verifisert mot appen.
- Gjennomgangen av registeret er gjort med grep på navn. Kommandoer som bare finnes i motoren uten
  registerpost, kan være undervurdert der det er merket «Delvis» eller «Mangler».
- Forslag for «spesielle punkter» i algebrafeltet og areal mellom kurver er ikke verifisert.
