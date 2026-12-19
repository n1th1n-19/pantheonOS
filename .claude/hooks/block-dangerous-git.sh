#!/usr/bin/env bash
# Claude Code PreToolUse hook: blocks destructive git commands. Feature-branch pushes and tags still work.
# Reads the tool call as JSON on stdin; exit 2 with a message on stderr blocks the command.
set -uo pipefail

command="$(jq -r '.tool_input.command // empty')"

# POSIX extended regexes via bash's =~, so the hook also works with macOS's bash and grep.
S='[[:space:]]'
E="($S|$|;|&|\\|)"
patterns=(
  "git push($S.*)?($S-f$E|--force|--mirror|--delete|$S-d$E|$S\\+)" # force push, remote delete
  "git push$S.*[ :](main|master)$E"                                # straight to a protected branch
  "git reset$S.*--hard"
  "git clean($S.*)?$S-[a-zA-Z]*f"
  "git branch($S.*)?$S-D$E"
  "git checkout($S.*)?$S\\.$E"
  "git restore($S.*)?$S\\.$E"
)

for p in "${patterns[@]}"; do
  if [[ "$command" =~ $p ]]; then
    echo "BLOCKED: '$command' is a destructive git command (rule: $p). Ask the user to run it themselves." >&2
    exit 2
  fi
done
exit 0
