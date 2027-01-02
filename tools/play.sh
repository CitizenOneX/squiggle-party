#!/bin/sh
# Build the game, copy it to the tablet and start it. Run on the Mac.
#   tools/play.sh           build, copy and start
#   tools/play.sh --copy    build and copy only
#   tools/play.sh --which   say what is checked out here and what is on the tablet
# What is copied is what is checked out, so a branch can be tried before it is merged.
set -eu
cd "$(dirname "$0")/.."
. tools/tablet.sh
here="$(git branch --show-current) $(git log -1 --format='%h %s')"
[ -z "$(git status --porcelain)" ] || here="$here (and changes not committed)"
if [ "${1:-}" = --which ]; then
    echo "here:   $here"
    echo "tablet: $($T "cat $D/version 2>/dev/null || echo 'not known: copied before versions were kept'")"
    exit
fi
cargo build -q --release --bin linedraw
for u in rm1cc linedraw magicpaper; do
    if $T "systemctl is-active --quiet $u"; then echo "$u is running on the tablet: end it first" >&2; exit 1; fi
done
put $REL/linedraw linedraw
put tools/launch launch
put tools/restore restore
[ ! -f players ] || put players players 644
echo "$here" > target/version
put target/version version 644
echo "copied to the tablet: $here"
[ "${1:-}" = --copy ] || { $T $D/launch && echo "started: Quit on the screen, or Left+Right held for 2 seconds, ends it"; }
