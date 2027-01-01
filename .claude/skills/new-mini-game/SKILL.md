---
name: new-mini-game
description: Design and add a mini-game to Squiggle Party, from an idea (often a child's) to a branch ready for the tablet. Use when somebody suggests a game, when asked to "make a game out of" something, or to change a game's rules, scoring or difficulty.
---

# A new mini-game

## 1. Settle the idea

A game is one page, one player and 5 to 60 seconds, ending in 0 to 100 points.
Before any code, answer in a line each:

- **What does the pen do that no other game asks for?** (`Mini::ALL` has them.)
- **What is the risk?** Fun comes from two things that pull apart: quick but
  neat, near the wall but not in it.
- **What is silly or nice about it?** A burp, a wet cat, a surprise at the end.
- **How does it get easier?** Each player has a level: `Big` is easy, `Small`
  hard. Change sizes and tolerances, not the rules.

Keep what the person who suggested it cared about, and say in the PR and the
README that one of the players invented it. No names, ages or initials.

What the panel allows: black and white while drawing. Grey is a checkerboard.
Ink appears at once, but something that follows the pen flickers, so prefer
games without it. Nothing should move by itself more than a few times a second.

## 2. Build it

Branch from `main`. Put the game's own parts in a file of its own if they are
more than some 60 lines (`src/colour.rs` and `src/kick.rs` are good examples).
Add the name to `enum Mini`, and the compiler finds most other places in
`src/mini.rs`:

| Where | What |
|---|---|
| `Mini::ALL`, `name`, `rules` | New ones go first. Rules: at most three short lines |
| `limit` | Only for a clock on the page; then also the `CLOCK` list in `src/party.rs` |
| `own_page` | If seeing another's page would help |
| `Puzzle`, `Turn::new` | The page, made from `rng` only: a turn is replayed from its seed |
| `asks` | The line under the page |
| `has_done` and `several` in `stroke` | **Not found by the compiler.** A Done button; short strokes count |
| `stroke` | When it is over, and hints that say what to do next |
| `finish` | The points and the note |
| `ideal` | A perfect go. Tests, instructions and pictures all use it |
| `draw`, `ink` | The whole page, and only what is new. They must agree to the pixel |
| `demo` | How much of the perfect go the instructions show |

"Pick a game" has room for 20 (`mini_at` in `src/app.rs`). There are 20 now:
**the next game needs a second page**, or smaller tiles.

Also: `speed` and `care` in `examples/pictures.rs`, the README (the count at
the top, and a picture with a line), and the description on GitHub once merged.

## 3. Points that are kind and fair

- A good try by a child on `Big` should bring 50 or more. Finishing is worth a
  good deal by itself; the rest is for speed and care.
- No cliffs: missing one of nine must not cost two thirds.
- Speed counts only as far as the rest is right, or scribbling wins. Test it.
- Near misses count. Hands are less exact than one thinks, and a line beside
  the target looks like a hit to whoever drew it.
- Say what was wrong and what to do: "Oops, you missed number 8!", not "Too
  wobbly!". A player who is told nothing makes the same mistake ten times.
- If there is a wrong way that looks right, show it crossed out in the
  instructions.
- Nothing vanishes without a word.

## 4. Check it

```sh
tools/look.sh game <new folder> <Mini> Big 5      # then other levels and seeds
tools/check.sh                                    # all tests
```

Look at the sheet (see the `look-at-pages` skill). The points should fall from
perfect to shaky, and the note should be true. The tests try every game in
`Mini::ALL` with a perfect and a shaky go. Add:

- the game to `what_moves_with_the_pen_leaves_the_page_as_it_was`, if it has
  its own `ink`
- one test for what the game is about, with a cheat that must not pay.

Run `bench` too, with the game in its list: more than about 50 us a point on
the Mac will lag on the tablet.

## 5. Let them play

PR, then the `try-on-tablet` skill. Afterwards replay the real turns
(`tools/look.sh turns`) and tune from those: first guesses are usually too hard.
