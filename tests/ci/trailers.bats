#!/usr/bin/env bats
# scripts/ci/trailers.sh rejects AI attribution in commit messages.

setup() {
  CHECK="$BATS_TEST_DIRNAME/../../scripts/ci/trailers.sh"
  WORK="$(mktemp -d)"
  cd "$WORK" || exit 1
  git init -q -b main .
  git config user.name tester
  git config user.email tester@example.com
  git commit -q --allow-empty -m "base"
  BASE="$(git rev-parse HEAD)"
}

teardown() { rm -rf "$WORK"; }

commit() { git commit -q --allow-empty -m "$1"; }

@test "passes for plain commits and human co-authors" {
  commit "feat: add thing"
  commit $'fix: thing\n\nCo-Authored-By: Jane Doe <jane@example.com>'
  run "$CHECK" "$BASE..HEAD"
  [ "$status" -eq 0 ]
}

@test "passes for humans whose names match AI product words" {
  commit $'feat: x\n\nCo-Authored-By: Devin Smith <devin.smith@example.com>'
  commit $'feat: y\n\nCo-Authored-By: Claude Monet <claude@example.com>'
  run "$CHECK" "$BASE..HEAD"
  [ "$status" -eq 0 ]
}

@test "fails on an AI co-author trailer and names the commit" {
  commit $'feat: x\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>'
  sha="$(git rev-parse --short HEAD)"
  run "$CHECK" "$BASE..HEAD"
  [ "$status" -eq 1 ]
  [[ "$output" == *"$sha"* ]]
}

@test "fails on other AI tools, any case" {
  for who in "GitHub Copilot <copilot@github.com>" "chatgpt <x@openai.com>" "gemini <g@google.com>"; do
    git reset -q --hard "$BASE"
    commit $'feat: x\n\nco-authored-by: '"$who"
    run "$CHECK" "$BASE..HEAD"
    [ "$status" -eq 1 ]
  done
}

@test "fails on a generated-with line" {
  commit $'docs: x\n\nGenerated with Claude Code'
  run "$CHECK" "$BASE..HEAD"
  [ "$status" -eq 1 ]
}

@test "passes on an empty range" {
  run "$CHECK" "$BASE..HEAD"
  [ "$status" -eq 0 ]
}
