#!/bin/sh
# Run the tests on the Mac and, given a folder, draw the screens there as PNGs.
set -eu
RUST_ENV="${RUST_ENV:-/Volumes/Projects/Tools/rust/env.sh}"
[ -f "$RUST_ENV" ] && . "$RUST_ENV"
OUT="${1:+$(cd "$1" && pwd)}"
cd "$(dirname "$0")/.."
MAC="$(rustc -vV | sed -n 's/^host: //p')"
cargo test -q --lib --target "$MAC"
[ -z "$OUT" ] || cargo run -q --example preview --target "$MAC" -- "$OUT"
