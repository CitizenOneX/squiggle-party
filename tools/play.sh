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
SCREEN=/home/root/apps/launcher/screen
$T "[ -x $SCREEN ]" || { echo "install rM1-launcher on the tablet first: https://github.com/CitizenOneX/rM1-launcher" >&2; exit 1; }
now="$($T "$SCREEN status")"
[ "$now" = xochitl ] || { echo "$now is running on the tablet: end it first" >&2; exit 1; }
put $REL/linedraw linedraw
put tools/app.conf app.conf 644
$T "mkdir -p /home/root/apps/linedraw && mv $D/app.conf /home/root/apps/linedraw/app.conf"
[ ! -f players ] || put players players 644
echo "$here" > target/version
put target/version version 644
echo "copied to the tablet: $here"
[ "${1:-}" = --copy ] || { $T "$SCREEN run linedraw" && echo "started: Quit on the screen, or Left+Right held for 2 seconds, ends it"; }
