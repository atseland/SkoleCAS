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
