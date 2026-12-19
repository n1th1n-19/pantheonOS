#!/usr/bin/env bats
# .claude/hooks/block-dangerous-git.sh stops destructive git commands before Claude Code runs them.

setup() { HOOK="$BATS_TEST_DIRNAME/../../.claude/hooks/block-dangerous-git.sh"; }

check() { printf '{"tool_input":{"command":%s}}' "$(jq -Rn --arg c "$1" '$c')" | "$HOOK"; }

@test "allows feature branch pushes, tags and normal git" {
  for c in "git push -u origin feat/isis" "git push" "git push origin v0.1.0-rc1" \
    "git push -q -u origin docs/main-page" "git status" "git commit -s -m x" "git reset --soft HEAD~1" \
    "git switch -q main" "git branch -d old" "git restore README.md" "make test"; do
    run check "$c"
    [ "$status" -eq 0 ] || { echo "wrongly blocked: $c"; return 1; }
  done
}

@test "blocks force pushes and remote deletes" {
  for c in "git push --force" "git push -f origin feat/x" "git push --force-with-lease" \
    "git push origin +feat/x" "git push --mirror" "git push --delete origin feat/x" "git push origin -d feat/x" \
    "cd repo && git push --force"; do
    run check "$c"
    [ "$status" -eq 2 ] || { echo "not blocked: $c"; return 1; }
    [[ "$output" == *BLOCKED* ]]
  done
}

@test "blocks pushes straight to main or master" {
  for c in "git push origin main" "git push origin HEAD:main" "git push -u origin master"; do
    run check "$c"
    [ "$status" -eq 2 ] || { echo "not blocked: $c"; return 1; }
  done
}

@test "blocks history and work-tree destruction" {
  for c in "git reset --hard" "git reset --hard origin/main" "git clean -f" "git clean -fdx" \
    "git clean -xfd" "git branch -D feat/x" "git checkout ." "git checkout -- ." "git restore ." \
    "git restore --staged --worktree ."; do
    run check "$c"
    [ "$status" -eq 2 ] || { echo "not blocked: $c"; return 1; }
  done
}
