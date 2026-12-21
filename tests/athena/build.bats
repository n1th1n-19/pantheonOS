#!/usr/bin/env bats
# athena/build.sh cross-builds llama.cpp's llama-server for arm64 at the commit pinned in
# athena/llama.lock, statically linked so the armhf root filesystem needs no arm64 libraries, and
# packages it as pantheon-athena.

bats_require_minimum_version 1.5.0

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  SCRIPT="$REPO/athena/build.sh"
  T="$(mktemp -d)"
}

teardown() { rm -rf "$T"; }

@test "the lock pins llama.cpp to a release tag and a full commit" {
  run grep -Ex 'llama\.cpp\|b[0-9]+\|[0-9a-f]{40}' "$REPO/athena/llama.lock"
  [ "$status" -eq 0 ]
}

@test "dry run builds the pinned commit for the A55, static, capped so the PC keeps working" {
  commit="$(cut -d'|' -f3 "$REPO/athena/llama.lock")"
  run "$SCRIPT" --out "$T/out" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"podman run"* ]]
  [[ "$output" == *"--cpus 6"* ]]
  [[ "$output" == *"--memory 8g"* ]]
  [[ "$output" == *"$commit"* ]]
  [[ "$output" == *"GGML_CPU_ARM_ARCH=armv8.2-a+fp16"* ]]
  [[ "$output" == *"-DCMAKE_EXE_LINKER_FLAGS=-static"* ]]
  [[ "$output" == *"-DGGML_OPENMP=OFF"* ]]
  [[ "$output" == *"--target llama-server llama-bench"* ]]
  [ ! -e "$T/out" ]
}

@test "packages the binaries as an arm64 deb under /usr/lib/pantheon/athena" {
  mkdir -p "$T/bin"
  printf 'server' >"$T/bin/llama-server"
  printf 'bench' >"$T/bin/llama-bench"
  tag="$(cut -d'|' -f2 "$REPO/athena/llama.lock")"
  PANTHEON_PACKAGE_ONLY="$T/bin" run "$SCRIPT" --out "$T/out"
  [ "$status" -eq 0 ]
  deb="$T/out/pantheon-athena_${tag#b}_arm64.deb"
  [ -f "$deb" ]
  mkdir "$T/x"
  (cd "$T/x" && ar x "$deb" && tar -xzf control.tar.gz && tar -tvzf data.tar.gz >list)
  grep -qx 'Architecture: arm64' "$T/x/control"
  grep -qx 'Package: pantheon-athena' "$T/x/control"
  grep -Eq '^-rwxr-xr-x .* \./usr/lib/pantheon/athena/llama-server$' "$T/x/list"
  grep -Eq '^-rwxr-xr-x .* \./usr/lib/pantheon/athena/llama-bench$' "$T/x/list"
}

@test "refuses unknown options" {
  run "$SCRIPT" --bogus
  [ "$status" -eq 2 ]
}
