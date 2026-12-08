#!/usr/bin/env bash
# Vaktpost for agenter i dette repoet (kobles inn i .claude/settings.json).
# Kommer fra review av agentenes arbeidsmåte 2026-12-04: disken gikk full med parallelle
# worktrees, agenter tok tastaturfokus, drepte andres prosesser med pkill og installerte globalt.
#
# Innstillinger (miljøvariabler satt i hook-kommandoen):
#   AGENT_MAX_WORKTREES  maks antall worktrees ved siden av hovedmappa (standard 3)
#   AGENT_MIN_FREE_GB    minste ledige disk før nye worktrees/delegeringer (standard 40)
#   AGENT_FOCUS_GUARD    1 = nekt osascript-input, cliclick og fullskjerm-screencapture
set -u

MAX_WORKTREES=${AGENT_MAX_WORKTREES:-3}
MIN_FREE_GB=${AGENT_MIN_FREE_GB:-40}
HARD_FREE_GB=15
FOCUS_GUARD=${AGENT_FOCUS_GUARD:-0}

input=$(cat)
event=$(jq -r '.hook_event_name // empty' <<<"$input")
tool=$(jq -r '.tool_name // empty' <<<"$input")
dir=${CLAUDE_PROJECT_DIR:-$(pwd)}

free_gb() { df -g "$dir" 2>/dev/null | awk 'NR==2{print $4}'; }

base_ref() {
  if git -C "$dir" rev-parse -q --verify origin/main >/dev/null 2>&1; then echo origin/main; else echo main; fi
}

