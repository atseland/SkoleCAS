# Kodegjennomgang: `crates/skolecas-api` og `src-tauri`

Gren `main` (12ff413). Kun lesing; ingen filer i repoet er endret. `cargo test -p skolecas-api -p skolecas-app` er grønn (clippy er ikke kjørt).

«Bekreftet» betyr enten kjørt i et eget prøveprogram utenfor repoet mot `skolecas-api` (merket **kjørt**) eller entydig av koden (merket **kode**). «Mistenkt» er ikke reprodusert. Stier uten prefiks gjelder `crates/skolecas-api/`.

Antall: kritisk 0, høy 4, middels 11, lav 7.

---

## Høy

### API-1 · høy · robusthet · Panic i en motorkommando dreper motortråden for godt
`src-tauri/src/lib.rs:143-182` (løkken), `:127-133` (`engine`)
**Bekreftet (kode).** `rpc::call` kjøres uten `catch_unwind`. Én panic avslutter tråden `skolecas-motor`, og den startes aldri igjen. Følger:
- Den pågående jobbens `Channel` slippes uten svar, så løftet i `ui/src/transport.ts:92-96` blir aldri avgjort.
- Alle senere motorkommandoer, også køede, gir «motoren er stoppet». Appen er ubrukelig til omstart.
- Filkommandoer og autolagring går videre, og `rpc::lock` ignorerer forgiftet mutex. En `Session` avbrutt midt i en transaksjon eller bevegelse kan dermed lagres og skrives over en god sikkerhetskopi (denne siste delen er **mistenkt**).

E2e-serveren starter én tråd per forbindelse (`examples/e2e_server.rs`, `main`), så testene kan aldri se dette. En konkret utløser i debug-bygg finnes i API-5.
**Tiltak:** `catch_unwind` rundt `rpc::call`, svar med feil på alle `job.replies`, og bygg `Session` opp igjen fra siste gode tilstand (eller i det minste avslutt åpen gruppe og stopp autolagring av den). **Innsats: M**

### API-2 · høy · samtidighet · Hovedtråden venter på verten ved hver vindushendelse; `try_lock`-vernet virker ikke
`src-tauri/src/exam.rs:12-14, 53-57`, `src-tauri/src/lib.rs:281, 286-292`
**Bekreftet (kode).** `on_window_event` kaller først `exam::window_event`, som alltid kaller `active()` → `lock(&host)` (blokkerende). Det gjelder alle hendelser (flytting, størrelse, fokus), også utenfor eksamen. Motortråden holder samme lås gjennom hele `rpc::call` (`lib.rs:161-162`), og autolagringstråden gjennom `to_document()` pluss filskriving (`lib.rs:246-252`, `host.rs` `autosave`). Under en tung utregning fryser vinduet, i strid med kommentaren i `lib.rs` om at hovedtråden ikke skal vente. `try_lock`-grenen ved lukking nås først etter at den blokkerende låsen er tatt.
**Tiltak:** Hold eksamensflagget i en `AtomicBool` i `AppState` (oppdatert i `exam::after_command`/`resume`), og send eksamenshendelser inn i motorkøen i stedet for å låse på hovedtråden. **Innsats: S/M**

### API-3 · høy · sikkerhet · Eksamensmodus: CSV-import kan krysse starten av eksamen (TOCTOU)
`src/rpc.rs:348-350`, `src/sheet.rs:565-570`
**Bekreftet (kjørt).** Sperren sjekkes bare før filvelgeren vises. Prøve: `sheet_import_csv`, `start_exam` mens velgeren er «åpen», deretter filvalg → `{"done":true}`, `exam_active()==true`, og A1 i eksamensdokumentet inneholder teksten fra fila. `open` og `customtool_import` sjekker på nytt etter dialogen; CSV gjør det ikke. Filvelgerne lages uten foreldrevindu (`src-tauri/src/lib.rs`, `impl FileChooser`), så at menyen faktisk kan brukes mens dialogen står, må prøves på plattformen (**mistenkt** del).
**Tiltak:** Sjekk `exam_active()` under samme lås som importen (helst i en `Host::import_csv`), og la `start_exam` avvise mens en filkommando pågår. **Innsats: S**

