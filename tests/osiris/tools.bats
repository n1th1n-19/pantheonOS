#!/usr/bin/env bats
# osiris/tools.sh cross-builds PantheonOS's own programs (horus, mimir, hermes, metis, apis, eos, ra) as static armhf
# binaries and packages them as pantheon-tools, which osiris/rootfs.sh --debs puts in the image.

setup() {
  REPO="$(cd "$BATS_TEST_DIRNAME/../.." && pwd)"
  SCRIPT="$REPO/osiris/tools.sh"
  T="$(mktemp -d)"
}

teardown() { rm -rf "$T"; }

@test "dry run builds every tool static for armhf with the locked dependencies" {
  run "$SCRIPT" --out "$T/out" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld"* ]]
  [[ "$output" == *"cargo build --release --locked --target armv7-unknown-linux-musleabihf -p horus -p mimir -p hermes -p metis -p apis -p eos -p ra -p thor"* ]]
  [ ! -e "$T/out" ]
}

@test "links against an empty libdl, since static musl keeps dlopen in libc" {
  run "$SCRIPT" --out "$T/out" --dry-run
  [ "$status" -eq 0 ]
  [[ "$output" == *"CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_RUSTFLAGS=-L $REPO/target/musl-stub"* ]]
}

@test "packages the tools as an armhf deb in /usr/bin" {
  mkdir -p "$T/bin"
  for t in horus mimir hermes metis apis eos ra thor gaia; do printf '%s' "$t" >"$T/bin/$t"; done
  PANTHEON_PACKAGE_ONLY="$T/bin" PANTHEON_TOOLS_VERSION=0.1.0 run "$SCRIPT" --out "$T/out"
  [ "$status" -eq 0 ]
  deb="$T/out/pantheon-tools_0.1.0_armhf.deb"
  mkdir "$T/x"
  (cd "$T/x" && ar x "$deb" && tar -xzf control.tar.gz && tar -tvzf data.tar.gz >list)
  grep -qx 'Package: pantheon-tools' "$T/x/control"
  grep -qx 'Architecture: armhf' "$T/x/control"
  # mktemp folders are 0700; the package root must not carry that onto /
  grep -Eq "^drwxr-xr-x .* \./\$" "$T/x/list"
  for t in horus mimir hermes metis apis eos ra thor gaia; do
    grep -Eq "^-rwxr-xr-x .* \./usr/bin/$t$" "$T/x/list"
  done
}

@test "refuses unknown options" {
  run "$SCRIPT" --bogus
  [ "$status" -eq 2 ]
}
