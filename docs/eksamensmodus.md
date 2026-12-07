# Eksamensmodus

> **Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07). Koden beholdes for et senere spor med SEB. Ikke slett, ikke slå på uten brukerens beslutning.**
>
> Ett flagg: `EXAM_MODE_ENABLED` i `crates/skolecas-api/src/contract.rs` (til grensesnittet i `ui/src/generated/contract.ts`). Er det `false`, finnes ikke menyvalget «Start eksamensmodus», og `exam_start` avvises med feilkoden `exam.disabled`. En eksamen som sto aktiv i datamappen (`exam.json`) tas ikke opp igjen, så eleven låses ikke inne; filen røres ikke. Avslutningsveien (`exam_end`, `exam_event`, `exam_summary`) er uendret. Resten av dette dokumentet beskriver koden slik den er bygd, ikke hva appen gjør nå.

Eksamensmodus gjør det synlig at eleven arbeider i et rent SkoleCAS-vindu, og loggfører det
programmet selv kan se av avbrudd. **SkoleCAS er ikke en sikker eksamensnettleser.** Eksamensmodus
er et hjelpemiddel for tilsynet, ikke en sperre mot juks.

## Slik brukes den

1. Velg **Arkiv → Start eksamensmodus …** og bekreft. Har dokumentet ulagrede endringer, blir du
   spurt om å lagre dem først.
2. Valget **Sperr innliming av tekst fra andre programmer** er på fra start og kan slås av før du
   starter. Det kan ikke endres underveis.
3. Appen åpner et nytt, tomt dokument. Grensesnittet lastes på nytt, så for eksempel historikken i
   kalkulatoren fra før eksamen er borte.
4. Mens eksamensmodus er aktiv vises et oransje banner med klokke, brukt tid og antall hendelser,
   og en oransje ramme rundt hele vinduet.
5. Velg **Avslutt eksamensmodus** i banneret og bekreft. Dokumentet blir stående, så det kan
   lagres. Oppsummeringen (start, slutt, varighet og hendelser) kan lagres som en tekstfil med
   **Lagre logg …**. Loggen skrives samtidig til appens datamappe. Lukkes eller krasjer appen før
   den er lagret, vises oppsummeringen igjen ved neste oppstart, og **Arkiv → Siste eksamenslogg …**
   henter den fram senere.

## Det eksamensmodus gjør

| Tiltak | Hvordan |
| --- | --- |
| Nytt, tomt dokument | Motoren tømmer dokumentet og sikkerhetskopien fra før eksamen, også filene i Python-delappen. |
| Eksisterende filer kan ikke åpnes | Motoren avviser alle filkommandoer som leser en fil («Åpne», import av CSV og verktøyfiler, og import av `.py`-filer og datafiler i Python-delappen) og gir en tom liste over nylig brukte filer. Eksamensmodus kan heller ikke startes mens en filkommando pågår. |
| Verktøybiblioteket er skjult | Egne verktøy lagret før eksamen kan ikke brukes eller kopieres. Nye kan lages i dokumentet. |
| Annen fritekst fra før holdes utenfor | Perspektiver lagret for alle dokumenter er skjult, og nye dokumenter får ikke aksetitlene fra appens standardvalg. Alt er tilbake etter eksamen. |
| Fullskjerm, øverst, uten minimering | Settes av appvinduet. Går vinduet ut av fullskjerm, settes det tilbake når det får fokus igjen. |
| Lukking stoppes | Lukkeknappen, «Avslutt» i menyen og i Dock (macOS, også ved utlogging) gjør ingenting; forsøket loggføres. Motoren avviser også å lukke vinduet. |
| Minimering | Blir vinduet likevel minimert, hentes det fram igjen, og forsøket loggføres. |
| Tapt fokus | Hver gang vinduet mister fokus, loggføres det og telles i banneret. |
| Filvelgere | Loggen viser når en av appens filvelgere kom fram, og hvor lenge den sto (står den ennå når eksamen avsluttes, regnes tiden fram dit). Fokustap i den tiden føres for seg og telles ikke i banneret: velgeren tar selv fokus, så det kan ikke skilles fra et programbytte. |
| Innliming utenfra (valgfritt) | Bare tekst som er kopiert eller klippet ut inne i appen under eksamen, kan limes inn. Dra og slipp utenfra stoppes. Forsøk loggføres. |
| Omstart | Eksamensmodus lagres i appens datamappe. Avsluttes appen og startes igjen, er eksamensmodus fortsatt aktiv, og omstarten står i loggen. |
| Ingen nettverkstrafikk fra appen | SkoleCAS bruker ikke nettet, verken i eller utenfor eksamensmodus. Se «Nettverk» under. |

Python-delappen følger de samme reglene: dokumentet starter uten Python-filer, `python_open_file`
avvises som alle filkommandoer som leser, mens eksport av en fil og lagring av et bilde fra
programmet er skriving og virker. Innlimingssperren skal gjelde i Python-editoren også (den
bygges i grensesnittet, ikke i motoren).

Du kan fortsatt lagre og eksportere arbeidet ditt under eksamen, også animasjoner. Alt skrives bare
dit du velger i filvelgeren. En animasjonseksport som var påbegynt før eksamen, forkastes.