### API-4 · høy · sikkerhet · Eksamensmodus: tapt fokus logges ikke så lenge en filvelger står åpen
`src/exam.rs:291-293, 313-315` (`FileDialog`), `src/rpc.rs:343`, `src-tauri/src/exam.rs:43-50`
**Bekreftet (kjørt)** at `FocusLost` under en filkommando gir `focus_losses == 0`. En elev kan åpne «Lagre som», la dialogen stå, bytte til et annet program og komme tilbake uten spor i loggen; vinduet tas samtidig ned fra «alltid øverst». `docs/eksamensmodus.md` sier bare at appens egne filvelgere ikke telles, ikke at alt annet fokustap i perioden forsvinner. `dialog` er dessuten en `bool`, så to samtidige filkommandoer nullstiller hverandre.
**Tiltak:** Logg «filvelger åpnet/lukket» med varighet, eller logg fokustap med merket «under filvelger». Bruk en teller. **Innsats: S**

---

## Middels

### API-5 · middels · feil/robusthet · Heltallsoverflyt i verditabellen
`src/table.rs:123-132`
**Bekreftet (kjørt, debug).** `table_values` med `step = 1e-300` gir `panicked at table.rs:132: attempt to add with overflow`. `steps` er endelig, `as usize` mettes til `usize::MAX`, og `+ 1` flyter over. UI slipper gjennom alle endelige tall (`ui/src/components/TablePanel.tsx:30-33`), så også «slutt = 1e20» utløser det. I debug dør motoren (API-1). I release (ingen `overflow-checks`) pakkes verdien rundt til 0 og gir en tom tabell uten feilmelding.
**Tiltak:** Avvis `steps > MAX_ROWS as f64` før konvertering (eller `saturating_add`), og legg til test. **Innsats: S**

### API-6 · middels · sikkerhet · Eksamensmodus: fritekst fra før eksamen følger med inn
`src/perspectives.rs:93-95`, `src/host.rs:30`, `src/settings.rs` (`clean_view`, `x_label`/`y_label`)
**Bekreftet (kjørt)** for app-perspektiver: et perspektiv navngitt med en formel før `start_exam` returneres uendret av `perspectives` under eksamen (24 stk. × 60 tegn). Verktøybiblioteket skjules nettopp fordi det kan bære notater. Aksetitlene i appens standardvalg (2 × 40 tegn per visning) kopieres inn i det nye eksamensdokumentet (**kode**).
**Tiltak:** Skjul app-perspektiver og nullstill fritekst i standardvalgene under eksamen. **Innsats: S**

### API-7 · middels · feil · Eksamensloggen forsvinner hvis appen lukkes før den lagres
`src/exam.rs:321-348`
**Bekreftet (kjørt).** `end_exam` sletter `exam.json` og legger loggen bare i minnet (`finished`). Etter omstart er `exam_log()` `None`. Tilsynets eneste dokumentasjon går tapt ved avslutning eller krasj. Relatert: `close_window` (`src-tauri/src/lib.rs`) sjekker ikke `exam_active` og kan ødelegge vinduet og forkaste sikkerhetskopien under eksamen hvis grensesnittet kaller den.
**Tiltak:** Skriv ferdig logg til datamappen før `exam.json` slettes; avvis `close_window` under eksamen. **Innsats: S**

### API-8 · middels · robusthet · Skadede innstillinger, perspektiver og verktøybibliotek nullstilles og overskrives stille
`src/perspectives.rs:72-78, 126-130`, `src/custom_tools.rs:472-477, 510-522`, `src/settings.rs` (`AppSettings::load`, `:315-321`), `src/exam.rs:234-238`
**Bekreftet (kjørt)** for `perspectives.json`: avkuttet fil → tom liste → neste lagring skriver over, uten `.damaged`-kopi. `tools.json` og `settings.json` har samme mønster (**kode**). Alle skrives med `fs::write` (ikke atomisk), så et strømbrudd kan selv lage den avkuttede fila. `skolecas_doc` har allerede `write_atomic`, og autolagringen flytter skadede filer til side (`host.rs` `new`).
**Tiltak:** Felles `load_json`/`store_json` med atomisk skriving og flytting av uleselige filer; gjenbruk også for eksportfilene. Merk at `set_app_settings` og `save_perspective(App)` endrer minnet før skrivingen kan feile. **Innsats: S/M**

