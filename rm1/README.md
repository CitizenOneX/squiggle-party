# rm1

The reMarkable 1, without the game: what any app that has the whole screen
would need. It is a crate of its own, so nothing in here can use the game.

- [`device`](src/device.rs): sizes, device files, and raw pen and touch
  coordinates to pixels.
- [`fb`](src/fb.rs): a `Surface` to draw on, which is the e-ink panel on the
  tablet (`Framebuffer`) and memory on a computer (`MemSurface`), and
  refreshes with the panel's waveforms. Drawing goes to a hidden page, and
  `update` hands over what is finished.

## What belongs here

Something moves in when all of these are true:

1. It has nothing to do with the game: no players, turns, points or words.
2. It is about this tablet, or about e-ink, and was learned the hard way.
3. It has settled: it has not had to change for the last few games.

When in doubt it stays in the game. It is not meant to be shared yet:
[rM1cc](https://github.com/CitizenOneX/rM1cc) has its own version of these two
files, with other needs. What is truly common will show with a third app.

## Might follow

- Reading the pen, touch and buttons (now in `src/bin/linedraw.rs`), with
  events the kernel dropped, and palms.
- Waiting for the panel on another thread, so that the pen is never ignored
  (the same file).
- Thick lines, filled shapes and small vector pictures (`src/art.rs`).
- Putting a page back under something that moves (`src/critters.rs`).
- Starting and ending by the buttons (`src/chord.rs`, `tools/launch`,
  `tools/restore`).
