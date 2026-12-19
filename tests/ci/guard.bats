#!/usr/bin/env bats
# scripts/ci/guard.sh blocks phone images, archives and big files from entering git.

setup() {
  GUARD="$BATS_TEST_DIRNAME/../../scripts/ci/guard.sh"
  WORK="$(mktemp -d)"
  cd "$WORK" || exit 1
}

teardown() { rm -rf "$WORK"; }

@test "passes for ordinary source files" {
  echo 'echo hi' >ok.sh
  echo '# doc' >README.md
  run "$GUARD" ok.sh README.md
  [ "$status" -eq 0 ]
}

@test "fails on a partition image and names it" {
  echo x >boot.img
  run "$GUARD" boot.img
  [ "$status" -eq 1 ]
  [[ "$output" == *"boot.img"* ]]
}

@test "fails on firmware archives" {
  for f in AP.tar.md5 efs.tar sboot.bin.lz4 fw.zip layout.pit; do echo x >"$f"; done
  run "$GUARD" AP.tar.md5 efs.tar sboot.bin.lz4 fw.zip layout.pit
  [ "$status" -eq 1 ]
  for f in AP.tar.md5 efs.tar sboot.bin.lz4 fw.zip layout.pit; do [[ "$output" == *"$f"* ]]; done
}

@test "fails on compressed archives and upper-case names" {
  for f in backup.tar.gz rootfs.tar.xz BOOT.IMG Layout.PIT; do echo x >"$f"; done
  run "$GUARD" backup.tar.gz rootfs.tar.xz BOOT.IMG Layout.PIT
  [ "$status" -eq 1 ]
  for f in backup.tar.gz rootfs.tar.xz BOOT.IMG Layout.PIT; do [[ "$output" == *"$f"* ]]; done
}

@test "handles tracked names with spaces and non-ASCII letters" {
  git init -q .
  echo x >"my backup.img"
  echo x >"café.img"
  git add -f "my backup.img" "café.img"
  run "$GUARD"
  [ "$status" -eq 1 ]
  [[ "$output" == *"my backup.img"* ]]
  [[ "$output" == *"café.img"* ]]
}

@test "fails on a file over 5 MiB" {
  head -c $((5 * 1024 * 1024 + 1)) /dev/zero >big.dat
  run "$GUARD" big.dat
  [ "$status" -eq 1 ]
  [[ "$output" == *"big.dat"* ]]
}

@test "allows a file of exactly 5 MiB" {
  head -c $((5 * 1024 * 1024)) /dev/zero >edge.dat
  run "$GUARD" edge.dat
  [ "$status" -eq 0 ]
}

@test "skips paths that no longer exist (deleted in the change)" {
  run "$GUARD" gone.txt
  [ "$status" -eq 0 ]
}

@test "with no arguments checks every tracked file" {
  git init -q .
  echo x >system.img
  git add -f system.img
  run "$GUARD"
  [ "$status" -eq 1 ]
  [[ "$output" == *"system.img"* ]]
}
