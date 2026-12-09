# Én flate: CAS-loggen eier objektene

Mål (brukerens valg 2026-12-09): Utforsk (panel `algebra`), Graf og Geometri fjernes. Alt de kunne,
gjøres i én flate med CAS-logg og grafikk, der CAS håndterer objektene slik første steg la opp til
(én handling gir én rad, raden eier objektet). Første steg ligger på main (`8ce8cf7`); backlog fra
reviewen av det står i [review/2026-12-08/cas-flate-codex-backlog.md](review/2026-12-08/cas-flate-codex-backlog.md).

## Valg

Brukerens valg 2026-12-09 (anbefalt av orkestratoren, godtatt av brukeren):
- **3D** får CAS-panelet i stedet for Utforsk, og romverktøyene gir rader. Siste bølge.
- **Sortering og gruppering etter type** (fantes bare i Utforsk) droppes. Loggen står i rekkefølgen
  eleven skrev.
- **Objekter fra Python, regneark, tastaturvalg og egne verktøy** får en figurrad. En punktliste er
  én rad.
- **Vis ved Enter:** alt som kan tegnes, vises når raden lagres, slik funksjoner gjør i dag. Glidere
  for udefinerte navn og navn på objekter uten navn kommer i samme steg.
- **Full e2e** kjøres én gang før Codex-reviewen.
- **Ingen gamle filer finnes:** `graf` og `geometri` kan fjernes fra `SubApp`; standarddelapp og
  reserveverdi blir `cas`.

Orkestratorens valg (kan endres av brukeren):
- **Én handling, én rad, også når verktøyet lager flere objekter.** Raden skal lage det samme som
  når eleven skriver den inn selv (skjæring gir begge punktene, mangekant gir sidene, speiling gir
  hjørnene). `adopt` sletter ikke lenger det teksten ville laget.
- **Rene tall blir ikke objekter**, og CAS regner eksakt (`sin(30)` står). Uendret fra main.
- **Integrasjonsgren:** bølgene flettes inn i `integrasjon/en-flate`, ikke i main. Main flettes
  først etter full e2e og review, så main aldri står med fanene halvveis fjernet.

## Funn som styrer bølge 0

Fra to målinger mot motoren 2026-12-09 (grenene `t3/spike-cas-planverktoy-adopt` og
`t3/spike-utforsk-cas-paritet`, testene `spike_all_tools.rs` og `spike_input_parity.rs`):

| Kode | Funn |
|---|---|
| V1 | Verktøy med verdispørsmål (fast lengde, regulær mangekant, sirkel med radius, rotasjon, forstørrelse, tekst) gir ingen rad: `tool_value` kaller ikke `adopt`. |
| V2/Å2 | Konstruksjonskommandoer (`Midtpunkt`, `Skjæring`, `PunktPå`, `Sirkel(O, 2)`, `Linje(A, B)`, `Plan`, `NLøsODE`, `Forklaringsgrad` m.fl.) gir feilrad (`cas.notPoint`, `cas.notRelation`, `fit.input`), og da skjules øyet. 19 av 71 inndata. |
| V3 | `definition_text` skriver `navn = …`; navn med flere bokstaver (`trekant1 = Mangekant(…)`) leses ikke inn igjen. Skal være `:=`. |
| V4 | `adopt` sletter andre skjæringspunkt, tangent nr. 2, sidene i mangekanten og hjørnene i speil- og forskyvningsbildet. |
| V5 | Vinkel vises i radianer (1.5708), ikke 90°. |
| V6 | `PunktPå` skrives med rå parameter (`1.5707963267948966`). |
| Å1 | Bare funksjoner vises ved Enter. |
| Å4 | Glidere lages ikke ved Enter. |
| Å6 | `Hvis`-funksjoner står med `cas.ifUndecided` selv om grafen tegnes. |
| Å7 | Objekter uten navn får navn først ved visning. |
| A3 | Raden peker på objektet med navn, ikke id. |
| A9/B3 | Tastaturvalg (`a11y_tool_pick`) går forbi `adopt`. |

Spikene er nå regresjonstester: `cas_input_parity.rs` (CAS mot Utforsk) og `cas_all_tools.rs`
(hvert verktøy gir én rad som leses inn igjen til det samme og slettes med alt den laget).

### Valg etter bølge 0 og 1

Brukerens valg 2026-12-09:
- **Glidere ved Enter (Å4):** lages ikke automatisk. Raden spør eleven med «Lag glidere», fordi
  automatiske glidere gjør `Løs(f(1) = 3, f(2) = 9; a, b)` umulig. Erstatter «Vis ved Enter» for
  glidere over.
- **Glider-raden** får være høyere enn 75 px (106 px), så glideren kan dras presist.

