#!/bin/sh
# Build the game, copy it to the tablet and start it. Run on the Mac.
#   tools/play.sh           build, copy and start
#   tools/play.sh --copy    build and copy only
set -eu
RUST_ENV="${RUST_ENV:-/Volumes/Projects/Tools/rust/env.sh}"
[ -f "$RUST_ENV" ] && . "$RUST_ENV"
cd "$(dirname "$0")/.."
cargo build -q --release --bin linedraw
BIN=target/armv7-unknown-linux-musleabihf/release/linedraw
# The ssh alias rm1 is the USB address; the same name on Tailscale is tried next.
T=
for o in "" "-o HostName=${TAILNET_NAME:-rm1} -o HostKeyAlias=10.11.99.1"; do
    if ssh -o BatchMode=yes -o ConnectTimeout=5 $o rm1 true 2>/dev/null; then T="ssh -o BatchMode=yes $o rm1"; break; fi
done
[ -n "$T" ] || { echo "cannot reach the tablet (asleep?)" >&2; exit 1; }
for u in rm1cc linedraw; do
    if $T "systemctl is-active --quiet $u"; then echo "$u is running on the tablet: end it first" >&2; exit 1; fi
done
D=/home/root/linedraw
for f in "$BIN" tools/launch tools/restore; do
    n="$(basename "$f")"
    $T "mkdir -p $D && cat > $D/$n.new && chmod 755 $D/$n.new && mv $D/$n.new $D/$n" < "$f"
done
echo "copied to the tablet"
[ "${1:-}" = --copy ] || { $T $D/launch && echo "started: Quit on the screen, or Left+Right pressed together twice, ends it"; }
