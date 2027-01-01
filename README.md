# rM1-linedraw

A party of drawing games for a reMarkable 1, for one to eight people who pass
the tablet round, and quiet exercises for practising alone. The idea is that
children keep drawing when the family plays along: turns are short, everybody
is waiting for theirs, and the drawing practice is a side effect.

## The party

**Party!** asks who is in and how long it should last, and deals a random mix
of mini-games, or plays a single one. Everyone takes a turn at each game. The
places bring coins, pieces move along a board, the last game counts double,
there are bonus prizes (one is for whoever was last most often), and a podium.

| | |
|---|---|
| Grand Prix | drive a winding road; leaving it costs 2 seconds |
| Mirror, Mirror | draw the missing half of a picture |
| Fair Shares | cut things into two equal halves |
| Minefield | the mines show for a moment; then draw a safe way through |
| Sheep Lasso | one loop around the sheep but not the wolves |
| Dizzy Snail | a spiral with as many rings as fit, without touching |
| Flash! | a picture shows for a moment; draw it from memory |
| Star Chaser | join the numbered stars against the clock |
| Roller Coaster | fit the right number of hills, bowls, waves or loops |
| Shape Up! | circle, square, triangle and star, each in one go |
| Tightrope | straight lines from ring to ring |
| Twins | a line exactly as long as the one shown |
| Eyes Shut! | what it says; everyone votes (three players or more) |

Each player has a level (easy, medium or hard) that sets how wide the road is,
how long things show and how exact a drawing must be, so that adults and small
children can play for the same coins. The best result in each game at each
level is the family record.

To add a game: a variant of `Mini` and of `Puzzle` in `src/mini.rs`, with how
it is made, drawn and scored, and its `ideal` solution, which the
demonstration and the tests use.

## Players

The first start asks for a name, a piece, a hand and a level; after that they
are kept on the tablet. **Players** changes them or adds more. Players from an
older `players` file are taken over and choose a piece the first time they
join. Until someone has saved a profile the tablet reads that file; copy
`players.example` to start with a list. It is not committed.

## Practice

There are three exercises:

- **Dot to dot**: join two dots in one stroke.
- **Ghost lines**: the dots show for 1.5 to 3 seconds and disappear (sooner
  if the pen comes down); draw the line that joined them from memory. This trains judging place, length and
  angle, and the tips are about those.
- **Roller coaster**: trace a row of hills, bowls, waves or loops, then fit a
  different number of them in the same space, between the same lines. These
  are the shapes of letters without being letters. Stars are for the right
  number, even widths, reaching the lines and ending in the dot; the tracing
  is for practice and can be skipped. Six rides, one of them tall.

The first two have ten lines. Each line gets one to
three stars, what went well, and one thing to work on. Behind that are two
scores: how far the line strays from a straight line between its own ends,
and how close it starts and ends to the dots. A line can be tried again; the
best try counts. The last screen also says how many lines got three stars at
the first try, and names habits seen in those first tries.

There are three levels: **big**, **medium** and **small** dots. Three
stars need both ends in the dots, a straight line and no visible wobble;
bigger dots also come with shorter lines and ask less straightness. The dots
of ghost lines are larger at the two harder levels.

The other hand can be chosen on the next screen, to train it; each hand has
its own record. The game opens with the slant that suits the hand in use and
leaves the awkward one for later.

## Running it

    tools/check.sh [folder]   run the tests on the Mac; draw the screens as PNGs
                              (add `party` for those of the party)
    tools/play.sh             build, copy to the tablet and start it
    tools/setup-start.sh      once: let the tablet start it by itself

After `setup-start.sh`, pressing **Left+Right together twice quickly** starts
the game without the Mac. That adds a small service to the tablet's system
folder (`--remove` undoes it); a reMarkable update may remove it, and running
it again puts it back.

It needs the `rm1` ssh alias that rM1cc uses. While it runs, the tablet's own
interface is stopped; it returns when the game ends: **Quit** on the screen,
**Left+Right held for 2 seconds** (as in rM1cc), or 20 minutes untouched.

Everything lives in `/home/root/linedraw` on the tablet. Each scored stroke is
added to `strokes.jsonl` there (position, pressure and time of every sample),
to tune the scoring from real lines, and each finished game to `games`. The
party does the same in `party.jsonl` and `scores`; `profiles` holds the players.
Nothing is sent anywhere.

## Beside rM1cc

rM1cc listens for the same hold to *start* a session. This game takes the
buttons for itself while it runs, so the hold only ends the game. It will not
start while an rM1cc session is open.

`src/fb.rs` and `src/device.rs` began as copies from rM1cc. The font is
Patrick Hand, under the SIL Open Font License (`assets/fonts`).