Orkestratorens valg:
- **Mangekanter:** `Mangekant` og `RegulærMangekant` lager selv sider og hjørner, både skrevet og
  med verktøy, og raden eier dem (0R, R5).
- **`Nullpunkt`, `Ekstremalpunkt`, `Skjæring`, `Tangent` i CAS:** svaret står, og raden tegner også
  punktene eller linjen (0R, R6).
- **Spor M etter 0R:** kjeglesnitt i generell form/standardform (M1), merke flere objekter med
  Ctrl/Cmd-klikk (M2), Derivert/Integral i radens Analyser-meny (N2), Ctrl+D og F2 på valgt rad
  (N3). Eksempelknappene i tom Utforsk (N4) tas ikke med.
- **Sletting (C5, orkestratorens valg 2026-12-09):** som i Utforsk. Slettes raden til A, går A og
  alt som bygger på A, og radene som viser noe av det. Meldingen sier hva som gikk med
  (`flow.deletedOne/Many`), og angre gir alt tilbake (`cas_delete` svarer med `DeleteReport`).
  Agentens forslag: meldingen nevner ikke det raden selv eier (sider, hjørner, nye punkter), og de
  nye punktene til en rad som går med, slettes når ingen annen rad bruker dem. En regnerad uten
  objekt (`Avstand(A, B)`) står igjen.
- **Redefinisjon (C8b, orkestratorens valg 2026-12-09):** en ny rad `f(x) := …` når en tidligere
  rad viser f, tar over f. Objektet endres på stedet, så det som bygger på f, følger med, og
  meldingen «f ble endret» har angre. Den gamle raden står som historikk uten øye, med «Erstattet
  av rad n» (`CasRowDto::replaced_by`, utledet av hvilken rad som viser objektet, ikke lagret).
  Angre gir den gamle raden f tilbake. Agentens forslag: bare en *senere* rad tar over, og bare et
  objekt en rad viser; et objekt uten rad gir fortsatt `nameTaken`. Det som bygger på f, følger
  objektet også når radene regnes ut på nytt (`graphics_source` setter ikke inn den gamle teksten
  når en rad viser navnet).
- **Radene over følger et navn som endres (R1, C8b-b, orkestratorens valg 2026-12-09):** når et
  objekt endres, regnes radene som bygger på navnet, ut på nytt, så svar og graf alltid stemmer,
  som når en glider dras. `f(x) := x^2`, `g(x) := f(x) + 1`, `f(x) := x^2 + 3` gir g med den nye f;
  `a := 3`, `p(x) := a x^2`, `a := 5` gir p med a = 5 i både svar og graf. Regelen har én eier,
  `Scope` i `cas_rows.rs`, som både svaret (`compute`) og objektet (`graphics_source`) spør.
  Agentens forslag: den siste raden som definerer et navn uten objekt, gjelder for alle radene
  etter den første definisjonen, og de tidligere definisjonsradene står med «Erstattet av rad n».
  En rad som definerer navnet på nytt, regner selv med verdien før (`a := a + 1`). Bygger den nye
  definisjonen på navnet gjennom en rad over (`a := p(2)` etter `p(x) := a x^2`), gir den feilen
  `circular`, og radene over regner med den gamle. `a = 5` uten `:=` er fortsatt en likning til
  eleven velger. Endres eller slettes en definisjon, oppdateres objektene fra den første raden som
  definerer navnet (`Scope::reach`). «Erstattet av rad n» krever nå at den senere raden definerer
  navnet; et objekt som bare har fått navnet ved visning (`f(x) + 1` blir g), tar ikke over.
  Rader som bygger en følge (`a(1) := 1`, `a(n) := a(n-1) + 2`), er ikke nye definisjoner av a.
- **Definisjoner med glidere står med glidernavnet (R2, B2-a, orkestratorens valg 2026-12-09):**
  `f(x) := a x^3` og `f(x) = a x^3` svarer `f(x) = a x^3`, slik Utforsk viste definisjonen. Rader
  som regner (`f(2)`, `Løs(…)`, `Nullpunkt(f)`), bruker verdiene som før, og følger glideren.
  Agentens forslag: bare svaret som vises, endres; det raden gir videre, har verdiene. Bare
  funksjonsdefinisjoner (`b := 2a` svarer med verdien), og bare navn som er glidere i figuren,
  også en glider en rad eier (`a := 2` med glider). Et lokalt tall (`a := 3`) settes inn.
- **Kule og plan svarer med likningen (R3, orkestratorens valg 2026-12-09):** som en sirkel i
  planet (`space::equation`). Agentens forslag: bare plan og kule; linjer og sirkler i rommet har
  ingen likning på én linje og svarer som før. `≈` når tallene i likningen er avrundet.
