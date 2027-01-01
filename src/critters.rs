//! What the livelier mini-games are made of: something small that moves
//! along with the pen, a cake to eat, a maze, puddles, and snakes that are
//! filled in by pressing harder or softer.

use crate::art::{ball, fill, lines, picture, spikes, thick};
use crate::device::SCREEN_W;
use crate::fb::{MemSurface, Rect, Surface, BLACK, WHITE};
use crate::game::{line, Rng};
use crate::mini::encloses;
use crate::score::{dist, Sample, P};
use std::f32::consts::TAU;

/// A small picture made ready once, so that it can follow the pen.
#[derive(Default)]
pub struct Sprite {
    runs: Vec<(i32, i32, i32, u16)>,
}

struct Sheet {
    side: i32,
    px: Vec<Option<u16>>,
}

impl Surface for Sheet {
    fn fill(&mut self, r: Rect, colour: u16) {
        for y in r.y.max(0)..(r.y + r.h).min(self.side) {
            for x in r.x.max(0)..(r.x + r.w).min(self.side) {
                self.px[(y * self.side + x) as usize] = Some(colour);
            }
        }
    }
    fn set(&mut self, x: i32, y: i32, colour: u16) {
        self.fill(Rect::new(x, y, 1, 1), colour);
    }
}

impl Sprite {
    pub fn new(art: &str, size: f32) -> Sprite {
        let side = size as i32 + 12;
        let mut sheet = Sheet { side, px: vec![None; (side * side) as usize] };
        picture(&mut sheet, art, ((side / 2) as f32, (side / 2) as f32), size);
        let mut runs: Vec<(i32, i32, i32, u16)> = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let Some(c) = sheet.px[(y * side + x) as usize] else { continue };
                match runs.last_mut() {
                    Some(r) if r.1 == y - side / 2 && r.0 + r.2 == x - side / 2 && r.3 == c => r.2 += 1,
                    _ => runs.push((x - side / 2, y - side / 2, 1, c)),
                }
            }
        }
        Sprite { runs }
    }
    pub fn draw<S: Surface>(&self, s: &mut S, at: P) {
        for (x, y, w, c) in &self.runs {
            s.fill(Rect::new(at.0 as i32 + x, at.1 as i32 + y, *w, 1), *c);
        }
    }
}

/// Lets through only what falls inside the rectangle.
pub struct Clip<'a, S: Surface>(pub &'a mut S, pub Rect);

impl<S: Surface> Surface for Clip<'_, S> {
    fn fill(&mut self, r: Rect, colour: u16) {
        let c = self.1;
        let (x, y) = (r.x.max(c.x), r.y.max(c.y));
        let (w, h) = ((r.x + r.w).min(c.x + c.w) - x, (r.y + r.h).min(c.y + c.h) - y);
        if w > 0 && h > 0 {
            self.0.fill(Rect::new(x, y, w, h), colour);
        }
    }
    fn set(&mut self, x: i32, y: i32, colour: u16) {
        if self.1.has(x, y) {
            self.0.set(x, y, colour);
        }
    }
}

/// What is black on a page, row by row: quick to put back under something
/// that moves, however long it took to draw.
#[derive(Default)]
pub struct Ground(Vec<Vec<(i32, i32)>>);

impl Ground {
    pub fn new(draw: impl Fn(&mut MemSurface)) -> Ground {
        let mut s = MemSurface::new();
        draw(&mut s);
        Ground(s.pixels.chunks(SCREEN_W as usize).map(|row| {
            let (mut runs, mut x) = (Vec::new(), 0);
            while let Some(from) = row[x..].iter().position(|p| *p == BLACK).map(|i| x + i) {
                x = row[from..].iter().position(|p| *p != BLACK).map_or(row.len(), |i| from + i);
                runs.push((from as i32, (x - from) as i32));
            }
            runs
        }).collect())
    }
    pub fn draw<S: Surface>(&self, s: &mut S, part: Rect) {
        let rows = part.y.max(0) as usize..((part.y + part.h).max(0) as usize).min(self.0.len());
        for y in rows {
            for (x, w) in self.0[y].iter().filter(|r| r.0 < part.x + part.w && r.0 + r.1 > part.x) {
                s.fill(Rect::new(*x, y as i32, *w, 1), BLACK);
            }
        }
    }
}

