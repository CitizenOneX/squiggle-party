# rM1-linedraw

A game for practising line drawing on a reMarkable 1. This first version has
one exercise: join two dots in one stroke, ten times. Each line gets a score
for **straight** (how far it strays from a straight line between its own
ends) and **aim** (how close it starts and ends to the dots), and the
direction you draw least straight is named at the end.

    tools/check.sh [folder]   run the tests on the Mac; draw the screens as PNGs
    tools/play.sh             build, copy to the tablet and start it

It needs the `rm1` ssh alias that rM1cc uses. While it runs, the tablet's own
interface is stopped; it returns when the game ends: **Quit** on the screen,
**Left+Right pressed together twice quickly**, or 10 minutes untouched.

Everything lives in `/home/root/linedraw` on the tablet. Each scored stroke is
added to `strokes.jsonl` there (position, pressure and time of every sample),
to tune the scoring from real lines; nothing is sent anywhere.

## Beside rM1cc

rM1cc listens for Left+Right *held* for 2 seconds. This game takes the
buttons for itself while it runs, so that hold does nothing then. It will not
start while an rM1cc session is open.

`src/fb.rs` and `src/device.rs` began as copies from rM1cc. The font is
Patrick Hand, under the SIL Open Font License (`assets/fonts`).