- **«Fra figuren» (B1, agentens funn):** merket står fortsatt for punkter et verktøy lager uten
  egen rad («Nye punkter»): `Avstand(A, B)` etter sirkelverktøyet. Testen bruker det tilfellet.

### Fra 0M (agentens forslag; Å4 og mangekanter er avgjort over)
- **Å4 venter på et valg.** En glider radene regner med, gjør parametere til tall:
  `f(x) := a x^2 + b` og så `Løs(f(1) = 3, f(2) = 9; a, b)` feiler. En glider laget ved Enter kan
  ikke skilles fra en eleven laget uten et nytt felt i filen. En rad med udefinerte navn står
  uvist (`SLIDERS_ON_ENTER` i `cas_rows.rs`), og etter valget over spør raden med «Lag glidere»
  (`CasRowDto::undefined_names`, 0R R7).
- **Raden lager det samme som teksten, ikke mer.** Skrevet `Mangekant(A, B, C)` lager sidene, og
  `RegulærMangekant` lager hjørnene, som verktøyet (orkestratorens valg i 0R, R5; geo
  `add_with_companions`). Raden eier sidene, hjørnene, skjæringspunkt nr. 2 og hjørnene til et
  bilde, og de går med raden. Skrives raden om til andre hjørner, går sidene ingen mangekant har
  lenger, og de nye lages. Skjæringspunkt nr. 2 eies bare når raden er skrevet uten indeksen.
- **Et eget verktøy i CAS beholder alle utdata** (agentens forslag i 0R, R1): hovedobjektet får
  raden fra verktøyet, og hvert annet utdata sin egen rad. Ingenting eleven har valgt som utdata,
  slettes. Innebygde verktøy følger fortsatt «det samme som teksten».
- **CAS-kommandoer svarer og tegner** (orkestratorens valg i 0R, R6): `Nullpunkt(f)`,
  `Ekstremalpunkt(f)`, `Skjæring(f, g)` og `Tangent(1, f)` svarer med løsningene og tegner punktene
  eller linja ved Enter. Raden eier alle punktene.
- **Rader holder objektets id** i minnet; filen bruker fortsatt navn (`CasRow.graphics`).

## Bølger

Maks tre byggende agenter samtidig. Filer med én eier per bølge.

| Bølge | Spor | Eier av |
|---|---|---|
| 0 | **0M motor:** V1–V6, Å1, Å2, Å4, Å6, Å7, A3 | `crates/` (rader, adopt, cas_rows, session) |
| 0 | **0U UI-oppdeling:** `CasPanel.tsx` deles i rad-, verktøy- og loggkomponenter uten endret oppførsel; e2e-harness får hjelpere for CAS-flaten | `ui/src/components/Cas*`, `ui/e2e/harness.mjs` |
| 0b | **0R hvert objekt har en rad:** Python, regneark, tastaturvalg (app i RPC), egne verktøy, ett sted i `Session` | `crates/skolecas-api/src/session/`, RPC-kontrakt |
| 1 | **1V verktøy:** alle planverktøy i CAS-flaten med varianter, Alle verktøy, egne verktøy, festet/nylig, taster 1–6, Steg for steg | `ToolColumn`, `AllTools`, `geometryTools.ts`, `GraphicsView.tsx` |
| 1 | **1R radfunksjoner:** glider som kan dras i raden, egenskaper (farge, stil, lag osv.), gi nytt navn, dupliser, analyse, søk-notater, verditabell | CAS-radkomponentene fra 0U, `SettingsProperties.tsx`, `TablePanel.tsx` |
| 2 | **2F fjern fanene:** `SubApp`/`APPS`, `PRESETS`, panel `algebra`, i18n, innstillinger, Header; e2e flyttes til CAS-flaten | `layout.ts`, `settings.rs`, `model.rs`, `ui/e2e/` |
| 3 | **3D:** CAS-panel i 3D, romverktøy gir rader | `SpaceView.tsx`, `session/space.rs` |
| Slutt | Full e2e én gang, Codex safe-to-merge per modul, funn sjekkes i koden og vurderes før retting, flett til main | orkestrator |

Regler for agentene:
- Start med `git merge integrasjon/en-flate` i worktreen. Før du melder ferdig: flett inn
  `integrasjon/en-flate` på nytt og kjør de berørte testene.
- Tester flyttes, de slettes ikke. En test som må bort, står i rapporten med grunn.
- Ferdig når sporets funn er rettet og testene er grønne. Stopp og meld fra når noe krever nytt
  design, endring i filformatet utover `SubApp`, eller en tredje rettingsrunde.