### API-9 · middels · struktur/samtidighet · Filkommandoer går utenom motortråden og FIFO-køen
`src-tauri/src/lib.rs:190-198, 246-256`, `src/rpc.rs:335-396`, `src/export.rs` (`save`)
**Bekreftet (kode):** `open`, `save`, eksport og `to_document()` (som regner ut alle CAS-rader, `src/session.rs:794-806`) kjøres på tokio-tråder og autolagringstråden med standardstakk, ikke på motortråden med 64 MiB. Rekkefølgen mot køede motorkommandoer er ikke garantert. `save` frigir låsen mens dialogen står (`rpc.rs`, `"save"`), så et dokument byttet i mellomtiden skrives til den valgte fila.
**Mistenkt:** stack overflow (som avbryter prosessen) ved dype uttrykk, og at en ventende redigering ikke kommer med i lagringen. En prøve med `to_document` på 2 MiB-stakk med uttrykk innenfor parserens grenser krasjet ikke.
**Tiltak:** La filkommandoene legge selve arbeidet (etter dialogen) i motorkøen, og verifiser dokumentets `generation` etter dialogen. Autolagring bør være en jobb i køen. **Innsats: M**

### API-10 · middels · duplisering · Tall og verdier formateres mange steder, med ulike regler
`src/format.rs:88-131`, `src/probability.rs:168-196`, `src/a11y.rs:104`, `src/stats.rs:106-135`, `crates/skolecas-sheet/src/format.rs:33`, `src/labels.rs:10`, `src/templates.rs:10`, `src/object.rs:182`, `src/space.rs:380`, `src/a11y.rs` (`describe_value`)
**Bekreftet (kjørt):** med dokumentvalget «2 desimaler» viser algebrafeltet `√2 → 1.41`, mens regnearkcellen `=1/3` viser `0.3333333333` (om det er tilsiktet, står ikke i arkitekturen). **Kode:** to funksjoner `significant` med ulik avrunding; `a11y::short` hardkoder to desimaler; regnearket skriver `1.5e20`, resten `1.5·10^20`; `GeoValue → tekst` er implementert minst fire ganger (labels, templates, object, a11y). Tallformatet ligger dessuten i trådlokal tilstand (`format::scope`) som hvert inngangspunkt må huske å sette.
**Tiltak:** Én `Formatter { rounding, angle_unit, language }` som sendes eksplisitt, og én `value_text(GeoValue)`; regnearket får samme avrundingsvalg. **Innsats: L**

### API-11 · middels · feil/struktur · Gradmodus og kommandokunnskap ligger i api og gir feil svar
`src/calculator.rs:23-137` (`without_degrees`, `in_degrees`, `angle_values`), `src/cas_engine.rs:66-135`, `src/cas_rows.rs` (`run`)
**Bekreftet (kjørt):** i gradmodus gir CAS-raden `atan2(1,1)` svaret `180*(atan2(1, 1)*(π/180))/π`; kalkulatoren gir `180*atan2(1, 1)/π` som eksakt svar. **Kode:** kalkulatoren har egen graderomskriving (`in_degrees`) mens CAS-radene bruker `skolecas_geo::angles`; kommandonavn (`løs/solve…`, trigfunksjoner, `NLøsODE…`) er hardkodet i api.
**Tiltak:** Flytt vinkelenhet inn i cas/geo som ett API (`evaluate(expr, AngleUnit)`), og la motoren selv oppgi hvilke kommandoer som bare tegnes. **Innsats: M/L**

### API-12 · middels · struktur · Feil kommer til UI i minst åtte former
`src/dto.rs` (`ErrorDto`, `InputResult`, `CasResult`, `CalcResult`, `ToolResult`), `src/sheet.rs` (`SheetReply`), `src/stats.rs` (`StatsReply`), `src/table.rs` (`TableReply`, `ManualReply`), `src/props.rs` (`PropsResult`), `src/probability.rs` (`FieldError`), `src/rpc.rs` (`Result<_, String>`)
**Bekreftet (kode).** `Err(String)` er bare bokmål, uten kode, så nynorsk og engelsk får norsk tekst; `sheet_cell`/`sheet_copy` kaster koden fra en `ErrorDto` (`sheet.rs:500-511`), og `apply_suggestion` sender `GeoError::to_string()` rått (`session.rs:562-578`). `Error`-variantene i `InputResult`/`CasResult`/`CalcResult` har identiske felt, og det finnes sju lokale byggere (`session.rs:76,90,100`, `calculator.rs`, `custom_tools.rs:301,311`, `vector_form.rs:30`).
**Tiltak:** En felles `SpanError { error: ErrorDto, start, end }` og `Reply<T>`; rpc-feil som `{code, message}`. **Innsats: M**

