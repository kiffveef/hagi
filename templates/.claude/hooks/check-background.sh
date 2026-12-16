#!/bin/bash
# Claude Code PreToolUse hook to block Bash commands that background a process with `&` and never `wait`
# `cmd & echo $! > pid` records a wrapper's pid (npx, nohup, a subshell); killing it later leaves the
# real server running, so long-running processes belong in run_in_background, which TaskStop can stop
# Fail-open: a missing jq, unexpected input or a command this scanner cannot parse is allowed
# Output uses hookSpecificOutput.permissionDecision (top-level decision/reason is deprecated for PreToolUse)

if ! command -v jq &> /dev/null; then
  exit 0
fi

s=$(jq -r '.tool_input.command // empty' 2>/dev/null) || exit 0

# Most commands have no `&` outside &&, 2>&1, &>, |& and <&, so skip the scan for them
t=${s//&&/}
t=${t//>&/}
t=${t//&>/}
t=${t//|&/}
t=${t//<&/}
[[ "$t" == *"&"* ]] || exit 0

# Byte indexing keeps ${s:i:1} constant-time on long commands
LC_ALL=C
n=${#s}
nl=$'\n'
i=0
word=""
inword=0
quoted=0
cmdpos=1
bg=0
waited=0
hd_delims=()
hd_strips=()

# Close the current word; `wait` counts only as a command word, not as an argument or inside quotes
end_word() {
  if (( inword )); then
    if (( cmdpos && !quoted )) && [ "$word" = "wait" ]; then
      waited=1
    fi
    if (( !quoted )) && [[ "$word" =~ ^(then|do|else|elif|if|while|until|time|!)$ ]]; then
      cmdpos=1
    else
      cmdpos=0
    fi
  fi
  word=""
  inword=0
  quoted=0
}

# Skip a group opened at i by $1 and closed by $2 (${...}, $((...)), ((...))); its `&` is not an operator
skip_group() {
  local depth=0 ch
  while (( i < n )); do
    ch=${s:i:1}
    if [ "$ch" = "$1" ]; then
      ((depth++))
    elif [ "$ch" = "$2" ]; then
      ((depth--))
      if (( depth == 0 )); then
        ((i++))
        return 0
      fi
    fi
    ((i++))
  done
  exit 0
}

# Skip a quoted string starting after its opening quote $1; $2=1 honours backslash escapes
skip_quoted() {
  local ch
  while (( i < n )); do
    ch=${s:i:1}
    if (( $2 )) && [ "$ch" = "\\" ]; then
      ((i += 2))
      continue
    fi
    ((i++))
    [ "$ch" = "$1" ] && return 0
  done
  exit 0
}

# Read a heredoc delimiter word at i, removing its quotes
read_delim() {
  local ch delim="" strip=0
  if [ "${s:i:1}" = "-" ]; then
    strip=1
    ((i++))
  fi
  while [[ "${s:i:1}" == [[:blank:]] ]]; do ((i++)); done
  while (( i < n )); do
    ch=${s:i:1}
    case $ch in
      [[:space:]] | ';' | '&' | '|' | '(' | ')' | '<' | '>') break ;;
      \\) delim+=${s:i+1:1}; ((i += 2)) ;;
      \' | \")
        local rest=${s:i+1}
        [[ "$rest" == *"$ch"* ]] || exit 0
        local body=${rest%%"$ch"*}
        delim+=$body
        ((i += ${#body} + 2))
        ;;
      *) delim+=$ch; ((i++)) ;;
    esac
  done
  [ -n "$delim" ] || exit 0
  hd_delims+=("$delim")
  hd_strips+=("$strip")
}

# Skip the bodies of pending heredocs, starting at the line after i
skip_heredocs() {
  local k line rest pre
  for k in "${!hd_delims[@]}"; do
    # Without tab stripping one pattern search finds the delimiter line, far faster than a line loop
    if (( !hd_strips[k] )); then
      rest="$nl${s:i}$nl"
      pre=${rest%%"$nl${hd_delims[k]}$nl"*}
      if [ "$pre" = "$rest" ]; then
        i=$n
      else
        ((i += ${#pre} + ${#hd_delims[k]} + 1))
      fi
      continue
    fi
    while (( i < n )); do
      rest=${s:i}
      line=${rest%%"$nl"*}
      ((i += ${#line} + 1))
      if (( hd_strips[k] )); then
        line=${line#"${line%%[!$'\t']*}"}
      fi
      [ "$line" = "${hd_delims[k]}" ] && break
    done
  done
  hd_delims=()
  hd_strips=()
}

while (( i < n )); do
  c=${s:i:1}
  next=${s:i+1:1}
  case $c in
    \\)
      word+=$next
      inword=1
      quoted=1
      ((i += 2))
      ;;
    \')
      rest=${s:i+1}
      [[ "$rest" == *"'"* ]] || exit 0
      body=${rest%%"'"*}
      ((i += ${#body} + 2))
      inword=1
      quoted=1
      ;;
    \")
      ((i++))
      skip_quoted '"' 1
      inword=1
      quoted=1
      ;;
    \$)
      inword=1
      if [ "$next" = "'" ]; then
        ((i += 2))
        skip_quoted "'" 1
        quoted=1
      elif [ "$next" = "{" ]; then
        ((i++))
        skip_group '{' '}'
      elif [ "$next" = "(" ] && [ "${s:i+2:1}" = "(" ]; then
        ((i++))
        skip_group '(' ')'
      else
        word+=$c
        ((i++))
      fi
      ;;
    '#')
      if (( inword )); then
        word+=$c
        ((i++))
      else
        rest=${s:i}
        line=${rest%%"$nl"*}
        ((i += ${#line}))
      fi
      ;;
    ' ' | $'\t')
      end_word
      ((i++))
      ;;
    "$nl")
      end_word
      cmdpos=1
      ((i++))
      ((${#hd_delims[@]})) && skip_heredocs
      ;;
    ';' | '|')
      end_word
      cmdpos=1
      # ;; ;& ;;& || |& are all one operator
      [[ "$next" == [\;\&\|] ]] && ((i++))
      [ "${s:i+1:1}" = "&" ] && ((i++))
      ((i++))
      ;;
    '&')
      end_word
      if [ "$next" = "&" ]; then
        cmdpos=1
        ((i += 2))
      elif [ "$next" = ">" ]; then
        ((i += 2))
        [ "${s:i:1}" = ">" ] && ((i++))
      else
        bg=1
        cmdpos=1
        ((i++))
      fi
      ;;
    '<' | '>')
      end_word
      if [ "${s:i:3}" = "<<<" ]; then
        ((i += 3))
      elif [ "${s:i:2}" = "<<" ]; then
        ((i += 2))
        read_delim
      elif [ "$next" = "&" ]; then
        ((i += 2))
      elif [ "$next" = "(" ]; then
        cmdpos=1
        ((i += 2))
      else
        ((i++))
      fi
      ;;
    '(')
      end_word
      if [ "$next" = "(" ]; then
        skip_group '(' ')'
      else
        cmdpos=1
        ((i++))
      fi
      ;;
    ')' | '{' | '}' | '`')
      end_word
      cmdpos=1
      ((i++))
      ;;
    *)
      word+=$c
      inword=1
      ((i++))
      ;;
  esac
done
end_word

if (( bg && !waited )); then
  # shellcheck disable=SC2016 # backticks and $! are literal text in the message
  reason='Background `&` without `wait` orphans the process: killing $! hits the wrapper, not the server. Start it with run_in_background: true and stop it with TaskStop; for parallel jobs in one command, end with `wait`.'
  jq -n --arg r "$reason" '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "deny", permissionDecisionReason: $r}}'
fi
exit 0
