#!/bin/sh
# Draw pages on the Mac as they would be on the tablet, and one picture of
# them all side by side: <folder>/sheet.png.
# Usage: tools/look.sh game <folder> <Mini> [Big|Medium|Small] [seed]
#        tools/look.sh turns <folder> <party.jsonl> [Mini]
#        tools/look.sh sheet <out.png> <columns> <page.png>...
# The folder has to be empty or new, as old pages would be in the picture.
set -eu
RUST_ENV="${RUST_ENV:-/Volumes/Projects/Tools/rust/env.sh}"
[ -f "$RUST_ENV" ] && . "$RUST_ENV"
[ $# -ge 3 ] || { sed -n '2,7s/^# //p' "$0" >&2; exit 2; }
WHAT="$1" OUT="$2"
shift 2
MAC="$(rustc -vV | sed -n 's/^host: //p')"
run() {
    EXAMPLE="$1"
    shift
    cargo run -q --release --manifest-path "$(dirname "$0")/../Cargo.toml" --example "$EXAMPLE" --target "$MAC" -- "$@"
}
if [ "$WHAT" = sheet ]; then
    run sheet "$OUT" "$@"
    exit
fi
mkdir -p "$OUT"
[ -z "$(ls -A "$OUT")" ] || { echo "look: $OUT is not empty" >&2; exit 1; }
case "$WHAT" in
    game) MINI="$1"; shift; run page "$MINI" "$OUT" "$@" ;;
    turns) TURNS="$1"; MINI="${2:-}"; run replay "$TURNS" "$MINI" "$OUT" ;;
    *) echo "look: game, turns or sheet" >&2; exit 2 ;;
esac
run sheet "$OUT/sheet.png" 3 "$OUT"/*.png
echo "$OUT/sheet.png"
