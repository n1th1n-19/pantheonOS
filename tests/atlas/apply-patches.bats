#!/usr/bin/env bats
# atlas/apply-patches.sh applies a phone's kernel patches to the source tree, once.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  TMP="$(mktemp -d)"
  git -C "$TMP" init -q src
  printf 'one\n' >"$TMP/src/a.c"
  git -C "$TMP/src" add a.c
  git -C "$TMP/src" -c user.name=t -c user.email=t@t commit -qm base
  mkdir "$TMP/patches"
  printf -- '--- a/a.c\n+++ b/a.c\n@@ -1 +1,2 @@\n one\n+two\n' >"$TMP/patches/0001-two.patch"
  printf -- '--- a/a.c\n+++ b/a.c\n@@ -1,2 +1,3 @@\n one\n two\n+three\n' >"$TMP/patches/0002-three.patch"
}

teardown() { rm -rf "$TMP"; }

@test "applies the patches in name order" {
  run "$REPO/atlas/apply-patches.sh" "$TMP/src" "$TMP/patches"
  [ "$status" -eq 0 ]
  [ "$(cat "$TMP/src/a.c")" = "$(printf 'one\ntwo\nthree')" ]
}

@test "applies again on a reused source tree" {
  "$REPO/atlas/apply-patches.sh" "$TMP/src" "$TMP/patches"
  run "$REPO/atlas/apply-patches.sh" "$TMP/src" "$TMP/patches"
  [ "$status" -eq 0 ]
  [[ "$output" == *"applied 0001-two.patch 0002-three.patch"* ]]
  [ "$(cat "$TMP/src/a.c")" = "$(printf 'one\ntwo\nthree')" ]
}

@test "fails on a patch that does not apply" {
  printf -- '--- a/a.c\n+++ b/a.c\n@@ -1 +1,2 @@\n nope\n+x\n' >"$TMP/patches/0003-bad.patch"
  run "$REPO/atlas/apply-patches.sh" "$TMP/src" "$TMP/patches"
  [ "$status" -ne 0 ]
  [[ "$output" == *"0003-bad.patch"* ]]
}

@test "a folder without patches does nothing" {
  run "$REPO/atlas/apply-patches.sh" "$TMP/src" "$TMP/none"
  [ "$status" -eq 0 ]
}

@test "a changed patch replaces the old one" {
  "$REPO/atlas/apply-patches.sh" "$TMP/src" "$TMP/patches"
  rm "$TMP/patches/0002-three.patch"
  run "$REPO/atlas/apply-patches.sh" "$TMP/src" "$TMP/patches"
  [ "$status" -eq 0 ]
  [ "$(cat "$TMP/src/a.c")" = "$(printf 'one\ntwo')" ]
}

@test "takes a patch folder relative to the current folder" {
  cd "$TMP"
  run "$REPO/atlas/apply-patches.sh" "$TMP/src" patches
  [ "$status" -eq 0 ]
  [ "$(cat "$TMP/src/a.c")" = "$(printf 'one\ntwo\nthree')" ]
}
