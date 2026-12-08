# Testregime for SkoleCAS

**Status:** forslag, ikke innført. Gjeldende regler for testkjøring står i `CLAUDE.md` under «Tester» til dette er gjennomgått og vedtatt.
Ingen hooks, fasitfiler eller røyktester er bygget ennå.

Dokumentet er skrevet for agenter som skal gå gjennom testene som finnes, og for agenter som skriver nye.

## Valg og hvem som tok dem

| Valg | Tatt av | Status |
|---|---|---|
| Full e2e kjøres bare når brukeren ber om det. Ingen nattlig kjøring. | brukeren | bestemt |
| GIAC eller SymPy kan brukes som fasit for matematisk riktighet. GIAC er antatt raskest. | brukeren | bestemt |
| G3 (før push) håndheves med en hook. | brukeren | bestemt, ikke bygget |
| Appen skal støtte Windows og macOS ved lansering (Q7). | brukeren | bestemt |
| Tester på Windows/WebView2 mangler og er et hull (H4). | brukeren | bestemt |
| Windows-appen testes i GitHub Actions hvis kjøringen kommer i gang med en gang, ellers finnes en annen løsning (Q8). | brukeren | bestemt, tid ikke målt |
| Røyktesten kjøres i både Chromium (WebView2) og WebKit (WKWebView) lokalt. | agenten | forslag |
| Om fasitsvarene lagres som filer eller GIAC kjøres i testene (Q4). | brukeren | utsatt |
| Måling av faktiske tider før regimet innføres. | brukeren | ikke nå |
| Lag, merkelapper, budsjetter og prosessen under. | agenten | forslag |

## 1. Prinsipp

Hver risiko testes på det laveste laget som kan fange den, og bare der. Er samme oppførsel testet på to lag, skal grunnen stå i testen.

## 2. Lag

| Lag | Hører hjemme | Hører ikke hjemme | Budsjett (forslag) |
|---|---|---|---|
| L1 Rust-enhet | rene funksjoner, parser, feilkoder, lagrede filer, tidsavbrudd | I/O, UI | ms per test |
| L2 Fasit og egenskaper | matematisk riktighet mot GIAC/SymPy | koblingen til UI | sekunder per crate |
| L3 Kontrakt | DTO-er, generert TS, kommandoregister, i18n-koder | logikk | sekunder |
| LP Python uten UI | kjøring, sandkasse, pakker, filer i Python-delen | visning i UI | sekunder |
| L4 e2e | brukerflyt og kobling, ett eksempel per flyt | matematisk riktighet utover ett eksempel | hele suiten under 5 min |

### L1 Rust-enhet
- **Parser:** `parse(print(x)) == x`, desimalkomma og implisitt multiplikasjon. En fuzz-test sjekker at parseren aldri krasjer.
- **Lagrede filer:** et sett gamle dokumentfiler i repoet skal alltid kunne åpnes og gi samme innhold. En ny filversjon legger til en fil i settet, den fjerner ingen.
- **Heng:** tunge eller patologiske uttrykk gir svar eller en tidsavbruddsfeil innen fast tid.
- **Feilkoder:** `msg!`-sjekken som finnes i dag.

### L2 Fasit og egenskaper
- **Fasittabeller:** input og forventet svar per kommando. Hver kommando i `COMMANDS` har minst én rad, og en test feiler hvis den mangler.
- **Sammenligning med GIAC/SymPy:** svaret skal være matematisk likt, ikke ha lik tekst. Det betyr at differansen forenkles til 0, eller at verdiene er like i tilfeldige punkter. GeoGebra bruker GIAC, så vi sammenligner aldri hvordan svaret skrives (clean room).
- **Egenskapstester:** regler som gjelder for alle input. En løsning satt inn i likningen gjør den sann, den deriverte av et integral gir uttrykket tilbake, og like uttrykk har samme verdi i tilfeldige punkter.
- **Avvik fra fasiten:** når vi og fasiten er uenige, føres tilfellet i en liste over kjente avvik med begrunnelse. Det skal ikke slettes stille.
- Om fasitsvarene lagres som filer eller hentes ved kjøring, er ikke bestemt (Q4).

### L3 Kontrakt
- `UPDATE_TS=1 cargo test -p skolecas-api --test contract` skal ikke gi noen diff.
- Kommandoregisteret og feilkodene på nb, nn og en skal være komplette.

### LP Python uten UI
En tredjedel av e2e-filene gjelder Python. Logikk i Python-delen skal testes uten å starte appen. Gjennomgangen avklarer hvordan, og om `python-selftest` allerede dekker noe av det. Det er ikke sjekket.

### L4 e2e
- Én test per brukerflyt. Den viser at motor og UI henger sammen, ikke at matematikken er riktig.
- **Røyktest:** én kort test per område (cas, numbers, geometry, sheet, probability, python, settings, files). Hele settet bør ta under 2 min.
- **Faste e2e-tester som alltid er med i røyktesten:**
  - eksamensmodus låser det den skal og slipper ikke ut noe
  - a11y-sjekkene for skjermene som endres
