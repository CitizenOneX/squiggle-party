# Squiggle Party

A party game for the reMarkable 1. Up to eight people pass the tablet round
and battle it out in twenty drawing mini-games.

<p align="center"><img src="docs/img/party.gif" width="380" alt="A short party: three players eat a cake, steer a hamster through a maze and jump over puddles, and one of them wins"></p>

It began as a way to practise drawing lines and curves. What keeps children
drawing, it turned out, is playing *with* them: turns are short, somebody is
always about to lose the lead, and the practice happens by itself.

## The party

| <img src="docs/img/join.png" width="250" alt="Who's in?"> | <img src="docs/img/turn.png" width="250" alt="Now it's Max's turn!"> | <img src="docs/img/board.png" width="250" alt="The big race"> |
|:-:|:-:|:-:|
| Tap who is in | Pass the tablet round | Places bring coins, and coins move your piece |

- **A surprise mix** of 3, 5 or 8 mini-games, or one you choose yourself.
- **Close to the end.** The last game counts double. With three or more
  players there are bonus prizes, and one goes to whoever came last most.
- **Fair for all ages.** Each player has a level, easy, medium or hard, that
  sets how wide the road is, how long things show and how exact a drawing has
  to be. Grandparents and small children play for the same coins.
- **Family records** for every game at every level.
- **Your own piece.** Name, piece, hand and level are asked once and kept on
  the tablet. In Mirror, Mirror, left-handers get the picture on the side their
  hand does not cover.