### API-13 · middels · struktur/duplisering · Dispatcheren er en prefikskjede, og hver modul gjentar samme rammeverk
`src/rpc.rs:150-300, 335-396`, `ui/src/transport.ts:9-27`, `src-tauri/src/coalesce.rs:10-25`
**Bekreftet (kode).** Fire ulike rutingmåter (direkte arm, `handles()`-liste, `starts_with`, enkeltnavn); `perspectives::PREFIX = "perspective"` og `protocol` avhenger av rekkefølgen. `arguments()` er kopiert 10 ganger og `reply()`/`encode()` 7. Filkommandoene er listet i både Rust og TS uten paritetstest, og `exam_start`/`exam_end`/`SUPERSEDABLE`/`READS` er strenger spredt i skallet. En ny filkommando må inn fire steder (`FILE_COMMANDS` ×2, `call_file`, evt. `export::call_file`/`filter`).
**Tiltak:** Kommandotabell per modul (`&[(navn, type, håndterer)]`) med felles hjelpere; generer eller test TS-listen mot Rust. **Innsats: M**

### API-14 · middels · struktur · `Session` og `Host` er gudeobjekter spredt over mange filer
`src/session.rs:36-68`, `impl Session` i ca. 20 filer; `src/host.rs:17-40`
**Bekreftet (kode).** Dokument, verktøytilstand (2D, 3D, egne), bevegelser, tegnecache, spor, forklaringssteg, perspektiver og lagringsstatus ligger i samme struct med `pub(crate)`-felt. Det finnes tre veier til konstruksjonen (`self.construction`, `construction_mut`, `panel_construction` – de to siste er identiske, `:219` og `:251`), og invarianter (`end_gesture`, `record_traces`, `protocol_step = None`, `frame_revision += 1`) må huskes manuelt. Konkret avvik: `a11y_tool_pick` (`src/a11y.rs:518-545`) dupliserer `tool_click`, men nullstiller ikke `protocol_step`, selv om arkitekturen sier at et verktøyvalg viser alt igjen.
**Tiltak:** Del i `ToolState`, `ViewState`/`DynamicsState` og `DocumentFile`; én `mutate()`-inngang som ivaretar invariantene; la a11y gå gjennom samme verktøyfunksjon som klikk. **Innsats: L**

### API-15 · middels · test · Testene dekker ikke det de påstår, eller skallet i det hele tatt
- `src/exam.rs:384` **(kode)**: `assert!(host.open(dir.join("x.skcas")).is_err())` skal vise at eksamen sperrer åpning, men fila finnes ikke, så testen er grønn uansett. Sjekk feilteksten mot `NO_OPENING` med en gyldig fil.
- E2e-serveren har egen filvelger og ingen motorkø, sammenslåing, vindushendelser eller panic-oppførsel; API-1, API-2 og API-9 kan derfor ikke fanges. `src-tauri` har bare tester for `coalesce`, og `docs/eksamensmodus.md` sier selv at vindushåndteringen bare er kompilert.
- Ingen test for CSV-sperren (API-3) eller ytterverdier i `table_values` (API-5).
**Tiltak:** Flytt motorløkken ut i en testbar funksjon uten `AppHandle`, og legg til de nevnte testene. **Innsats: M**

---

## Lav

### API-16 · lav · ytelse · CAS-hurtigbufferen og autolagringen gjør mer arbeid enn nødvendig
`src/cas_engine.rs:133-153`, `src/session.rs:699-703, 726-728, 794-806`
**Bekreftet (kode), effekten ikke målt.** Nøkkelen er `format!("{mode:?}|{expr:?}|{definitions:?}")` med *alle* definisjoner i dokumentet, bygget for hver rad ved hver utregning; ved 256 oppføringer tømmes alt. `row_result` regner alle rader for å returnere én, og autolagringen gjør det samme under vertslåsen (forsterker API-2).
**Tiltak:** Nøkkel på de definisjonene uttrykket faktisk bruker (hash), LRU, og husk radresultatene per revisjon. **Innsats: M**

### API-17 · lav · duplisering · To veier for å endre objektegenskaper
`src/session.rs:359-432` (`update_object`/`ObjectPatch`) mot `src/props.rs` (`set_props`/`PropsPatch`)
**Bekreftet (kode).** Begge endrer definisjon, synlighet, farge og strektykkelse, med ulike regler: `update_object` ignorerer stille farger utenfor paletten, `set_props` godtar `#rrggbb` og fjerner dynamisk farge. `update_object` validerer og slår sammen gliderområdet to ganger (`:378-395` og `:413-424`).
**Tiltak:** La `update_object` bygge en `PropsPatch` og bruke samme stilkode. **Innsats: S/M**

