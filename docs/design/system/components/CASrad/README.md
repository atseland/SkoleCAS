Kode: ui/src/components/CasRow.tsx, ui/src/components/CasRowExtras.tsx, ui/src/components/CasRowSlider.tsx, ui/src/components/CasNextSteps.tsx, ui/src/styles/cas.css, ui/src/design/components.css

# CASrad

En rad i CAS-loggen: inndata i `mono` over, svaret i `matte` under. CAS-loggen eier alle objekter i 2D og 3D: en rad er en definisjon, et uttrykk, et punkt, en funksjon eller et legeme, og det eleven lager med verktøyene i grafikken, blir også rader. Raden er `li.cas-row.casrad`.

- **Venstre kolonne** (`.cas-left`): radnummeret (`.nr`, en knapp som setter inn en henvisning til raden) og øyet (`.cas-eye`, `aria-pressed`) som viser eller skjuler objektet i grafikken. Øyet finnes bare på rader som kan tegnes. Når «Skill objekter med mønster og form» er på, står objektets merke (`.pattern-badge`) ved øyet. En figurrad har en fargeprikk (`.cas-dot`) foran inndataen.
- **Midten:** `.inn` (inndata, kan klikkes for å redigere) og `.svar` med svaret i `matte`. Løsningsmengder skrives med «→ { *x* = −2, *x* = 2 }».
- **Høyre kolonne** (`.cas-side`): Egenskaper (`.cas-props`) for objektet raden eier, og Slett.
- **Tolkningsmerket** (`.cas-tag`) står etter svaret: «Definisjon», «Likning» eller «Uklart». Når motoren har tolket inntastingen, er det en knapp (`.cas-tag-valg`) som åpner en meny for å endre hvordan raden leses. «Mente du:» (`.cas-ask`) tilbyr to knapper når tolkningen er uklar.
- **Bytt eksakt og desimal** (`.cas-flip`) er en ikonknapp som bytter svaret i raden.
- **Sjekk og tilbud** er `.tekstknapp.kant`: «Sjekk i stedet om …» (`.cas-check`) når `=` ikke kan svare sant eller usant, og «Flytt til 3D» eller «Mente du: …» (`.cas-offer`) når raden hører til den andre flaten.
- **Glidere:** står det ukjente navn i raden, tilbyr den «Lag glidere *a*, *b*» (`.cas-make-sliders`, også Skift+Enter). En rad som definerer en glider (`a := 2`) får glideren under seg (`CasRowSlider`): dra, spill av og endre grensene.
- **Den aktive raden** (`.er-aktiv`, `matte-flate`) viser neste-steg-knappene (`.nestesteg`) som `.tekstknapp.kant`: Løs = 0, Faktoriser, Integrer og Flere ▾. Under et datasett kommer «Regresjon …».
- **Deloppgavemerke:** en rad som bare er `a)`, `b)` osv. vises som en overskrift uten svar (`.cas-merke`). Se komponenten Deloppgavemerke.
