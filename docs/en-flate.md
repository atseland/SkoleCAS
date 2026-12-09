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

## Funn som styrer bølge 0 (historisk)

**Status 2026-12-09: tabellen er historisk.** Den styrte bølge 0 og er ikke en liste over åpne feil. Spikene er blitt regresjonstester (se under), og A9/B3 er sjekket i koden: `a11y_tool_pick` går via `pick_in` og `adopt` (`cas_every_object.rs`), og A3 er rettet i `961fb84`. Hva som er åpent nå, står i [gjenstar.md](gjenstar.md). Q-valgene lenger ned er ikke endret.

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
- **Ett navn har én definisjon (Q10, brukerens valg 2026-12-09; erstatter C8b og R1):**
  - R-a: en rad som definerer et navn som alt er definert i en rad over (`:=`, og `f(x) = …` når
    den leses som definisjon; ikke følger som `a(1) := …`), gir feilen «f er alt definert i rad n» (`cas.alreadyDefined`) med
    en knapp som går til rad n. Feilen og `CasRowDto::defined_in` utledes hver gang og lagres ikke;
    en fil med to definisjoner av samme navn åpnes, og den senere raden viser feilen.
  - R-b: en rad ser bare oppover. Et navn som bare er definert lenger ned, er et fritt symbol
    (`Løs(f(1) = 3, f(2) = 9; a, b)` med frie a og b virker), og grafen følger samme regel som
    svaret (`Locals` i `cas_rows.rs`, som både `compute` og `graphics_source` spør).
  - R-c: dras en glider eller et punkt, eller endres en rad, regnes radene under på nytt.
  - R-d: følger (`a(1) := 1`, `a(n) := …`) er én definisjon. Python og regneark som kjøres på nytt,
    oppdaterer sine egne objekter og er ingen ny definisjon.
  - R-e: overtakelsen (`replaced_by`, «Erstattet av rad n», «f ble endret») og R1 er fjernet.
    R2 og R3 gjelder som før.
  - `a = 5` uten `:=`: er a definert over, er raden nektet og gir ingen påstand (Q13, som
    erstatter «påstand» fra denne Q10-teksten: `sann`/`usann` kommer bare fra `==`); ellers spør
    raden («Mente du: Definer a = 5 / Likning i a», se Q11 og Q12). Er a bare definert under, spør
    raden også, og regnes som definisjon til eleven velger; velges «Definer», får den senere
    definisjonen feilen. `f(x) = …` med f definert over spør fortsatt.
  - Q11 (brukerens valg 2026-12-09): `a = 5` med et nytt navn spør «Mente du: Definer a = 5 /
    Likning i a», slik `x = 5`, `y = 5` og `z = 5` alltid har gjort. Før Q11 ble raden en
    definisjon uten spørsmål.
  - Q12 (brukerens valg 2026-12-09): en uklar rad tegnes og regnes etter reserve-tolkningen mens
    den venter på elevens valg. Et lagret valg vinner alltid.
  - Reserven og avgrensningen (orkestratorens valg 2026-12-09, `readable` og `is_scalar` i
    `cas_rows.rs`): for et nytt navn er reserven definisjon, så radene under og filer lagret før
    Q11 (der `a = 5` ble definisjon uten lagret valg) har de samme verdiene som før; de får bare
    «Mente du» i tillegg. For x, y, z og navn som finnes fra før, er reserven likning. Raden spør
    bare når verdien er et tall eller et uttrykk i tall (tall, konstanter, navn som ikke er
    funksjoner, regneoperasjoner og innebygde funksjoner som `sqrt(4)`). `A = (1, 2)`, vektorer,
    lister, tekst, kommandoer (`c = Sirkel(A, 2)`) og `f(x) = …` er definisjoner uten spørsmål.
    Et navn en rad definerer i tekst, regnes som tall; at det kan være en liste, ser ikke raden.
    Rader som programmet setter inn (`Lag glidere`, `give_rows`) skrives med `:=` og spør aldri.
  - H1 (orkestratorens valg 2026-12-09): «Lag glidere» på en rad setter gliderradene rett over
    raden som spurte (`cas_rows::give_rows_above`), så raden og radene under ser dem og grafen
    følger samme regel som svaret. `$n` i radene fra den raden og nedover flyttes med. Angre
    fjerner gliderne og gir raden tilbake som før.
  - H2 (orkestratorens valg 2026-12-09): `f(x) = 2` etter `f(x) := x` tilbyr ikke «Definer». Den
    leses med den definerte f (likning i x, `x = 2`), med merknaden «f er definert i rad n» og
    knappen dit (`statement_of` gjelder også funksjonsnavn). Q13 nekter den bare når svaret ville
    blitt sann/usann (f er en konstant).
  - Q13 (`=` og `==`; punkt 1 og 2 er brukerens valg 2026-12-09, punkt 3 og 4 er orkestratorens
    tolkning, sagt til brukeren uten innvending, og punkt 5 til 8 er agentens forslag):
    1. **Brukerens valg:** `==` er den boolske sjekken. Den står som ≟ (likhetstegn med
       spørsmålstegn over; skrevet som tegnet ≟ i LaTeX, fordi `\overset{?}{=}` gir ugyldig MathML i
       KaTeX og tegnes som «=?» i WKWebView) i den formaterte raden over svaret, slik `:=`
       står som ≔. Raden svarer `sann`/`usann`. `==` spør aldri «Mente du» og definerer ikke.
    2. **Brukerens valg:** `a = 3` på en rad etter `a = 5` (navnet er definert over) nektes:
       teksten blir stående, men raden gir ikke svar, definerer ingenting, tegnes ikke og har
       ikke lappen «Likning». Meldingen forklarer at et navn bare kan defineres ett sted, og at
       eleven må bruke et annet navn (`cas.nameTaken`). Raden har to knapper: «Gå til rad n» og
       «Sjekk i stedet om a = 3» (ordlyden er brukerens valg), som gjør raden om til `a == 3`.
    3. **Orkestratorens tolkning:** `=` svarer aldri sann/usann. Også rader som `2a = 10` med a
       definert over og `1/3 + 1/4 = 7/12` (som før ble påstander) nektes, med meldingen
       «= definerer et navn eller løser en likning, og gir ikke sann eller usann. Vil du sjekke om
       det stemmer, bruk ==.» (`cas.equalsIsNotACheck`, agentens ordlyd) og knappen «Sjekk i
       stedet om …». Likninger med frie symboler (`x^2 = 4`) er som før.
    4. **Orkestratorens tolkning:** inne i kommandoer (`Løs(x = 2)`, `Hvis(a = 5, 1, 2)`) betyr
       `=` det samme som før. Parseren hadde `==` fra før som synonym for `=` (`Tok::EqEq`), også
       inne i kommandoer, og det er uendret; bare øverst i en CAS-rad betyr `==` sjekk
       (`skolecas_expr::top_level_equality`). Det finnes ikke to veier: samme `Expr::Equation`.
    5. **Agentens forslag:** `==` med frie symboler (`x^2 == 4`, `(x+1)^2 == x^2 + 2x + 1`) svarer
       som `=` gjør i dag (løsning eller likning, ikke sann/usann); det finnes ingen ny logikk for
       «identisk likhet». Sjekken er `sann`/`usann` når begge sider er tall etter innsetting.
    6. **Agentens forslag:** nekting er en feil på raden (`error`, `CasRowDto::can_check`), utledd
       hver gang og ikke lagret, så gamle filer med påstandsrader åpnes uten feil og viser den nye
       meldingen. Knappen er `cas_check` og er én vanlig redigering av raden (ett angresteg).
    7. **Agentens forslag:** `$2 = 6` (`=` med et svar fra en rad) var en definisjon av «Zref_2»
       og er nå en likning, så den behandles som andre `=`-rader (nektet, med «Sjekk i stedet»).
    8. **Avgrensninger (agentens valg, ikke avklart med brukeren):**
       - `p = ErVinkelrett(u, v)` er en definisjon og svarer fortsatt sann/usann; det er et unntak
         fra «`=` svarer aldri sann/usann» i punkt 3.
       - Formelen over svaret for `==`-rader er ny; uten den ville ≟ bare stått i utskriften, for
         CAS-raden viser ellers bare tekstfeltet (unntatt likningssett).
       - Lappen «Likning» fjernes på alle rader som er avgjort sann/usann, ikke bare nektede rader.
       - En `a = …` (ikke funksjonsform) nektes også der den før løste en likning, f.eks. `a = 3`
         når a er definert som `b + 1`.
       - Knappene som kjører en kommando (Løs, NLøs, Faktoriser, Utvid, Deriver, Integrer) er
         uendret: `=` og `==` løses der. Ctrl/⌘+Enter (`Numeric`) og Behold er vanlig inntasting og
         følger reglene over.
       - Kalkulatoren og algebrafeltet er ikke endret (de bruker ikke CAS-radene).
  - H3 (agentens funn, ikke gjort): en rad som feilet fordi et navn manglet, vises ikke av seg selv
    når den senere blir gyldig. Raden har ikke noe lagret «ønsket vist»; uten det kan ikke en rad
    som bevisst står uvist (spør «Lag glidere») skilles fra en som feilet. Å lagre det endrer
    radformatet (filformatet), så det trenger et valg fra brukeren.
  - Agentens forslag: filer åpnes uten migrering. Objekter uten rad (eldre filer) får rader i
    avhengighetsrekkefølge ved innlasting, nederst, så en CAS-rad over dem ser navnene deres som
    frie symboler.
  - C8b og R1 (orkestratorens valg tidligere 2026-12-09) er erstattet av dette.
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