/// Whether anything within `r` of `p` can be in the rectangle.
pub(crate) fn within(rect: Rect, p: P, r: f32) -> bool {
    p.0 + r >= rect.x as f32 && p.0 - r <= (rect.x + rect.w) as f32 && p.1 + r >= rect.y as f32 && p.1 - r <= (rect.y + rect.h) as f32
}

// ---- Something to eat

pub const MUNCHER: &str = "k M50 50 L92 22 C70 -10 4 0 4 50 C4 100 70 110 92 78 Z
    w E 48 24 8 8
    k E 51 24 3.5 3.5";

pub const TREATS: [&str; 3] = [
    // A birthday cake.
    "k M6 54 L94 54 L94 94 L6 94 Z
     k M20 28 L80 28 L80 54 L20 54 Z
     s3 M34 28 V14 M50 28 V12 M66 28 V14
     k E 34 9 2.5 4.5
     k E 50 7 2.5 4.5
     k E 66 9 2.5 4.5
     w M9 57 L91 57 L91 62 C88 72 84 72 81 63 C78 72 73 75 70 64 C66 72 62 72 59 63 C56 76 50 76 47 64 C44 72 40 72 37 63 C34 74 28 74 25 64 C22 72 12 72 9 62 Z
     w M23 31 L77 31 L77 34 C74 43 69 42 66 35 C63 45 57 45 54 35 C50 42 47 42 44 35 C40 46 35 45 32 35 C29 42 25 41 23 34 Z
     w E 18 84 4 4
     w E 34 84 4 4
     w E 50 84 4 4
     w E 66 84 4 4
     w E 82 84 4 4",
    // A doughnut.
    "k E 50 50 48 46
     w E 50 50 45 43
     k M50 10 C66 6 74 16 82 22 C92 32 86 42 91 52 C94 66 82 68 78 78 C68 92 58 84 48 89 C34 92 30 82 20 76 C8 68 15 58 9 48 C6 34 18 30 24 20 C32 8 42 14 50 10 Z
     w E 50 50 17 16
     k E 50 50 14 13
     w E 50 50 11 10
     w M26 34 L34 30 L35 33 L27 37 Z
     w M58 20 L66 24 L64 27 L56 23 Z
     w M74 40 L77 48 L74 49 L71 41 Z
     w M68 66 L74 60 L76 62 L70 68 Z
     w M42 76 L50 78 L49 81 L41 79 Z
     w M22 58 L26 65 L23 67 L19 60 Z
     w M42 22 L44 30 L41 31 L39 23 Z",
    // A slice of watermelon.
    "k M2 24 L98 24 C98 106 2 106 2 24 Z
     w M8 24 L92 24 C90 96 10 96 8 24 Z
     k M13 24 L87 24 C84 88 16 88 13 24 Z
     w E 30 36 2.5 4
     w E 45 34 2.5 4
     w E 60 36 2.5 4
     w E 74 34 2.5 4
     w E 36 51 2.5 4
     w E 52 51 2.5 4
     w E 67 50 2.5 4
     w E 44 65 2.5 4
     w E 59 64 2.5 4",
];

const CRUMB: i32 = 12;
const ACROSS: i32 = SCREEN_W / CRUMB + 1;
pub const TREAT: f32 = 1060.0;

/// Where there is something to eat, as the numbers of small squares.
pub fn crumbs(art: &str, at: P) -> Vec<u32> {
    let mut s = MemSurface::new();
    picture(&mut s, art, at, TREAT);
    let down = (at.1 + TREAT / 2.0) as i32 / CRUMB + 2;
    (0..down * ACROSS).filter(|i| {
        let (x, y) = (i % ACROSS * CRUMB, i / ACROSS * CRUMB);
        (0..16).filter(|j| x + 11 < SCREEN_W && s.get(x + j % 4 * 3 + 1, y + j / 4 * 3 + 1) == BLACK).count() > 2
    }).map(|i| i as u32).collect()
}

/// Nothing anyone would notice is left.
const CLEAN: f32 = 0.99;

