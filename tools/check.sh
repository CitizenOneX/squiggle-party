#!/bin/sh
# Run the tests on the Mac and, given a folder, draw the screens there as PNGs.
# Usage: tools/check.sh [folder [party | 0|1|2: big, medium or small dots [1: ghost lines, 2: roller coaster]]]
set -eu
RUST_ENV="${RUST_ENV:-/Volumes/Projects/Tools/rust/env.sh}"
[ -f "$RUST_ENV" ] && . "$RUST_ENV"
OUT="${1:+$(cd "$1" && pwd)}"
cd "$(dirname "$0")/.."
MAC="$(rustc -vV | sed -n 's/^host: //p')"
cargo test -q --workspace --lib --target "$MAC"
[ "${2:-}" != party ] || exec cargo run -q --release --example party --target "$MAC" -- "$OUT"
[ -z "$OUT" ] || cargo run -q --example preview --target "$MAC" -- "$OUT" "${2:-0}" "${3:-0}"
