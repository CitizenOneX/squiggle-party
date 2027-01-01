#!/bin/sh
# Build the game, copy it to the tablet and start it. Run on the Mac.
#   tools/play.sh           build, copy and start
#   tools/play.sh --copy    build and copy only
set -eu
cd "$(dirname "$0")/.."
. tools/tablet.sh
cargo build -q --release --bin linedraw
for u in rm1cc linedraw; do
    if $T "systemctl is-active --quiet $u"; then echo "$u is running on the tablet: end it first" >&2; exit 1; fi
done
put $REL/linedraw linedraw
put tools/launch launch
put tools/restore restore
[ ! -f players ] || put players players 644
echo "copied to the tablet"
[ "${1:-}" = --copy ] || { $T $D/launch && echo "started: Quit on the screen, or Left+Right held for 2 seconds, ends it"; }