/// How much was eaten (0 to 1), and when it was all gone.
pub fn eaten(crumbs: &[u32], r: f32, strokes: &[Vec<Sample>]) -> (f32, Option<u64>) {
    let Some(most) = crumbs.last() else { return (0.0, None) };
    let mut left = vec![false; *most as usize + 1];
    crumbs.iter().for_each(|c| left[*c as usize] = true);
    let (mut gone, reach) = (0, (r / CRUMB as f32) as i32 + 1);
    for w in strokes.iter().flat_map(|s| s.windows(2)) {
        let n = (dist(w[0].at, w[1].at) / 10.0).ceil().max(1.0);
        for i in 1..=n as usize {
            let t = i as f32 / n;
            let p = (w[0].at.0 + (w[1].at.0 - w[0].at.0) * t, w[0].at.1 + (w[1].at.1 - w[0].at.1) * t);
            let (cx, cy) = (p.0 as i32 / CRUMB, p.1 as i32 / CRUMB);
            for y in (cy - reach).max(0)..=cy + reach {
                for x in (cx - reach).max(0)..=(cx + reach).min(ACROSS - 1) {
                    let mid = ((x * CRUMB + CRUMB / 2) as f32, (y * CRUMB + CRUMB / 2) as f32);
                    if let Some(l) = left.get_mut((y * ACROSS + x) as usize).filter(|l| **l && dist(mid, p) <= r) {
                        *l = false;
                        gone += 1;
                    }
                }
            }
        }
        if gone as f32 >= CLEAN * crumbs.len() as f32 {
            return (1.0, Some(w[1].ms));
        }
    }
    (gone as f32 / crumbs.len() as f32, None)
}

// ---- A maze

/// A hamster on a Segway.
pub const HAMSTER: &str = "s5 M30 80 H70 L77 36 L62 38
    k E 50 86 14 13
    w E 50 86 6 5.5
    o4 E 42 56 18 22
    k E 33 11 8 8
    k E 55 10 8 8
    o4 E 45 27 21 18
    k E 53 24 3.5 4
    k E 66 29 4 3
    s4 M46 50 L64 42
    k E 38 77 10 4";

pub struct Maze {
    n: usize,
    at: P,
    pub cell: f32,
    /// A wall to the right of, and under, each room.
    right: Vec<bool>,
    down: Vec<bool>,
    pub way: Vec<P>,
}

impl Maze {
    pub fn new(n: usize, rng: &mut Rng) -> Maze {
        loop {
            let side = 1200.0;
            let mut m = Maze { n, at: ((SCREEN_W as f32 - side) / 2.0, 252.0), cell: side / n as f32, right: vec![true; n * n], down: vec![true; n * n], way: Vec::new() };
            let (mut seen, mut from, mut path) = (vec![false; n * n], vec![0; n * n], vec![0usize]);
            seen[0] = true;
            while let Some(&c) = path.last() {
                let mut go: Vec<usize> = Vec::new();
                if c % n > 0 { go.push(c - 1) }
                if c % n < n - 1 { go.push(c + 1) }
                if c >= n { go.push(c - n) }
                if c + n < n * n { go.push(c + n) }
                go.retain(|d| !seen[*d]);
                if go.is_empty() {
                    path.pop();
                    continue;
                }
                let d = go[rng.below(go.len())];
                (seen[d], from[d]) = (true, c);
                let first = c.min(d);
                if c.abs_diff(d) == 1 { m.right[first] = false } else { m.down[first] = false }
                path.push(d);
            }
            let mut c = n * n - 1;
            m.way.push(m.mid(c));
            while c != 0 {
                c = from[c];
                m.way.push(m.mid(c));
            }
            m.way.reverse();
            // Neither over at once nor through every room.
            if (n * 5 / 2..n * n / 2 + n / 2).contains(&m.way.len()) {
                return m;
            }
        }
    }
    fn mid(&self, c: usize) -> P {
        (self.at.0 + ((c % self.n) as f32 + 0.5) * self.cell, self.at.1 + ((c / self.n) as f32 + 0.5) * self.cell)
    }

