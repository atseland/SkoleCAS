# Status for funnene etter fiksbølgene (4. desember 2026)

Fiksbølgene R1–R6 og restrundene S1–S3 (Sonnet-agenter i egne worktrees, flettet av orkestratoren) er inne på `main`.
Status er satt ut fra agentenes sluttrapporter, kontrollert mot at de navngitte testene finnes på `main`,
og fulle sjekker på `main` etter siste fletting.
**R** = rettet · **D** = delvis · **Å** = åpen (ikke tatt). **B** = dokumentert begrensning, låst med test.

| Rapport | Rettet | Delvis | Åpen |
|---|---|---|---|
| api.md | 18 | 4 | 0 |
| geo.md | 18 | 1 | 0 |
| cas.md | 17 | 2 | 0 |
| kjerne.md | 24 | 3 | 0 |
| frontend.md | 15 | 2 | 0 |
| uiux.md | 25 | 0 | 0 |
| tverrgaende.md | 14 | 3 | 0 |
| **Sum** | **131** | **15** | **0** |

(Etter R1–R6: 110 / 31 / 5.)

## Per funn

**API:** 1 R · 2 R (vindusoppførsel ikke prøvd i appen) · 3 R · 4 D (logikken testet; programbytte mens en systemfilvelger har fokus, og velgeren over fullskjerm/«alltid øverst», må prøves i appen) · 5 R · 6 R · 7 R · 8 R · 9 R · 10 R · 11 D (feil svar og vinkellister rettet; ingen felles `evaluate(expr, unit)` ennå) · 12 R · 13 R · 14 D (eksamen, animasjon og regneark skilt ut; `ToolState`/`ViewState`/én `mutate()` ikke tatt) · 15 D (skallets ren-logikk testet; selve vindushåndteringen utestet, e2e-serveren har ingen motorkø) · 16 R · 17 R (bare `update_object`) · 18 R (felles `Surface` for SVG/PNG) · 19 R · 20 R · 21 R · 22 R (ikke prøvd i appen)

**GEO:** 1–12 R · 13 D (`symbolic.rs` delt i `symbolic/`; `Tool::build` og `compute` er fortsatt store match-er) · 14–19 R

**CAS:** 1–5 R · 6 D (feilmeldingen rettet, flere smale topper funnet; en topp utenfor søkepunktene kan fortsatt overses uten varsel, se `crates/skolecas-cas/LIMITATIONS.md`) · 7–13 R · 14 D (`ode`, `integrate`, `command` delt; `node::func`, `solve::substitution`, `inversion::invert` m.fl. er fortsatt store) · 15–17 R · 18 R (rotsøk, kvadratur, Gauss og grenseanslag ligger i `skolecas-num`; to rotsøk der er beholdt med vilje, låst av `both_root_searches_agree_on_well_behaved_functions`) · 19 R. `fuzz_full` (20 000 tilfeller) er grønn på `main`.

**KJ:** 1–10 R · 11 R (B: noen verdier appen skriver om, og ukjent innhold den ikke kan lese) · 12 R · 13 D (sammensatte kriterier i `AntallHvis` er fortsatt O(n·w)) · 14 R (som CAS-18) · 15 R (B: `2e3` i uttrykk leses som `2·e3`) · 16–19 R · 20 D (ikke gått systematisk gjennom) · 21–24 R · 25 D (lexer/parser i moduler; regnearkets egen delskanner `sheet/scan.rs` gjenstår)

**FE:** 1–6 R · 7 D (glider, pekeroppløsning, celleadresser og kalkulatorhistorikk flyttet til Rust; treffområdet for tekst anslås fortsatt i `ui/src/graphics/hit.ts`) · 8 D (håndspeilede typer genereres nå; 19 `as Key`-kast gjenstår) · 9–17 R (15: B for fargene i `svg.rs` og mørkt tema, holdt i takt av test)

**UX:** 1–25 R

**TV:** 1–6 R · 7 D (navnelister i `cas/angle.rs`, `cas/funcs.rs`, `cas/school.rs`, `num/commands.rs`, `api/probability/chart.rs` og TypeScript står utenfor registeret) · 8–9 R · 10 D (CI skrevet, ikke kjørt – repoet har ingen remote) · 11–14 R · 15 D

