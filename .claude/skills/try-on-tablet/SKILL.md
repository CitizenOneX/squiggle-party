---
name: try-on-tablet
description: Put a branch of the game on the real reMarkable 1, have it tried by hand, and only then merge its PR. Use when a change that players can see is ready, when asked to update the tablet or "deploy", before merging any PR that touches src/ or tools/, and to put the tablet back on main.
---

# Trying a branch on the tablet before it is merged

Tests and simulator pictures do not show how the pen feels, whether ink keeps
up, or whether children understand a game. So: branch, PR, tablet, hands,
merge. The order matters: **do not merge, or offer to, before the branch has
been tried on the tablet and the user has said that it is good.** A change
that never reaches the tablet (README, comments, tests) can skip steps 2-3.

## 1. Branch and PR

Work on a branch (kebab-case, no slashes), with its PR open. Then, on the Mac:

```sh
tools/check.sh                    # all tests
tools/check.sh <folder> party     # every screen as a PNG: look at the changed ones
git status --short                # commit first, so that the version means something
```

## 2. Copy the branch

Copy only when the user has said that the tablet is free. Then check it:

```sh
ssh -o BatchMode=yes rm1 'systemctl is-active linedraw rm1cc magicpaper'   # all: inactive
pgrep -fl "console.ts --tablet"                                 # nothing
```

(Without the cable, add `-o HostName=rm1 -o HostKeyAlias=10.11.99.1`.)

- **If a game, an rM1cc session or Magic Paper is running, stop.** Never end it. Say that
  the branch is ready, and wait to be told that they have finished.
- Not reachable usually means asleep. Only a person can wake it: ask.

```sh
tools/play.sh --copy              # builds and copies what is checked out
tools/play.sh --which             # "here" and "tablet" must be the same
```

Use `--copy`: without it the script also starts the game, which puts the
tablet's own interface away. Starting is for the user: Left and Right together
twice, quickly. Players, scores and records are not touched by a copy.

## 3. Have it tried

Give a short list: each change, how to get to it, and what only hands can tell
(speed of the ink, size of the keys, whether the words are understood). Then
wait. Afterwards the turns can be looked at:

```sh
ssh -o BatchMode=yes rm1 'cat /home/root/linedraw/party.jsonl' > <scratch folder>/party.jsonl
cargo run -q --release --target <this computer's> --example replay -- <that file> [Mini [folder for PNGs]]
```

These are a family's drawings: keep them out of the repo, PRs and pictures.

If something is wrong, fix it on the same branch, push, and go back to 2.

## 4. Merge

When the user says that it is good:

```sh
gh pr merge <number> --merge --delete-branch
git switch main && git pull --ff-only
git diff --quiet <tried commit> main && echo "main is what was tried"
```

If that prints nothing, main holds something that was not tried: say so, and
offer step 2 from main. Otherwise the tablet already has it; `--which` goes on
showing the branch's name until the next copy.

## If it is no good

Put the last merged version back: `git switch main && tools/play.sh --copy`,
with the same check that nobody is playing.
