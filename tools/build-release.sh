#!/bin/sh
# Builds the release binary of the app without this computer's folder paths
# in it: the home folder, Cargo's folder, and the repository are replaced by
# fixed names. Arguments are passed to `cargo build`, for example
# `tools/build-release.sh --offline --locked -j1`. tools/release.sh refuses a
# binary that still holds one of those paths.
set -eu
repo=$(cd "$(dirname "$0")/.." && pwd)
cargo_home=${CARGO_HOME:-$HOME/.cargo}
# Where several prefixes match a path, the compiler takes the last, so the
# home folder comes first. The unit separator allows spaces in a path.
sep=$(printf '\037')
flags="--remap-path-prefix=$HOME=home"
flags="$flags$sep--remap-path-prefix=$cargo_home=cargo"
flags="$flags$sep--remap-path-prefix=$repo=amipro-linux"
# The same for C and C++ code that dependencies compile (no spaces allowed).
maps="-ffile-prefix-map=$HOME=home -ffile-prefix-map=$cargo_home=cargo -ffile-prefix-map=$repo=amipro-linux"
CARGO_ENCODED_RUSTFLAGS=$flags \
CFLAGS="${CFLAGS:-} $maps" CXXFLAGS="${CXXFLAGS:-} $maps" \
  exec cargo build --release --manifest-path "$repo/app/cosmic/Cargo.toml" "$@"
