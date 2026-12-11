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
    deny "Bare ${free} GB ledig disk (grense ${MIN_FREE_GB} GB). Ikke start nye worktrees eller byggende agenter nå. Kjør cargo clean i ferdige worktrees og si fra til brukeren hvis det ikke holder. Worktrees slettes ikke for hånd; ~/ATSeland/maskin/bin/rydd-worktrees.sh fjerner merget worktrees hver natt."
  fi
  n=$(worktrees | wc -l | tr -d ' ')
  if [ "$n" -ge "$MAX_WORKTREES" ]; then
    merged=$(worktrees | awk '$3=="merget"{print "  " $1 " (" $2 ")"}')
    deny "Det finnes allerede ${n} worktrees (maks ${MAX_WORKTREES}). Flett inn ferdige grener og vent på at ~/ATSeland/maskin/bin/rydd-worktrees.sh fjerner dem (hver natt, merget, rene og urørte i 24 t); slett dem ikke for hånd. Si fra til brukeren hvis det blokkerer.${merged:+ Merget (fjernes av skriptet):
$merged}"
  fi
}

# E2e går gjennom pnpm-skriptene, som har kø for hele maskinen og gjenbruker resultatet når koden og
# kommandoen er uendret (maskin/bin/testkjor.py, brukerens valg 2026-12-09, Q1; før det nektet vakta
# samme fil på samme kode, brukerens valg 2026-12-08). Vakta nekter hele suiten uten brukerens ja, og
# e2e som startes direkte med node, utenom køen.
e2e_gate() {
  local cmd=$1 seg full=""
  local pnpm="\\bpnpm\\b[^;&|]*[[:space:]](run[[:space:]]+)?e2e(:[a-z]+)?([[:space:]][^;&|]*|[;&|)'\"]|\$)"
  local runner='\bnode\b[^;&|]*e2e/(stress|webkit|shard|ytelse-ui)\.mjs\b[^;&|]*'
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
    # e2e:app kjører én fast fil mot den ekte Tauri-appen (ui/e2e-app/), ikke suiten.
    # Bare skriptet alene (med -C/--dir og en omdirigering til slutt) er unntatt: argumenter etter det
    # (filer, mapper, globmønster) legges bak `node --test`, og en kommentar kan skjule et annet skript.
    *e2e:app*)
      grep -Eq '^pnpm([[:space:]]+(-C|--dir)[[:space:]=]+[^[:space:]]+)*[[:space:]]+(run[[:space:]]+)?e2e:app([[:space:]]+[0-9]?>)?[[:space:]]*$' <<<"$seg" || full=1
      # Argumenter i anførselstegn er fjernet fra $seg; se etter dem i den opprinnelige kommandoen.
      grep -Eq "e2e:app[[:space:]]+[^[:space:]0-9;&|]" <<<"$1" && full=1
      ;;
    *stress*) grep -Eq -- '--file[= ]' <<<"$seg" || full=1 ;;
    # Ytelsesmålingen kjører ingen testfiler, bare scenariene i e2e/ytelse-ui.mjs (forslag fra
    # implementer 2026-12-11, godtatt av orkestratoren, ikke brukerens valg). Direkte med node nektes lenger ned.
    *e2e:ytelse* | *ytelse-ui.mjs*) ;;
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

  [ "$approved" = 1 ] && return 0
  if grep -Eq -- '--p(å|a)-nytt' <<<"$cmd"; then
    deny "--på-nytt kjører e2e igjen på kode som allerede har et resultat. Les sammendraget fra forrige kjøring (stien står i utdataene, under .git/testkjor/). En test du mistenker er ustabil, gjenskapes med pnpm -C ui e2e:stress --file <område> --runs 5. Har brukeren bedt om ny kjøring: legg til '# godkjent-av-bruker'."
  fi
  local direkte=""
  while IFS= read -r seg; do
    case "$seg" in "" | *--check* | *shard.mjs*--list*) ;; *) direkte=1 ;; esac
  done < <(grep -oE "$direct|$runner" <<<"$cmd")
  if [ -n "$direkte" ]; then
    deny "E2e kjøres gjennom pnpm-skriptene, ikke direkte med node: pnpm -C ui e2e:files e2e/<område>.test.mjs [flere filer] (filtrer med --test-name-pattern), eller pnpm -C ui e2e:stress --file <område> --runs 5. Skriptene bygger ui, står i kø for hele maskinen (maks to samtidig) og gir det lagrede resultatet når koden er uendret. Har brukeren bedt om direkte kjøring: legg til '# godkjent-av-bruker'."
  fi
}

