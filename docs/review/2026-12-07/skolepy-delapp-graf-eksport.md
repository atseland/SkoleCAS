# Backlog fra review av grenen `t3/skolepy-delapp-graf-eksport` (2026-12-07)

Uavhengig review i to runder (`7af8cd3` og `a47dfb0`). Det som ble rettet, står i git-loggen. Funnene under
er ikke rettet, etter brukerens beslutning etter runde 2. Alle er **regresjon fra grenen**: koden kom
inn med Python-delappen eller polylinjene.

## F3: varig nettleserlagring i Python-workeren (krav til SEB-sporet)

- **Hva:** `ui/src/python/sandbox.ts` fjerner varige lagre fra en sperreliste (indexedDB, caches,
  navigator.storage og flere). `navigator.storageBuckets` står ikke på lista, så elevkode kan fortsatt
  lagre data der.
- **Rotårsak:** en sperreliste blir aldri komplett når nettleserne legger til nye API-er.
- **Hvorfor det kan vente:** eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07). Uten
  eksamen er det ingen grense å smugle data over.
- **Krav til SEB-sporet:** tøm all nettleserdata robust ved eksamensstart og -slutt, for eksempel med
  `clear_all_browsing_data` i webviewen. Sperrelista blir da bare forsvar i dybden.

## F5: berøring nær enden av et linjestykke

- **Hvor:** `crates/skolecas-geo/src/polyline.rs` (ca. linje 223, `with_function`).
- **Hva:** en berøring finnes bare når `|f(x) - y|` har et lokalt minimum inne i stykket. Ligger
  berøringen nær et hjørne, men ikke nøyaktig i det, blir den ikke funnet.
- **Inneholder også:** et stykke som har både en vanlig krysning og en berøring, gir bare krysningen.

## F6: første beregning av skjæring mellom to polylinjer

- **Hvor:** `polyline.rs` `locus_locus` og `compute/curves.rs`.
- **Hva:** blokkene med avgrensningsboks og det huskede svaret gjør vanlige tilfeller raske. Verste fall
  er fortsatt O(n·m) første gang, for eksempel når to polylinjer ligger oppå hverandre eller har
  avgrensningsbokser som overlapper overalt.

## F2: nettsperren i Python-workeren

- **Utviklingsmodus:** `vite dev` setter ingen CSP på workeren. Bare JS-sperren gjelder, og den stopper
  ikke dynamisk `import()`. Appen og e2e-serveren setter CSP på alle svar.
- **fetch og XHR:** `sandbox.ts` (ca. linje 77) sjekker den tolkede URL-en, men sender det opprinnelige
  argumentet videre. Et `Request`-objekt eller et objekt med egen `toString` kan i teorien gi en annen
  URL ved sending enn ved sjekk. CSP-en (`connect-src`) stopper det i appen.

## N2: selvtesttesten kan slette en tom mappe som fantes fra før

- **Hvor:** `src-tauri/src/selftest.rs` (ca. linje 121, testen `data_dir_is_new_and_only_it_is_removed`).
- **Hva:** testen lager mappa `skolecas-selftest-<pid>` med `create_dir_all` og fjerner den til slutt.
  Fantes en tom mappe med det navnet fra før, slettes den. Det gjelder bare testen, ikke selvtesten i
  appen.
