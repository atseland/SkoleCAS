# Gap-analyse: SkoleCAS mot studiene og læreplanen

Dato: 2026-12-03, statusene oppdatert mot koden 2026-12-08 og rettet for én flate 2026-12-09 (Graf, Geometri og Utforsk er fjernet, se [en-flate.md](en-flate.md); delappene er nå `cas`, `threeD`, `sheet`, `python`, `probability`, `calculator`). Åpne punkter fra denne analysen står også i [gjenstar.md](gjenstar.md). Kilder: `docs/study/classic6.md`, `docs/study/calculator-suite.md`, `docs/*.md`,
`crates/skolecas-cas/LIMITATIONS.md`, kommandoregisteret `crates/skolecas-expr/src/commands.rs` (`COMMANDS`), hjelperegisteret
`crates/skolecas-api/src/commands_help/registry.rs`, `ui/src/layout.ts`, `ui/src/tools.ts`, `ui/e2e/*.test.mjs`. Ingen kode er endret, ingen tester er kjørt.

**Status:** *Finnes* = implementert og dekket av kode eller e2e-test. *Delvis* = noe av funksjonen finnes,
resten mangler. *Mangler* = finnes ikke i registeret eller UI-et. Studienes punkter merket «(fra offentlig
kunnskap)» er ikke verifisert mot appen; de er vurdert ut fra det de beskriver.

## 1. Studiefunksjoner → status

### 1a. Classic 6, prioritering (seksjon 9)

| Funksjon | Status | Bevis |
|---|---|---|
| **Må ha:** sammenkoblede visninger (CAS-logg ↔ grafikk ↔ regneark; algebrapanelet Utforsk er fjernet) | Finnes | `ui/src/layout.ts` (PRESETS); ARCHITECTURE «Én objektmodell»; e2e `sheet.test.mjs`: «lar celler følge glidere, og objekter følge celler» |
| **Må ha:** inntasting med kommandoer, norske navn + engelske aliaser | Finnes | `registry.rs`, f.eks. `&["Løs", "Solve"]`; e2e `autocomplete.test.mjs` |
| **Må ha:** verktøylinje med geometriverktøy og hjelpelinje | Finnes | `layout.ts` (grupper per delapp); `tools.ts`; 54 `hint.*`-nøkler i `i18n/nb.json` |
| **Må ha:** CAS-rader, eksakt/numerisk, `$n`-referanser, substitusjon | Finnes | e2e `cas.test.mjs`: «regner ut CAS-rader, og $1 følger raden over»; `Substituer`, `Numerisk`; `CasSubstituteDialog.tsx` |
| **Må ha:** glidere med animasjon og synlighetsbetingelser | Finnes | `components/SliderControl.tsx` (spill/pause); e2e «skjuler objekter etter vilkår» |
| **Må ha:** tilgjengelighet fra start (roller, etiketter, tastatur) | Delvis | `docs/universell-utforming.md`; e2e `a11y-axe.test.mjs` og `a11y.test.mjs`. VoiceOver og NVDA/JAWS er ikke prøvd («Kjente mangler») |
| **Må ha:** eksport PNG/SVG og eget format | Finnes | e2e `settings.test.mjs`: «eksporterer SVG … PNG og tekstfiler»; `.skcas` i ARCHITECTURE |
| **Må ha:** eksamensmodus (låst, begrenset deling) | Finnes | `docs/eksamensmodus.md`; e2e `settings.test.mjs`: «kjører eksamensmodus med banner, sperrer og logg» |
| **Bør ha:** regneark med formelreferanser og fylling | Finnes | e2e `sheet.test.mjs`: «skriver, regner ut og fyller formler med relative referanser». Fylling mot høyre krever peker (kjent mangel) |
| **Bør ha:** sannsynlighetspanel med fordelingsvisning | Finnes | `ProbabilityDistribution.tsx`; e2e `probability.test.mjs` |
| **Bør ha:** egenskapsdialog med faner | Delvis | `SettingsProperties.tsx`: fire faner (Grunnleggende, Farge, Stil, Avansert). Ingen egen Algebra-fane |
| **Bør ha:** lag (nivåer) | Finnes | `props.layer` 0–9 i `SettingsProperties.tsx`; `geo/style.rs` (`layer: u8`) |
| **Bør ha:** perspektiver som kan lagres og byttes | Delvis | Delapp og om grafikken vises lagres med dokumentet (`restoreLayout` i `layout.ts`; e2e «lagrer utsnitt og paneler med dokumentet»). Navngitte perspektiver finnes bare i motoren (`skolecas-api/src/perspectives.rs`, `perspectiveApi` i `ui/src/dynamicsApi.ts`); ingen UI bruker dem (`PerspectiveMenu.tsx` er borte) |
| **Bør ha:** innstillinger for avrunding, vinkelenhet, språk | Finnes | e2e: «avrunder verdiene som vises», «sin(30) = 0,5 i gradmodus», «husker språk og skriftstørrelse» |
| **Kan ha:** 3D med kamera og flater | Finnes | `docs/kjeglesnitt-og-3d.md`; `ui/e2e/space.test.mjs` |
| **Kan ha:** Grafikk 2 | Finnes | `layout.ts` (`graphics2`); `Workspace.tsx` rendrer `GraphicsView view="graphics2"` |
| **Kan ha:** dynamisk farge | Finnes | `ColorRule` i `skolecas-geo/src/actions.rs`; `Farge`-kommandoen; `dynamicColour` i `SettingsProperties.tsx` |
| **Kan ha:** tekst i grafikk | Finnes | `components/GraphicsTexts.tsx`; e2e «tegner tekster og glidere i grafikkfeltet» |
| **Kan ha:** regresjon og statistikkpanel med boksplott | Delvis | Regresjon er algebrakommandoer (`RegLin`, `RegPoly` osv.). `SheetStatsDialog.tsx` («Histogram og boksplott», `sheet.stats.plot`); histogram og boksplott er ikke kommandoer |
| **Kan ha:** delingslenker | Mangler | Bevisst utelatt; lokal lagring er prinsippet (ARCHITECTURE) |

