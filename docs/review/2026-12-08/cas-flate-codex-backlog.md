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