- **Plattform (H4):** appen skal støtte Windows og macOS. e2e starter motoren bak en testserver og kjører grensesnittet i en hodeløs nettleser, ikke i Tauri. Standard er Chromium, samme motor som WebView2 på Windows. `E2E_BROWSER=webkit` gir WebKit, nærmest WKWebView på macOS (`ui/e2e/harness.mjs`). Begge kan kjøres lokalt på macen.
  - **Forslag:** røyktesten kjøres i både Chromium og WebKit. Det dekker begge nettlesermotorene uten ventetid.
  - **Det dette ikke dekker:** selve Windows-appen, altså Tauri-skallet, WebView2-isolering (COOP/COEP), filstier og dialoger, skrifter og skalering, og Python i appen. Det testes i den ekte appen på `windows-latest` i GitHub Actions, startet for hånd. `python-selftest.yml` gjør dette for Python allerede, men er aldri kjørt. Forslag: kjøres før release og når noe plattformavhengig endres.
  - **Alternativ hvis Actions er for tregt:** en Windows 11 ARM-VM på macen, eventuelt som self-hosted runner. Raskere å starte, men trenger 4–8 GB av macens 24 GB og må vedlikeholdes.

## 3. Gates

| Gate | Når | Innhold | Håndheving |
|---|---|---|---|
| G1 | commit | `cargo fmt --all`, `cargo check` | forslag: hook |
| G2 | agenten melder ferdig | `cargo test` for berørt crate, clippy, kontrakt, `pnpm -C ui build`, berørte e2e-filer | agentens ansvar |
| G3 | før push av `main` | alle Rust-tester (L1–L3), LP og røyktesten | hook (bestemt av brukeren) |
| Full | når brukeren ber om det | alle e2e-filer | for hånd |

**Endring i en delt crate** (`skolecas-expr`, `skolecas-api` o.l.): «berørte e2e» blir ellers nesten alle filene. Da kjøres L1–L3 og røyktesten i stedet. Full e2e bare på forespørsel.

**Bare CSS, tekst eller dokumentasjon:** G1 og `pnpm -C ui build`. Ingen e2e.

## 4. Regler for nye tester

- En feilretting får en regresjonstest på laveste lag som kan fange feilen.
- e2e bare for nye flyter i UI.
- Ingen venting på tid (`sleep`, faste timeouts). Vent på tilstand.
- Tilfeldige data får fast seed, og seeden skrives ut når testen feiler.
- En test som ikke kan gjenskapes stopper flettingen (se `CLAUDE.md`).

## 5. Gjennomgang av eksisterende tester

### Merkelapper
Hver test får nøyaktig én:
- **BEHOLD:** riktig lag, ingen duplikat, innenfor budsjettet.
- **FLYTT NED:** hører hjemme på et lavere lag, f.eks. en e2e-test som sjekker et matematisk svar og bør bli en L2-rad.
- **SLÅ SAMMEN:** flere tester dekker det samme.
- **SLETT:** tester detaljer i implementasjonen, funksjoner som er borte, eller noe som ikke kan gå galt.
- **RETT:** ustabil, treg eller avhengig av rekkefølge.

### Oversikt per område
`reader` lager én tabell per område i `docs/review/tester-<område>.md`:

| Fil | Test | Lag | Beskytter mot | Tid | Duplikat av | Merkelapp | Begrunnelse |
|---|---|---|---|---|---|---|---|

Funn merkes [kode] eller [docs].

### Rekkefølge
1. Mål hvor tiden går: kald bygging i ny worktree, `cargo test` per crate og hver e2e-fil. Utsatt av brukeren. Til målingen er gjort, er tallene i avsnitt 6 gjetninger.
2. `reader` lager oversikten for ett område.
3. Brukeren godkjenner SLETT og SLÅ SAMMEN for området.
4. `implementer` gjør endringene i en worktree og kjører G2.
5. Neste område. Python og CAS først, fordi de trolig har flest e2e-tester som hører hjemme på et lavere lag (antakelse).

## 6. Forventet tid (gjetning, ikke målt)

| Scenario | Gates | Anslag |
|---|---|---|
| Bare CSS, tekst eller docs | G1 og ui-build | under 1 min |
| UI-logikk | G2 og 1–2 e2e-filer | 2–4 min |
| Én motor-crate | G2 og 1–2 e2e-filer | 4–8 min |
| Delt crate | G2 med L1–L3 og røyktest | 6–10 min |
| Push av `main` | G3 | 4–7 min |
| Full e2e | | 15 min i dag, målet er 5 |

Kald bygging i en ny worktree kommer i tillegg og er trolig det som koster mest. En delt build-cache (`CARGO_TARGET_DIR` eller sccache) bør vurderes sammen med målingen.

## 7. Kjente hull

| Hull | Alvor | Dekkes av |
|---|---|---|
| H1 Python mangler et lag uten UI | kritisk | LP |
| H2 Eksamensmodus er ikke en fast gate | kritisk | røyktesten |
| H3 Gamle lagrede filer testes ikke systematisk | kritisk | L1 |
| H4 Den ekte Windows-appen testes ikke (nettlesermotoren dekkes av Chromium) | kritisk (brukeren) | Actions eller VM, se L4 |
| H5 Heng og ytelse | middels | L1 |
| H6 Visuell gjengivelse (MathML, grafer) testes av ingen lag | middels | skjermbildeliste ved release (forslag) |
| H7 Universell utforming er ikke en gate | middels | røyktesten |

## 8. Åpne spørsmål

- **Q4:** Lagres fasitsvarene som filer, eller kjøres GIAC i testene? Utsatt av brukeren.
- **Q8:** Kommer Windows-kjøringen i Actions raskt nok i gang? Avgjøres ved å kjøre `python-selftest.yml` én gang og måle.