    /// When the other end was reached, and where walls were run into.
    /// Brushing against a wall is no harm.
    pub fn ride(&self, strokes: &[Vec<Sample>]) -> (Option<u64>, Vec<P>) {
        let n = self.n as i32;
        let (mut at, mut bumps) = ((0i32, 0i32), Vec::new());
        let goal = self.way[self.way.len() - 1];
        for w in strokes.iter().flat_map(|s| s.windows(2)) {
            let steps = (dist(w[0].at, w[1].at) / 8.0).ceil().max(1.0);
            for i in 1..=steps as usize {
                let t = i as f32 / steps;
                let p = (w[0].at.0 + (w[1].at.0 - w[0].at.0) * t, w[0].at.1 + (w[1].at.1 - w[0].at.1) * t);
                let (x, y) = ((p.0 - self.at.0) / self.cell, (p.1 - self.at.1) / self.cell);
                // Only well inside another room counts as being there.
                let room = |v: f32, now: i32| if v < now as f32 - 0.15 || v > now as f32 + 1.15 { (v.floor() as i32).clamp(0, n - 1) } else { now };
                let to = (room(x, at.0), room(y, at.1));
                if to != at {
                    let across = |y: i32| (at.0.min(to.0)..at.0.max(to.0)).filter(|x| self.right[(y * n + x) as usize]).count();
                    let down = |x: i32| (at.1.min(to.1)..at.1.max(to.1)).filter(|y| self.down[(y * n + x) as usize]).count();
                    let walls = (across(at.1) + down(to.0)).min(down(at.0) + across(to.1));
                    bumps.extend((0..walls).map(|_| p));
                    at = to;
                }
                if at == (n - 1, n - 1) && dist(p, goal) < 0.42 * self.cell {
                    return (Some(w[1].ms), bumps);
                }
            }
        }
        (None, bumps)
    }

    /// What of it can be seen in `part` of the page.
    pub fn draw<S: Surface>(&self, s: &mut S, part: Rect) {
        let (n, c) = (self.n, self.cell);
        let wall = |s: &mut S, x: f32, y: f32, w: f32, h: f32| s.fill(Rect::new((self.at.0 + x) as i32 - 4, (self.at.1 + y) as i32 - 4, w as i32 + 8, h as i32 + 8), BLACK);
        let side = n as f32 * c;
        for (x, y, w, h) in [(0.0, 0.0, side, 0.0), (0.0, side, side, 0.0), (0.0, 0.0, 0.0, side), (side, 0.0, 0.0, side)] {
            wall(s, x, y, w, h);
        }
        for i in 0..n * n {
            let (x, y) = ((i % n) as f32 * c, (i / n) as f32 * c);
            if !within(part, (self.at.0 + x + c, self.at.1 + y + c), c + 8.0) {
                continue;
            }
            if self.right[i] && i % n < n - 1 {
                wall(s, x + c, y, 0.0, c);
            }
            if self.down[i] && i / n < n - 1 {
                wall(s, x, y + c, c, 0.0);
            }
        }
        let goal = self.way[self.way.len() - 1];
        if within(part, goal, c / 2.0) {
            // A sunflower: hamsters go a long way for one.
            fill(s, &[spikes(goal, c * 0.36, 12, 0.66)], BLACK);
            ball(s, goal, c * 0.19, WHITE);
            for i in 0..7 {
                let (sin, cos) = (i as f32 / 6.0 * TAU).sin_cos();
                let r = if i == 6 { 0.0 } else { c * 0.11 };
                ball(s, (goal.0 + cos * r, goal.1 + sin * r), c * 0.028, BLACK);
            }
        }
    }
}

// ---- Puddles

pub struct Puddle {
    pub mid: P,
    /// Where on the road it begins and ends.
    pub from: usize,
    pub to: usize,
    pub edge: Vec<P>,
}

/// `n` puddles on the road; over most of them the only way is to jump.
pub fn puddles(road: &[P], half: f32, n: usize, rng: &mut Rng) -> Vec<Puddle> {
    let step = dist(road[0], road[1]).max(1.0);
    let room = (road.len() as f32 - 500.0 / step) / n as f32;
    (0..n).map(|i| {
        let at = (290.0 / step + room * (i as f32 + rng.between(0.25, 0.75))) as usize;
        let long = rng.between(48.0, 74.0);
        // One in three leaves a dry strip to squeeze past.
        let (aside, wide) = if i % 3 == 1 { (half * if rng.next() < 0.5 { 0.62 } else { -0.62 }, half * 0.74) } else { (0.0, half + 20.0) };
        let (a, b) = (road[at - 3], road[at + 3]);
        let d = (dist(a, b).max(0.1), b.0 - a.0, b.1 - a.1);
        let (ux, uy) = (d.1 / d.0, d.2 / d.0);
        let mid = (road[at].0 - uy * aside, road[at].1 + ux * aside);
        let (p, q) = (rng.between(0.0, TAU), rng.between(0.0, TAU));
        let edge: Vec<P> = (0..80).map(|k| k as f32 / 80.0 * TAU).map(|t| {
            let k = 1.0 + 0.045 * (3.0 * t + p).sin() + 0.035 * (5.0 * t + q).sin();
            let (u, v) = (t.cos() * long * k, t.sin() * wide * k);
            (mid.0 + ux * u - uy * v, mid.1 + uy * u + ux * v)
        }).collect();
        // Also on a bend, where it may lie along the road.
        let wet: Vec<usize> = (at.saturating_sub(40)..(at + 40).min(road.len())).filter(|i| edge.iter().any(|e| dist(*e, road[*i]) < 12.0) || encloses(&edge, road[*i])).collect();
        let (from, to) = (wet.first().map_or(at, |i| i - 1), wet.last().map_or(at, |i| i + 2));
Puddle { mid, from, to, edge }
    }).collect()
}

