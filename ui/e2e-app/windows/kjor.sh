#!/bin/sh
# Kjører ui/e2e-app mot Windows-appen (WebView2) i Windows 11-VM-en på hermes (docs/gjenstar.md B5).
#
#   sh ui/e2e-app/windows/kjor.sh <run-id> [testfiler relativt til ui/ ...]
#
# <run-id> er en kjøring av python-selftest.yml; den bygger e2e-appen som artefakten
# skolecas-app-windows-e2e (debug, med WebDriver-pluginen). Uten testfiler kjøres alle i e2e-app/.
#
# Før første kjøring etter at VM-en er startet: dobbeltklikk kjor-jobber.cmd i Shared i VM-en
# (http://<hermes>:8006), så jobbkøen kjører i skrivebordsøkta. Skriptet legger testene, appen og
# ui-filene i en egen mappe per jobb i Shared, publiserer jobben til slutt, venter på svaret og henter
# skjermbildene til e2e-app/skjermbilder/windows/. Jobbkøen har ingen frist: henger en jobb, stopp den
# i VM-en.
set -eu
run=${1:?bruk: kjor.sh <run-id> [testfiler ...]}
shift
host=${E2E_WINDOWS_HOST:-hermes}
share=.local/share/windows-test/shared
container=windows-test
ui=$(cd "$(dirname "$0")/../.." && pwd)
files=${*:-$(cd "$ui" && echo e2e-app/*.test.mjs)}

# Testfilene settes rett inn i jobbskriptet, så bare enkle stier til e2e-app/*.test.mjs slipper
# gjennom, de må finnes, og minst én må være valgt (ellers søker node --test selv, eller kjører en
# hjelpefil uten tester og melder grønt).
count=0
for f in $files; do
  case $f in *[!A-Za-z0-9._/-]* | *..*) echo "ugyldig testfil: $f" >&2; exit 2 ;; esac
  case $f in e2e-app/*.test.mjs) ;; *) echo "ikke en testfil i e2e-app/: $f" >&2; exit 2 ;; esac
  [ -f "$ui/$f" ] || { echo "finnes ikke: ui/$f" >&2; exit 2; }
  count=$((count + 1))
done
[ "$count" -gt 0 ] || { echo "ingen testfiler valgt" >&2; exit 2; }

# Samba i containeren gir Windows leases som ikke brytes når filer skrives rett på hermes, og da ser
# Windows ikke nye jobber. dockur skriver smb.conf på nytt ved hver start, så merket ligger i
# /dev/shm (en ny tmpfs for hver containerstart) og settes først når endringen er lest inn og Windows
# har koblet til på nytt.
ssh "$host" "docker exec $container sh -ec '
  test -f /dev/shm/skolecas-leases-av && exit 0
  grep -q \"smb2 leases = no\" /etc/samba/smb.conf ||
    sed -i \"/^\[global\]/a\    smb2 leases = no\n    smb3 directory leases = no\n    oplocks = no\" /etc/samba/smb.conf
  smbcontrol smbd reload-config
  smbcontrol smbd close-share Data
  touch /dev/shm/skolecas-leases-av'"

# Appen fra kjøringen, lastet ned én gang.
cache="$(git -C "$ui" rev-parse --path-format=absolute --git-common-dir)/windows-e2e/$run"
if [ ! -f "$cache/skolecas-app-e2e.exe" ]; then
  gh run download "$run" -R atseland/SkoleCAS -n skolecas-app-windows-e2e -D "$cache"
fi
built=$(gh run view "$run" -R atseland/SkoleCAS --json headSha --jq .headSha)
echo "app fra $built, tester fra $(git -C "$ui" rev-parse HEAD)$(git -C "$ui" diff --quiet HEAD -- . || echo ' (med ucommittede endringer)')"

job="e2e-$(date +%Y%m%d-%H%M%S)-$$"
data="$share/kjoringer/$job"
ssh "$host" "mkdir -p $data/ui $share/jobb"
rsync -a --exclude skjermbilder "$ui/e2e-app/" "$host:$data/e2e-app/"
rsync -a "$ui/package.json" "$ui/pnpm-lock.yaml" "$ui/pnpm-workspace.yaml" "$host:$data/ui/"
rsync -a "$cache/skolecas-app-e2e.exe" "$host:$data/"
# smoke.test.mjs sammenligner «Om SkoleCAS» med NOTICE i repo-roten.
rsync -a "$ui/../NOTICE" "$host:$data/"
shasum -a 256 "$cache/skolecas-app-e2e.exe" | cut -d' ' -f1 | ssh "$host" "cat > $data/sha256"
rsync -a "$ui/e2e-app/windows/runner.ps1" "$ui/e2e-app/windows/kjor-jobber.cmd" "$host:$share/"

# Jobben publiseres sist (mv), så jobbkøen aldri ser en halv jobb.
script=$(sed -e "s#JOB#$job#g" -e "s#FILES#$files#" "$ui/e2e-app/windows/e2e.ps1")
printf '%s\n' "$script" | ssh "$host" "cat > $share/jobb/$job.tmp && mv $share/jobb/$job.tmp $share/jobb/$job.ps1"
echo "jobb $job sendt; venter (jobbkøen må kjøre i VM-en)"

# Første kjøring installerer Node og avhengighetene (ca. 2 min); testene tar ca. 1 min.
waited=0
until ssh "$host" "test -f $share/jobb/$job.ferdig"; do
  if [ "$waited" -ge 900 ]; then
    echo "ingen svar etter 15 min: kjører jobbkøen i VM-en? Jobben ligger fortsatt i køen." >&2
    exit 1
  fi
  if [ "$waited" -eq 30 ] && ssh "$host" "test -f $share/jobb/$job.ps1"; then
    echo "jobben er ikke plukket opp: start kjor-jobber.cmd i Shared i VM-en" >&2
  fi
  sleep 10
  waited=$((waited + 10))
done
ssh "$host" "cat $share/jobb/$job.log"
rm -rf "$ui/e2e-app/skjermbilder/windows"
mkdir -p "$ui/e2e-app/skjermbilder"
scp -qr "$host:$data/skjermbilder" "$ui/e2e-app/skjermbilder/windows" 2>/dev/null || true
code=$(ssh "$host" "cat $share/jobb/$job.ferdig" | tr -d '\r ')
ssh "$host" "rm -rf $data $share/jobb/kjorer/$job.ps1"
echo "exit $code"
exit "${code:-1}"
