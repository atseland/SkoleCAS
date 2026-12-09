# Én flate for CAS og grafikk: funn fra Codex som venter (2026-12-08)

Kilde: to safe-to-merge-reviewer fra Codex av grenen `t3/cas-verktoy-rader-eksakt-maaling` mot main,
2026-12-08. **Brukerens valg:** sammenslåingen flettes inn, og herding og større testing
defineres etterpå på main. Funnene under ble vurdert av orkestratoren som ikke blokkerende,
fordi de ikke er verre enn main i vanlig bruk eller ikke kan miste arbeid. Alle er lest i koden
(påstanden er sannsynlig), men ingen er gjenskapt i appen. A = review av motor og dokument,
B = review av brukerflate og svarvisning.

Rettet før fletting (commit `5fd9391`): A2 (slett rad tok punkter en regnerad brukte),
A10 (verktøy i CAS ga nytt punkt navnet til en CAS-rad), B1 (verktøykolonnen ble ikke byttet
ved fanebytte CAS ↔ Geometri), B2 (utkast nederst i CAS havnet over en ny figurrad), B5
(`{x = 1, y = 2}` ble vist som `x = 1 ∨ y = 2`), B8 (minus etter `!` og `⌋` ble satt som fortegn).

## Status 2026-12-09

Sjekket mot koden ved opprydding ([gjenstar.md](../../gjenstar.md) har de åpne). Tabellen «Venter» under er uendret og viser stillingen 2026-12-08.

| Kode | Status | Bevis |
|---|---|---|
| A3 | **Rettet** | Raden holder objektets id i minnet; filen lagrer navn og leser det om til id (commit `961fb84`; `crates/skolecas-api/tests/cas_tool_rows.rs:126` og `:143`) [kode]. |
| A9/B3 | **Rettet** | `a11y_tool_pick` (`crates/skolecas-api/src/a11y.rs:518`) kaller `pick_in`, som i CAS går gjennom `as_cas_row` og `adopt` (`session/tools.rs:76–107`). `cas_every_object.rs:244–255` plukker to punkter med `a11y_tool_pick` og får raden `a := Linjestykke(A, B)`; ett angresteg tar alt [kode]. Beskrivelsen i tabellen under («går rett til `plane_pick`») stemmer ikke lenger. |
| A7 | Åpen | Ikke gjenskapt; ingen lagret «ønsket vist» (se H3 i [en-flate-backlog.md](../2026-12-09/en-flate-backlog.md)) [docs]. |
| A5 | Åpen | Ikke gjenskapt; ingen test med `cos(60)` i `crates/skolecas-api` [docs]. |
| B4 | Åpen | `number_only` i `crates/skolecas-api/src/cas_rows.rs:1331` skjuler øyet for alle svar som er et tall uten frie symboler, også `Deriver(2x + 3)` [kode]. |
| B7 | Uklart | `speak_answer` (`crates/skolecas-api/src/a11y/speech.rs:691`) deler på « ∨ », men om ≈-svar tolkes, er ikke sjekket [docs]. |
| A4, A6, A8, A11, B6 | Åpne | Ikke sjekket ved opprydding utover at de ikke står som rettet i git-loggen [docs]. |

## Avvist

| Kode | Funn | Grunn |
|---|---|---|
| A1 | Slett rad fjerner også punkter laget i Geometri-fanen | **Brukerens valg (Q5):** punktene som står under raden som «Nye punkter», går med raden; ett angresteg tar alt tilbake. Testen `deleting_a_typed_row_takes_unlisted_points_from_another_tab_and_one_undo_restores_all` dekker det. Ordet «Nye» passer dårlig for punkter fra en annen fane; vurder ordlyden. |

## Venter

| Kode | Funn | Str. | Notat |
|---|---|---|---|
| A3 | Raden peker på objektet med navn, ikke id | M | Gis en vist funksjon nytt navn i Graf og et nytt objekt tar det gamle navnet, kan raden overskrive eller slette det nye ved ny utregning eller sletting. `session/rows.rs`. Knytt raden til objektets id, eller oppdater koblingen ved navnebytte. |
| A4 | Eksakt måling slår opp figurens parametre i CAS-radens navnerom | M | `t = 1`, `A = (t, 0)` i Graf og `t := 3` i CAS: `Avstand(A, B)` gir 3, ikke 1. `cas_rows.rs` rundt `measured`. |
| A5 | Eksakte koordinater i gradmodus | S | `A = (cos(60), 0)` i gradmodus måles som 60 radianer. Konverter koordinatuttrykket før det settes inn. |
| A6 | Senere funksjonsdefinisjoner når tidligere rader | M | `f(2)` på rad 1 og `f(x) := x^2` på rad 2: rad 1 får 4, fordi den viste funksjonen ligger i konstruksjonen. Arbeidsloggen viser ikke veien. |
| A7 | Automatisk visning prøves ikke igjen etter retting | S | `f(x) := a*x` uten `a`, så rettet til `2*x`: grafen kommer ikke før eleven trykker øyet. Skill skjulevalg fra mislykket visning. |
| A8 | Skjul en graf som en annen bruker | S | `g(x) := f(x) + 1`, skjul `f`, vis igjen: avvises fordi navnet er tatt. Behold koblingen og slå synligheten av og på. |
| A9/B3 | Tastaturvalg av objekter lager ingen CAS-rad | M | `a11y_tool_pick` går rett til `plane_pick` og hopper over `adopt`. Trenger delappen i RPC-en (kontraktendring). Viktig for universell utforming. |
| A11 | `$1` og `#1` til en sirkelrad gir `Sirkel(A, B)`, ikke likningen | S | `figure_outcome` endrer bare visningen. |
| B4 | Øyeknappen mangler for konstante funksjoner | S | `Deriver(2x + 3)` gir 2; main kunne tegne `y = 2`. `numberOnly` ser bare på svaret. |
| B6 | Løsningen av et likningssett kan ikke limes inn igjen | S | Markdown-eksporten skriver `x = 1, y = 2`, som parseren avviser. Gi en kopierbar form. |
| B7 | Skjermleser og desimalsvar med ∨ | S–M | `x ≈ -1.414 ∨ x ≈ 1.414` kan ikke leses av `speak_answer`, så råteksten leses. Les «omtrent lik» og «eller». |