## Nettverk

- Appens egen kode åpner ingen nettverksforbindelser, og eksamensmodus slår derfor ikke av noe.
- Innholdsregelen i appvinduet (CSP) tillater bare appens egne ressurser og kommunikasjonen med
  Rust-delen, så grensesnittet kan ikke hente noe utenfra.
- Skrivebordsutgavene (macOS, Windows og Linux) bygges uten HTTP-bibliotek
  (`cargo tree -p skolecas-app --target <mål> -e normal` viser verken `reqwest` eller `hyper`).
- Bygges appen for iOS eller Android, tar Tauri med `reqwest` og `hyper` til sin egen
  utviklingsserver. Slike utgaver er ikke vurdert her.
- Nettlesermotoren operativsystemet stiller med (WebKit, WebView2 eller WebKitGTK) styres ikke av
  SkoleCAS og kan ha egen trafikk.
- Den automatiske testen kontrollerer at grensesnittet under en eksamen bare henter fra appen
  selv.

## Det eksamensmodus **ikke** garanterer

- **Den hindrer ikke bruk av andre programmer.** Eleven kan bytte program, bruke en annen skjerm,
  telefon eller en annen maskin. Programbytte på samme maskin vises normalt som «Fokus tapt», men
  ikke alt tar fokus (for eksempel varsler, flytende vinduer, verktøy for skjermdeling eller en
  annen skjerm man bare ser på).
- **Den slår ikke av nettet på maskinen.** At SkoleCAS selv ikke bruker nettet, sier ingenting om
  andre programmer.
- **Den ser ikke hva som skjer mens en filvelger står framme.** Bytter eleven program da, står det
  bare som tid med filvelger i loggen. Lang tid der bør tilsynet spørre om.
- **Den kan omgås av en som vil.** Appen kan tvangsavsluttes, datamappen kan endres eller slettes
  (da forsvinner både eksamensmodusen og loggen), en annen kopi av appen kan startes, og maskinen
  kan kjøre i en virtuell maskin.
- **Loggen er ikke signert og beviser ingenting alene.** Den er en vanlig tekstfil som kan
  redigeres etter at den er lagret. Klokkeslettene kommer fra maskinens klokke.
- **Innlimingssperren gjelder bare inne i appen.** Eleven kan alltid skrive av tekst for hånd.
- **Filer eleven lagrer under eksamen**, kan ikke åpnes igjen før eksamensmodus er avsluttet.
  Velger eleven «Ny» under eksamen, kan det forrige dokumentet derfor ikke hentes fram igjen før
  etterpå, og bare hvis det ble lagret. (Etter en omstart tilbys likevel den automatiske
  sikkerhetskopien av dokumentet eleven arbeidet i under eksamen.)

## Anbefaling til tilsynet

- Se at det oransje banneret og rammen er synlig under hele eksamen, og at «Brukt tid» stemmer
  med når eksamen startet. Et banner med kort brukt tid betyr at modusen er startet på nytt.
- La eleven avslutte eksamensmodus mens du ser på, og kontroller tallene for tapt fokus og
  omstarter, og hvor lenge filvelgere har vært framme. Lagre loggen sammen med besvarelsen.
- Trengs reelle sperrer, må de komme fra operativsystemet, enhetsadministrasjonen eller en egen
  sikker eksamensløsning.

## Teknisk

- Reglene står samlet i `crates/skolecas-api/src/exam_policy.rs` (`ExamRules`, og vinduet i
  `exam_policy/window.rs`), tilstanden og loggen i `exam.rs` (`exam/state.rs` og `exam/record.rs`). Grensesnittet får reglene med
  eksamensstatusen, og `src-tauri/src/exam.rs` gjør dem mot vinduet. En ny begrensning føres inn i
  `ExamRules`, ikke der den brukes.
- En ny filkommando føres inn i tabellen i `crates/skolecas-api/src/files.rs` som lesende eller
  skrivende; en test går gjennom alle, og en ukjent kommando avvises under eksamen.
- Tilstanden ligger i `exam.json` i appens datamappe så lenge eksamen pågår. Ferdige logger ligger
  som `exam-log-<sluttid>.json` (`.ny.json` til de er lagret eller lukket) og slettes ikke av appen.
- Kan `exam.json` ikke leses, fortsetter eksamensmodus med en ny logg, den gamle fila tas vare på
  som `exam.damaged`, og det meldes fra. Lar den seg ikke flytte, overskrives den ikke, og eksamen
  kan da ikke avsluttes før den er ryddet bort. Når fila er borte, kan eksamen avsluttes uten at
  appen startes på nytt.
- Kjøres grensesnittet i en vanlig nettleser (bare for testing), meldes tapt fokus av nettsiden,
  og det finnes ingen fullskjerm- eller lukkesperre.
- Reglene for vinduet er enhetstestet, men selve vindushåndteringen (fullskjerm, lukking,
  minimering, «Avslutt» fra Dock, fokus rundt filvelgere) er ikke prøvd automatisk. Prøv den på hver
  plattform før den tas i bruk.
