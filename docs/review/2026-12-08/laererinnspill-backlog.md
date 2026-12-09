# Lærerinnspill: backlog (2026-12-08)

Kilde: innspill fra mattelærere i et norsk lærerforum (mai og desember 2026), sammenstilt av brukeren.
Navn er utelatt fordi repoet er offentlig. Status er sjekket i koden 2026-12-08 (lest, ikke kjørt).
Størrelse: S = et par filer, M = flere filer og kanskje kontraktendring, L = ny logikk, XL = eget prosjekt.

**Status 2026-12-09 (sjekket i koden):** noe er startet eller overtatt av én flate; se «Status 2026-12-09» under hver tabell.
F3 og F4 pågår (egne agenter). F2 og F12 er åpne. F1, F7 og F19 er trolig overtatt av én flate og Q10–Q13, men ikke sett i appen.
Åpne punkter fra denne filen står også i [gjenstar.md](../../gjenstar.md).
Merkingen «Brukerens valg» betyr at brukeren har bestemt det 2026-12-08. Resten er forslag.

## Klar når arbeidet starter

| Kode | Punkt | Str. | Notat |
|---|---|---|---|
| F2 | Euler e vises annerledes enn variabelen e | S | `latex.rs`: `Constant::E` og `exp` til `\mathrm{e}`, oppdater latex-forventninger i testene. Sjekk at eksport viser det riktig. Lovet i tråden. |
| F12 | Klikkbart «mente du 2.5» ved desimalkomma | S | Bare UI: knapp i `InputError.tsx`; feilen `decimalComma` bærer allerede rettet tekst og span. |
| F3 | Vindusbytte (alt-tab) skal ikke sende inn halvferdig inntasting | S | **Brukerens valg:** det viktige er at inntastet tekst lagres som tilstand i appen, så teksten står der når man kommer tilbake. Blur-commit finnes i `AlgebraRow.tsx`, `SheetGrid.tsx` og `SheetPanel.tsx` (formellinja), og `onChange` i noen felt. Test først i ekte app hvordan WKWebView rapporterer fokus. |
| F4 | Aksenavn rett i grafikken | M | **Brukerens valg:** aksene har standardnavn x og y i bokser; klikk på boksen gjør at man kan endre teksten. I dag bare i innstillinger (`xLabel`/`yLabel`). Eksamensmodus låser aksenavn. |
| F24 | Løs som ikke finner eksakt svar | M–L | **Brukerens valg:** automatisk numerisk reserve, med tydelig merke om at eksakt løsning ikke ble funnet. Bruk `mark_approximated` og `note` på raden. Avklar om et numerisk svar kan brukes videre i senere rader. Brukeren mener at fullstendigheten (NLøs fant ikke alle løsninger før) er håndtert i dagens numeriske løsning; ikke verifisert. |
| F23a | Verifisere Windows-bygg | S | Kjør `python-selftest.yml` på Windows, og test manuelt på en ekte PC (UI, filvelger, skalering). |

**Status 2026-12-09 for tabellen over:**
- **F2:** åpen. `crates/skolecas-expr/src/latex.rs:16` gir fortsatt `"e"` for `Constant::E` [kode].
- **F12:** åpen. `ui/src/components/InputError.tsx` har bare «Lag glidere»-knappen; ingen knapp for `decimalComma` [kode].
- **F3:** pågår (egen agent i kode).
- **F4:** pågår (egen agent i kode).
- **F24:** ikke bygget [docs]. Numerisk søk finnes for nullpunkter (`crates/skolecas-cas/src/lib.rs:555`), men ikke som reserve i Løs; ikke sjekket videre.
- **F23a:** ikke gjort. `gh run list --workflow python-selftest.yml` gir ingen kjøringer [kode].

## Krever avklaring først

