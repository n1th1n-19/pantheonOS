#!/usr/bin/env bats
# thoth/build.sh cross-builds sherpa-onnx's speech programs (speech to text, text to speech, keyword
# spotting) for arm64 at the commit pinned in thoth/sherpa.lock, fully static so the armhf root
# filesystem needs no arm64 C library (sherpa-onnx's own "static" release still needs one), and
# packages them as pantheon-thoth.

bats_require_minimum_version 1.5.0

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  SCRIPT="$REPO/thoth/build.sh"
  T="$(mktemp -d)"
}

teardown() { rm -rf "$T"; }

@test "the lock pins sherpa-onnx to a release tag and a full commit" {
  run grep -Ex 'sherpa-onnx\|v[0-9.]+\|[0-9a-f]{40}' "$REPO/thoth/sherpa.lock"
  [ "$status" -eq 0 ]
}

@test "dry run builds the pinned commit for arm64, fully static, capped so the PC keeps working" {
  commit="$(cut -d'|' -f3 "$REPO/thoth/sherpa.lock")"
  run "$SCRIPT" --out "$T/out" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"podman run"* ]]
  [[ "$output" == *"--cpus 6"* ]]
  [[ "$output" == *"--memory 6g"* ]]
  [[ "$output" == *"$commit"* ]]
  [[ "$output" == *"-DCMAKE_SYSTEM_PROCESSOR=aarch64"* ]]
  [[ "$output" == *"-DSHERPA_ONNX_ENABLE_PORTAUDIO=OFF"* ]]
  # kaldi_native_io runs find_package(Python3) at configure time
  [[ "$output" == *" python3 "* ]]
  [[ "$output" == *"-DCMAKE_EXE_LINKER_FLAGS=-static"* ]]
  [[ "$output" == *"--target sherpa-onnx-offline sherpa-onnx-offline-tts sherpa-onnx-keyword-spotter"* ]]
  [ ! -e "$T/out" ]
}

@test "dry run also keeps the static C API libraries for the Thoth daemon to link" {
  run "$SCRIPT" --out "$T/out" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"--target sherpa-onnx-offline sherpa-onnx-offline-tts sherpa-onnx-keyword-spotter sherpa-onnx-c-api"* ]]
  [[ "$output" == *"/out/lib"* ]]
}

@test "dry run builds the thoth daemon for arm64, fully static, against those libraries" {
  run "$SCRIPT" --out "$T/out" --dry-run
  [ "$status" -eq 0 ]
  # Debian's own rustc (1.85) is older than the workspace needs
  [[ "$output" == *"docker.io/library/rust:1.100.1-slim-trixie"* ]]
  [[ "$output" == *"rustup target add aarch64-unknown-linux-gnu"* ]]
  [[ "$output" == *"SHERPA_ONNX_LIB_DIR=/out/lib"* ]]
  [[ "$output" == *"-C target-feature=+crt-static"* ]]
  # sherpa-onnx-sys asks for libstdc++ as a shared library; only the archive may be found
  [[ "$output" == *"libstdc++.so.off"* ]]
  [[ "$output" == *"-l:libstdc++.a"* ]]
  [[ "$output" == *"-l:libc.a"* ]]
  # and the build fails if the program still names a shared library
  [[ "$output" == *"aarch64-linux-gnu-readelf -d"* ]]
  [[ "$output" == *"-p thoth --features engine --target aarch64-unknown-linux-gnu"* ]]
}

@test "packages the programs as an arm64 deb under /usr/lib/pantheon/thoth" {
  mkdir -p "$T/bin"
  for p in sherpa-onnx-offline sherpa-onnx-offline-tts sherpa-onnx-keyword-spotter thoth; do printf '%s' "$p" >"$T/bin/$p"; done
  tag="$(cut -d'|' -f2 "$REPO/thoth/sherpa.lock")"
  PANTHEON_PACKAGE_ONLY="$T/bin" run "$SCRIPT" --out "$T/out"
  [ "$status" -eq 0 ]
  deb="$T/out/pantheon-thoth_${tag#v}_arm64.deb"
  [ -f "$deb" ]
  mkdir "$T/x"
  (cd "$T/x" && ar x "$deb" && tar -xzf control.tar.gz && tar -tvzf data.tar.gz >list)
  grep -qx 'Architecture: arm64' "$T/x/control"
  grep -qx 'Package: pantheon-thoth' "$T/x/control"
  for p in sherpa-onnx-offline sherpa-onnx-offline-tts sherpa-onnx-keyword-spotter; do
    grep -Eq "^-rwxr-xr-x .* \./usr/lib/pantheon/thoth/$p$" "$T/x/list"
  done
  grep -Eq "^-rwxr-xr-x .* \./usr/bin/thoth$" "$T/x/list"
}

@test "refuses unknown options" {
  run "$SCRIPT" --bogus
  [ "$status" -eq 2 ]
}
