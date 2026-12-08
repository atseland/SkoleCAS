#!/bin/sh
# Kjører e2e gjennom testkjor.py i maskin-repoet: kø for hele maskinen (maks to kjøringer samtidig,
# brukerens valg 2026-12-08), samme resultat igjen når koden og kommandoen er uendret, og logg og
# sammendrag i <git-common-dir>/testkjor/. Se docstringen i maskin/bin/testkjor.py.
# Finnes ikke skriptet (CI, annen maskin), kjøres kommandoen direkte, med en advarsel.
w="$HOME/ATSeland/maskin/bin/testkjor.py"
[ -x "$w" ] && exec "$w" "$@"
echo "testkjor: fant ikke $w; kjører uten kø og gjenbruk" >&2
bygg=""
while [ $# -gt 0 ] && [ "$1" != "--" ]; do
  case "$1" in
  --bygg) bygg=$2; shift ;;
  --maks-repo) shift ;;
  esac
  shift
done
shift
[ -z "$bygg" ] || sh -c "$bygg" || exit
exec "$@"
