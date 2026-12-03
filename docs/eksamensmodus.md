# Eksamensmodus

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
   **Lagre logg …**.

## Det eksamensmodus gjør

| Tiltak | Hvordan |
| --- | --- |
| Nytt, tomt dokument | Motoren tømmer dokumentet og sikkerhetskopien fra før eksamen. |
| Eksisterende filer kan ikke åpnes | Motoren avviser «Åpne» og gir en tom liste over nylig brukte filer. Verktøyfiler (`.skverktøy`) kan ikke importeres. |
| Verktøybiblioteket er skjult | Egne verktøy lagret før eksamen kan ikke brukes eller kopieres. Nye kan lages i dokumentet. |
| Fullskjerm, øverst, uten minimering | Settes av appvinduet. Går vinduet ut av fullskjerm, settes det tilbake når det får fokus igjen. |
| Lukking stoppes | Lukkeknappen og «Avslutt» i menyen gjør ingenting; forsøket loggføres. |
| Minimering | Blir vinduet likevel minimert, hentes det fram igjen, og forsøket loggføres. |
| Tapt fokus | Hver gang vinduet mister fokus, loggføres det og telles i banneret. Appens egne filvelgere telles ikke. |
| Innliming utenfra (valgfritt) | Bare tekst som er kopiert eller klippet ut inne i appen under eksamen, kan limes inn. Dra og slipp utenfra stoppes. Forsøk loggføres. |
| Omstart | Eksamensmodus lagres i appens datamappe. Avsluttes appen og startes igjen, er eksamensmodus fortsatt aktiv, og omstarten står i loggen. |
| Ingen nettverkstrafikk fra appen | SkoleCAS bruker ikke nettet, verken i eller utenfor eksamensmodus. Se «Nettverk» under. |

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
  omstarter. Lagre loggen sammen med besvarelsen.
- Trengs reelle sperrer, må de komme fra operativsystemet, enhetsadministrasjonen eller en egen
  sikker eksamensløsning.

## Teknisk

- Reglene håndheves i Rust (`crates/skolecas-api/src/exam.rs`). Vinduet styres fra
  `src-tauri/src/exam.rs`.
- Tilstanden ligger i `exam.json` i appens datamappe så lenge eksamen pågår.
- Kjøres grensesnittet i en vanlig nettleser (bare for testing), meldes tapt fokus av nettsiden,
  og det finnes ingen fullskjerm- eller lukkesperre.
- Vindushåndteringen (fullskjerm, lukking, minimering) er bare kontrollert ved kompilering; de
  automatiske testene kjører i en hodeløs nettleser. Prøv den på hver plattform før den tas i bruk.
