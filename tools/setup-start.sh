#!/bin/sh
# Let the tablet start the game by itself: Left+Right pressed together
# twice, quickly. Run on the Mac. Safe to run again; a reMarkable software
# update may remove the service, and running this again puts it back.
#
# On the tablet it adds:
#   /home/root/linedraw/starter
#   /etc/systemd/system/linedraw-starter.service, started now and at boot
# Undo: tools/setup-start.sh --remove
set -eu
cd "$(dirname "$0")/.."
. tools/tablet.sh
if [ "${1:-}" = --remove ]; then
    $T "systemctl disable --now linedraw-starter 2>/dev/null; rm -f /etc/systemd/system/linedraw-starter.service $D/starter; systemctl daemon-reload"
    echo "removed"
    exit 0
fi
cargo build -q --release --bin starter
put $REL/starter starter
put tools/linedraw-starter.service linedraw-starter.service 644
# A copy on the root filesystem: /home is not mounted yet when systemd reads
# its units at boot, so a link into /home would not load.
$T "cp $D/linedraw-starter.service /etc/systemd/system/ && systemctl daemon-reload && systemctl enable linedraw-starter 2>&1 | grep -v '^Created symlink'; systemctl restart linedraw-starter; sleep 1; systemctl is-active linedraw-starter"