### 1b. Classic 6, funksjonsseksjoner

| Funksjon | Status | Bevis |
|---|---|---|
| Delapper: CAS (med grafikk og planverktøy), 3D, Regneark, Sannsynlighet, Kalkulator, Python | Finnes | `APPS` i `ui/src/generated/contract.ts` (cas, threeD, sheet, python, probability, calculator), `SubApp` i `crates/skolecas-doc/src/model.rs` og `PANELS` i `layout.ts`. Graf og Geometri finnes ikke som egne delapper; gamle filer åpnes i CAS |
| Perspektiver med flere paneler samtidig, dra/dokke | Delvis | Hver delapp har faste paneler (`PRESETS` i `layout.ts`); grafikken kan skjules og bredden dras (`widthOf`). Ingen dokking, og `togglePanel`/`weight` finnes ikke lenger |
| Verktøy: Flytt, Punkt, Linje, Vinkelrett/parallell | Finnes | `layout.ts` (`perpendicular`, `parallel`) |
| Median i trekant, aksedeling | Finnes | `median` og `angleBisector` i `layout.ts` (gruppen `group.triangle`) |
| Mangekant og regulær mangekant | Finnes | `polygon`, `regularPolygon` i `layout.ts` |
| Sirkel med tre punkter, sirkel med radius | Finnes | `circle3`, `circleRadius` i `layout.ts` |
| Kjeglesnitt (ellipse, hyperbel, parabel), fem punkter | Finnes | `ellipse`, `hyperbola`, `parabola`, `conic5`; e2e `conics.test.mjs` |
| Vinkel, avstand, areal, stigning | Finnes | `angle`, `distance`, `area`, `slope` i `layout.ts` |
| Speiling, rotasjon, translasjon, skalering | Finnes | `reflect`, `rotate`, `translate`, `dilate`; `Speil`, `Roter`, `Forskyv`, `Skaler` i registeret |
| Glidebryter, flytt grafikkfelt | Finnes | `slider`; `ytelse.test.mjs: bevegelser` |
| Bue, sektor, tekstverktøy som verktøy | Finnes | `arc`, `arc3`, `sector`, `sector3`, `text` i `layout.ts` |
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
| 2. Sidebar med få ikoner for paneler | Fjernet | Ingen sidebar (ingen treff på «sidebar» i `ui/src/components` eller `layout.ts`); panelene følger delappen (`PRESETS` i `layout.ts`), og CAS-flaten har verktøykolonnen i grafikken |
| 3. Ulagrede data-varsel (Lagre / Ikke lagre / Avbryt) | Finnes | `CloseDialog.tsx`; e2e «lagrer fra spørsmålet når vinduet lukkes» |
| 4. Algebrapanel med forslag og spesielle punkter | Delvis | Algebrapanelet (Utforsk) er fjernet; CAS-loggen har tatt over. Forslag finnes (`CompletionLayer.tsx`, e2e «foreslår Løs»). Forslag for nullpunkt, skjæring, topp/bunn er ikke verifisert |
| 4b. Eksakt/desimal-veksling | Ikke verifisert | `AlgebraRow.tsx` er borte. Svarformen velges i innstillinger (`prefs.answerForm`, `SettingsPreferences.tsx:243`) og i kalkulatoren (`CalculatorPanel.tsx:341`); en veksling per CAS-rad er ikke funnet i `CasRow.tsx` |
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

