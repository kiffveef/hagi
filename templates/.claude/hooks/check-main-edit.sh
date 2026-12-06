#!/bin/bash
# Claude Code PreToolUse hook to block file edits while the repo is on main/master
# Allows .claude/ and git-ignored paths, which are outside the branch workflow
# Fail-open: a missing tool or unexpected input allows the edit, as --only installs may lack hooks
# Output uses hookSpecificOutput.permissionDecision (top-level decision/reason is deprecated for PreToolUse)

if ! command -v jq &> /dev/null || ! command -v git &> /dev/null; then
  exit 0
fi

# Emit a deny decision with the given reason
deny() {
  cat << EOF
{
  "hookSpecificOutput": {
    "hookEventName": "PreToolUse",
    "permissionDecision": "deny",
    "permissionDecisionReason": "$1"
  }
}
EOF
}

file=$(jq -r '.tool_input.file_path // .tool_input.notebook_path // empty' 2>/dev/null) || exit 0
[ -n "$file" ] || exit 0
[[ "$file" = /* ]] || file="$PWD/$file"

# A new file does not exist yet, so resolve the repo from its nearest existing parent
dir=$(dirname -- "$file")
while [ ! -d "$dir" ]; do
  parent=$(dirname -- "$dir")
  [ "$parent" = "$dir" ] && exit 0
  dir=$parent
done

# Allow the initial commit's files, matching the pre-commit hook
git -C "$dir" rev-parse --verify -q HEAD >/dev/null || exit 0
branch=$(git -C "$dir" branch --show-current 2>/dev/null) || exit 0
if [ "$branch" != "main" ] && [ "$branch" != "master" ]; then
  exit 0
fi

# Compare physical paths so a symlinked checkout still matches the toplevel
toplevel=$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null) || exit 0
toplevel=$(cd "$toplevel" 2>/dev/null && pwd -P) || exit 0
realdir=$(cd "$dir" 2>/dev/null && pwd -P) || exit 0
path="$realdir${file#"$dir"}"

# .claude/ may itself be the hagi sync repo, whose toplevel then ends in /.claude
case "$path" in
  "$toplevel"/.claude/*) exit 0 ;;
  */.claude/*) [[ "$toplevel" == */.claude ]] && exit 0 ;;
esac

# Exit 1 means not ignored; 0 (ignored) and errors allow
git -C "$toplevel" check-ignore -q -- "$path" 2>/dev/null
[ $? -eq 1 ] || exit 0

deny "File edits on $branch are blocked. Create a branch first: git switch -c <branch>"
exit 0
