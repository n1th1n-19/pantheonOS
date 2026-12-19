#!/usr/bin/env bats
# scripts/ci/dco.sh requires a Signed-off-by line matching the commit author.

setup() {
  CHECK="$BATS_TEST_DIRNAME/../../scripts/ci/dco.sh"
  WORK="$(mktemp -d)"
  cd "$WORK" || exit 1
  git init -q -b main .
  git config user.name "Ada Lovelace"
  git config user.email ada@example.com
  git commit -q --allow-empty -m "base"
  BASE="$(git rev-parse HEAD)"
}

teardown() { rm -rf "$WORK"; }

@test "passes when every commit is signed off by its author" {
  git commit -q -s --allow-empty -m "feat: one"
  git commit -q -s --allow-empty -m "feat: two"
  run "$CHECK" "$BASE..HEAD"
  [ "$status" -eq 0 ]
}

@test "fails on a commit without sign-off and names it" {
  git commit -q --allow-empty -m "feat: unsigned"
  sha="$(git rev-parse --short HEAD)"
  run "$CHECK" "$BASE..HEAD"
  [ "$status" -eq 1 ]
  [[ "$output" == *"$sha"* ]]
}

@test "fails when the sign-off names someone else" {
  git commit -q --allow-empty -m $'feat: x\n\nSigned-off-by: Someone Else <else@example.com>'
  run "$CHECK" "$BASE..HEAD"
  [ "$status" -eq 1 ]
}

@test "ignores merge commits" {
  git switch -q -c side
  git commit -q -s --allow-empty -m "feat: side"
  git switch -q main
  git merge -q --no-ff --no-edit side
  run "$CHECK" "$BASE..HEAD"
  [ "$status" -eq 0 ]
}