- **On your own?** Play for points and records, or use the quiet
  [practice](#practice) exercises.

## The mini-games

| <img src="docs/img/munch.png" width="190" alt="Munch!"> | <img src="docs/img/maze.png" width="190" alt="Hamster Maze"> | <img src="docs/img/puddles.png" width="190" alt="Muddy Puddles"> | <img src="docs/img/squash.png" width="190" alt="Squashy Snakes"> |
|:-:|:-:|:-:|:-:|
| **Munch!**<br>Your piece eats all it touches. Every last crumb! | **Hamster Maze**<br>Ride a hamster on a Segway to the sunflower. | **Muddy Puddles**<br>Lift the pen to jump over the mud. | **Squashy Snakes**<br>Press hard for the fat bits, softly for the thin. |
| <img src="docs/img/race.png" width="190" alt="Grand Prix"> | <img src="docs/img/mirror.png" width="190" alt="Mirror, Mirror"> | <img src="docs/img/slice.png" width="190" alt="Fair Shares"> | <img src="docs/img/mines.png" width="190" alt="Minefield"> |
| **Grand Prix**<br>Race along a winding road. Leaving it costs 2 seconds. | **Mirror, Mirror**<br>Draw the missing half before time runs out. | **Fair Shares**<br>One cut each: two equal halves. | **Minefield**<br>See the mines, then sneak past from memory. |
| <img src="docs/img/lasso.png" width="190" alt="Sheep Lasso"> | <img src="docs/img/snail.png" width="190" alt="Dizzy Snail"> | <img src="docs/img/flash.png" width="190" alt="Flash!"> | <img src="docs/img/stars.png" width="190" alt="Star Chaser"> |
| **Sheep Lasso**<br>One loop around the sheep. No wolves! | **Dizzy Snail**<br>Spiral out without touching your own line. | **Flash!**<br>It shows for a moment. Draw it from memory. | **Star Chaser**<br>Join the stars in order, against the clock. |
| <img src="docs/img/coaster.png" width="190" alt="Roller Coaster"> | <img src="docs/img/shapes.png" width="190" alt="Shape Up!"> | <img src="docs/img/twins.png" width="190" alt="Twin Worms"> | <img src="docs/img/tightrope.png" width="190" alt="Tightrope"> |
| **Roller Coaster**<br>Fit the right number of hills, bowls, waves or loops. | **Shape Up!**<br>Four shapes, each in one go, and what was good about them. | **Twin Worms**<br>Draw the twin's body, exactly as long. | **Tightrope**<br>Pull three ropes straight. |

And four more:

| <img src="docs/img/colour.png" width="190" alt="A fish with its stripes coloured in"> | <img src="docs/img/kick.png" width="190" alt="A ball bent around a wall of players into the goal"> | <img src="docs/img/hose.png" width="190" alt="Flowers in pots, some watered from a hose"> | <img src="docs/img/blind.png" width="190" alt="Five houses drawn with eyes shut, to vote on"> |
|:-:|:-:|:-:|:-:|
| **Colour In!**<br>A fat felt-tip pen and a picture with grey parts. Be quick, but stay inside the lines! Invented by one of the players. | **Free Kick**<br>Five kicks. Bend the ball around the wall, quickly and smoothly, before the keeper gets there. | **Thirsty Flowers**<br>Flowers pop up and soon go again. Water them with a straight line from the hose, past the sleeping cats. Invented and sketched by one of the players. | **Eyes Shut!**<br>For three or more: everybody draws the same thing without looking, and then everybody votes. |

## How drawings are scored

With geometry, on the tablet. There is no machine learning, no account and no
network connection, and nothing leaves the tablet.

The digitizer reports where the pen is, and how hard it presses, about 200
times a second, so the game
has the line itself and need not recognise a picture of one. It then measures
what matters in each game: how much the distance from a circle's middle
varies, what share of a fish lies on each side of a cut, how far on average a
reflection is from the true one. That makes it quick and even-handed, and it
can say what was off ("more of a rectangle") as well as how much.

## Practice

Three exercises for one person, with stars and a tip after every line, three
sizes, and a record for each hand:

- **Dot to dot**: join two dots with one straight stroke.
- **Ghost lines**: the dots disappear; draw the line from memory.
- **Roller coaster**: trace a row of bumps, then fit a different number in
  the same space. These are the shapes letters are made of, without being
  letters.

The summary goes by the first try at each line, and names habits, such as
lines in one direction that always bow the same way.

## Setting up

You need a reMarkable 1 that you can reach over SSH with a key, a Mac or Linux
computer, and a [Rust](https://rustup.rs) toolchain with the
`armv7-unknown-linux-musleabihf` target.

It is a personal project. It has only been run on one reMarkable 1, with OS
3.29.1.0, and built on a Mac. It is not for the reMarkable 2 or Paper Pro,
whose screens work differently.

1. Connect the tablet by USB, where it is `10.11.99.1`. The root password is
   under Settings > Help > Copyrights and licenses. Install your SSH key and
   add an alias to `~/.ssh/config`:

   ```
   Host rm1
     HostName 10.11.99.1
     User root
     IdentityFile ~/.ssh/<your key>
     IdentitiesOnly yes
   ```

2. Install [rM1-launcher](https://github.com/CitizenOneX/rM1-launcher), which
   gives the game the screen and starts it from the tablet's buttons.

3. Build the game, copy it to the tablet and start it:

   ```
   tools/play.sh
   ```

To start it without the computer, press **Left and Right together twice,
quickly**. `gesture=` in [`tools/app.conf`](tools/app.conf) can change that.

`tools/play.sh --copy` updates the game without starting it. It copies whatever
is checked out, so a branch can be tried before it is merged;
`tools/play.sh --which` says what the tablet has. Without the
cable, the scripts look for the tablet as `rm1` on Tailscale (set
`TAILNET_NAME` if it has another name there).

To leave, tap **Quit** or hold Left and Right for 2 seconds. It also ends
after 20 minutes untouched.

### What it does to the tablet

While the game runs, the tablet's own interface is stopped; it comes back when
the game ends. Everything lives in `/home/root/linedraw`, except for
`/home/root/apps/linedraw/app.conf`, which tells rM1-launcher about it.

Players, results and every stroke are kept in that folder, to tune the scoring
from real drawings. Delete `party.jsonl` and `strokes.jsonl` whenever you like.

## Working on it

The whole game runs without a tablet, drawing to PNG files:

| | |
|---|---|
| `tools/check.sh` | run the tests |
| `tools/check.sh <folder> party` | also draw every screen of the party |
| `tools/look.sh game <new folder> Munch` | draw one mini-game: instructions, page, and three ways to play it |
| `tools/check.sh <folder> [0-2 [1-2]]` | the same for the practice exercises |
| `cargo run --example pictures -- docs/img` | make the pictures on this page |
| `cargo run --example replay -- party.jsonl` | score kept turns again, after changing the scoring |

The two `cargo` lines need `--target` with your own computer's target, as the
default is the tablet's.

To add a mini-game, add a variant to `Mini` and `Puzzle` in
[`src/mini.rs`](src/mini.rs), with how its page is made, drawn and scored, and
its `ideal` solution, which the demonstration and the tests use. The rest:

- [`src/kick.rs`](src/kick.rs): free kicks, and how smooth a curve is
- [`src/critters.rs`](src/critters.rs): what moves with the pen, mazes, puddles, snakes
- [`src/party.rs`](src/party.rs): turns, places, coins, the board
- [`src/app.rs`](src/app.rs): the way in, and the players
- [`src/art.rs`](src/art.rs): the pieces, as small vector pictures
- [`src/game.rs`](src/game.rs), [`src/score.rs`](src/score.rs), [`src/bumps.rs`](src/bumps.rs): practice
- [`src/bin/linedraw.rs`](src/bin/linedraw.rs): the pen, touch and buttons, and what to refresh when
- [`rm1/`](rm1/README.md): the tablet's screen and devices, with nothing of the game in it

On e-ink, full redraws are slow, so each mini-game fits on one page, and live
ink and small animations use the panel's fast black-and-white mode. Waiting
for the panel happens on another thread, so the pen is never ignored.

## Thanks

To the family who play-tested it. The panel and input code began in
[rM1cc](https://github.com/CitizenOneX/rM1cc), Claude Code on the same tablet;
the two can be installed side by side. The font is
[Patrick Hand](assets/fonts/PatrickHand-OFL.txt), under the SIL Open Font
License. The code is under the [MIT License](LICENSE).

Not connected with reMarkable AS.