## 2. Kommandoer: status

Verifisert mot `commands.rs` (`COMMANDS`), `registry.rs` og UI-nøkler.

| Kommando / funksjon | Status | Merknad |
|---|---|---|
| Lister (`{…}`), `Element`, `Sorter`, `Filtrer`, `Unik`, `Snu`, `Median` | Finnes | `Op::List` i `commands.rs`; `skolecas-geo/src/lists.rs`. Listelengde heter `Antall`; `Lengde` er segment og vektor |
| `Zip` | Mangler | Ingen treff. `Følge` (`Sequence`) finnes |
| Sum, Produkt, Følge | Finnes | `commands.rs` |
| Geometrisk sted (`GeometriskSted`, `Locus`) | Finnes | `skolecas-geo/src/locus.rs`; verktøyet `locus` |
| Spor | Finnes | `skolecas-api/src/trace.rs`; `TraceControls.tsx`. Egenskap ved objektet, ikke en kommando |
| Konstruksjonsforklaring | Finnes | `skolecas-api/src/protocol.rs`; `ProtocolPanel.tsx` |
| Egendefinerte verktøy (makroer) | Finnes | `skolecas-api/src/custom_tools.rs`; `skolecas-geo/src/macros.rs`; `CustomToolDialogs.tsx`; filformat `toolfile.rs` i `skolecas-doc` |
| Grafikk 2 | Finnes | Panel, ikke kommando |
| Dynamiske farger | Finnes | `Farge` med kanaler, `ColorRule` |
| Animasjonseksport | Finnes | GIF og PNG-bilder i zip: `skolecas-api/src/animate.rs`; `AnimationExportDialog.tsx` |
| Vektorregning 2D | Delvis | `Skalarprodukt`, `Projeksjon`, `Vektor`, `Vinkel` finnes. `Kryssprodukt` finnes ikke |
| Matriser | Finnes | `Matrise`, `Determinant`, `Invers`, `Rang`, `Trappeform` i `commands.rs`; `skolecas-geo/src/matrices.rs`. Begrensninger i LIMITATIONS |
| Komplekse tall i UI | Delvis | `i` er en konstant, `KLøs` finnes. Ingen `Re`, `Im`, `Konjugert`, `Arg`, og ingen kompleks visning i grafikk |
| Differensiallikninger | Finnes | `LøsODE` (analytisk), `NLøsODE`, `Retningsfelt` |
| Rekker / Taylor | Finnes | `Taylor` (`Taylorpolynom`), `Rekke` (alias for `Sum`), `GeometriskSum` |
| Trigonometriske likninger i grader | Delvis | Gradmodus finnes. Trig-likninger uten kjent metode avvises, og trig-ulikheter krever intervall (LIMITATIONS) |
| Prosent / vekstfaktor | Finnes | `Prosent`, `Vekstfaktor`, `Helhet` i `commands.rs` |
| Regresjon fra algebralister | Finnes | `RegLin`, `RegPoly`, `RegEksp`, `RegPot`, `RegLog`, `RegLogistisk` (`Op::Regression`) |
| Polynomdivisjon (rest) | Mangler | Ingen treff. `Delbrøk` finnes |
| Vis / Skjul / Farge som kommandoer | Finnes | `Op::Action` i `commands.rs` |
| ZoomInn / ZoomUt / Vinduoppsett som kommandoer | Mangler | Finnes som UI-handlinger |
| Histogram / boksplott som kommando | Mangler | Finnes i regnearkdialogen (`SheetStatsDialog.tsx`) |
| Integral mellom to kurver | Ikke verifisert | Bestemt `Integral` finnes. Areal mellom kurver er ikke sjekket |