# Én linje per worktree (utenom hovedmappa): "<sti> <gren> <merget|ikke-merget>".
# "merget" = grenen er inne i main, worktreen er ren og ikke rørt på 30 min
# (en helt ny worktree står på main uten commits og ser ellers merget ut).
worktrees() {
  local base; base=$(base_ref)
  git -C "$dir" worktree list --porcelain 2>/dev/null | awk '/^worktree /{w=$2} /^branch /{sub("refs/heads/","",$2); print w, $2}' | tail -n +2 |
    while read -r w b; do
      local idx state=ikke-merget
      idx=$(git -C "$w" rev-parse --git-path index 2>/dev/null)
      case "$idx" in /*) ;; *) idx="$w/$idx" ;; esac
      if git -C "$dir" merge-base --is-ancestor "$b" "$base" 2>/dev/null &&
        [ -z "$(git -C "$w" status --porcelain 2>/dev/null)" ] &&
        [ -n "$(find "$idx" -mmin +30 2>/dev/null)" ]; then
        state=merget
      fi
      echo "$w $b $state"
    done
}

deny() {
  jq -n --arg r "$1" '{hookSpecificOutput:{hookEventName:"PreToolUse",permissionDecision:"deny",permissionDecisionReason:$r}}'
  exit 0
}

worktree_gate() {
  local free n merged
  free=$(free_gb)
  if [ -n "$free" ] && [ "$free" -lt "$MIN_FREE_GB" ]; then
    deny "Bare ${free} GB ledig disk (grense ${MIN_FREE_GB} GB). Ikke start nye worktrees eller byggende agenter nå. Fjern merget worktrees (git worktree remove), kjør cargo clean i ferdige worktrees, og si fra til brukeren hvis det ikke holder."
  fi
  n=$(worktrees | wc -l | tr -d ' ')
  if [ "$n" -ge "$MAX_WORKTREES" ]; then
    merged=$(worktrees | awk '$3=="merget"{print "  " $1 " (" $2 ")"}')
    deny "Det finnes allerede ${n} worktrees (maks ${MAX_WORKTREES}). Flett inn og fjern ferdige worktrees før du starter flere.${merged:+ Merget og klare til fjerning (sjekk git status først):
$merged}"
  fi
}

# Samme e2e-fil to ganger på samme kode (brukerens valg 2026-12-08, etter kvelder med 2–4 like
# kjøringer). Koden er HEAD pluss uncommittede endringer i worktreen, beregnet likt i
# maskin/bin/testkjor.py (som pnpm e2e-skriptene går gjennom); endres den ene, må den andre følge. Hele suiten krever brukerens ja.
# Loggen ligger i git-mappa, delt av alle worktrees: <nøkkel> <fil> <tid>.
e2e_gate() {
  local cmd=$1 cwd=${2:-$dir} here=${2:-$dir} target wt key log file pattern when hits files seg full=""
  local pnpm="\\bpnpm\\b[^;&|]*[[:space:]](run[[:space:]]+)?e2e(:[a-z]+)?([[:space:]][^;&|]*|[;&|)'\"]|\$)"
  local runner='\bnode\b[^;&|]*e2e/(stress|webkit|shard)\.mjs\b[^;&|]*'
  local direct='\bnode\b[^;&|]*[[:space:]]--test\b[^;&|]*'
  local end="([[:space:]\"')]|\$)"
  # Tekst i anførselstegn er argumenter (grep, jq, sed, commit-meldinger), ikke kommandoer, så den
  # telles ikke. Unntak: `bash -c`, `sh -c`, `zsh -c` og `eval` kjører teksten.
  local bare
  bare=$(sed -E "s/'[^']*'//g; s/\"[^\"]*\"//g" <<<"$cmd")
  grep -Eq '\b(ba|z)?sh[[:space:]]+-c\b|\beval\b' <<<"$bare" || cmd=$bare
  grep -Eq "$pnpm|$runner|$direct" <<<"$cmd" || return 0

  # Hele suiten (funn fra review 2026-12-08): pnpm e2e og e2e:webkit, stress uten --file, shard uten
  # --list, og node --test uten filnavn, med en mappe eller med et globmønster.
  while IFS= read -r seg; do
    case "$seg" in
    *--check*) ;;
    *e2e:files*)
      grep -Eq '\.test\.mjs' <<<"$seg" || full=1
      grep -Eq '[^[:space:]]*\*[^[:space:]]*' <<<"$seg" && full=1
      ;;
    *stress*) grep -Eq -- '--file[= ]' <<<"$seg" || full=1 ;;
    *shard.mjs*) grep -Eq -- '--list\b' <<<"$seg" || full=1 ;;
    *) full=1 ;;
    esac
  done < <(grep -oE "$pnpm|$runner" <<<"$cmd")
  while IFS= read -r seg; do
    grep -Eq "\.[cm]?[jt]s$end" <<<"$seg" || full=1
    grep -Eq "[^[:space:]]*\*[^[:space:]]*\.mjs|(^|[[:space:]\"'/])e2e/?$end" <<<"$seg" && full=1
  done < <(grep -oE "$direct" <<<"$cmd")
  if [ "$approved" = 0 ] && [ -n "$full" ]; then
    deny "Hele e2e-suiten kjøres bare når brukeren ber om det (CLAUDE.md, «Tester»). Kjør de berørte filene med navn, uten globmønster: pnpm -C ui e2e:files e2e/<område>.test.mjs [flere filer]. Én ustabil test: pnpm -C ui e2e:stress --file <område> --runs 5. Har brukeren bedt om full e2e: legg til '# godkjent-av-bruker'."
  fi

  files=$(grep -oE "$direct|$pnpm" <<<"$cmd" | grep -oE '[A-Za-z0-9_.-]+\.test\.mjs' | sort -u | sed 's|^|e2e/|')
  [ -n "$files" ] || return 0
  [ "$approved" = 1 ] && return 0

  # Worktreen kommandoen kjører i: cwd, så hver `cd` og `pnpm -C` i rekkefølge.
  while read -r target; do
    [ -n "$target" ] || continue
    case "$target" in /*) ;; *) target="$here/$target" ;; esac
    [ -d "$target" ] && here=$target
  done < <(grep -oE '(^|[;&|[:space:](])(cd|pnpm[[:space:]]+-C)[[:space:]]+[^;&|[:space:])]+' <<<"$cmd" | awk '{print $NF}')
  wt=$(git -C "$here" rev-parse --show-toplevel 2>/dev/null) || wt=$(git -C "$cwd" rev-parse --show-toplevel 2>/dev/null) || return 0

  key=$({
    git -C "$wt" rev-parse HEAD
    git -C "$wt" diff HEAD --binary
    git -C "$wt" ls-files -o --exclude-standard -z | (cd "$wt" && xargs -0 shasum 2>/dev/null)
  } | shasum | cut -c1-16)
  pattern=$(grep -oE -- "--test-name-pattern[= ](\"[^\"]*\"|'[^']*'|[^[:space:]]+)" <<<"$cmd" | shasum | cut -c1-8)
  log="$(git -C "$wt" rev-parse --path-format=absolute --git-common-dir)/agent-e2e-runs.log"

  # Loggen: "<nøkkel> <fil> <tid> startet|ferdig <kommando-hash>". «ferdig» skrives av PostToolUse
  # (e2e_done) når kjøringen gikk i forgrunnen og ikke ble avbrutt. Bare en ferdig kjøring sperrer;
  # en som startet de siste 3 minuttene sperrer også, så samme fil ikke startes to ganger samtidig.
  # Linjer uten status er fra før 2026-12-08 og regnes som ferdige.
  local recent now
  now=$(date +%s)
  hits=""
  for file in $files; do
    when=$(awk -v k="$key-$pattern" -v f="$file" '$1==k && $2==f && ($4=="" || $4=="ferdig") {print $3}' "$log" 2>/dev/null | tail -1)
    if [ -n "$when" ]; then
      hits="$hits $file (kjørt $when)"
      continue
    fi
    recent=$(awk -v k="$key-$pattern" -v f="$file" '$1==k && $2==f && $4=="startet" {print $6}' "$log" 2>/dev/null | tail -1)
    [ -n "$recent" ] && [ $((now - recent)) -lt 180 ] && hits="$hits $file (startet for under 3 min siden)"
  done
  if [ -n "$hits" ]; then
    deny "Allerede kjørt på nøyaktig denne koden i $wt:$hits. Ikke kjør samme e2e på nytt: les utdataene du har. Sammendrag og logg for denne koden ligger i $(dirname "$log")/testkjor/$key/ (én mappe per kommando, sammendrag.txt og logg.txt). En avbrutt kjøring eller en i bakgrunnen sperrer ikke etter 3 min. Har brukeren bedt om ny kjøring: legg til '# godkjent-av-bruker'."
  fi
  local hash
  hash=$(shasum <<<"$1" | cut -c1-12)
  for file in $files; do echo "$key-$pattern $file $(date '+%Y-%m-%dT%H:%M') startet $hash $now" >>"$log"; done
}

# PostToolUse: marker kjøringene fra samme kommando som ferdige, men bare når den gikk i forgrunnen
# og ikke ble avbrutt. Nøkkelen tas fra «startet»-linjen, så filer testene lager underveis ikke
# endrer den.
e2e_done() {
  local cmd=$1 cwd=${2:-$dir} hash log
  [ "$(jq -r '.tool_input.run_in_background // false' <<<"$input")" = true ] && return 0
  [ "$(jq -r '.tool_response.interrupted // false' <<<"$input" 2>/dev/null)" = true ] && return 0
  log="$(git -C "$cwd" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)/agent-e2e-runs.log"
  [ -f "$log" ] || return 0
  hash=$(shasum <<<"$cmd" | cut -c1-12)
  # Bare den siste starten av denne kommandoen (samme sekund), ikke eldre som ble avbrutt.
  local done
  done=$(awk -v h="$hash" -v t="$(date '+%Y-%m-%dT%H:%M')" '
    $4=="startet" && $5==h { if ($6 > last) { last=$6; n=0 } if ($6 == last) line[++n]=$1 " " $2 " " t " ferdig " h }
    END { for (i=1; i<=n; i++) print line[i] }' "$log")
  [ -n "$done" ] && echo "$done" >>"$log"
  return 0
}

case "$event" in
SessionStart)
  free=$(free_gb)
  list=$(worktrees)
  n=$(printf '%s' "$list" | grep -c . || true)
  echo "Agentstatus: ${free:-?} GB ledig disk; ${n} worktrees (maks ${MAX_WORKTREES})."
  if [ "${free:-999}" -lt "$MIN_FREE_GB" ]; then echo "ADVARSEL: under ${MIN_FREE_GB} GB ledig. Rydd før nytt arbeid."; fi
  printf '%s\n' "$list" | awk '$3=="merget"{print "Merget worktree som bør fjernes: " $1 " (" $2 ")"}'
  if git -C "$dir" remote | grep -q .; then
    ahead=$(git -C "$dir" rev-list --count origin/main..main 2>/dev/null || echo "?")
    [ "$ahead" != "0" ] && echo "main er ${ahead} commits foran origin/main (ikke sikkerhetskopiert)."
  else
    echo "Repoet har ingen remote: alt arbeid finnes bare på denne disken."
  fi
  exit 0
  ;;
PreToolUse) ;;
PostToolUse)
  [ "$tool" = Bash ] && e2e_done "$(jq -r '.tool_input.command // empty' <<<"$input")" "$(jq -r '.cwd // empty' <<<"$input")"
  exit 0
  ;;
*) exit 0 ;;
esac

case "$tool" in
Bash)
  cmd=$(jq -r '.tool_input.command // empty' <<<"$input")
  approved=0
  grep -q '# godkjent-av-bruker' <<<"$cmd" && approved=1

  # Globale installasjoner og endringer utenfor repoet krever brukerens ja.
  if [ "$approved" = 0 ] && grep -Eq '(^|[;&|[:space:](])(brew (install|upgrade|reinstall)|cargo install|pipx install|uv tool install|tlmgr install|gem install|yarn global add)\b|\b(npm|pnpm)\b[^;&|]*[[:space:]](-g|--global)\b|\bpip3? install\b[^;&|]*(--user|--break-system-packages)' <<<"$cmd"; then
    deny "Global installasjon krever brukerens ja. Spør brukeren først (hva, hvorfor, hvor stort). Har brukeren alt sagt ja i denne økten: kjør kommandoen igjen med '# godkjent-av-bruker' til slutt."
  fi

  # pkill/killall på navn treffer prosessene til andre agenter og brukeren.
  if grep -Eq '(^|[;&|[:space:](])(pkill|killall)\b' <<<"$cmd" && ! grep -qF "$dir" <<<"$cmd"; then
    deny "Ikke bruk pkill/killall på et navn: det treffer andre agenters (og brukerens) prosesser. Finn PID-en for din egen prosess (lsof -ti :PORT, eller pgrep -f med full sti til denne mappa: $dir) og bruk kill <pid>."
  fi

  e2e_gate "$cmd" "$(jq -r '.cwd // empty' <<<"$input")"

  if grep -Eq '\bgit\b[^;&|]*\bworktree add\b' <<<"$cmd"; then
    worktree_gate
  fi

  # Bygg med nesten full disk gir ENOSPC hos alle agenter samtidig.
  if grep -Eq '\b(cargo (build|test|clippy|run|check)|npm (ci|install|i)|pnpm (install|i|build|e2e)|next build|tauri build)\b' <<<"$cmd"; then
    free=$(free_gb)
    if [ -n "$free" ] && [ "$free" -lt "$HARD_FREE_GB" ]; then
      deny "Bare ${free} GB ledig disk. Ikke bygg nå: rydd merget worktrees og byggemapper, og si fra til brukeren."
    fi
  fi

  if [ "$FOCUS_GUARD" = 1 ]; then
    if grep -Eq '\bcliclick\b' <<<"$cmd" ||
      { grep -Eq '\bosascript\b' <<<"$cmd" && grep -Eiq 'keystroke|key code|click|frontmost|activate|set (position|size|bounds)' <<<"$cmd"; } ||
      { grep -Eq '\bscreencapture\b' <<<"$cmd" && ! grep -Eq '\bscreencapture\b[^;&|]*[[:space:]]-l' <<<"$cmd"; }; then
      deny "Dette tar brukerens tastatur eller skjerm (osascript-input, cliclick, aktivering eller fullskjermbilde). Brukeren jobber på maskinen. Se CLAUDE.md: bruk scripts/verify-run.sh, AMARK_EVAL/AMARK_BROWSER_SCRIPT og screencapture -l <vindu-id>."
    fi
  fi
  ;;
Agent | Task)
  [ "$(jq -r '.tool_input.isolation // empty' <<<"$input")" = worktree ] && worktree_gate
  free=$(free_gb)
  if [ -n "$free" ] && [ "$free" -lt "$HARD_FREE_GB" ]; then deny "Bare ${free} GB ledig disk. Rydd før du starter flere agenter."; fi
  ;;
*delegate_task*)
  if grep -qi worktree <<<"$(jq -c '.tool_input' <<<"$input")"; then
    worktree_gate
  else
    free=$(free_gb)
    if [ -n "$free" ] && [ "$free" -lt "$HARD_FREE_GB" ]; then deny "Bare ${free} GB ledig disk. Rydd før du starter flere agenter."; fi
  fi
  ;;
esac
exit 0