# Kode redigeres med Edit-verktøyet, ikke med perl -i, sed -i, omdirigering (>, >>, tee) eller
# python/node som skriver filer (brukerens valg 2026-12-09, Q8). Myk sperre: gjelder bare filer under
# crates/, ui/ og src-tauri/, og slipper gjennom når kommandoen har en begrunnelse
# ('# skriptredigering: <grunn>') eller brukerens ja.
script_edit_gate() {
  local cmd=$1 cwd=$2 bare paths='(^|[[:space:]/=<>])(crates|ui|src-tauri)(/|[[:space:]]|$)' hit="" incode=""
  local code='(crates|ui|src-tauri)/'
  grep -Eq '# skriptredigering:[[:space:]]*[^[:space:]]' <<<"$cmd" && return 0
  # Tekst i anførselstegn er argumenter (regex i sed, commit-meldinger), ikke stier eller flagg.
  bare=$(sed -E "s/'[^']*'//g; s/\"[^\"]*\"//g" <<<"$cmd")
  # Står kommandoen i en kodemappe (cwd eller `cd crates/…`), er en relativ sti også kode (funn fra
  # review-rettingen 2026-12-09: `cat >> tests/x.rs` fra crates/skolecas-api slapp gjennom).
  if grep -Eq '/(crates|ui|src-tauri)(/|$)' <<<"$cwd" ||
    grep -Eq '(^|[;&|[:space:](])cd[[:space:]]+([^;&|[:space:]]*/)?(crates|ui|src-tauri)([/[:space:];&|]|$)' <<<"$bare"; then
    incode=1
    # En relativ sti (ikke /, ~, $VAR eller et flagg) eller en sti gjennom en kodemappe. En sti i
    # en variabel (`> $S/server.log`) peker nesten alltid ut av repoet (scratch, logg).
    code='([^-/~$[:space:]&;|]|[^[:space:]&;|]*(crates|ui|src-tauri)/)'
  else
    code='[^[:space:]&;|]*(crates|ui|src-tauri)/'
  fi
  if [ -n "$incode" ] || grep -Eq "$paths" <<<"$bare"; then
    grep -Eq '\b(perl|sed)\b[^;&|]*[[:space:]](-[a-zA-Z]*i([.[:space:]]|$)|--in-place)' <<<"$bare" && hit=1
    grep -Eq "(^|[^0-9&>])>>?[[:space:]]*$code" <<<"$bare" && hit=1
    grep -Eq "\\btee\\b[^;&|]*[[:space:]]$code" <<<"$bare" && hit=1
  fi
  # Python og node skriver ofte med stien i anførselstegn, så her sjekkes hele kommandoen.
  grep -Eq '\b(python3?|node)\b' <<<"$cmd" &&
    grep -Eq 'write_text|write_bytes|\.write\(|writeFileSync|appendFileSync|open\([^)]*,[[:space:]]*['"'"'"][wa]' <<<"$cmd" &&
    { [ -n "$incode" ] || grep -Eq "(crates|ui|src-tauri)/" <<<"$cmd"; } && hit=1
  [ -n "$hit" ] || return 0
  deny "Kode i crates/, ui/ og src-tauri/ redigeres med Edit-verktøyet (CLAUDE.md, «Arbeidsmåte»), ikke med perl -i, sed -i, >, >>, tee eller python/node som skriver filer. Les med Read og rediger med Edit. Trengs en masseendring som Edit ikke klarer: legg til '# skriptredigering: <hvorfor>' i kommandoen."
}

case "$event" in
SessionStart)
  free=$(free_gb)
  list=$(worktrees)
  n=$(printf '%s' "$list" | grep -c . || true)
  echo "Agentstatus: ${free:-?} GB ledig disk; ${n} worktrees (maks ${MAX_WORKTREES})."
  if [ "${free:-999}" -lt "$MIN_FREE_GB" ]; then echo "ADVARSEL: under ${MIN_FREE_GB} GB ledig. Rydd før nytt arbeid."; fi
  printf '%s\n' "$list" | awk '$3=="merget"{print "Merget worktree (fjernes av rydd-worktrees.sh i natt): " $1 " (" $2 ")"}'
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

  [ "$approved" = 1 ] || script_edit_gate "$cmd" "$(jq -r '.cwd // empty' <<<"$input")"

  e2e_gate "$cmd" "$(jq -r '.cwd // empty' <<<"$input")"

  if grep -Eq '\bgit\b[^;&|]*\bworktree add\b' <<<"$cmd"; then
    worktree_gate
  fi

  # Bygg med nesten full disk gir ENOSPC hos alle agenter samtidig.
  if grep -Eq '\b(cargo (build|test|clippy|run|check)|npm (ci|install|i)|pnpm (install|i|build|e2e)|next build|tauri build)\b' <<<"$cmd"; then
    free=$(free_gb)
    if [ -n "$free" ] && [ "$free" -lt "$HARD_FREE_GB" ]; then
      deny "Bare ${free} GB ledig disk. Ikke bygg nå: kjør cargo clean i ferdige worktrees og si fra til brukeren (worktrees slettes ikke for hånd)."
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
