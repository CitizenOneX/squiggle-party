# rM1-linedraw

A game for practising line drawing on a reMarkable 1. There are two
exercises, of ten lines each:

- **Dot to dot**: join two dots in one stroke.
- **Ghost lines**: the dots show for 2 to 4 seconds and disappear; draw the
  line that joined them from memory. This trains judging place, length and
  angle, and the tips are about those.

Each line gets one to
three stars, what went well, and one thing to work on. Behind that are two
scores: how far the line strays from a straight line between its own ends,
and how close it starts and ends to the dots. A line can be tried again; the
best try counts. The last screen also says how many lines got three stars at
the first try, and names habits seen in those first tries.

There are three levels: **big**, **medium** and **small** dots. Three
stars need both ends in the dots, a straight line and no visible wobble;
bigger dots also come with shorter lines and ask less straightness. The dots
of ghost lines are larger at the two harder levels.

The game asks once which hand you draw with. It opens with the slant that
suits that hand and leaves the awkward one for later. The hand can be changed
on the screen where the exercise is chosen.

    tools/check.sh [folder]   run the tests on the Mac; draw the screens as PNGs
    tools/play.sh             build, copy to the tablet and start it

It needs the `rm1` ssh alias that rM1cc uses. While it runs, the tablet's own
interface is stopped; it returns when the game ends: **Quit** on the screen,
**Left+Right held for 2 seconds** (as in rM1cc), or 10 minutes untouched.

Everything lives in `/home/root/linedraw` on the tablet. Each scored stroke is
added to `strokes.jsonl` there (position, pressure and time of every sample),
to tune the scoring from real lines; nothing is sent anywhere.

## Beside rM1cc

rM1cc listens for the same hold to *start* a session. This game takes the
buttons for itself while it runs, so the hold only ends the game. It will not
start while an rM1cc session is open.

`src/fb.rs` and `src/device.rs` began as copies from rM1cc. The font is
Patrick Hand, under the SIL Open Font License (`assets/fonts`).