pub fn draw_puddle<S: Surface>(s: &mut S, p: &Puddle) {
    let at = |i: usize, k: f32| (p.mid.0 + (p.edge[i % 80].0 - p.mid.0) * k, p.mid.1 + (p.edge[i % 80].1 - p.mid.1) * k);
    fill(s, std::slice::from_ref(&p.edge), BLACK);
    for (i, k, r) in [(9, 1.17, 7.0), (31, 1.2, 5.0), (52, 1.15, 8.0), (70, 1.22, 5.0)] {
        ball(s, at(i, k), r, BLACK);
    }
    // The light on it.
    for (k, from) in [(0.66, 42), (0.38, 4)] {
        thick(s, &(from..from + 13).map(|i| at(i, k)).collect::<Vec<_>>(), 5.0, WHITE);
    }
}

pub fn draw_road<S: Surface>(s: &mut S, road: &[P], half: f32) {
    for (r, colour) in [(half + 7.0, BLACK), (half, WHITE)] {
        for p in road.iter().step_by(2).chain(road.last()) {
            ball(s, *p, r, colour);
        }
    }
}

// ---- Flowers to water

/// Where the water comes out.
pub const NOZZLE: P = (702.0, 1225.0);
pub const POT: (i32, i32) = (240, 222);

pub struct Pot {
    pub at: P,
    /// When it comes up, from the start of the turn (ms).
    pub from: u64,
    /// The cats that come and sleep beside the way to it, for as long as it is thirsty.
    pub cats: Vec<P>,
}

impl Pot {
    pub fn room(&self) -> Rect {
        let pot = Rect::new(self.at.0 as i32 - POT.0 / 2, self.at.1 as i32 - POT.1 / 2, POT.0, POT.1);
        self.cats.iter().map(|c| Rect::new(c.0 as i32 - 74, c.1 as i32 - 74, 148, 148)).fold(pot, Rect::with)
    }
}

/// `n` pots, none where another has been, the last gone when `limit` is over.
pub fn pots(n: usize, stay: u64, limit: u64, rng: &mut Rng) -> Vec<Pot> {
    let mut room: Vec<P> = (0..25).map(|i| (212.0 + 245.0 * (i % 5) as f32, 345.0 + 225.0 * (i / 5) as f32))
        .filter(|p| dist(*p, NOZZLE) > 240.0 && (p.1 < 1200.0 || (p.0 - NOZZLE.0).abs() > 400.0)).collect();
    rng.shuffle(&mut room);
    let gap = (limit - stay - 700) / (n as u64 - 1);
    room.into_iter().take(n).enumerate().map(|(i, at)| Pot { at, from: 600 + gap * i as u64, cats: vec![] }).collect()
}

/// How near a cat's middle the water may come before it gets wet.
pub const CAT: f32 = 54.0;