| Kode | Punkt | Str. | Notat |
|---|---|---|---|
| F1 | Skille likning og definisjon i CAS | M | **Brukerens valg:** skal godkjennes visuelt før implementering. `f(x) = 2x+1` er allerede en definisjon i vår CAS; problemet er rader som ser like ut men blir likninger (`as_equation` i `cas_rows.rs`). Kan løses i UI alene. |
| F7 | Knappetrykk vises som kommando | S–M | **Brukerens valg:** avklares på overordnet nivå: gir det mening å ha CAS, Utforsk og geometri som separate faner, eller er det mye kode for liten gevinst? Geometriverktøy skriver allerede `M = Midtpunkt(A, B)` i algebraraden, men den er skjult i geometrioppsettet. CAS-knapper viser bare et merke. |
| F19 | CAS-definisjoner i grafikken | M | **Brukerens valg:** hører til diskusjonen i F7. Avkrysningen «Vis» per CAS-rad finnes. |
| F5 | Regresjon for P-fag | M | **Brukerens valg:** viktig, men ikke nødvendigvis som lag over hele appen; formen må diskuteres. Motor og «legg i grafikk» finnes i regnearkets dialog (`SheetStatsDialog.tsx`, `stats_to_graphics`). |
| F25a | Skjæring kurve–plan i 3D | L | **Brukerens valg:** trenger bedre forklaring før avgjørelse. Forslag: trolig utenfor læreplanen; linje–plan, linje–linje og plan–kule finnes. |

**Status 2026-12-09 for tabellen over:**
- **F1:** trolig overtatt. `a = 5` med et nytt navn spør «Mente du: Definer a = 5 / Likning i a» (Q11), `==` er sjekken og `=` svarer aldri sann/usann (Q13), og `a = 3` etter `a = 5` nektes (Q10, Q13). Se [en-flate.md](../../en-flate.md). Ikke godkjent visuelt av brukeren (kravet i F1) og ikke sett i appen.
- **F7:** trolig overtatt. Egne faner for CAS, Utforsk og geometri finnes ikke lenger (`SubApp` i `crates/skolecas-doc/src/model.rs` har ikke Graf og Geometri; Utforsk er fjernet), og et verktøytrykk gir en rad med kommandoen som tekst (`crates/skolecas-api/tests/cas_all_tools.rs`, `cas_every_object.rs`) [kode]. Brukerens svar på overordnet nivå er gitt ved at én flate ble valgt.
- **F19:** trolig overtatt. CAS-raden har øye for å vise i grafikken, og alt som kan tegnes vises ved Enter (en-flate.md, «Vis ved Enter») [docs].
- **F5:** åpen, formen er ikke avgjort (V6 i gjenstar.md). `SheetStatsDialog.tsx` finnes [kode].
- **F25a:** åpen, venter på forklaring og valg (V7 i gjenstar.md).

## Kanskje

| Kode | Punkt | Notat |
|---|---|---|
| F6 | Flytte og lukke paneler | **Brukerens valg:** «kanskje»; trolig løst ved at appen har en annen layout enn GeoGebra. |
| F21 | Avbryt tung beregning | **Brukerens valg:** «kanskje»; tidsgrenser i Rust tar det meste. Mulig liten spinner som vises etter 1 s når noe tar tid. |

## Senere

| Kode | Punkt | Notat |
|---|---|---|
| F20a | Lineær tekst og «kopier som tekst» for leselist | **Brukerens valg:** viktig, men ikke i første release; egen diskusjon. Str. L. Må prøves med leselist og ekte bruker. |
| F23b | macOS App Store | **Brukerens valg:** del av en senere release; brukeren har kontoen klar hos Apple. Krever sandkasse, sertifikater og gjennomgang. |

## Bygges ikke

| Kode | Punkt | Notat |
|---|---|---|
| F20b | Egen konvertering til matematikk-punktskrift | **Brukerens valg:** enig i å ikke bygge. Leselist-programvaren konverterer selv; appen leverer lineær tekst (F20a). |
| F25b | Skjæring kurve–kurve og kurve–flate i 3D | Forslag: XL, ikke prioritert. |

## Allerede løst (svar i tråden)

Trig-likninger med intervall, definisjonsmengde (`f(x) := 1/x, x > 0`), feilmeldinger med koder og
«ingen reelle løsninger», gradinnstilling for hele appen, `**` som potens, funksjon med start og slutt,
klikk på CAS-resultat setter inn referanse, sletteknapp per CAS-rad, regneark med x/y-overskrifter tegner
ikke y=x, visning av navn og verdi på punkter, Python i appen.

Ikke undersøkt: om siste CAS-rad kan scrolles opp på tavla, og om en hjelpeboks dekker svaret.
