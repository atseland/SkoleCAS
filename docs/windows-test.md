# Windows-testmiljøet på hermes

En Windows 11-VM på hermes, for å teste SkoleCAS i WebView2 på ekte x64-Windows. Satt opp
2026-12-09 og 2026-12-10. `ui/e2e-app` (16 tester) var grønn der 2026-12-10, to løyper på rad
(docs/gjenstar.md B5).

## Hvor det bor
- **VM-en:** containeren `windows-test` (dockur/windows, Windows 11 Enterprise Evaluation, 4 GB RAM,
  2 kjerner, norsk tastatur og tid). Oppsettet og driftskommandoene står i maskin-repoet:
  `~/ATSeland/maskin/hermes/windows-test/compose.yml`. Den startes bare ved behov; ingen autostart.
- **Delt mappe:** `~/.local/share/windows-test/shared` på hermes er «Shared» (Z:) i Windows.
- **Ren Windows:** øyeblikksbilde i `~/.local/share/windows-test/snapshot-ren` på hermes; kommandoen
  for å gå tilbake står i `compose.yml`. Evalueringen varer 90 dager.
- **Innlogging:** brukeren `elev`. Passordet ligger i en fil på hermes (se `compose.yml`), aldri i git
  eller i chat.
- Portene er bare åpne på tailnet-adressen til hermes: nettleser (noVNC) på port 8006, RDP
  (Windows App på macen) på 3389.

## Kjøre e2e-app-testene
1. Appen kommer fra GitHub, ikke fra macen: `python-selftest.yml` (startes for hånd,
   `workflow_dispatch`) bygger debug-appen med WebDriver-pluginen som artefakten
   `skolecas-app-windows-e2e`. Grenen må altså være pushet, og push krever brukerens go.
2. Etter at VM-en er startet: dobbeltklikk `kjor-jobber.cmd` i Shared i VM-en, så jobbkøen kjører i
   skrivebordsøkta (appvinduet trenger et skrivebord).
3. Fra macen: `sh ui/e2e-app/windows/kjor.sh <run-id> [e2e-app/<fil>.test.mjs ...]`. Skriptet laster
   ned appen én gang, legger jobben i Shared, venter på svaret og henter skjermbildene til
   `ui/e2e-app/skjermbilder/windows/`. Jobbkøen har ingen frist: henger en jobb, stopp den i VM-en.

For hånd (uten WebDriver): samme kjøring lagrer debug-appen som `skolecas-app-windows-debug`. Last ned
med `gh run download <run-id>`, kopier med `scp` til `hermes:~/.local/share/windows-test/shared` og
start den fra Shared i VM-en. Artefaktene ligger i 14 dager (debug) og 7 dager (e2e) og kan lastes ned av alle, siden repoet er
offentlig; de er bare debug-bygg.

Delene: `ui/e2e-app/windows/kjor.sh` (macen), `runner.ps1` og `kjor-jobber.cmd` (jobbkøen i VM-en),
`e2e.ps1` (én jobb).

## Kjente begrensninger
- WebDriver-pluginen slår på fokusemulering i WebView2, så et ekte vindusbytte gir ingen focus/blur
  under en økt (B1 i gjenstar.md må prøves for hånd).
- VM-en har ingen GPU; WebGL 2 går i programvare.
- Norsk tastatur i VM-en: amerikanske taster fra noVNC blir feil («+» sendes som `-`, «=» som
  `Shift+0`).
- Samba-leases slås av i containeren av `kjor.sh` ved første kjøring etter start; ellers ser
  Windows ikke nye jobber.
- Ikke prøvd her: filvelgeren, skalering og en ekte PC (B5). PDF-eksporten
  (`sh ui/e2e-app/windows/kjor.sh <run-id> e2e-app/pdf.test.mjs`, B9 fase 4) går forbi filvelgeren
  med testkroken `e2e_next_path`; grønn i VM-en 2026-12-10 (GitHub-kjøring 48627773929).