`Normal` er både fordelingen og den vinkelrette linjen. Motoren avgjør etter argumentene (tall gir
fordelingen, geometri gir linjen), og hjelpen viser begge (`commands_help/tests.rs`, `DISPATCHED`).

## 3. Forventninger i norsk matematikk (læreplan)

| Trinn | Behov | Status |
|---|---|---|
| 1T | Likninger, ulikheter, faktorisering, lineære systemer | Finnes. Faktorisering av grad ≥ 3 uten rasjonale røtter er ufullstendig (LIMITATIONS) |
| 1T | Funksjoner og grafer, derivasjon | Finnes |
| 1P | Prosent og vekst | Finnes (`Prosent`, `Vekstfaktor`) |
| 1P | Sannsynlighet, kombinatorikk (`nCr`, `nPr`, `Fakultet`) | Finnes |
| R1 | Vektorer i planet, skalarprodukt | Finnes (`Skalarprodukt`, `Projeksjon`); kryssprodukt mangler |
| R1 | Trigonometri i grader og likninger | Delvis |
| R2 | Derivasjon, integrasjon, grenser | Finnes |
| R2 | Differensiallikninger | Finnes (`LøsODE`, `NLøsODE`) |
| R2 | Rekker og Taylor-rekker | Finnes (`Taylor`, `Rekke`) |
| R2 | Matriser og komplekse tall | Matriser finnes; komplekse tall delvis |
| R2 | Kurver (parameter) | Finnes (`Kurve`) |
| S1 | Statistikk, histogram, boksplott | Delvis (regneark; ikke som kommandoer) |
| S1 | Regresjon fra data | Finnes (regneark og `RegLin` m.fl.) |
| S2 | Normal, binomisk, konfidensintervall, hypotesetest | Finnes (e2e `probability.test.mjs`, t-test og intervall) |
| Del 2 på eksamen | Eksamensmodus, utskrift, eksport | Finnes |

## 4. Gjenstående mangler

Den opprinnelige listen «Top 15 anbefalinger for neste bølge» er erstattet av denne. Resten av den
(liste- og regresjonskommandoer, prosent, matriser, Taylor, ODE, sted, spor, konstruksjonsforklaring,
dynamisk farge, manglende verktøy, makroer, animasjonseksport) er bygget. Punktene under er agentens forslag, ikke vedtatt av
brukeren; de står også under «Senere» i [gjenstar.md](gjenstar.md). Kommandonavnene 1–6 er sjekket mot `commands.rs`
2026-12-09: ingen finnes (`Zip`, `Kryssprodukt`, `Konjugert`, `Histogram`, `ZoomInn`, polynomdivisjon). Størrelse: S = én implementer-økt, M = en til to økter, L = flere.

| # | Tiltak | Størrelse |
|---|---|---|
| 1 | `Zip` for lister | S |
| 2 | `Kryssprodukt` | S |
| 3 | `Re`, `Im`, `Konjugert`, `Arg` og kompleks visning | M |
| 4 | Polynomdivisjon med rest | S |
| 5 | Histogram og boksplott som kommandoer | S–M |
| 6 | `ZoomInn`, `ZoomUt`, `Vinduoppsett` som kommandoer | S |
| 7 | PDF-eksport av bilde | M |
| 8 | Trig-ulikheter uten intervall | L |
| 9 | Dokking av paneler | L |

- Gjennomgangen av registeret er gjort med grep på navn. Kommandoer som bare finnes i motoren uten
  registerpost, kan være undervurdert der det er merket «Delvis» eller «Mangler».
- Forslag for «spesielle punkter» i algebrafeltet og areal mellom kurver er ikke verifisert.
