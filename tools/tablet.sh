# Sourced by the other tools: builds, and finds the tablet.
# Sets T (the ssh command) and gives put <file> <name> [mode].
RUST_ENV="${RUST_ENV:-/Volumes/Projects/Tools/rust/env.sh}"
[ -f "$RUST_ENV" ] && . "$RUST_ENV"
D=/home/root/linedraw
REL=target/armv7-unknown-linux-musleabihf/release
# The ssh alias rm1 is the USB address; the same name on Tailscale is tried next.
T=
for o in "" "-o HostName=${TAILNET_NAME:-rm1} -o HostKeyAlias=10.11.99.1"; do
    if ssh -o BatchMode=yes -o ConnectTimeout=5 $o rm1 true 2>/dev/null; then T="ssh -o BatchMode=yes $o rm1"; break; fi
done
[ -n "$T" ] || { echo "cannot reach the tablet (asleep?)" >&2; exit 1; }
# Written under a new name and renamed, so that a running program is not disturbed.
put() {
    $T "mkdir -p $D && cat > $D/$2.new && chmod ${3:-755} $D/$2.new && mv $D/$2.new $D/$2" < "$1"
}
