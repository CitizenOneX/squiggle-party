---
name: look-at-pages
description: See what the game looks like without a tablet - render any page or mini-game as the reMarkable 1 would show it, put pages side by side, replay real turns with today's scoring, and read the tablet's own screen. Use after changing anything that is drawn or scored, when asked for a screenshot or "what does it look like", when a game seems unfair or unclear, or when something looked wrong on the tablet.
---

# Looking at pages

Everything is drawn on a `Surface`. On the tablet that is the `Framebuffer`,
on the Mac a `MemSurface` in memory: the same code, pixel for pixel. There is
no simulator to start. Small programs in `examples/` draw and save PNGs.

## Which one

| To see | Run |
|---|---|
| One mini-game: instructions, page, and a perfect, hasty and shaky go with their points | `tools/look.sh game <new folder> Colour [Big\|Medium\|Small] [seed]` |
| Real turns, scored again as the code is now | `tools/look.sh turns <new folder> <party.jsonl> [Mini]` |
| Every screen of a party | `tools/check.sh <folder> party` (also runs all tests) |
| Any PNGs side by side | `tools/look.sh sheet <out.png> <columns> <files>` |
| The README's pictures, again | `cargo run -q --release --example pictures --target <this computer's> -- docs/img` |
| How long things take to draw | `cargo run -q --release --example bench --target <this computer's>` |

Then **open the sheet and look at it**: tests do not notice words that run
into each other, or a picture nobody can recognise. Try several seeds and all
three levels. Write to the scratch folder, not the repo.

`pictures` changes most files in `docs/img` a little. Keep those that matter,
and `git checkout` the rest.

## Real turns

```sh
ssh -o BatchMode=yes rm1 'cat /home/root/linedraw/party.jsonl' > <scratch folder>/party.jsonl
```

Reading is fine while someone plays. This is the best way to judge scoring:
in Star Chaser, most "failed" turns turned out to have touched every star.
These are a family's drawings: keep them out of the repo, PRs and pictures.

## The tablet's own screen

```sh
ssh -o BatchMode=yes rm1 'dd if=/dev/fb0 bs=2816 count=1872 2>/dev/null' > <scratch folder>/now.raw
```

2816 bytes a row, 1408 pixels of RGB565, of which 1404 are seen. Take it twice
and compare: if they differ, somebody is playing.

## What this cannot show

- **The panel.** `/dev/fb0` is what was handed over, not what the e-ink made
  of it. Ghosts, flicker and refreshes that went wrong need a person or a photo.
- **Time.** The tablet is some 30 times slower than a Mac.
- **The hand.** Whether ink keeps up, and whether children understand: see the
  `try-on-tablet` skill.

## Refreshes, when something was wrong on the panel

- `Act::Fast(rect)` draws everything and refreshes only `rect`. If something
  outside changed too, it stays as it was on the panel. Widen the rect.
- The panel reads the framebuffer some time after `update`. Draw only on the
  page in memory; `update` hands over what is finished.
