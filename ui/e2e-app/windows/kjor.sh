#!/bin/sh
# Kjører ui/e2e-app mot Windows-appen (WebView2) i Windows 11-VM-en på hermes (docs/gjenstar.md B5).
#
#   sh ui/e2e-app/windows/kjor.sh <run-id> [testfiler relativt til ui/ ...]
#
# <run-id> er en kjøring av python-selftest.yml; den bygger e2e-appen som artefakten
# skolecas-app-windows-e2e (debug, med WebDriver-pluginen). Uten testfiler kjøres alle i e2e-app/.
#
# Før første kjøring etter at VM-en er startet: dobbeltklikk kjor-jobber.cmd i Shared i VM-en
# (http://<hermes>:8006), så jobbkøen kjører i skrivebordsøkta. Skriptet legger testene, appen og en
# jobb i Shared, venter på svaret og henter skjermbildene til e2e-app/skjermbilder/windows/.
set -eu
run=${1:?bruk: kjor.sh <run-id> [testfiler ...]}
shift
host=${E2E_WINDOWS_HOST:-hermes}
share=.local/share/windows-test/shared
container=windows-test
ui=$(cd "$(dirname "$0")/../.." && pwd)
files=${*:-$(cd "$ui" && echo e2e-app/*.test.mjs)}

# Samba i containeren gir Windows leases som ikke brytes når filer skrives rett på hermes, og da ser
# Windows ikke nye jobber. dockur skriver smb.conf på nytt ved hver start, så dette sjekkes hver gang.
ssh "$host" "docker exec $container sh -c '
  grep -q \"smb2 leases = no\" /etc/samba/smb.conf && exit 0
  sed -i \"/^\[global\]/a\    smb2 leases = no\n    smb3 directory leases = no\n    oplocks = no\" /etc/samba/smb.conf
  smbcontrol smbd reload-config && smbcontrol smbd close-share Data'"

# Appen fra kjøringen, lastet ned én gang.
cache="$(git -C "$ui" rev-parse --git-common-dir)/windows-e2e/$run"
if [ ! -f "$cache/skolecas-app-e2e.exe" ]; then
  gh run download "$run" -R atseland/SkoleCAS -n skolecas-app-windows-e2e -D "$cache"
fi
built=$(gh run view "$run" -R atseland/SkoleCAS --json headSha --jq .headSha)
echo "app fra $built, tester fra $(git -C "$ui" rev-parse HEAD)$(git -C "$ui" diff --quiet HEAD -- . || echo ' (med ucommittede endringer)')"

rsync -a --delete --exclude skjermbilder "$ui/e2e-app/" "$host:$share/e2e-app/"
rsync -a "$ui/e2e-app/windows/runner.ps1" "$ui/e2e-app/windows/kjor-jobber.cmd" "$host:$share/"
rsync -a "$ui/package.json" "$ui/pnpm-lock.yaml" "$ui/pnpm-workspace.yaml" "$host:$share/ui/"
rsync -a "$cache/skolecas-app-e2e.exe" "$host:$share/"

job="e2e-$(date +%Y%m%d-%H%M%S)"
sed "s#FILES#$files#" "$ui/e2e-app/windows/e2e.ps1" |
  ssh "$host" "mkdir -p $share/jobb && cat > $share/jobb/$job.tmp && mv $share/jobb/$job.tmp $share/jobb/$job.ps1"
echo "jobb $job sendt; venter (jobbkøen må kjøre i VM-en)"

# Første kjøring installerer Node og avhengighetene (ca. 2 min); testene tar ca. 1 min.
waited=0
until ssh "$host" "test -f $share/jobb/$job.ferdig"; do
  if [ "$waited" -ge 900 ]; then
    echo "ingen svar etter 15 min: kjører jobbkøen i VM-en?" >&2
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
scp -qr "$host:$share/skjermbilder" "$ui/e2e-app/skjermbilder/windows" 2>/dev/null || true
code=$(ssh "$host" "cat $share/jobb/$job.ferdig" | tr -d '\r ')
echo "exit $code"
exit "$code"