### API-18 · lav · duplisering · Småkopier som alt har begynt å sprike
**Bekreftet (kode).** `object::kind` og `custom_tools::kind_dto` (`src/custom_tools.rs:144`) kartlegger samme enum, men bare den første viser linjer gitt ved likning som `equation`. `HIT_PX` er definert to ganger; base64 er håndskrevet to ganger (`export.rs:75`, `space.rs:267`); `svg.rs` og `raster.rs` holder konstanter og tegnelogikk parallelt («må stemme med»), og paletten er kopiert fra CSS.
**Tiltak:** Én kartlegging, delte konstanter, og en felles «tegneflate»-trait for SVG og raster. **Innsats: S–M**

### API-19 · lav · død kode · Kommandoer grensesnittet ikke kaller
**Bekreftet (søk i `ui/src` og `ui/e2e`).** `sheet_cell` (`src/sheet.rs:500`) har ingen kaller. `autosave` (`src/rpc.rs:267`) kalles bare fra e2e-testene, men er tilgjengelig i appen. `lib.rs` har `use skolecas_num as _;` med utdatert begrunnelse (num er i bruk).
**Tiltak:** Fjern `sheet_cell`; flytt `autosave` til testserveren. **Innsats: S**

### API-20 · lav · feil · Lagring forkaster en ubesvart sikkerhetskopi
`src/host.rs:162-167`
**Bekreftet (kjørt)** på API-nivå: `save_to` av et annet dokument setter `recovery = None` og sletter kopien. **Mistenkt** nåbart: gjenopprettingsdialogen er modal, men menyvalget «Lagre» går direkte til `fileCommand` (`ui/src/files.ts`).
**Tiltak:** Behold kopien til `recover` er kalt, eller avvis lagring til da. **Innsats: S**

### API-21 · lav · samtidighet · En animasjonsjobb overlever bytte av dokument
`src/host.rs` (`open`, `new_document`), `src/animate.rs:333-382`
**Bekreftet (kode).** `host.animation` nullstilles bare ved `anim_start`/`cancel`/`save` og eksamensstart. Etter «Ny»/«Åpne» tegner `anim_step` den gamle konstruksjonen med det nye dokumentets valg, og filforslaget får nytt navn. En ferdig GIF på opptil 400 M piksler kan også bli liggende i minnet.
**Tiltak:** Nullstill ved dokumentbytte. **Innsats: S**

### API-22 · lav · robusthet · «Avslutt» fra Dock kan gå utenom lukkespørsmålet og eksamenssperren
`src-tauri/src/menu.rs`, `src-tauri/src/lib.rs` (`run`)
**Mistenkt.** Menyens «Avslutt» er byttet ut fordi standardvalget går utenom vinduet, men `RunEvent::ExitRequested` håndteres ikke; avslutning fra Dock eller ved utlogging må prøves på macOS.
**Tiltak:** Håndter `ExitRequested` med samme logikk som `CloseRequested`. **Innsats: S**

---

## Sjekket uten funn
- Devtools, `SKOLECAS_TRACE` og `SKOLECAS_SEED` er bak `cfg(debug_assertions)`; ingen `devtools`-feature i release.
- CSP er stram (`default-src 'self'`; bare `style-src 'unsafe-inline'`), capabilities er bare `core:default`.
- Nylige filer åpnes bare fra listen; filskriving i det leste skjer til brukervalgt sti eller datamappen. HTML-eksport av forklaringen og SVG-tekst escapes.
- `sheet_structure`, `sheet_fill`, `sheet_view`, `cas_eval`/`cas_delete` tålte ytterverdier i prøven.

## Topp 5
1. **API-1** – én panic dreper motortråden; appen er død til omstart, og testene kan ikke se det.
2. **API-2** – hovedtråden låser verten ved hver vindushendelse, så vinduet fryser under tunge utregninger.
3. **API-3** – CSV-innhold kan importeres inn i eksamensdokumentet (kjørt).
4. **API-4** – fokustap logges ikke mens en filvelger står åpen (kjørt).
5. **API-8** – skadede bibliotek- og innstillingsfiler overskrives stille; skrivingen er ikke atomisk.