/// Lets cats lie down on both sides of the way to each pot, with a gap of
/// twice `room` between them. Where there is no space for two there is one,
/// or none. Never in the way of another pot that is up at the same time.
/// Returns how many cats there are.
pub fn cats(pots: &mut [Pot], stay: u64, room: f32, rng: &mut Rng) -> usize {
    let off = |c: P, to: P| {
        let (d, e) = ((to.0 - NOZZLE.0, to.1 - NOZZLE.1), (c.0 - NOZZLE.0, c.1 - NOZZLE.1));
        let t = ((d.0 * e.0 + d.1 * e.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0.0, 1.0);
        (e.0 - d.0 * t).hypot(e.1 - d.1 * t)
    };
    for i in 0..pots.len() {
        let (at, from) = (pots[i].at, pots[i].from);
        let long = dist(at, NOZZLE);
        let side = ((at.1 - NOZZLE.1) / long * (CAT + room), (NOZZLE.0 - at.0) / long * (CAT + room));
        let fits = |c: &P| {
            (90.0..1314.0).contains(&c.0) && (300.0..1190.0).contains(&c.1) && dist(*c, NOZZLE) > 165.0
                && pots.iter().enumerate().filter(|(_, p)| p.from < from + stay).all(|(j, p)| {
                    ((c.0 - p.at.0).abs() > 155.0 || (c.1 - p.at.1).abs() > 145.0)
                        && (j == i || p.from + stay <= from || off(*c, p.at) > CAT + room && p.cats.iter().all(|d| dist(*c, *d) > 135.0))
                })
        };
        let mut best = Vec::new();
        for _ in 0..30 {
            let t = rng.between(0.35, 0.85);
            let mid = (NOZZLE.0 + (at.0 - NOZZLE.0) * t, NOZZLE.1 + (at.1 - NOZZLE.1) * t);
            let two: Vec<P> = [(mid.0 + side.0, mid.1 + side.1), (mid.0 - side.0, mid.1 - side.1)].into_iter().filter(fits).collect();
            if two.len() > best.len() {
                best = two;
            }
        }
        pots[i].cats = best;
    }
    pots.iter().map(|p| p.cats.len()).sum()
}

/// A cat curled up asleep, and one that has just got wet.
pub const CATS: [&str; 2] = [
    "k E 52 58 46 34
     k M8 50 L10 22 L26 34 L40 32 L54 20 L56 50 Z
     k E 32 52 26 21
     s3 M78 15 H88 L78 26 H88 M92 2 H99 L92 10 H99
     w M17 50 C19 56 25 56 27 50 L25 49 C23 52 21 52 19 49 Z
     w M37 50 C39 56 45 56 47 50 L45 49 C43 52 41 52 39 49 Z
     w M29 58 L35 58 L32 62 Z
     w M40 84 C60 86 80 78 86 60 L82 58 C76 74 60 80 42 79 Z",
    "k M24 96 C20 60 30 50 50 50 C70 50 80 60 76 96 Z
     k M22 12 L36 22 L64 22 L78 12 L80 44 C78 62 22 62 20 44 Z
     s7 M74 90 C96 88 96 66 88 54
     w E 38 36 7 8
     w E 62 36 7 8
     k E 38 37 2.5 3.5
     k E 62 37 2.5 3.5
     w E 50 51 6 5
     s3 M18 40 L2 36 M18 47 L2 50 M82 40 L98 36 M82 47 L98 50
     k M8 2 C2 12 6 17 9 17 C13 17 15 12 8 2 Z
     k M50 -4 C44 6 48 11 51 11 C55 11 57 6 50 -4 Z
     k M92 2 C86 12 90 17 93 17 C97 17 99 12 92 2 Z",
];

/// Flowers in a pot: in bloom, or hanging their heads.
pub fn flowers(happy: bool) -> String {
    let mut art = String::new();
    if happy {
        art += "s3.5 M46 60 C44 46 36 40 26 28 M50 60 V24 M54 60 C56 48 64 42 75 32\n";
        for (x, y) in [(25.0, 24.0), (50.0, 15.0), (76.0, 28.0)] {
            for i in 0..5 {
                let (sin, cos) = ((i as f32 - 1.25) / 5.0 * TAU).sin_cos();
                art += &format!("o3 E {} {} 6.5 6.5\n", x + 8.5 * cos, y + 8.5 * sin);
            }
            art += &format!("k E {x} {y} 5.5 5.5\n");
        }
    } else {
        art += "s3.5 M46 60 C44 34 24 30 20 50 M50 60 C48 30 62 24 64 42 M54 60 C58 40 76 38 80 54\n";
        for (x, y) in [(19.0, 55.0), (65.0, 47.0), (81.0, 59.0)] {
            art += &format!("k M{} {y} C{} {} {} {} {} {y} L{} {} L{x} {} L{} {} Z\n", x - 7.0, x - 7.0, y - 10.0, x + 7.0, y - 10.0, x + 7.0, x + 5.0, y + 7.0, y + 2.0, x - 5.0, y + 7.0);
        }
    }
    art + "o4 M31 68 L69 68 L65 97 L35 97 Z\no4 M26 58 L74 58 L74 69 L26 69 Z"
}

/// Nobody came: what is left of them.
pub const TOO_LATE: &str = "s3.5 M44 60 L41 50 M51 60 L54 46 L61 51 M58 60 L60 54
    k E 20 93 7 3.5
    k E 81 94 7 3.5
    o4 M31 68 L69 68 L65 97 L35 97 Z
    o4 M26 58 L74 58 L74 69 L26 69 Z";

pub fn draw_hose<S: Surface>(s: &mut S) {
    let coil: Vec<P> = (0..=150).map(|i| i as f32 / 150.0).map(|t| {
        let (sin, cos) = (t * 2.75 * TAU + 0.5 * TAU).sin_cos();
        (560.0 + cos * (28.0 + 122.0 * t), 1402.0 + sin * (10.0 + 48.0 * t))
    }).collect();
    let mut tube = coil;
    let end = tube[tube.len() - 1];
    tube.extend(lines(&format!("M{} {} C{} {} 700 1440 702 1320", end.0, end.1, end.0 + 60.0, end.1 - 4.0)).remove(0));
    thick(s, &tube, 20.0, BLACK);
    thick(s, &tube, 11.0, WHITE);
    let (x, y) = NOZZLE;
    fill(s, &[vec![(x - 26.0, y + 104.0), (x + 26.0, y + 104.0), (x + 17.0, y + 40.0), (x - 17.0, y + 40.0)]], BLACK);
    fill(s, &[vec![(x - 30.0, y + 42.0), (x + 30.0, y + 42.0), (x + 30.0, y + 26.0), (x - 30.0, y + 26.0)]], BLACK);
    for d in [-20.0, 0.0, 20.0] {
        ball(s, (x + d, y + 14.0 - if d == 0.0 { 6.0 } else { 0.0 }), 4.0, BLACK);
    }
}

// ---- Snakes

const THIN: f32 = 12.0;
const FAT: f32 = 104.0;
/// A pen held as usual presses nearly as hard as can be measured (the median
/// over a family is 3700 of 4095), so the skill is in pressing softly.
/// The thinnest line comes well before the pen leaves the page.
const SOFT: f32 = 1600.0;
const HARD: f32 = 3700.0;

pub fn brush(pressure: i32) -> f32 {
    THIN + (FAT - THIN) * ((pressure as f32 - SOFT) / (HARD - SOFT)).clamp(0.0, 1.0)
}
pub fn press(width: f32) -> i32 {
    (SOFT + (width - THIN) / (FAT - THIN) * (HARD - SOFT)) as i32
}

pub struct Snake {
    pub mid: Vec<P>,
    pub wide: Vec<f32>,
}

impl Snake {
    /// One that has swallowed `n` things.
    pub fn new(y: f32, n: usize, rng: &mut Rng) -> Snake {
        let (a, high, waves) = (rng.between(0.0, TAU), rng.between(25.0, 50.0), rng.between(1.0, 1.7));
        let mid = (0..=120).map(|i| i as f32 / 120.0).map(|t| (150.0 + 1010.0 * t, y + high * ((waves * t * TAU + a).sin() - (waves * TAU + a).sin() * t))).collect();
        let lumps: Vec<(f32, f32)> = (0..n).map(|i| ((i as f32 + rng.between(0.4, 0.6)) / n as f32 * 0.84 + 0.06, rng.between(64.0, 78.0))).collect();
        let wide = (0..=120).map(|i| i as f32 / 120.0).map(|t| {
            let lump = lumps.iter().map(|(c, h)| h * (-((t - c) / (0.20 / n as f32)).powi(2)).exp()).sum::<f32>();
            (16.0 + 10.0 * (t * 8.0).min(1.0) + lump).min(FAT)
        }).collect();
        Snake { mid, wide }
    }
    pub fn nearest(&self, p: P) -> (usize, f32) {
        self.mid.iter().enumerate().map(|(i, q)| (i, dist(p, *q))).fold((0, f32::MAX), |a, b| if b.1 < a.1 { b } else { a })
    }
    /// How much of its length the pen has been along.
    pub fn along(&self, ink: &[&[Sample]]) -> f32 {
        let been = |x: f32| ink.iter().flat_map(|l| l.windows(2)).any(|w| {
            let (a, b) = (w[0].at.0, w[1].at.0);
            (a.min(b) - 12.0..=a.max(b) + 12.0).contains(&x)
        });
        self.mid.iter().filter(|p| been(p.0)).count() as f32 / self.mid.len() as f32
    }
    /// How much of the snake was left empty, and how much ink went beside
    /// it, both as a part of the snake.
    pub fn missed_and_spilt(&self, ink: &[&[Sample]]) -> (f32, f32) {
        const C: f32 = 7.0;
        let (x0, y0, w, h) = (60.0, self.mid[0].1 - 230.0, 183usize, 66usize);
        let mut full = vec![false; w * h];
        for p in ink.iter().flat_map(|l| l.windows(2)) {
            let n = (dist(p[0].at, p[1].at) / 6.0).ceil().max(1.0);
            for i in 0..=n as usize {
                let t = i as f32 / n;
                let (x, y) = (p[0].at.0 + (p[1].at.0 - p[0].at.0) * t - x0, p[0].at.1 + (p[1].at.1 - p[0].at.1) * t - y0);
                let r = (brush(p[0].pressure) + (brush(p[1].pressure) - brush(p[0].pressure)) * t) / 2.0;
                for cy in ((y - r) / C).max(0.0) as usize..(((y + r) / C).max(0.0) as usize + 1).min(h) {
                    for cx in ((x - r) / C).max(0.0) as usize..(((x + r) / C).max(0.0) as usize + 1).min(w) {
                        if dist(((cx as f32 + 0.5) * C, (cy as f32 + 0.5) * C), (x, y)) <= r {
                            full[cy * w + cx] = true;
                        }
                    }
                }
            }
        }
        let (mut all, mut missed, mut spilt) = (0.0, 0.0, 0.0);
        let end = self.mid[self.mid.len() - 1];
        for (i, full) in full.into_iter().enumerate() {
            let p = (x0 + ((i % w) as f32 + 0.5) * C, y0 + ((i / w) as f32 + 0.5) * C);
            let (k, d) = self.nearest(p);
            let inside = d <= self.wide[k] / 2.0;
            all += inside as u32 as f32;
            missed += (inside && !full) as u32 as f32;
            // Under the head nobody sees it.
            spilt += (full && !inside && dist(p, end) > 75.0) as u32 as f32;
        }
        (missed / all, spilt / all)
    }
    fn body<S: Surface>(&self, s: &mut S, more: f32, colour: u16) {
        for (i, w) in self.mid.windows(2).enumerate() {
            for k in 0..2 {
                let t = k as f32 / 2.0;
                let p = (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
                ball(s, p, (self.wide[i] + (self.wide[i + 1] - self.wide[i]) * t) / 2.0 + more, colour);
            }
        }
    }
    pub fn draw<S: Surface>(&self, s: &mut S) {
        self.body(s, 5.0, BLACK);
        self.body(s, 0.0, WHITE);
    }
    /// Its outline over the ink, to see what was spilt.
    pub fn outline<S: Surface>(&self, s: &mut S, colour: u16) {
        for side in [-0.5, 0.5] {
            let l: Vec<P> = (1..self.mid.len() - 1).map(|i| {
                let (a, b) = (self.mid[i - 1], self.mid[i + 1]);
                let d = dist(a, b).max(0.1);
                (self.mid[i].0 - (b.1 - a.1) / d * self.wide[i] * side, self.mid[i].1 + (b.0 - a.0) / d * self.wide[i] * side)
            }).collect();
            for w in l.windows(2) {
                line(s, w[0], w[1], 4, colour, 0);
            }
        }
    }
    pub fn head<S: Surface>(&self, s: &mut S) {
        let p = self.mid[self.mid.len() - 1];
        for l in lines("M0 0 L34 0 M34 0 L50 -11 M34 0 L50 11") {
            thick(s, &l.iter().map(|q| (p.0 + 88.0 + q.0, p.1 + 4.0 + q.1)).collect::<Vec<_>>(), 5.0, BLACK);
        }
        fill(s, &[lines("E 44 0 50 38").remove(0).iter().map(|q| (p.0 + q.0, p.1 + q.1)).collect()], BLACK);
        for dy in [-16.0, 16.0] {
            ball(s, (p.0 + 52.0, p.1 + dy), 11.0, WHITE);
            ball(s, (p.0 + 56.0, p.1 + dy), 5.0, BLACK);
        }
    }
}