## Kjente rester
- **Integrasjon:** en smal topp utenfor søkepunktene kan overses uten varsel (CAS-6, `crates/skolecas-cas/LIMITATIONS.md`).
- **Ekstremalpunkt:** `Ekstremalpunkt(abs(e^x - x - 2)^3, 0, 3)` mangler bunnpunktet i 1.146 (fantes fra før; låst av `a_flat_kink_found_only_numerically_can_be_missing`). Ekstremalpunkt innen ca. 2·10⁻⁶ fra en knekk meldes i knekken; svært flate spisser (`^(1/200)`) tas for et sprang.
- **Nullpunkt:** ekte røtter innen ca. 10⁻¹² fra en pol eller åpen kant regnes som hull; svært korte nullstykker (under ca. 1/1000 av intervallet) kan overses.
- **Avrunding:** `c = If(0.1+0.2>0.3, 1, 2)` viser 2 i algebrafeltet, mens `(c, 0)` blir (1, 0); `ceil` har samme avvik.
- **`Vinkel`/`atan2`:** virker ikke for navn definert bare i CAS eller for tallsett i rommet. `Curve(…)`/`Surface(…)` med `f'` gir «Ukjent funksjon».
- **Grensesnitt:** i 3D og i 2D-felt bredere enn 760 px står verktøyveiledningen fortsatt i hjørnet over tegneflaten.
- **Struktur:** se D-ene over og [backlog-struktur-cas-geo.md](backlog-struktur-cas-geo.md).

## Endret oppførsel som følge av fiksene
### R1–R6
- Punktum er desimaltegn overalt; komma gir «Bruk punktum som desimaltegn: 2.5». CSV-eksport bruker komma mellom kolonner og punktum som desimaltegn; komma-tall i CSV-import beholdes som tekst med varsel og knapp.
- Eksakt svar er standard; uhåndterlige svar får i tillegg en ≈-linje (regel i `crates/skolecas-api/src/result.rs`).
- Én vinkelenhet per dokument med RAD/GRAD-merke; Kalkulatorens knapper endrer den.
- Kommandoer skrevet med små bokstaver lagres med registrert skrivemåte (`løs` → `Løs`); kommandonavn kan ikke brukes som objektnavn (eldre filer får nye navn ved lasting).
- `nCr(x, 2)` tegnes bare i heltallene; trigonometri av svært store, ikke-eksakte argumenter avvises; `x!=3` skrevet av brukeren er en feil.
- `Løs`/`NLøs` uten intervall avslår når det finnes uendelig mange løsninger nær poler (f.eks. `cot`-likninger).
- 3D åpner med Verktøy-panelet; mattetastaturet åpner seg selv bare ved berøring/penn.
- Feilmeldinger stables (maks 4), sletting og tømming gir «Angre» i stedet for bekreftelse.
- Farger kan skrives `#rgb` og lagres som `#rrggbb`.

### S1–S3
- **Kalkulator:** `ans` gir forrige svar også når det er betinget; regning med et betinget svar avslås med forklaring. `ans5` uten fem svar er en feil. Historikken overlever omlasting utenfor eksamen; eksamensstart tømmer den. `If(1>0, 2, 3)` gir 2; uavgjort vilkår gir forklarende melding.
- **Navn:** `R2` kan ikke være objektnavn (eldre filer får `R2_1`).
- **Tall:** sannsynlighets- og testfeltene leser `2e-1` som 0.2. I regnearket er `=1E3` og `=2e-1` feil med forslag («Skriv 1*E3 eller 1000»); lagrede ark med slike formler viser `#SYNTAKS`.
- **Regneark:** sum, snitt, standardavvik og varians regnes nøyaktig før avrunding (siste siffer kan avvike fra før).
- **Filer:** ukjente felt fra nyere versjoner bevares på alle nivåer.
- **Numerikk:** spisser og hull håndteres strengere (`NLøs(ln(x - 1) + 28 = 0, x, 0, 3)` gir ikke lenger `x = 1`). `Nullpunkt`, `NLøs`, `Vendepunkt` og `Ekstremalpunkt` tar med punkter i begge ender av et lukket intervall. Null på et helt intervall meldes med grensene. Integraler som finnes men ikke kan regnes nøyaktig, får «ikke nøyaktig nok» i stedet for «divergerer». Noen integraler som ble avvist, gir nå svar.
- **Vinkler:** `atan2` med kjent retning er eksakt (`atan2(1, 2)` = `atan(1/2)`); `Vinkel` av tallpar gir π/2 eller 90.
- **3D:** `z = f'(y) + x` er en flate; likninger med kall som ikke kan skrives ut, grad over 12 eller svært liten krumning tegnes som flater, ikke plan; plan med store konstanter har verdi.
- **Objekter:** én vei for egenskapsendring (`update_object`); ugyldige farger gir feil; gliderområdet i egenskapsdialogen er del av samme angresteg. Å lage et eget verktøy kan feile (`tool.different`) når et sted eller en tekst blir annerledes.
- **Grensesnitt:** i smale grafikkfelt er verktøyveiledningen en stripe over tegneflaten (figuren flyttes ca. 30 px ned mens et verktøy er valgt). Komplekse løsninger i hint vises som formel. Fordelinger har fulle navn; «Mye brukt» står øverst i kommandohjelpen. CAS-knappene gjentar ikke kommandoen.
- **Eksamen:** `ExamStatus` har `rules`; en filvelger som står åpen ved eksamensslutt får tiden ført i loggen.
