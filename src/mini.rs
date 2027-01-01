//! The mini-games of a party. Each is one page for one player and a few
//! strokes of the pen, and ends in 0 to 100 points. Where a game has several
//! parts they are all on the page at once, as the panel is slow to change.

use crate::art::{ball, fill, lines, picture, spikes, thick, MINE, SHEEP, WOLF};
use crate::bumps::{self, Shape, Track};
use crate::colour::{self, Page};
use crate::critters::{self, brush, draw_puddle, draw_road, Clip, Ground, Maze, Pot, Puddle, Snake, Sprite, HAMSTER, MUNCHER, NOZZLE, TREATS};
use crate::device::{PX_PER_MM, SCREEN_W};
use crate::fb::{grey16, Rect, Surface, BLACK, WHITE};
use crate::game::{disc, dot, line, path, Rng};
use crate::kick::{self, Scene, Shot, FIELD, KICKS};
use crate::players::Hand;
use crate::score::{dist, resample, scale, score, Exercise, Level, Sample, P};
use crate::text::Text;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mini {
    Tightrope,
    Mirror,
    Flash,
    Shapes,
    Race,
    Mines,
    Coaster,
    Slice,
    Stars,
    Snail,
    Twins,
    Lasso,
    Blind,
    Munch,
    Maze,
    Puddles,
    Squash,
    Colour,
    Hose,
    Kick,
}

impl Mini {
    pub const ALL: [Mini; 20] = [
        Mini::Colour, Mini::Kick, Mini::Hose, Mini::Munch, Mini::Maze, Mini::Puddles, Mini::Squash,
        Mini::Race, Mini::Mirror, Mini::Slice, Mini::Mines, Mini::Lasso, Mini::Snail, Mini::Flash,
        Mini::Stars, Mini::Coaster, Mini::Shapes, Mini::Tightrope, Mini::Twins, Mini::Blind,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mini::Tightrope => "Tightrope",
            Mini::Mirror => "Mirror, Mirror",
            Mini::Flash => "Flash!",
            Mini::Shapes => "Shape Up!",
            Mini::Race => "Grand Prix",
            Mini::Mines => "Minefield",
            Mini::Coaster => "Roller Coaster",
            Mini::Slice => "Fair Shares",
            Mini::Stars => "Star Chaser",
            Mini::Snail => "Dizzy Snail",
            Mini::Twins => "Twin Worms",
            Mini::Lasso => "Sheep Lasso",
            Mini::Blind => "Eyes Shut!",
            Mini::Colour => "Colour In!",
            Mini::Munch => "Munch!",
            Mini::Maze => "Hamster Maze",
            Mini::Puddles => "Muddy Puddles",
            Mini::Squash => "Squashy Snakes",
            Mini::Hose => "Thirsty Flowers",
            Mini::Kick => "Free Kick",
        }
    }

    /// What to do, in at most three short lines.
    pub fn rules(self) -> &'static [&'static str] {
        match self {
            Mini::Tightrope => &["Pull three ropes tight!", "One straight line from ring to ring."],
            Mini::Mirror => &["Half the picture is missing.", "Draw its reflection before time runs out!"],
            Mini::Flash => &["A picture shows for a moment...", "and it's gone! Draw it from memory."],
            Mini::Shapes => &["Draw four perfect shapes,", "each in one go."],
            Mini::Race => &["Race to the finish!", "Every time you leave the road", "costs 2 seconds."],
            Mini::Mines => &["Look where the mines are. They vanish!", "Then draw a safe way to the flag."],
            Mini::Coaster => &["Fit the right number of bumps", "on each track, in one go."],
            Mini::Slice => &["One cut each, right across.", "Make two equal halves!"],
            Mini::Stars => &["Join the stars in order: 1, 2, 3...", "The clock starts when you see them!"],
            Mini::Snail => &["Spiral out from the middle.", "More rings, more points! But it ends", "if the line touches itself."],
            Mini::Twins => &["Every worm has a twin,", "exactly as long. But the twins have lost", "their bodies! Draw them back on."],
            Mini::Lasso => &["One loop around all the sheep.", "Leave the wolves outside!"],
            Mini::Blind => &["Draw with your eyes shut!", "Then everyone picks the best one."],
            Mini::Colour => &["Colour in all the grey parts", "with a big fat pen. Be quick,", "but don't go over the lines!"],
            Mini::Munch => &["Eat it all up, every last crumb,", "as fast as you can!"],
            Mini::Maze => &["Ride through the maze to the sunflower.", "Quick! But every wall you bump into", "costs points."],
            Mini::Puddles => &["Run to the finish! To jump over", "a puddle, lift the pen and land", "on the other side. Splat costs 2 seconds."],
            Mini::Kick => &["Five free kicks! Bend the ball", "around the wall, into the goal.", "A quick, smooth kick beats the keeper."],
            Mini::Hose => &["Water the flowers before they go!", "Water only goes straight, so squeeze", "between the cats, not around them!"],
            Mini::Squash => &["Fill the snakes from tail to head.", "Press hard where they are fat,", "and very softly where they are thin."],
        }
    }

    /// Each player gets a page of their own, as it would not be fair to
    /// have watched the one before.
    pub fn secret(self) -> bool {
        matches!(self, Mini::Flash | Mini::Mines)
    }

    /// Whether it would help to have seen someone else's page.
    pub fn own_page(self) -> bool {
        self.secret() || matches!(self, Mini::Hose | Mini::Kick)
    }

    /// Time for the whole turn (ms), for the games with a clock on the page.
    fn limit(self) -> Option<u64> {
        match self {
            Mini::Mirror => Some(45_000),
            Mini::Flash => Some(40_000),
            Mini::Snail => Some(25_000),
            Mini::Blind => Some(25_000),
            Mini::Colour => Some(60_000),
            Mini::Munch => Some(35_000),
            Mini::Hose => Some(30_000),
            Mini::Kick => Some(60_000),
            _ => None,
        }
    }
}

/// Where the games are drawn: between the title and the points.
pub const PAGE: Rect = Rect::new(90, 230, SCREEN_W - 180, 1250);
pub const DONE: Rect = Rect::new(SCREEN_W - 450, 1700, 360, 130);
/// The time left.
pub const CLOCK: Rect = Rect::new(90, 178, SCREEN_W - 180, 22);
const MID: P = (SCREEN_W as f32 / 2.0, 855.0);

/// Halves of pictures: how far from the mirror, and how far down.
const HALVES: [&str; 7] = [
    "M0 32 C10 4 42 -2 48 14 C54 34 26 48 4 50 C32 50 44 66 36 82 C28 96 8 86 0 64 M0 28 C4 14 10 6 18 6",
    "M0 24 C6 2 48 -2 48 32 C48 60 16 78 0 98",
    "M0 2 L22 30 L10 30 L32 56 L14 56 L42 84 L8 84 L8 98 L0 98",
    "M0 10 L30 10 C30 42 24 56 6 62 L6 82 L26 86 L26 96 L0 96 M30 18 C50 14 48 46 25 46",
    "M0 24 L14 26 L38 4 L44 50 C42 82 20 94 0 94 M12 48 L26 42 M0 66 L8 62 M12 72 L36 68",
    "M0 38 L18 38 L18 14 L32 0 L46 14 L46 96 L12 96 L12 76 C12 62 4 58 0 58",
    "M0 2 C16 16 22 40 20 62 L44 84 L44 96 L20 84 L0 84 M0 30 C10 30 10 48 0 48",
];

/// Pictures to remember, 100 by 100.
const SCENES: [&str; 9] = [
    "M20 45 L50 12 L80 45 L80 92 L20 92 Z M42 92 L42 64 L58 64 L58 92",
    "M8 50 C25 18 62 18 75 50 C62 82 25 82 8 50 M75 50 L95 28 L95 72 Z E 28 43 3 3",
    "M12 66 L88 66 L72 88 L28 88 Z M50 66 L50 8 L82 56 L50 56",
    "E 50 70 26 23 E 50 32 17 15 M34 18 L66 18 M41 18 L41 2 L59 2 L59 18",
    "M8 50 C12 8 88 8 92 50 Z M50 50 L50 82 C50 98 32 98 32 82",
    "M50 6 L76 90 L8 38 L92 38 L24 90 Z",
    "M22 28 L70 28 L66 88 L26 88 Z M69 40 C94 36 92 72 67 70",
    "M50 42 L50 96 M50 80 C36 80 30 70 28 62 M50 72 C64 72 70 62 72 54 E 50 24 18 18",
    "M30 8 L30 74 M30 8 L74 20 L74 84 E 20 76 11 9 E 64 86 11 9 M30 24 L74 36",
];

const DARES: [&str; 12] = [
    "a snowman", "a cat", "a house", "a pirate ship", "an elephant", "a bicycle",
    "a monster", "a birthday cake", "a dinosaur", "a cow", "a robot", "a banana on holiday",
];

/// Things to share out.
const FOOD: [&str; 7] = [
    "E 50 50 46 46",
    "M50 6 C62 6 62 24 64 36 C70 50 86 58 84 76 C80 98 20 98 16 76 C14 58 30 50 36 36 C38 24 38 6 50 6 Z",
    "M4 50 C18 20 54 18 70 42 L96 24 L90 50 L96 76 L70 58 C54 82 18 80 4 50 Z",
    "M50 4 C76 4 88 42 86 62 C84 84 68 96 50 96 C32 96 16 84 14 62 C12 42 24 4 50 4 Z",
    "M6 78 L90 14 C98 40 98 60 90 84 Z",
    "M4 50 C4 -2 96 -2 96 50 L66 54 L70 94 L30 94 L34 54 Z",
    "M14 60 C0 56 2 34 20 34 C20 10 54 6 60 26 C78 16 94 32 86 48 C102 54 98 78 82 78 L22 80 C6 80 4 66 14 60 Z",
];

enum Puzzle {
    Ropes(Vec<(P, P)>),
    Mirror { half: usize, given_left: bool },
    Flash(usize),
    Shapes,
    Race { road: Vec<P>, half: f32 },
    Mines { at: Vec<P>, safe: Vec<P> },
    Coaster(Vec<(Track, P, P)>),
    Slice(Vec<Vec<P>>),
    Stars(Vec<P>),
    Snail,
    Twins(Vec<(P, P, P)>),
    Lasso { sheep: Vec<P>, wolves: Vec<P>, loop_: Vec<P> },
    Blind(&'static str),
    Munch { treat: &'static str, crumbs: Vec<u32>, r: f32 },
    Maze(Maze),
    Puddles { road: Vec<P>, half: f32, at: Vec<Puddle>, ground: Ground },
    Squash(Vec<Snake>),
    Colour(Page),
    Hose { pots: Vec<Pot>, stay: u64 },
    Kick(Vec<Scene>),
}

/// What a stroke led to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The ink stays as it is; more to come.
    More,
    /// The stroke is thrown away: show the page without it.
    Again,
    Over,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    pub points: i32,
    /// What happened, and what would bring more points.
    pub note: String,
}

pub struct Turn {
    pub mini: Mini,
    pub level: Level,
    puzzle: Puzzle,
    pub strokes: Vec<Vec<Sample>>,
    /// Which part of the page each stroke belongs to.
    part: Vec<usize>,
    hint: String,
    /// The page is there only to be looked at, for now.
    looking: bool,
    /// When the page was first ready to be drawn on.
    began: Option<u64>,
    pub score: Option<Score>,
    /// What each part came to, to show beside it.
    labels: Vec<(P, String)>,
    /// What moves along with the pen, large and a little smaller.
    rider: [Sprite; 2],
    /// The flowers: how well each was watered, how it is shown now, and the
    /// pictures of a thirsty one, a happy one, and one that is past it.
    wet: Vec<Option<f32>>,
    shown: Vec<Look>,
    flowers: [Sprite; 3],
    /// Which of each pot's cats got wet, and how a cat looks dry and wet.
    splashed: Vec<[bool; 2]>,
    cats: [Sprite; 2],
    /// The free kick on show, and how those taken went.
    kick: usize,
    shots: Vec<Shot>,
    team: kick::Art,
    /// In the demonstration: a line that will not do.
    not_so: Vec<P>,
    /// Where there is ink to be wiped off.
    mess: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Gone,
    Thirsty,
    Happy,
    Late,
}

fn pick(level: Level, v: [f32; 3]) -> f32 {
    v[level as usize]
}

fn points_of(strokes: &[Vec<Sample>]) -> Vec<Vec<P>> {
    strokes.iter().map(|s| s.iter().map(|p| p.at).collect()).collect()
}

fn length(l: &[P]) -> f32 {
    l.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// Points along the lines, about `step` apart.
fn spread(shape: &[Vec<P>], step: f32) -> Vec<P> {
    shape.iter().flat_map(|l| {
        let n = (length(l) / step) as usize;
        if l.len() < 2 || n < 2 { l.clone() } else { resample(l, n + 1) }
    }).collect()
}

/// How far apart two drawings are: the mean distance from each point of
/// one to the nearest of the other, both ways, so that what is missing
/// counts as much as what should not be there.
fn apart(a: &[Vec<P>], b: &[Vec<P>], step: f32) -> f32 {
    let (a, b) = (spread(a, step), spread(b, step));
    if a.is_empty() || b.is_empty() {
        return f32::MAX;
    }
    let way = |from: &[P], to: &[P]| {
        from.iter().map(|p| to.iter().map(|q| (p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).fold(f32::MAX, f32::min).sqrt()).sum::<f32>() / from.len() as f32
    };
    (way(&a, &b) + way(&b, &a)) / 2.0
}

/// Left, top, width and height.
fn bounds(shape: &[Vec<P>]) -> (P, f32, f32) {
    let all = || shape.iter().flatten();
    let (x0, x1) = all().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = all().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    ((x0, y0), (x1 - x0).max(1.0), (y1 - y0).max(1.0))
}

fn placed(shape: &[Vec<P>], c: P, k: f32) -> Vec<Vec<P>> {
    shape.iter().map(|l| l.iter().map(|p| (c.0 + (p.0 - 50.0) * k, c.1 + (p.1 - 50.0) * k)).collect()).collect()
}

/// `shape` moved and sized (not stretched) to sit where `ink` is.
fn over(shape: &[Vec<P>], ink: &[Vec<P>]) -> (Vec<Vec<P>>, f32) {
    let (a, aw, ah) = bounds(shape);
    let (b, bw, bh) = bounds(ink);
    let k = (bw + bh) / (aw + ah);
    let (ca, cb) = ((a.0 + aw / 2.0, a.1 + ah / 2.0), (b.0 + bw / 2.0, b.1 + bh / 2.0));
    (shape.iter().map(|l| l.iter().map(|p| (cb.0 + (p.0 - ca.0) * k, cb.1 + (p.1 - ca.1) * k)).collect()).collect(), (bw + bh) / 2.0)
}

/// Distance from a point to a line of straight pieces.
fn near(p: P, l: &[P]) -> f32 {
    l.windows(2).map(|w| {
        let (d, e) = ((w[1].0 - w[0].0, w[1].1 - w[0].1), (p.0 - w[0].0, p.1 - w[0].1));
        let t = ((d.0 * e.0 + d.1 * e.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6)).clamp(0.0, 1.0);
        (e.0 - d.0 * t).hypot(e.1 - d.1 * t)
    }).fold(f32::MAX, f32::min)
}

pub(crate) fn encloses(l: &[P], p: P) -> bool {
    (0..l.len()).filter(|i| {
        let (a, b) = (l[*i], l[(i + 1) % l.len()]);
        (a.1 <= p.1) != (b.1 <= p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0)
    }).count() % 2 == 1
}

fn smooth(p: &[P]) -> Vec<P> {
    let at = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize];
    let mut out = Vec::new();
    for i in 0..p.len() as isize - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for j in 0..40 {
            let t = j as f32 / 40.0;
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            out.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
        }
    }
    out.push(p[p.len() - 1]);
    let n = (length(&out) / 8.0) as usize;
    resample(&out, n)
}

/// `n` places in the page at least `gap` from each other and that `ok` allows.
fn scatter(rng: &mut Rng, n: usize, gap: f32, margin: f32, ok: impl Fn(P) -> bool) -> Option<Vec<P>> {
    let mut out: Vec<P> = Vec::new();
    for _ in 0..4000 {
        if out.len() == n {
            break;
        }
        let p = (rng.between(PAGE.x as f32 + margin, (PAGE.x + PAGE.w) as f32 - margin), rng.between(PAGE.y as f32 + margin, (PAGE.y + PAGE.h) as f32 - margin));
        if ok(p) && out.iter().all(|q| dist(p, *q) >= gap) {
            out.push(p);
        }
    }
    (out.len() == n).then_some(out)
}

const GRID: f32 = 24.0;
const MINE_R: f32 = 48.0;
const START: P = (MID.0, 1420.0);
const FLAG: P = (MID.0, 300.0);

/// The shortest way past the mines with a little room to spare.
fn safe_way(mines: &[P]) -> Option<Vec<P>> {
    let (w, h) = ((PAGE.w as f32 / GRID) as i32, (PAGE.h as f32 / GRID) as i32 + 1);
    let at = |x: i32, y: i32| (PAGE.x as f32 + (x as f32 + 0.5) * GRID, PAGE.y as f32 + y as f32 * GRID);
    let cell = |p: P| (((p.0 - PAGE.x as f32) / GRID) as i32, ((p.1 - PAGE.y as f32) / GRID).round() as i32);
    let ((sx, sy), (fx, fy)) = (cell(START), cell(FLAG));
    let mut best = vec![f32::MAX; (w * h) as usize];
    let mut from = vec![(0, 0); (w * h) as usize];
    let i = |x: i32, y: i32| (y * w + x) as usize;
    best[i(sx, sy)] = 0.0;
    let mut todo = std::collections::VecDeque::from([(sx, sy)]);
    while let Some((x, y)) = todo.pop_front() {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= w || ny >= h || mines.iter().any(|m| dist(*m, at(nx, ny)) < MINE_R + 30.0) {
                continue;
            }
            let d = best[i(x, y)] + (dx as f32).hypot(dy as f32);
            if d + 0.01 < best[i(nx, ny)] {
                best[i(nx, ny)] = d;
                from[i(nx, ny)] = (x, y);
                todo.push_back((nx, ny));
            }
        }
    }
    if best[i(fx, fy)] == f32::MAX {
        return None;
    }
    let (mut out, mut c) = (vec![FLAG], (fx, fy));
    while c != (sx, sy) {
        c = from[i(c.0, c.1)];
        out.push(at(c.0, c.1));
    }
    out.push(START);
    out.reverse();
    Some(out)
}

/// The corners of one of the four shapes, or its outline, 100 by 100.
const FOUR: [(&str, &str); 4] = [
    ("circle", "E 50 50 50 50"),
    ("square", "M0 0 H100 V100 H0 Z"),
    ("triangle", "M50 0 L100 86.600 L0 86.600 Z"),
    ("star", "M50 0 L80.900 95.100 L0 36.300 L100 36.300 L19.100 95.100 Z"),
];

/// The box each of the four is drawn in.
fn box_of(i: usize) -> Rect {
    Rect::new(90 + 622 * (i as i32 % 2), 215 + 630 * (i as i32 / 2), 602, 610)
}
/// The middle of the room for drawing: under the name, above the verdict.
fn quarter(i: usize) -> P {
    let r = box_of(i);
    ((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32 + 5.0)
}

/// The `n` points of a closed line that enclose the most: its corners, in order.
fn corners(l: &[P], n: usize) -> Vec<P> {
    let p = resample(l, 49);
    let area = |a: P, b: P, c: P| ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs();
    let (mut best, mut out) = (-1.0, Vec::new());
    for i in 0..48 {
        for k in i + 2..48 {
            // The best corner on each side of the line from i to k.
            let far = |r: std::ops::Range<usize>| r.map(|j| (area(p[i], p[j], p[k]), j)).fold((-1.0, 0), |a, b| if b.0 > a.0 { b } else { a });
            let (x, y) = (far(i + 1..k), if n == 4 { far(k + 1..48) } else { (0.0, 0) });
            if y.0 >= 0.0 && x.0 + y.0 > best {
                best = x.0 + y.0;
                out = if n == 4 { vec![p[i], p[x.1], p[k], p[y.1]] } else { vec![p[i], p[x.1], p[k]] };
            }
        }
    }
    out
}

fn turned(shape: &[P], by: f32) -> Vec<P> {
    let (s, c) = by.sin_cos();
    shape.iter().map(|p| (p.0 * c - p.1 * s, p.0 * s + p.1 * c)).collect()
}

/// What is said of a good one.
const FINE: [&str; 4] = ["lovely and round!", "super square!", "sharp as can be!", "what a star!"];

/// How good one of the `FOUR` shapes is: points, the shape it was measured
/// against, and why. Only what makes the shape what it is counts: any
/// triangle is a triangle, and nothing has to stand upright.
fn judge(i: usize, ink: &[P], level: Level) -> (f32, Vec<P>, &'static str) {
    let one = |l: &[P]| vec![l.to_vec()];
    let (_, w, h) = bounds(&one(ink));
    let size = (w + h) / 2.0;
    let loose = pick(level, [1.0, 0.8, 0.62]);
    let off = |shape: &[P]| 100.0 * apart(&one(ink), &one(shape), size / 110.0) / size;
    let worst = |v: &[(f32, &'static str)], good: &'static str| v.iter().copied().fold((85.0, good), |a, b| if b.0 < a.0 { b } else { a }).1;
    let closed = |mut c: Vec<P>| { c.push(c[0]); c };
    match i {
        0 => {
            let p = resample(ink, 120);
            let c = (p.iter().map(|q| q.0).sum::<f32>() / 120.0, p.iter().map(|q| q.1).sum::<f32>() / 120.0);
            let r = p.iter().map(|q| dist(*q, c)).sum::<f32>() / 120.0;
            let shape: Vec<P> = (0..=60).map(|i| (i as f32 / 60.0 * TAU).sin_cos()).map(|(s, k)| (c.0 + r * k, c.1 + r * s)).collect();
            let round = scale(off(&shape), 1.2, 12.0 * loose);
            let gap = scale(100.0 * dist(ink[0], ink[ink.len() - 1]) / size, 9.0, 60.0);
            (0.85 * round + 0.15 * gap, shape, worst(&[(round, if (w / h).ln().abs() > 0.14 { "a bit of an egg" } else { "a bit bumpy" }), (gap, "the ends don't meet")], FINE[0]))
        }
        1 => {
            let c = corners(ink, 4);
            let side = |i: usize| dist(c[i], c[(i + 1) % 4]);
            let (short, long) = (0..4).map(side).fold((f32::MAX, 0.0f32), |a, b| (a.0.min(b), a.1.max(b)));
            let bend = (0..4).map(|i| {
                let (a, b, d) = (c[(i + 3) % 4], c[i], c[(i + 1) % 4]);
                let t = (a.1 - b.1).atan2(a.0 - b.0) - (d.1 - b.1).atan2(d.0 - b.0);
                ((t.to_degrees().rem_euclid(360.0) - 180.0).abs() - 90.0).abs()
            }).fold(0.0, f32::max);
            let straight = scale(off(&closed(c.clone())), 1.2, 8.0 * loose);
            let same = scale(long / short.max(1.0), 1.1, 1.0 + 1.5 * loose);
            let square = scale(bend, 7.0, 45.0 * loose);
            let tall = (side(0) + side(2) - side(1) - side(3)).abs() > 0.15 * (long + short);
            (0.35 * straight + 0.4 * same + 0.25 * square, closed(c), worst(&[
                (straight, "wobbly sides"), (same, if tall { "more of a rectangle" } else { "sides not the same" }), (square, "a bit skew"),
            ], FINE[1]))
        }
        2 => {
            let c = corners(ink, 3);
            let shape = closed(c.clone());
            let straight = scale(off(&shape), 1.2, 8.0 * loose);
            let area = ((c[1].0 - c[0].0) * (c[2].1 - c[0].1) - (c[1].1 - c[0].1) * (c[2].0 - c[0].0)).abs() / 2.0;
            let long = (0..3).map(|i| dist(c[i], c[(i + 1) % 3])).fold(0.0, f32::max);
            // Height over the longest side; an even one has 0.87.
            let fat = scale(-2.0 * area / (long * long), -0.4, -0.08);
            (0.8 * straight + 0.2 * fat, shape, worst(&[(straight, "wobbly sides"), (fat, "very thin")], FINE[2]))
        }
        _ => {
            // Turned whichever way suits it best.
            let star: Vec<P> = lines(FOUR[3].1).remove(0);
            let fitted = (-12..12).map(|k| over(&[turned(&star, k as f32 * 3.0f32.to_radians())], &one(ink)).0.remove(0));
            let (d, shape) = fitted.map(|f| (off(&f), f)).fold((f32::MAX, Vec::new()), |a, b| if b.0 < a.0 { b } else { a });
            let p = scale(d, 2.0, 15.0 * loose);
            (p, shape, if p >= 85.0 { FINE[3] } else if p >= 45.0 { "points not all the same" } else { "five points, all alike" })
        }
    }
}

const SLICES: [(P, f32); 3] = [((380.0, 540.0), 480.0), ((1024.0, 540.0), 480.0), ((MID.0, 1160.0), 560.0)];
const SNAIL_R: f32 = 600.0;

/// The pieces a stroke cuts a shape into, as parts of the whole, biggest first.
fn cut(shape: &[P], stroke: &[P]) -> Vec<f32> {
    const CELL: f32 = 4.0;
    let ((x0, y0), w, h) = bounds(&[shape.to_vec()]);
    let (w, h) = ((w / CELL) as i32 + 1, (h / CELL) as i32 + 1);
    let mut free: Vec<bool> = (0..w * h).map(|i| encloses(shape, (x0 + (i % w) as f32 * CELL, y0 + (i / w) as f32 * CELL))).collect();
    let mut wall = vec![false; free.len()];
    // A cut that stops just short of the edge still counts.
    let mut s = stroke.to_vec();
    let stretch = |a: P, b: P| {
        let d = dist(a, b).max(1.0);
        (a.0 + (a.0 - b.0) / d * 22.0, a.1 + (a.1 - b.1) / d * 22.0)
    };
    let k = s.len().saturating_sub(1).min(12);
    let (a, b) = (stretch(s[0], s[k]), stretch(s[s.len() - 1], s[s.len() - 1 - k]));
    s.insert(0, a);
    s.push(b);
    for p in spread(&[s], 2.0) {
        let (x, y) = (((p.0 - x0) / CELL).round() as i32, ((p.1 - y0) / CELL).round() as i32);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
            if (0..w).contains(&(x + dx)) && (0..h).contains(&(y + dy)) {
                wall[((y + dy) * w + x + dx) as usize] = true;
            }
        }
    }
    for (f, w) in free.iter_mut().zip(&wall) {
        *f &= !w;
    }
    let mut sizes = Vec::new();
    for i in 0..free.len() {
        if !free[i] {
            continue;
        }
        let (mut todo, mut n) = (vec![i as i32], 0);
        free[i] = false;
        while let Some(c) = todo.pop() {
            n += 1;
            let x = c % w;
            for (ok, d) in [(x > 0, c - 1), (x + 1 < w, c + 1), (c >= w, c - w), (c + w < w * h, c + w)] {
                if ok && free[d as usize] {
                    free[d as usize] = false;
                    todo.push(d);
                }
            }
        }
        sizes.push(n as f32);
    }
    let all: f32 = sizes.iter().sum();
    // Crumbs are not pieces.
    let mut sizes: Vec<f32> = sizes.into_iter().map(|n| n / all).filter(|n| *n > 0.01).collect();
    sizes.sort_by(|a, b| b.total_cmp(a));
    sizes
}

/// How many times a stroke goes round before it touches itself or leaves
/// the circle, and where that was.
fn rings(stroke: &[P]) -> (f32, Option<P>) {
    const CELL: f32 = 5.0;
    let n = (length(stroke) / 4.0) as usize;
    if n < 20 {
        return (0.0, None);
    }
    let side = (2.0 * SNAIL_R / CELL) as i32 + 4;
    let mut seen = vec![u32::MAX; (side * side) as usize];
    let (mut turned, mut before) = (0.0f32, None::<f32>);
    for (i, p) in resample(stroke, n).iter().enumerate() {
        let d = (p.0 - MID.0, p.1 - MID.1);
        let r = d.0.hypot(d.1);
        if r > SNAIL_R {
            return (turned.abs() / TAU, Some(*p));
        }
        if r < 24.0 {
            continue;
        }
        let a = d.1.atan2(d.0);
        if let Some(b) = before {
            turned += (a - b + PI).rem_euclid(TAU) - PI;
        }
        before = Some(a);
        let (x, y) = (((d.0 + SNAIL_R) / CELL) as i32 + 1, ((d.1 + SNAIL_R) / CELL) as i32 + 1);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)] {
            let c = seen[((y + dy) * side + x + dx) as usize];
            if c != u32::MAX && i as u32 - c > 12 {
                return (turned.abs() / TAU, Some(*p));
            }
        }
        seen[(y * side + x) as usize] = i as u32;
    }
    (turned.abs() / TAU, None)
}

/// How a drive went: how far along the road it got, when it reached the
/// end, and where it left the road.
fn drive(road: &[P], half: f32, ahead: usize, strokes: &[Vec<Sample>]) -> (usize, Option<u64>, Vec<P>) {
    let (mut at, mut off, mut crashes) = (0usize, false, Vec::new());
    for s in strokes {
        for w in s.windows(2).flat_map(|w| {
            let n = (dist(w[0].at, w[1].at) / 12.0).ceil().max(1.0) as usize;
            (1..=n).map(move |i| {
                let t = i as f32 / n as f32;
                ((w[0].at.0 + (w[1].at.0 - w[0].at.0) * t, w[0].at.1 + (w[1].at.1 - w[0].at.1) * t), w[1].ms)
            })
        }) {
            let (p, ms) = w;
            // Only a little way ahead, so that there are no short cuts.
            let (i, d) = (at.saturating_sub(12)..(at + ahead).min(road.len())).map(|i| (i, dist(road[i], p))).fold((at, f32::MAX), |a, b| if b.1 < a.1 { b } else { a });
            if d > half {
                if !off {
                    crashes.push(p);
                }
                off = true;
                if d > half + 30.0 {
                    continue;
                }
            } else {
                off = false;
            }
            at = at.max(i);
            if at + 4 >= road.len() {
                return (road.len(), Some(ms), crashes);
            }
        }
    }
    (at, None, crashes)
}

/// How many of the stars were joined in order, and when the last was reached.
fn chase(stars: &[P], r: f32, strokes: &[Vec<Sample>]) -> (usize, Option<u64>) {
    let mut next = 0;
    for w in strokes.iter().flat_map(|s| s.windows(2)) {
        while next < stars.len() && near(stars[next], &[w[0].at, w[1].at]) <= r {
            next += 1;
            if next == stars.len() {
                return (next, Some(w[1].ms));
            }
        }
    }
    (next, None)
}

/// The most stars that were reached one after the other in order, if some
/// may be missing in between.
fn joined(stars: &[P], r: f32, strokes: &[Vec<Sample>]) -> usize {
    // The longest row of stars so far that ends with each one.
    let mut best = vec![0usize; stars.len()];
    for w in strokes.iter().flat_map(|s| s.windows(2)) {
        for (i, p) in stars.iter().enumerate() {
            if near(*p, &[w[0].at, w[1].at]) <= r {
                best[i] = best[i].max(1 + best[..i].iter().max().copied().unwrap_or(0));
            }
        }
    }
    best.into_iter().max().unwrap_or(0)
}

/// Whether the page was scribbled over, rather than star joined to star.
fn scribbled(stars: &[P], strokes: &[Vec<Sample>]) -> bool {
    let ink: f32 = strokes.iter().flat_map(|s| s.windows(2)).map(|w| dist(w[0].at, w[1].at)).sum();
    ink > 2.0 * length(stars)
}

impl Turn {
    pub fn new(mini: Mini, level: Level, hand: Hand, rng: &mut Rng) -> Turn {
        let puzzle = match mini {
            Mini::Tightrope => Puzzle::Ropes((0..3).map(|i| {
                let (w, dy) = (rng.between(640.0, 1060.0), rng.between(-130.0, 130.0));
                let x = rng.between(150.0, 1254.0 - w);
                let y = 420.0 + 430.0 * i as f32;
                ((x, y - dy), (x + w, y + dy))
            }).collect()),
            Mini::Mirror => Puzzle::Mirror { half: rng.below(HALVES.len()), given_left: hand == Hand::Right },
            Mini::Flash => Puzzle::Flash(rng.below(SCENES.len())),
            Mini::Shapes => Puzzle::Shapes,
            Mini::Race => {
                let mut p = Vec::new();
                for row in 0..4 {
                    let y = 340.0 + 335.0 * row as f32;
                    let mut xs = [190.0, 460.0, 730.0, 960.0, 1190.0];
                    if row % 2 == 1 {
                        xs.reverse();
                    }
                    for x in xs {
                        p.push((x, y + rng.between(-58.0, 58.0)));
                    }
                }
                Puzzle::Race { road: smooth(&p), half: pick(level, [56.0, 44.0, 32.0]) }
            }
            Mini::Mines => {
                let n = [7, 10, 13][level as usize];
                let (mut at, mut safe) = (Vec::new(), None);
                while safe.is_none() {
                    // Two are always on the straight way.
                    let (a, b) = ((MID.0 + rng.between(-40.0, 40.0), rng.between(560.0, 760.0)), (MID.0 + rng.between(-40.0, 40.0), rng.between(960.0, 1160.0)));
                    let Some(more) = scatter(rng, n - 2, 165.0, 60.0, |p| [START, FLAG].iter().all(|q| dist(p, *q) > 200.0) && dist(p, a) > 165.0 && dist(p, b) > 165.0) else { continue };
                    at = more;
                    at.extend([a, b]);
                    safe = safe_way(&at);
                }
                Puzzle::Mines { at, safe: safe.unwrap_or_default() }
            }
            Mini::Coaster => {
                let (unit, width) = bumps::size(level);
                let more = level as usize;
                let first = if rng.next() < 0.5 { Shape::Hills } else { Shape::Waves };
                let second = if rng.next() < 0.6 { Shape::Loops } else { Shape::Bowls };
                let counts = [3 + rng.below(3) + more, 4 + rng.below(4) + more];
                Puzzle::Coaster([(first, counts[0], 680.0), (second, counts[1], 1260.0)].into_iter().map(|(shape, want, base)| {
                    let t = Track { shape, trace: want, want, unit, tall: false };
                    let (x, y) = ((SCREEN_W as f32 - width) / 2.0, base - t.dots_up());
                    (t, (x, y), (x + width, y))
                }).collect())
            }
            Mini::Slice => {
                let mut food: Vec<usize> = (1..FOOD.len()).collect();
                rng.shuffle(&mut food);
                // The round one is the easiest, and comes first.
                food.insert(0, 0);
                Puzzle::Slice(SLICES.iter().zip(food).map(|((c, size), f)| {
                    let (sin, cos) = rng.between(-0.5, 0.5).sin_cos();
                    let k = size / 100.0;
                    lines(FOOD[f])[0].iter().map(|p| (p.0 - 50.0, p.1 - 50.0)).map(|p| (c.0 + (p.0 * cos - p.1 * sin) * k, c.1 + (p.0 * sin + p.1 * cos) * k)).collect()
                }).collect())
            }
            Mini::Stars => {
                let n = [9, 11, 13][level as usize];
                loop {
                    if let Some(s) = scatter(rng, n, 220.0, 70.0, |_| true) {
                        break Puzzle::Stars(s);
                    }
                }
            }
            Mini::Snail => Puzzle::Snail,
            Mini::Twins => Puzzle::Twins((0..3).map(|i| {
                let y = 430.0 + 420.0 * i as f32;
                // The first lies flat like its twin, so that it is plain what
                // is asked; then one at a slant, and one nearly upright.
                let a = [rng.between(-0.05, 0.05), rng.between(0.5, 0.9), rng.between(1.2, 1.5)][i] * if rng.next() < 0.5 { 1.0 } else { -1.0 };
                let l = if i == 0 { rng.between(230.0, 400.0) } else { rng.between(190.0, 340.0) };
                let half = (a.cos() * l / 2.0, a.sin() * l / 2.0);
                ((340.0 - half.0, y - half.1), (340.0 + half.0, y + half.1), (760.0, y))
            }).collect()),
            Mini::Lasso => loop {
                let (a, b) = (rng.between(0.0, TAU), rng.between(0.0, TAU));
                let r = |t: f32| 395.0 + 95.0 * (2.0 * t + a).sin() + 75.0 * (3.0 * t + b).sin();
                let gap = |p: P| dist(p, MID) - r((p.1 - MID.1).atan2(p.0 - MID.0));
                let wolves = [3, 5, 6][level as usize];
                let (Some(sheep), Some(wolves)) = (scatter(rng, 6, 150.0, 70.0, |p| gap(p) < -85.0), scatter(rng, wolves, 170.0, 70.0, |p| (85.0..260.0).contains(&gap(p)))) else { continue };
                break Puzzle::Lasso { sheep, wolves, loop_: (0..=120).map(|i| i as f32 / 120.0 * TAU).map(|t| (MID.0 + t.cos() * r(t), MID.1 + t.sin() * r(t))).collect() };
            },
            Mini::Blind => Puzzle::Blind(DARES[rng.below(DARES.len())]),
            Mini::Munch => {
                let treat = TREATS[rng.below(TREATS.len())];
                Puzzle::Munch { treat, crumbs: critters::crumbs(treat, MID), r: pick(level, [76.0, 64.0, 52.0]) }
            }
            Mini::Colour => {
                let (r, slack) = colour::PENS[level as usize];
                Puzzle::Colour(Page::new(rng.below(colour::PICTURES.len()), r, slack))
            }
            Mini::Maze => Puzzle::Maze(Maze::new([6, 8, 10][level as usize], rng)),
            Mini::Puddles => {
                let mut p = Vec::new();
                for row in 0..3 {
                    let mut xs = [190.0, 460.0, 730.0, 960.0, 1190.0];
                    if row % 2 == 1 {
                        xs.reverse();
                    }
                    p.extend(xs.map(|x| (x, 420.0 + 430.0 * row as f32 + rng.between(-60.0, 60.0))));
                }
                let (road, half) = (smooth(&p), pick(level, [82.0, 70.0, 58.0]));
                let at = critters::puddles(&road, half, [5, 7, 9][level as usize], rng);
                let ground = Ground::new(|s| {
                    draw_road(s, &road, half);
                    flags(s, road[road.len() - 1], half);
                    disc(s, road[0], 14, BLACK);
                    at.iter().for_each(|p| draw_puddle(s, p));
                });
                Puzzle::Puddles { road, half, at, ground }
            }
            Mini::Hose => {
                let stay = pick(level, [5000.0, 4400.0, 3800.0]) as u64;
                // The garden with the most cats, of a few.
                let gardens: Vec<_> = (0..6).map(|_| {
                    let mut pots = critters::pots([10, 11, 12][level as usize], stay, 30_000, rng);
                    (critters::cats(&mut pots, stay, pick(level, ROOM), rng), pots)
                }).collect();
                let (_, pots) = gardens.into_iter().max_by_key(|g| g.0).unwrap();
                Puzzle::Hose { pots, stay }
            }
            Mini::Kick => Puzzle::Kick((0..KICKS).map(|i| Scene::new(level, i, rng)).collect()),
            Mini::Squash => Puzzle::Squash((0..3).map(|i| Snake::new(430.0 + 420.0 * i as f32, 1 + i.min(1) + level as usize, rng)).collect()),
        };
        let mut t = Turn { mini, level, puzzle, strokes: Vec::new(), part: Vec::new(), hint: String::new(), looking: mini.secret(), began: None, score: None, labels: Vec::new(), rider: Default::default(), wet: Vec::new(), shown: Vec::new(), flowers: Default::default(), splashed: Vec::new(), cats: Default::default(), kick: 0, shots: Vec::new(), team: Default::default(), not_so: Vec::new(), mess: None };
        if let Puzzle::Hose { pots, .. } = &t.puzzle {
            t.splashed = vec![[false; 2]; pots.len()];
            t.cats = critters::CATS.map(|c| Sprite::new(c, 124.0));
            (t.wet, t.shown) = (vec![None; pots.len()], vec![Look::Gone; pots.len()]);
            t.flowers = [&critters::flowers(false)[..], &critters::flowers(true), critters::TOO_LATE].map(|art| Sprite::new(art, 204.0));
        }
        t.ride(if mini == Mini::Maze { HAMSTER } else { MUNCHER });
        t.hint = match &t.puzzle {
            Puzzle::Flash(_) => "Look carefully...".into(),
            Puzzle::Mines { .. } => "Where are the mines? Remember!".into(),
            Puzzle::Blind(what) => format!("Eyes shut! Draw {what}."),
            Puzzle::Race { .. } => "The clock starts when you do. Go!".into(),
            Puzzle::Snail => "Start in the middle. Round and round!".into(),
            _ => String::new(),
        };
        if t.hint.is_empty() {
            t.hint = t.asks().into();
        }
        t
    }

    /// What is to be done, in one line.
    fn asks(&self) -> &'static str {
        match self.mini {
            Mini::Tightrope => "Three straight lines, each in one go.",
            Mini::Mirror => "Draw the other half!",
            Mini::Flash => "Draw what you saw! Any size, anywhere.",
            Mini::Shapes => "Four shapes, each in one go. Nice and big!",
            Mini::Race => "Stay on the road!",
            Mini::Mines => "Draw a safe way to the flag!",
            Mini::Coaster => "Fill both tracks, each in one go.",
            Mini::Slice => "One cut each: two equal halves!",
            Mini::Stars => "1, 2, 3... Quick, join them in order!",
            Mini::Snail => "Round and round!",
            Mini::Twins => "Draw each twin's body: just as long as the first!",
            Mini::Lasso => "One loop around all the sheep. No wolves!",
            Mini::Blind => "Keep them shut!",
            Mini::Colour => "Fill in all the grey, and mind the lines!",
            Mini::Munch => "Munch munch munch! Lift the pen when it's gone.",
            Mini::Maze => "To the sunflower! Mind the walls.",
            Mini::Puddles => "Lift the pen to jump over the puddles!",
            Mini::Kick => "Bend it around the wall!",
            Mini::Hose => "Straight, and between the cats!",
            Mini::Squash => "Hard where it's fat, softly where it's thin!",
        }
    }

    pub fn over(&self) -> bool {
        self.score.is_some()
    }

    pub fn drawing(&self) -> bool {
        !self.looking && !self.over()
    }

    /// How long the page stays before it goes blank.
    pub fn look_ms(&self) -> Option<u64> {
        self.looking.then(|| pick(self.level, if self.mini == Mini::Mines { [6000.0, 4500.0, 3500.0] } else { [4000.0, 3000.0, 2000.0] }) as u64)
    }

    pub fn hide(&mut self) {
        self.looking = false;
        self.hint = self.asks().into();
    }

    /// The page is on view: the clock starts, if it has not.
    pub fn shown(&mut self, now: u64) {
        if self.drawing() {
            self.began.get_or_insert(now);
        }
    }

    /// Time left, in the games that have a clock.
    pub fn left(&self, now: u64) -> Option<u64> {
        let limit = self.mini.limit().filter(|_| self.drawing())?;
        Some((self.began? + limit).saturating_sub(now))
    }

    /// The same as a part of the whole.
    pub fn part_left(&self, now: u64) -> Option<f32> {
        Some(self.left(now)? as f32 / self.mini.limit()? as f32)
    }

    /// Whether the player says when it is finished.
    /// Whether anything has been drawn.
    pub fn begun(&self) -> bool {
        !self.strokes.is_empty()
    }

    pub fn has_done(&self) -> bool {
        self.drawing() && matches!(self.mini, Mini::Mirror | Mini::Flash | Mini::Race | Mini::Stars | Mini::Munch | Mini::Maze | Mini::Puddles | Mini::Squash | Mini::Colour)
    }

    pub fn stroke(&mut self, stroke: Vec<Sample>) -> Step {
        if !self.drawing() || stroke.is_empty() {
            return Step::More;
        }
        if self.mini == Mini::Hose {
            return self.water(stroke);
        }
        if self.mini == Mini::Kick {
            return self.shoot(stroke);
        }
        let pts: Vec<P> = stroke.iter().map(|s| s.at).collect();
        let long = length(&pts);
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        let several = matches!(self.mini, Mini::Mirror | Mini::Flash | Mini::Blind | Mini::Race | Mini::Stars | Mini::Munch | Mini::Maze | Mini::Puddles | Mini::Squash | Mini::Colour);
        if long < 25.0 && !several {
            return Step::Again; // a touch, not a stroke
        }
        // The part of the page it was meant for, if there are parts left.
        let nearest = |at: &dyn Fn(usize) -> f32, n: usize| (0..n).fold((0, f32::MAX), |best, i| if at(i) < best.1 { (i, at(i)) } else { best }).0;
        let mid = { let (c, w, h) = bounds(std::slice::from_ref(&pts)); (c.0 + w / 2.0, c.1 + h / 2.0) };
        let (part, parts) = match &self.puzzle {
            Puzzle::Ropes(r) => {
                let i = nearest(&|i| (dist(a, r[i].0) + dist(b, r[i].1)).min(dist(a, r[i].1) + dist(b, r[i].0)), 3);
                if dist(a, b) < 0.4 * dist(r[i].0, r[i].1) {
                    self.hint = "All the way to the other ring, in one go!".into();
                    return Step::Again;
                }
                (i, 3)
            }
            Puzzle::Shapes => {
                if long < 250.0 {
                    self.hint = "Bigger, and in one go!".into();
                    return Step::Again;
                }
                let i = nearest(&|i| dist(mid, quarter(i)), 4);
                let (_, w, h) = bounds(std::slice::from_ref(&pts));
                if dist(a, b) > 0.3 * (w + h) {
                    self.hint = format!("Keep the pen down for the whole {}!", FOUR[i].0);
                    return Step::Again;
                }
                (i, 4)
            }
            Puzzle::Coaster(t) => {
                let i = nearest(&|i| (mid.1 - (t[i].0.unit * -0.5 + if i == 0 { 680.0 } else { 1260.0 })).abs(), 2);
                if (a.0 - b.0).abs() < 0.4 * (t[i].2 .0 - t[i].1 .0) {
                    self.hint = "All the way to the other ring, in one go!".into();
                    return Step::Again;
                }
                (i, 2)
            }
            Puzzle::Slice(shapes) => {
                let i = nearest(&|i| dist(mid, SLICES[i].0), 3);
                if cut(&shapes[i], &pts).len() < 2 {
                    self.hint = "Cut right across, from edge to edge!".into();
                    return Step::Again;
                }
                (i, 3)
            }
            Puzzle::Twins(t) => (nearest(&|i| dist(a, t[i].2).min(dist(b, t[i].2)), 3), 3),
            Puzzle::Mines { .. } => {
                if dist(a, START) > 130.0 || dist(b, FLAG) > 130.0 {
                    self.hint = "From the start to the flag, in one go!".into();
                    return Step::Again;
                }
                (0, 1)
            }
            Puzzle::Snail => {
                if rings(&pts).0 < 1.0 {
                    self.hint = "Start in the middle. Round and round!".into();
                    return Step::Again;
                }
                (0, 1)
            }
            Puzzle::Lasso { .. } => {
                if long < 400.0 {
                    self.hint = "One big loop around the sheep!".into();
                    return Step::Again;
                }
                (0, 1)
            }
            Puzzle::Squash(snakes) => {
                // Going softly, the pen easily comes off the page: then
                // they go on with the same snake.
                let i = nearest(&|i| snakes[i].nearest(mid).1, 3);
                if self.filled(i) {
                    self.hint = "That one is full! Any hungry ones?".into();
                    return Step::Again;
                }
                (i, usize::MAX)
            }
            Puzzle::Maze(m) => {
                if dist(a, self.rest()) > 0.9 * m.cell {
                    self.hint = "Start from the hamster!".into();
                    return Step::Again;
                }
                (0, usize::MAX)
            }
            Puzzle::Puddles { .. } => {
                let far = dist(a, self.rest());
                if far > if self.strokes.is_empty() { 130.0 } else { 330.0 } {
                    self.hint = if self.strokes.is_empty() { "Start at the start!" } else { "Too far! Jump just over the puddle." }.into();
                    return Step::Again;
                }
                (0, usize::MAX)
            }
            _ => (0, usize::MAX),
        };
        if parts != usize::MAX && self.part.contains(&part) {
            self.hint = "That one is done: no second goes!".into();
            return Step::Again;
        }
        self.hint = self.asks().into();
        self.strokes.push(stroke);
        self.part.push(part);
        let over = match &self.puzzle {
            Puzzle::Race { road, half } => drive(road, *half, 25, &self.strokes).1.is_some(),
            Puzzle::Stars(s) => chase(s, self.star_reach(), &self.strokes).1.is_some(),
            Puzzle::Munch { crumbs, r, .. } => critters::eaten(crumbs, *r, &self.strokes).1.is_some(),
            Puzzle::Colour(page) => {
                let d = page.done(&self.strokes);
                let left = d.parts.iter().filter(|p| **p < colour::FULL).count();
                if left == 0 {
                    self.hint = "All done? Fill any gaps, or press Done!".into();
                } else if left < d.parts.len() {
                    self.hint = format!("Lovely! {left} more to go.");
                }
                // Nothing anyone would notice is left.
                left == 0 && d.all >= 0.985
            }
            Puzzle::Maze(m) => m.ride(&self.strokes).0.is_some(),
            Puzzle::Puddles { road, half, .. } => drive(road, *half, JUMP, &self.strokes).1.is_some(),
            Puzzle::Squash(_) => {
                if !self.filled(part) {
                    self.hint = "Keep going, all the way to the head!".into();
                }
                (0..3).all(|i| self.filled(i))
            }
            _ => self.part.len() == parts,
        };
        if let Puzzle::Stars(s) = &self.puzzle {
            let (n, _) = chase(s, self.star_reach(), &self.strokes);
            if n < s.len() {
                let missed = joined(s, self.star_reach(), &self.strokes) > n;
                self.hint = if missed { format!("Oops, you missed number {}! Carry on from there.", n + 1) } else { format!("Keep going! Number {} is next.", n + 1) };
            }
        }
        if over {
            self.finish();
            Step::Over
        } else {
            Step::More
        }
    }

    /// A line that may bring water to a flower.
    fn water(&mut self, stroke: Vec<Sample>) -> Step {
        let Puzzle::Hose { pots, stay } = &self.puzzle else { return Step::More };
        let pts: Vec<P> = stroke.iter().map(|s| s.at).collect();
        let (mut a, mut b) = (pts[0], pts[pts.len() - 1]);
        if dist(b, NOZZLE) < dist(a, NOZZLE) {
            (a, b) = (b, a);
        }
        let began = self.began.unwrap_or(0);
        let (from, to) = (stroke[0].ms.saturating_sub(began), stroke[stroke.len() - 1].ms.saturating_sub(began));
        // One that goes while the line is on its way still gets the water.
        let up: Vec<(usize, &Pot)> = pots.iter().enumerate().filter(|(i, p)| self.wet[*i].is_none() && p.from <= to && from < p.from + stay).collect();
        let pot = up.iter().map(|(i, p)| (*i, p))
            .map(|(i, p)| (i, dist(p.at, b))).filter(|p| p.1 < 150.0).min_by(|a, b| a.1.total_cmp(&b.1));
        let long = dist(a, b).max(1.0);
        let bow = pts.iter().map(|p| near(*p, &[a, b])).fold(0.0, f32::max) / long;
        let most = pick(self.level, [0.12, 0.10, 0.08]);
        let cat = up.iter().flat_map(|(i, p)| p.cats.iter().enumerate().map(|(k, c)| (*i, k, *c))).find(|c| near(c.2, &pts) < critters::CAT);
        self.hint = match pot {
            _ if dist(a, NOZZLE) > 150.0 => "Start at the hose!",
            _ if cat.is_some() => "MIAOW! Cats hate water!",
            None => match pots.iter().enumerate().filter(|(_, p)| p.from <= to).find(|(_, p)| dist(p.at, b) < 150.0) {
                Some((i, _)) if self.wet[i].is_some() => "Those are happy already!",
                Some(_) => "Too late for those!",
                None => "No flowers there!",
            },
            // Once around is no wobble.
            Some((i, _)) if bow > most && pots[i].cats.len() == 1 => "Not around the cat! Straight past it!",
            Some((i, _)) if bow > most && !pots[i].cats.is_empty() => "Not around the cats! Straight between them!",
            Some(_) if bow > most || length(&pts) > 1.25 * long => "Too wobbly! The water wants it straight.",
            Some((i, _)) => {
                self.wet[i] = Some(0.6 + 0.004 * scale(bow, 0.012, most));
                ["Splash! Happy flowers.", "Lovely! They were so thirsty.", "Glug glug glug!"][i % 3]
            }
        }.into();
        let r = { let (c, w, h) = bounds(std::slice::from_ref(&pts)); Rect::new(c.0 as i32 - 8, c.1 as i32 - 8, w as i32 + 16, h as i32 + 16) };
        self.mess = Some(self.mess.map_or(r, |m| m.with(r)));
        if let Some((i, k, _)) = cat.filter(|_| dist(a, NOZZLE) <= 150.0) {
            self.splashed[i][k] = true;
            self.mess = self.mess.map(|m| m.with(pots[i].room()));
        }
        self.strokes.push(stroke);
        self.part.push(0);
        if self.wet.iter().all(Option::is_some) {
            self.finish();
            return Step::Over;
        }
        Step::More
    }

    fn shoot(&mut self, stroke: Vec<Sample>) -> Step {
        if let Some(next) = self.whistle() {
            if stroke[0].ms < next {
                return Step::More; // the last one is still in the net
            }
            self.kick += 1;
        }
        let Puzzle::Kick(scenes) = &self.puzzle else { return Step::More };
        let scene = &scenes[self.kick];
        if dist(stroke[0].at, scene.ball) > 130.0 {
            self.hint = "Start at the ball!".into();
            return Step::Again;
        }
        let Some(shot) = scene.kick(&stroke) else {
            self.hint = "All the way into the goal!".into();
            return Step::Again;
        };
        self.hint = shot.said().into();
        self.shots.push(shot);
        self.strokes.push(stroke);
        self.part.push(self.kick);
        if self.shots.len() == KICKS {
            self.finish();
            return Step::Over;
        }
        Step::More
    }

    /// When the next free kick is set up, if one has just been taken.
    fn whistle(&self) -> Option<u64> {
        let last = self.strokes.last()?.last()?;
        (self.mini == Mini::Kick && self.shots.len() > self.kick && self.drawing()).then_some(last.ms + 1300)
    }

    /// What a stroke changes besides its own ink.
    pub fn moved(&self) -> Option<Rect> {
        self.whistle().map(|_| FIELD)
    }

    /// When the page changes by itself: how long from now.
    pub fn next_change(&self, now: u64) -> Option<u64> {
        if let Some(next) = self.whistle() {
            return Some(next.saturating_sub(now));
        }
        let Puzzle::Hose { pots, stay, .. } = &self.puzzle else { return None };
        if self.mess.is_some() {
            return Some(220); // time to see the line
        }
        let t = now.saturating_sub(self.began?);
        pots.iter().flat_map(|p| [p.from, p.from + stay]).filter(|e| *e > t).min().map(|e| e - t)
    }

    /// Lets flowers come and go, and wipes off ink that has done its work.
    /// While the pen is `busy`, nothing is taken away. Returns what to
    /// refresh, and whether there is something new to say.
    pub fn change<S: Surface>(&mut self, s: &mut S, now: u64, busy: bool) -> Option<(Rect, bool)> {
        if let Some(next) = self.whistle() {
            if busy || now < next {
                return None;
            }
            self.kick += 1;
            self.hint = self.asks().into();
            s.fill(FIELD, WHITE);
            self.ground(s, FIELD);
            self.rider(s, self.rest());
            kick::tally(s, &self.team, &self.shots);
            return Some((FIELD, true));
        }
        let (Puzzle::Hose { pots, stay, .. }, Some(began)) = (&self.puzzle, self.began) else { return None };
        let t = now.saturating_sub(began);
        let mut dirty = self.mess.filter(|_| !busy);
        for (i, p) in pots.iter().enumerate() {
            let look = if self.wet[i].is_some() { Look::Happy } else if t < p.from { Look::Gone } else if t < p.from + stay { Look::Thirsty } else { Look::Late };
            if look == self.shown[i] || busy && self.shown[i] != Look::Gone {
                continue;
            }
            self.shown[i] = look;
            if busy {
                self.flower(s, i);
            }
            let mut room = p.room();
            if self.guided() == Some(i) {
                room = room.with(Rect::new(NOZZLE.0 as i32 - 8, NOZZLE.1 as i32 - 8, 16, 16));
            }
            dirty = Some(dirty.map_or(room, |d| d.with(room)));
        }
        let wiped = !busy && self.mess.take().is_some();
        let r = dirty?;
        let r = { let (x, y) = (r.x.max(PAGE.x - 80), r.y.max(PAGE.y)); Rect::new(x, y, (r.x + r.w).min(SCREEN_W - 10) - x, (r.y + r.h).min(PAGE.y + PAGE.h) - y) };
        if r.w <= 0 || r.h <= 0 {
            return wiped.then_some((PAGE, true));
        }
        if !busy {
            let mut c = Clip(s, r);
            c.fill(r, WHITE);
            self.garden(&mut c);
        }
        Some((r, wiped))
    }

    fn flower<S: Surface>(&self, s: &mut S, i: usize) {
        let Puzzle::Hose { pots, .. } = &self.puzzle else { return };
        match self.shown[i] {
            Look::Gone => {}
            Look::Late => self.flowers[2].draw(s, pots[i].at),
            Look::Thirsty => {
                if self.guided() == Some(i) && !self.over() {
                    path(s, &self.ideal()[i], 9, BLACK, true);
                }
                self.flowers[0].draw(s, pots[i].at);
                // At the end, when all pots are there, the cats have gone.
                for (c, wet) in pots[i].cats.iter().zip(self.splashed[i]).filter(|_| !self.over()) {
                    self.cats[wet as usize].draw(s, *c);
                }
            }
            Look::Happy => self.flowers[1].draw(s, pots[i].at),
        }
    }

    /// The first pot behind two cats has its way marked, to show what to do.
    fn guided(&self) -> Option<usize> {
        let Puzzle::Hose { pots, .. } = &self.puzzle else { return None };
        pots.iter().position(|p| p.cats.len() == 2)
    }

    fn garden<S: Surface>(&self, s: &mut S) {
        critters::draw_hose(s);
        (0..self.shown.len()).for_each(|i| self.flower(s, i));
    }

    /// In a game where things happen by the clock: when a perfect player
    /// would begin the stroke `i` of the `ideal`.
    pub fn cue(&self, i: usize) -> Option<u64> {
        if self.mini == Mini::Kick {
            return self.whistle().map(|w| w + 200);
        }
        let Puzzle::Hose { pots, .. } = &self.puzzle else { return None };
        Some(self.began? + pots.get(i)?.from + 300)
    }

    /// All the strokes meant for a part of the page.
    fn inks(&self, part: usize) -> Vec<&[Sample]> {
        self.strokes.iter().zip(&self.part).filter(|(_, p)| **p == part).map(|(l, _)| &l[..]).collect()
    }

    /// Whether the pen has been along a snake, give or take a bit.
    fn filled(&self, i: usize) -> bool {
        matches!(&self.puzzle, Puzzle::Squash(snakes) if snakes[i].along(&self.inks(i)) >= 0.88)
    }

    fn star_r(&self) -> f32 {
        pick(self.level, [62.0, 50.0, 40.0])
    }

    /// How near to a star's middle counts: a little beyond its tips, as many
    /// a good line only just went by.
    fn star_reach(&self) -> f32 {
        pick(self.level, [80.0, 66.0, 54.0])
    }

    /// The picture as it should be.
    fn target(&self) -> Vec<Vec<P>> {
        match &self.puzzle {
            Puzzle::Mirror { half, given_left } => half_at(*half, if *given_left { 1.0 } else { -1.0 }),
            Puzzle::Flash(i) => placed(&lines(SCENES[*i]), MID, 10.5),
            _ => Vec::new(),
        }
    }

    /// The turn is over, by finishing or by running out of time.
    pub fn finish(&mut self) {
        self.looking = false;
        let ink = points_of(&self.strokes);
        let in_part = |i: usize| self.part.iter().position(|p| *p == i).map(|j| (&self.strokes[j], &ink[j]));
        let mut labels = Vec::new();
        let seconds = |ms: u64| format!("{:.1} seconds", ms as f32 / 1000.0);
        let (points, note): (f32, String) = match &self.puzzle {
            Puzzle::Ropes(r) => {
                let (mut sum, mut worst) = (0.0, (f32::MAX, String::new()));
                for (i, (a, b)) in r.iter().enumerate() {
                    let got = in_part(i).and_then(|(s, _)| score(s, *a, *b, Exercise::Dots, self.level));
                    let p = got.as_ref().map_or(0.0, |g| 0.55 * g.straight + 0.45 * g.aim);
                    sum += p / 3.0;
                    labels.push(((MID.0, a.1.max(b.1) + 120.0), format!("{p:.0}")));
                    if p < worst.0 {
                        worst = (p, got.map_or("One rope is missing.".into(), |g| g.note));
                    }
                }
                (sum, if sum >= 92.0 { "All three good and tight!".into() } else { worst.1 })
            }
            Puzzle::Mirror { .. } => {
                let d = apart(&ink, &self.target(), 9.0) / PX_PER_MM;
                let p = scale(d, pick(self.level, [1.2, 0.9, 0.7]), pick(self.level, [16.0, 12.5, 10.0]));
                (p, if ink.is_empty() { "Nothing in the mirror!".into() } else { format!("On average {d:.0} mm from a perfect reflection.") })
            }
            Puzzle::Flash(_) => {
                if ink.is_empty() {
                    (0.0, "It was gone too soon!".into())
                } else {
                    let (shape, size) = over(&self.target(), &ink);
                    let d = 100.0 * apart(&ink, &shape, size / 100.0) / size;
                    let p = scale(d, pick(self.level, [2.5, 2.0, 1.6]), pick(self.level, [15.0, 12.5, 10.0]));
                    (p, if p >= 75.0 { "What a memory! The real one is in grey." } else { "The real one is in grey." }.into())
                }
            }
            Puzzle::Shapes => {
                let (mut sum, mut best) = (0.0, (-1.0, ""));
                for (i, (name, _)) in FOUR.iter().enumerate() {
                    let Some((_, l)) = in_part(i) else { continue };
                    let (p, _, why) = judge(i, l, self.level);
                    // No fault-finding with a good one.
                    let why = if p >= 85.0 { FINE[i] } else { why };
                    sum += p / 4.0;
                    if p > best.0 {
                        best = (p, name);
                    }
                    let r = box_of(i);
                    labels.push(((quarter(i).0, (r.y + r.h - 22) as f32), format!("{p:.0}: {why}")));
                }
                (sum, if best.0 > 0.0 { format!("Your {} was the best of them.", best.1) } else { "Each one in a single go!".into() })
            }
            Puzzle::Race { road, half } => {
                let (at, end, crashes) = drive(road, *half, 25, &self.strokes);
                labels.extend(crashes.iter().map(|p| (*p, String::new())));
                match (end, self.strokes.first()) {
                    (Some(end), Some(first)) => {
                        let ms = end - first[0].ms;
                        let total = ms as f32 / 1000.0 + 2.0 * crashes.len() as f32;
                        let p = scale(total, pick(self.level, [11.0, 9.0, 8.0]), pick(self.level, [60.0, 48.0, 40.0])).max(10.0);
                        (p, match crashes.len() {
                            0 => format!("{}, and never off the road!", seconds(ms)),
                            1 => format!("{} + 1 crash = {total:.1}", seconds(ms)),
                            n => format!("{} + {n} crashes = {total:.1}", seconds(ms)),
                        })
                    }
                    _ => (at as f32 / road.len() as f32 * 30.0, "You did not reach the finish.".into()),
                }
            }
            Puzzle::Mines { at, safe } => {
                let hits: Vec<P> = ink.first().map_or(Vec::new(), |l| at.iter().copied().filter(|m| near(*m, l) <= MINE_R).collect());
                labels.extend(hits.iter().map(|p| (*p, "BOOM!".to_string())));
                let detour = ink.first().map_or(9.0, |l| length(l) / length(safe));
                let p = if ink.is_empty() { 0.0 } else { (75.0 - 28.0 * hits.len() as f32).max(5.0) + 0.25 * scale(detour, 1.0, 1.8) };
                (p, match hits.len() {
                    0 if detour > 1.4 => "Safe! A shorter way brings more points.".into(),
                    0 => "Safe and sound!".into(),
                    1 => "BOOM! One mine.".into(),
                    n => format!("BOOM! {n} mines."),
                })
            }
            Puzzle::Coaster(tracks) => {
                let (mut sum, mut worst) = (0.0, (f32::MAX, String::new()));
                for (i, (t, a, b)) in tracks.iter().enumerate() {
                    let got = in_part(i).and_then(|(s, _)| bumps::score(s, *a, *b, t, self.level));
                    let p = got.as_ref().map_or(0.0, |g| (0.7 * g.straight + 0.3 * g.aim).max(5.0));
                    sum += p / 2.0;
                    labels.push(((MID.0, if i == 0 { 780.0 } else { 1360.0 }), format!("{p:.0}")));
                    if p < worst.0 {
                        worst = (p, got.map_or("One track is empty.".into(), |g| g.note));
                    }
                }
                (sum, worst.1)
            }
            Puzzle::Slice(shapes) => {
                let (mut sum, mut best) = (0.0, 0.0f32);
                for (i, shape) in shapes.iter().enumerate() {
                    let big = in_part(i).map_or(1.0, |(_, l)| cut(shape, l).first().copied().unwrap_or(1.0)) * 100.0;
                    // More than two pieces are shared as fairly as can be.
                    let p = scale((big - 50.0).abs(), 0.7, pick(self.level, [20.0, 15.0, 11.0]));
                    sum += p / 3.0;
                    best = best.max(100.0 - big.max(100.0 - big));
                    labels.push(((SLICES[i].0 .0, SLICES[i].0 .1 + SLICES[i].1 / 2.0 + 55.0), format!("{:.0} : {:.0}", big, 100.0 - big)));
                }
                (sum, if best >= 49.0 { "One of those is as fair as it gets!" } else { "Would you take the smaller half?" }.into())
            }
            Puzzle::Stars(stars) => {
                let (n, end) = chase(stars, self.star_reach(), &self.strokes);
                let (all, messy) = (stars.len() as f32, scribbled(stars, &self.strokes));
                match (end, self.began) {
                    (Some(end), began) => {
                        let ms = end.saturating_sub(began.unwrap_or(end));
                        let quick = scale(ms as f32 / 1000.0 / all, pick(self.level, [0.9, 0.75, 0.6]), pick(self.level, [5.0, 3.8, 3.0]));
                        // To have them all is worth a good deal, however long it took.
                        (if messy { (0.5 * quick).max(10.0) } else { 60.0 + 0.4 * quick }, format!("All {} stars in {}!", stars.len(), seconds(ms)))
                    }
                    _ if messy => (30.0 * n as f32 / all, format!("You got {n} of {} in order.", stars.len())),
                    _ => {
                        let n = joined(stars, self.star_reach(), &self.strokes);
                        (60.0 * n as f32 / all, if n + 2 >= stars.len() { format!("{n} of {} stars. So close!", stars.len()) } else { format!("You caught {n} of {} stars!", stars.len()) })
                    }
                }
            }
            Puzzle::Snail => {
                let (n, hit) = ink.first().map_or((0.0, None), |l| rings(l));
                labels.extend(hit.map(|p| (p, String::new())));
                let p = (100.0 * (n / pick(self.level, [9.0, 13.0, 17.0])).powf(0.75)).min(100.0);
                (p, if hit.is_some() { format!("{n:.1} rings, then... bump!") } else { format!("{n:.1} rings without a bump!") })
            }
            Puzzle::Twins(t) => {
                let (mut sum, mut worst) = (0.0, 0.0f32);
                for (i, (a, b, _)) in t.iter().enumerate() {
                    let want = dist(*a, *b);
                    let off = in_part(i).map_or(100.0, |(_, l)| 100.0 * (dist(t[i].2, tail(l, t[i].2)) - want) / want);
                    sum += scale(off.abs(), 2.0, pick(self.level, [42.0, 32.0, 24.0])) / 3.0;
                    let way = if off > 0.0 { "long" } else { "short" };
                    let said = match off.abs() {
                        d if d < 2.5 => "Perfect twins!".to_string(),
                        d if d < 10.0 => format!("Just a bit too {way}"),
                        d if d < 30.0 => format!("Too {way}"),
                        _ => format!("Way too {way}!"),
                    };
                    worst = worst.max(off.abs());
                    labels.push(((1010.0, t[i].2 .1 + 110.0), if in_part(i).is_none() { "Still no body!".into() } else { said }));
                }
                (sum, if worst < 8.0 { "Hard to tell which twin is which!".into() } else { "The grey mark is where the tail should end.".into() })
            }
            Puzzle::Lasso { sheep, wolves, .. } => match ink.first() {
                None => (0.0, "The rope never left your hand!".into()),
                Some(l) => {
                    let (s, w) = (sheep.iter().filter(|p| encloses(l, **p)).count(), wolves.iter().filter(|p| encloses(l, **p)).count());
                    let secs = (self.strokes[0][l.len() - 1].ms - self.strokes[0][0].ms) as f32 / 1000.0;
                    let all = s == sheep.len() && w == 0;
                    let quick = if all { 0.3 * scale(secs, pick(self.level, [3.5, 3.0, 2.5]), pick(self.level, [16.0, 13.0, 10.0])) } else { 0.0 };
                    let p = (70.0 * s as f32 / sheep.len() as f32 - 20.0 * w as f32).max(5.0) + quick;
                    (p, if all {
                        format!("Every sheep is safe, in {secs:.1} seconds!")
                    } else if w > 0 {
                        format!("{s} sheep and {w} {} in there. Uh-oh!", if w == 1 { "wolf" } else { "wolves" })
                    } else {
                        format!("{s} of {} sheep. Come back, the rest of you!", sheep.len())
                    })
                }
            },
            Puzzle::Munch { crumbs, r, .. } => {
                let (part, end) = critters::eaten(crumbs, *r, &self.strokes);
                match (end, self.strokes.first()) {
                    (Some(end), Some(first)) => {
                        let ms = end - first[0].ms;
                        let quick = scale(ms as f32 / 1000.0, pick(self.level, [6.0, 7.5, 9.5]), 32.0);
                        (55.0 + 0.45 * quick, format!("All gone in {}! Burp.", seconds(ms)))
                    }
                    _ => (55.0 * part, if part > 0.9 { "Nearly! Just a few crumbs left.".into() } else { format!("You ate {:.0}%. Full already?", part * 100.0) }),
                }
            }
            Puzzle::Colour(page) => {
                let d = page.done(&self.strokes);
                let ms = self.strokes.last().and_then(|s| s.last()).map_or(0, |p| p.ms - self.strokes[0][0].ms);
                let full = scale(d.all, 0.975, 0.0) / 100.0;
                let neat = scale(d.spilt, 0.005, pick(self.level, [0.30, 0.24, 0.18])) / 100.0;
                // By how much grey there was: some pictures have more.
                let quick = scale(ms as f32 / 1000.0 / page.much(), pick(self.level, [0.22, 0.24, 0.26]), 1.1) / 100.0;
                // To be quick is worth nothing without being neat.
                let p = full.powi(2) * (30.0 + 45.0 * neat + 25.0 * neat * quick);
                (p, if d.all < 0.9 {
                    format!("{:.0}% coloured in. There was more grey!", 100.0 * d.all)
                } else if d.spilt < 0.01 && d.all > 0.97 {
                    format!("So neat! All done in {}.", seconds(ms))
                } else {
                    format!("{:.0}% coloured in, and {:.0}% over the lines.", 100.0 * d.all, (100.0 * d.spilt).ceil())
                })
            }
            Puzzle::Maze(m) => {
                let (end, bumps) = m.ride(&self.strokes);
                labels.extend(bumps.iter().map(|p| (*p, String::new())));
                match (end, self.strokes.first()) {
                    (Some(end), Some(first)) => {
                        let ms = end - first[0].ms;
                        let quick = scale(ms as f32 / 1000.0, pick(self.level, [5.0, 8.0, 11.0]), pick(self.level, [50.0, 60.0, 70.0]));
                        // However slow, the honest way beats going through two walls.
                        ((60.0 + 0.4 * quick - 20.0 * bumps.len() as f32).max(10.0), match bumps.len() {
                            0 => format!("{}, without a bump!", seconds(ms)),
                            1 => format!("{} and one bump. Ouch!", seconds(ms)),
                            n => format!("{} and {n} bumps. Ouch!", seconds(ms)),
                        })
                    }
                    (_, None) => (0.0, "The hamster is still waiting.".into()),
                    _ => (5.0, "No sunflower for the hamster today.".into()),
                }
            }
            Puzzle::Puddles { road, half, at, .. } => {
                let (got, end, off) = drive(road, *half, JUMP, &self.strokes);
                let wet: Vec<P> = at.iter().filter(|p| ink.iter().flat_map(|l| l.windows(2)).any(|w| {
                    let n = (dist(w[0], w[1]) / 10.0).ceil().max(1.0);
                    (0..=n as usize).map(|i| i as f32 / n).any(|t| encloses(&p.edge, (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)))
                })).map(|p| p.mid).collect();
                labels.extend(wet.iter().map(|p| (*p, "SPLAT!".to_string())));
                labels.extend(off.iter().map(|p| (*p, String::new())));
                match (end, self.strokes.first()) {
                    (Some(end), Some(first)) => {
                        let ms = end - first[0].ms;
                        let total = ms as f32 / 1000.0 + 2.0 * (wet.len() + off.len()) as f32;
                        let p = scale(total, pick(self.level, [6.0, 6.0, 6.0]), pick(self.level, [42.0, 36.0, 32.0])).max(10.0);
                        let what = |n: usize, one: &str, more: &str| match n { 0 => String::new(), 1 => format!(", 1 {one}"), n => format!(", {n} {more}") };
                        (p, if wet.len() + off.len() == 0 {
                            format!("{}, and your socks are dry!", seconds(ms))
                        } else {
                            format!("{}{}{}", seconds(ms), what(wet.len(), "splat", "splats"), what(off.len(), "time off the path", "times off the path"))
                        })
                    }
                    _ => (got as f32 / road.len() as f32 * 30.0, "You did not reach the finish.".into()),
                }
            }
            Puzzle::Squash(snakes) => {
                let (mut sum, mut heavy) = (0.0, 0.0);
                for (i, snake) in snakes.iter().enumerate() {
                    let l = self.inks(i);
                    if l.is_empty() {
                        continue;
                    }
                    let (missed, spilt) = snake.missed_and_spilt(&l);
                    let p = scale(100.0 * (1.0 - (1.0 - missed) / (1.0 + spilt)), 20.0, pick(self.level, [92.0, 86.0, 80.0]));
                    sum += p / 3.0;
                    heavy += spilt - missed;
                    let why = if p >= 85.0 { "what a touch!" } else if spilt > missed { "softer where it's thin" } else { "harder where it's fat" };
                    labels.push(((MID.0 - 60.0, snake.mid[0].1 + 200.0), format!("{p:.0}: {why}")));
                }
                (sum, if sum == 0.0 { "Hungry snakes!" } else if sum >= 85.0 { "Hard and soft, just right!" } else if heavy > 0.0 { "Hardly touch the page for the thin bits." } else { "Press down hard for the fat bits!" }.into())
            }
            Puzzle::Hose { pots, .. } => {
                let (n, all) = (self.wet.iter().flatten().count(), pots.len());
                // Those that got nothing are there to be seen again.
                self.shown = self.wet.iter().map(|w| if w.is_some() { Look::Happy } else { Look::Thirsty }).collect();
                let cats = self.splashed.iter().flatten().filter(|c| **c).count();
                ((self.wet.iter().flatten().sum::<f32>() * 100.0 / all as f32 - 3.0 * cats as f32).max(0.0), match n {
                    0 => "Not a drop! Poor flowers.".into(),
                    n if cats > 0 => format!("{n} of {all} watered, and {cats} wet {}!", if cats == 1 { "cat" } else { "cats" }),
                    n if n == all => format!("All {all} are happy! Green fingers!"),
                    n => format!("{n} of {all} watered. The rest are still thirsty."),
                })
            }
            Puzzle::Kick(_) => {
                let goals = self.shots.iter().filter(|s| s.end == kick::End::Goal).count();
                (self.shots.iter().map(Shot::points).sum::<f32>() / KICKS as f32, match goals {
                    0 => "No goals, but what a wall!".into(),
                    1 => "1 goal! And the crowd goes wild!".into(),
                    KICKS => "5 goals out of 5! Is your name Messi?".into(),
                    n => format!("{n} goals out of {KICKS}!"),
                })
            }
            Puzzle::Blind(what) => (0.0, format!("It's {what}! Of course it is.")),
        };
        self.labels = labels;
        self.hint.clear();
        self.score = Some(Score { points: points.round() as i32, note });
    }

    /// A perfect go at it, for showing how the game works and for tests.
    pub fn ideal(&self) -> Vec<Vec<P>> {
        match &self.puzzle {
            Puzzle::Ropes(r) => r.iter().map(|(a, b)| resample(&[*a, *b], 60)).collect(),
            Puzzle::Mirror { .. } | Puzzle::Flash(_) => self.target(),
            Puzzle::Shapes => FOUR.iter().enumerate().map(|(i, f)| placed(&lines(f.1), quarter(i), 4.2).remove(0)).collect(),
            Puzzle::Race { road, .. } => vec![road.clone()],
            Puzzle::Mines { safe, .. } => vec![safe.clone()],
            Puzzle::Coaster(t) => t.iter().map(|(t, a, b)| t.shape.path(t.want, *a, *b, t.height())).collect(),
            Puzzle::Slice(shapes) => shapes.iter().map(|s| {
                let ((x0, y0), w, h) = bounds(std::slice::from_ref(s));
                let (mut lo, mut hi) = (x0, x0 + w);
                let down = |x: f32| resample(&[(x, y0 - 30.0), (x, y0 + h + 30.0)], 80);
                let left = |x: f32| {
                    let n = 60 * 60;
                    let inside = |i: &usize| encloses(s, (x0 + w * ((i % 60) as f32 + 0.5) / 60.0, y0 + h * ((i / 60) as f32 + 0.5) / 60.0));
                    let all = (0..n).filter(inside).count() as f32;
                    (0..n).filter(|i| x0 + w * ((i % 60) as f32 + 0.5) / 60.0 < x).filter(inside).count() as f32 / all
                };
                for _ in 0..12 {
                    let mid = (lo + hi) / 2.0;
                    if left(mid) < 0.5 { lo = mid } else { hi = mid }
                }
                down(lo)
            }).collect(),
            Puzzle::Stars(s) => vec![s.clone()],
            Puzzle::Snail => vec![(0..=2000).map(|i| i as f32 / 2000.0).map(|t| {
                let (sin, cos) = (t * 17.5 * TAU).sin_cos();
                (MID.0 + cos * t * 570.0, MID.1 + sin * t * 570.0)
            }).collect()],
            Puzzle::Twins(t) => t.iter().map(|(a, b, c)| resample(&[*c, (c.0 + dist(*a, *b), c.1)], 40)).collect(),
            Puzzle::Lasso { loop_, .. } => vec![loop_.clone()],
            Puzzle::Munch { r, .. } => {
                let (half, rows) = (critters::TREAT / 2.0, (critters::TREAT / (1.6 * r)).ceil() as usize);
                let mut l = Vec::new();
                for i in 0..=rows {
                    let y = MID.1 - half + critters::TREAT * i as f32 / rows as f32;
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    l.extend([(MID.0 - side * (half - 40.0), y), (MID.0 + side * (half - 40.0), y)]);
                }
                let n = (length(&l) / 12.0) as usize;
                vec![resample(&l, n)]
            }
            Puzzle::Colour(page) => page.ideal(),
            Puzzle::Maze(m) => vec![m.way.clone()],
            Puzzle::Puddles { road, at, .. } => {
                let mut from = 0;
                let mut out: Vec<Vec<P>> = at.iter().map(|p| {
                    let l = road[from..p.from].to_vec();
                    from = p.to;
                    l
                }).collect();
                out.push(road[from..].to_vec());
                out
            }
            Puzzle::Squash(s) => s.iter().map(|s| s.mid.clone()).collect(),
            Puzzle::Kick(scenes) => scenes.iter().map(|s| s.ideal.clone()).collect(),
            Puzzle::Hose { pots, .. } => pots.iter().map(|p| {
                let d = dist(p.at, NOZZLE);
                resample(&[NOZZLE, (p.at.0 + (NOZZLE.0 - p.at.0) / d * 90.0, p.at.1 + (NOZZLE.1 - p.at.1) / d * 90.0)], 60)
            }).collect(),
            Puzzle::Blind(_) => lines(HALVES[4]).iter().chain(&half_mirrored(4)).map(|l| l.iter().map(|p| (MID.0 - 90.0 + p.0 * 8.0 + (p.1 * 0.11).sin() * 90.0, 420.0 + p.1 * 8.0 + (p.0 * 0.2).cos() * 60.0)).collect()).collect(),
        }
    }

    /// How hard a perfect go presses here.
    pub fn press(&self, at: P) -> i32 {
        let Puzzle::Squash(snakes) = &self.puzzle else { return 2500 };
        let (i, _, snake) = snakes.iter().map(|s| (s.nearest(at), s)).map(|(n, s)| (n.0, n.1, s)).fold((0, f32::MAX, &snakes[0]), |a, b| if b.1 < a.1 { b } else { a });
        critters::press(snake.wide[i])
    }

    /// Who is to move along with the pen, as a picture.
    pub fn ride(&mut self, art: &str) {
        if self.mini == Mini::Kick {
            // The ball goes with the pen, and the piece has kicked it.
            self.rider = [Sprite::new(kick::BALL, 64.0), Sprite::new(art, 130.0)];
            return;
        }
        let size = match &self.puzzle {
            Puzzle::Munch { r, .. } => 1.36 * r,
            Puzzle::Maze(m) => 0.66 * m.cell,
            Puzzle::Puddles { half, .. } => 1.3 * half,
            _ => return,
        };
        self.rider = [Sprite::new(art, size), Sprite::new(art, size * 0.8)];
    }

    /// Where the rider waits while the pen is up.
    fn rest(&self) -> P {
        if let Puzzle::Kick(scenes) = &self.puzzle {
            let drawn = self.strokes.get(self.kick).and_then(|l| l.last());
            return self.shots.get(self.kick).map(|s| s.at).or(drawn.map(|p| p.at)).unwrap_or(scenes[self.kick].ball);
        }
        match (self.strokes.last().and_then(|s| s.last()), &self.puzzle) {
            (Some(p), _) => p.at,
            (_, Puzzle::Maze(m)) => m.way[0],
            (_, Puzzle::Puddles { road, .. }) => road[0],
            _ => (MID.0 - 480.0, 290.0),
        }
    }

    fn rider<S: Surface>(&self, s: &mut S, at: P) {
        // It bobs as it eats.
        let small = self.mini == Mini::Munch && ((at.0 / 50.0) as i32 + (at.1 / 50.0) as i32) % 2 == 1;
        self.rider[small as usize].draw(s, at);
    }

    /// What lies under the rider, as far as it is in `part`.
    fn ground<S: Surface>(&self, s: &mut S, part: Rect) {
        match &self.puzzle {
            Puzzle::Maze(m) => m.draw(s, part),
            Puzzle::Puddles { ground, .. } => ground.draw(s, part),
            Puzzle::Kick(scenes) => {
                let scene = &scenes[self.kick];
                scene.draw(s, &self.team, self.shots.get(self.kick), part);
                let by = if scene.ball.0 > MID.0 { 125.0 } else { -125.0 };
                self.rider[1].draw(s, (scene.ball.0 + by, scene.ball.1 - 10.0));
            }
            _ => {}
        }
    }

    /// The whole page, and how it was solved once it is over.
    pub fn draw<S: Surface>(&self, s: &mut S, text: &Text) {
        let over = self.over();
        let grey = grey16(9);
        match &self.puzzle {
            Puzzle::Ropes(r) => for (a, b) in r {
                for p in [a, b] {
                    line(s, (p.0, p.1 + self.level.radius(Exercise::Dots) as f32), (p.0, p.1 + 150.0), 8, BLACK, 0);
                    line(s, (p.0 - 40.0, p.1 + 150.0), (p.0 + 40.0, p.1 + 150.0), 8, BLACK, 0);
                    dot(s, *p, Exercise::Dots, self.level);
                }
            },
            Puzzle::Mirror { half, given_left } => {
                line(s, (MID.0, 240.0), (MID.0, 1470.0), 4, BLACK, 18);
                for l in half_at(*half, if *given_left { -1.0 } else { 1.0 }) {
                    thick(s, &l, 7.0, BLACK);
                }
                if self.level == Level::Big && !over {
                    for p in spread(&self.target(), 190.0) {
                        disc(s, p, 6, BLACK);
                    }
                }
                if over {
                    for l in self.target() {
                        thick(s, &l, 4.0, grey);
                    }
                }
            }
            Puzzle::Flash(_) => if self.looking {
                for l in self.target() {
                    thick(s, &l, 8.0, BLACK);
                }
            } else if over && !self.strokes.is_empty() {
                for l in self::over(&self.target(), &points_of(&self.strokes)).0 {
                    thick(s, &l, 4.0, grey);
                }
            },
            Puzzle::Shapes => for (i, (name, art)) in FOUR.iter().enumerate() {
                let r = box_of(i);
                let (x0, y0, x1, y1) = (r.x as f32, r.y as f32, (r.x + r.w) as f32, (r.y + r.h) as f32);
                for (a, b) in [((x0, y0), (x1, y0)), ((x0, y1), (x1, y1)), ((x0, y0), (x0, y1)), ((x1, y0), (x1, y1))] {
                    line(s, a, b, 2, BLACK, 10);
                }
                // Small and in the corner, so that the room is for drawing.
                for l in placed(&lines(art), (x0 + 42.0, y0 + 42.0), 0.42) {
                    thick(s, &l, 3.0, BLACK);
                }
                text.draw(s, r.x + 80, r.y + 58, name, 52.0, BLACK);
                if let Some(j) = self.part.iter().position(|p| *p == i).filter(|_| over) {
                    let ink = points_of(&self.strokes[j..=j]).remove(0);
                    thick(s, &judge(i, &ink, self.level).1, 4.0, grey);
                }
            },
            Puzzle::Race { road, half } => {
                let (a, b) = (road[0], road[road.len() - 1]);
                draw_road(s, road, *half);
                disc(s, a, 14, BLACK);
                text.centred(s, a.0 as i32, (a.1 - half) as i32 - 25, "START", 46.0, BLACK);
                flags(s, b, *half);
            }
            Puzzle::Mines { at, safe } => {
                ball(s, START, 34.0, BLACK);
                text.draw(s, START.0 as i32 + 55, START.1 as i32 + 20, "START", 54.0, BLACK);
                line(s, (FLAG.0, FLAG.1 + 40.0), (FLAG.0, FLAG.1 - 66.0), 6, BLACK, 0);
                fill(s, &[vec![(FLAG.0, FLAG.1 - 66.0), (FLAG.0 + 84.0, FLAG.1 - 34.0), (FLAG.0, FLAG.1 - 4.0)]], BLACK);
                if self.looking || over {
                    for m in at {
                        picture(s, MINE, *m, 2.0 * MINE_R);
                    }
                }
                if over && self.labels.len() > 0 {
                    path(s, safe, 3, grey, false);
                }
            }
            Puzzle::Coaster(tracks) => for (i, (t, a, b)) in tracks.iter().enumerate() {
                let base = if i == 0 { 680.0 } else { 1260.0 };
                line(s, (90.0, base), (SCREEN_W as f32 - 90.0, base), 2, BLACK, 0);
                line(s, (90.0, base - t.unit), (SCREEN_W as f32 - 90.0, base - t.unit), 2, BLACK, 12);
                let label = format!("Fit {} {}", t.want, t.shape.name());
                text.draw(s, 90, (base - t.unit) as i32 - 110, &label, 84.0, BLACK);
                // What one looks like, but not how wide to make it.
                let (x, y) = (90.0 + text.width(&label, 84.0) as f32 + 60.0, base - t.unit - 110.0 - if t.shape == Shape::Bowls { 60.0 } else { 0.0 });
                path(s, &t.shape.path(2, (x, y), (x + 150.0, y), 60.0), 4, BLACK, false);
                for p in [a, b] {
                    dot(s, *p, Exercise::Bumps, self.level);
                }
            },
            Puzzle::Slice(shapes) => for shape in shapes {
                let mut l = shape.clone();
                l.push(l[0]);
                thick(s, &l, 9.0, BLACK);
            },
            Puzzle::Stars(stars) => for (i, p) in stars.iter().enumerate() {
                let r = self.star_r();
                fill(s, &[spikes(*p, r + 14.0, 5, 0.62)], BLACK);
                fill(s, &[spikes(*p, r + 4.0, 5, 0.62)], WHITE);
                let px = r * 1.15;
                text.centred(s, p.0 as i32, (p.1 + px * 0.33) as i32, &(i + 1).to_string(), px, BLACK);
            },
            Puzzle::Snail => {
                for i in 0..720 {
                    let (sin, cos) = (i as f32 / 360.0 * PI).sin_cos();
                    if i / 6 % 2 == 0 {
                        ball(s, (MID.0 + cos * (SNAIL_R + 6.0), MID.1 + sin * (SNAIL_R + 6.0)), 4.0, BLACK);
                    }
                }
                ball(s, MID, 13.0, BLACK);
            }
            Puzzle::Twins(t) => for (i, (a, b, c)) in t.iter().enumerate() {
                worm(s, *a, *b);
                head(s, *c);
                if i < 2 {
                    line(s, (90.0, c.1 + 210.0), (SCREEN_W as f32 - 90.0, c.1 + 210.0), 2, BLACK, 10);
                }
            },
            Puzzle::Lasso { sheep, wolves, .. } => {
                for p in sheep {
                    picture(s, SHEEP, *p, 142.0);
                }
                for p in wolves {
                    picture(s, WOLF, *p, 124.0);
                }
            }
            Puzzle::Munch { treat, r, .. } => {
                picture(s, treat, MID, critters::TREAT);
                for l in points_of(&self.strokes) {
                    thick(s, &l, 2.0 * r, WHITE);
                    if over {
                        path(s, &l, 3, grey, false);
                    }
                }
            }
            Puzzle::Colour(page) => {
                page.draw(s);
                for l in points_of(&self.strokes) {
                    page.ink(s, &l);
                }
                if !over {
                    page.sample(s, text);
                } else {
                    page.treat(s, &page.done(&self.strokes));
                }
            }
            Puzzle::Maze(_) | Puzzle::Puddles { .. } => self.ground(s, Rect::SCREEN),
            Puzzle::Squash(snakes) => for snake in snakes {
                snake.draw(s);
                snake.head(s);
            },
            Puzzle::Hose { .. } => {
                if !self.not_so.is_empty() {
                    path(s, &self.not_so, 9, BLACK, true);
                    let (x, y) = self.not_so[self.not_so.len() / 2];
                    for k in [-1.0, 1.0] {
                        thick(s, &[(x - 48.0, y - 48.0 * k), (x + 48.0, y + 48.0 * k)], 20.0, BLACK);
                    }
                }
                self.garden(s);
            }
            Puzzle::Kick(_) => {
                self.ground(s, FIELD);
                kick::tally(s, &self.team, &self.shots);
            }
            Puzzle::Blind(_) => if !over {
                text.centred(s, MID.0 as i32, 330, &self.hint, text.fit(&self.hint, 100.0, 1224), BLACK);
            },
        }
        for l in &self.strokes {
            match &self.puzzle {
                Puzzle::Munch { .. } | Puzzle::Colour(_) => {}
                // Wiped off in play, and shown again at the end.
                Puzzle::Hose { .. } => if over || self.began.is_none() {
                    path(s, &l.iter().map(|p| p.at).collect::<Vec<_>>(), if over { 3 } else { 6 }, if over { grey } else { BLACK }, false);
                },
                // Only the last, as the others went past another wall.
                Puzzle::Kick(_) if !self.strokes.get(self.kick).is_some_and(|k| std::ptr::eq(k, l)) => {}
                Puzzle::Squash(_) => l.windows(2).for_each(|w| {
                    squash(s, &w[0], &w[1]);
                }),
                _ => l.windows(2).for_each(|w| line(s, w[0].at, w[1].at, 5, BLACK, 0)),
            }
        }
        if matches!(self.mini, Mini::Munch | Mini::Maze | Mini::Puddles | Mini::Kick) {
            self.rider(s, self.rest());
        }
        if let Some(shot) = self.shots.get(self.kick) {
            // On the grass, where nobody stands.
            let at = (if self.strokes[self.kick][0].at.0 > MID.0 { 300.0 } else { 1104.0 }, 1200.0);
            fill(s, &[spikes(at, 190.0, 13, 0.68)], BLACK);
            fill(s, &[spikes(at, 172.0, 13, 0.68)], WHITE);
            text.centred(s, at.0 as i32, at.1 as i32 + 24, shot.word(), 72.0, BLACK);
        }
        if let Puzzle::Squash(snakes) = &self.puzzle {
            for (i, snake) in snakes.iter().enumerate().filter(|(i, _)| self.part.contains(i)) {
                snake.head(s);
                if over {
                    snake.outline(s, grey16(if self.part.contains(&i) { 11 } else { 0 }));
                }
            }
        }
        if let Puzzle::Twins(t) = &self.puzzle {
            for (l, part) in self.strokes.iter().zip(&self.part) {
                thick(s, &l.iter().map(|p| p.at).collect::<Vec<_>>(), WORM, BLACK);
                head(s, t[*part].2);
            }
        }
        if !over {
            return;
        }
        if let (Puzzle::Lasso { .. }, Some(l)) = (&self.puzzle, self.strokes.first()) {
            line(s, l[0].at, l[l.len() - 1].at, 4, BLACK, 14);
        }
        if let Puzzle::Twins(t) = &self.puzzle {
            for (i, (a, b, c)) in t.iter().enumerate() {
                let Some(j) = self.part.iter().position(|p| *p == i) else { continue };
                let q = tail(&points_of(&self.strokes[j..=j])[0], *c);
                // Where a twin of the right length would end.
                let (k, d) = (dist(*a, *b) / dist(*c, q).max(1.0), dist(*c, q).max(1.0));
                let (e, n) = ((c.0 + (q.0 - c.0) * k, c.1 + (q.1 - c.1) * k), ((q.1 - c.1) / d * 50.0, (c.0 - q.0) / d * 50.0));
                line(s, (e.0 - n.0, e.1 - n.1), (e.0 + n.0, e.1 + n.1), 7, grey, 0);
            }
        }
        for (p, label) in &self.labels {
            match self.mini {
                Mini::Mines => {
                    fill(s, &[spikes(*p, 120.0, 11, 0.6)], BLACK);
                    fill(s, &[spikes(*p, 104.0, 11, 0.6)], WHITE);
                    text.centred(s, p.0 as i32, p.1 as i32 + 16, label, 48.0, BLACK);
                }
                Mini::Puddles if !label.is_empty() => {
                    fill(s, &[spikes(*p, 104.0, 11, 0.62)], BLACK);
                    fill(s, &[spikes(*p, 90.0, 11, 0.62)], WHITE);
                    text.centred(s, p.0 as i32, p.1 as i32 + 13, label, 40.0, BLACK);
                }
                Mini::Race | Mini::Snail | Mini::Maze | Mini::Puddles => {
                    fill(s, &[spikes(*p, 46.0, 8, 0.5)], BLACK);
                    fill(s, &[spikes(*p, 30.0, 8, 0.5)], WHITE);
                }
                _ => {
                    // On white, so that it can be read over a drawing.
                    let px = text.fit(label, if self.mini == Mini::Shapes { 54.0 } else { 64.0 }, 570);
                    let w = text.width(label, px);
                    let on = |p: P| Rect::new(p.0 as i32 - w / 2 - 12, p.1 as i32 - 54, w + 24, 72);
                    // Where it hides the least of what was drawn.
                    let elsewhere: &[P] = match self.mini {
                        Mini::Twins => &[(0.0, 0.0), (0.0, -200.0), (150.0, 0.0), (150.0, -200.0)],
                        Mini::Shapes => &[(0.0, 0.0), (0.0, -470.0)],
                        _ => &[(0.0, 0.0)],
                    };
                    let hidden = |r: Rect| self.strokes.iter().flatten().filter(|q| {
                        let (x, y) = (q.at.0 as i32 - r.x, q.at.1 as i32 - r.y);
                        (-12..r.w + 12).contains(&x) && (-12..r.h + 12).contains(&y)
                    }).count();
                    let p = elsewhere.iter().map(|d| (p.0 + d.0, p.1 + d.1)).min_by_key(|p| hidden(on(*p))).unwrap_or(*p);
                    s.fill(on(p), WHITE);
                    text.centred(s, p.0 as i32, p.1 as i32, label, px, BLACK);
                }
            }
        }
    }

    /// Ink as it comes out of the pen: what the stroke has gained since its
    /// point `from` was shown (0 for a new one). Returns what to refresh.
    pub fn ink<S: Surface>(&self, s: &mut S, stroke: &[Sample], from: usize) -> Option<Rect> {
        let at = stroke.last()?.at;
        let new = &stroke[from.min(stroke.len() - 1)..];
        let around = |p: P, r: f32| Rect::new((p.0 - r) as i32 - 1, (p.1 - r) as i32 - 1, 2 * r as i32 + 3, 2 * r as i32 + 3);
        let all = |r: f32| new.iter().map(|p| around(p.at, r)).reduce(Rect::with);
        let before = if from == 0 { self.rest() } else { new[0].at };
        if self.whistle().is_some() {
            return None; // the ball is not back yet
        }
        match &self.puzzle {
            Puzzle::Twins(t) => {
                thick(s, &new.iter().map(|p| p.at).collect::<Vec<_>>(), WORM, BLACK);
                // The body goes behind the face.
                for (_, _, c) in t.iter().filter(|t| new.iter().any(|p| dist(t.2, p.at) < 34.0 + WORM)) {
                    head(s, *c);
                }
                all(WORM / 2.0 + 2.0)
            }
            Puzzle::Colour(page) => {
                page.ink(s, &new.iter().map(|p| p.at).collect::<Vec<_>>());
                all(page.r + 2.0)
            }
            Puzzle::Squash(_) => {
                new.windows(2).for_each(|w| squash(s, &w[0], &w[1]));
                all(new.iter().map(|p| brush(p.pressure)).fold(0.0, f32::max) / 2.0 + 2.0)
            }
            Puzzle::Munch { r, .. } => {
                // Where it was has been eaten already.
                ball(s, before, *r, WHITE);
                ball(s, new[0].at, *r, WHITE);
                thick(s, &new.iter().map(|p| p.at).collect::<Vec<_>>(), 2.0 * r, WHITE);
                self.rider(s, at);
                Some(all(r + 2.0)?.with(around(before, r + 2.0)))
            }
            Puzzle::Maze(_) | Puzzle::Puddles { .. } | Puzzle::Kick(_) => {
                let r = match &self.puzzle { Puzzle::Maze(m) => 0.33 * m.cell, Puzzle::Puddles { half, .. } => 0.65 * half, _ => 32.0 } + 7.0;
                // A new stroke may have been shown with just its first point.
                let holes = [before, new[0].at].map(|p| around(p, r));
                for (i, hole) in holes.into_iter().enumerate().filter(|(i, _)| *i == 0 || from == 0) {
                    let mut c = Clip(s, hole);
                    c.fill(hole, WHITE);
                    self.ground(&mut c, hole);
                    let was = if i == 0 { before } else { new[0].at };
                    let near = |w: &[Sample]| dist(w[0].at, was).min(dist(w[1].at, was)) < 2.0 * r + 60.0;
                    let old = if self.mini == Mini::Kick { &[] } else { &self.strokes[..] };
                    for l in old.iter().map(|l| &l[..]).chain([&stroke[..=from.min(stroke.len() - 1)]]) {
                        l.windows(2).filter(|w| near(w)).for_each(|w| line(&mut c, w[0].at, w[1].at, 5, BLACK, 0));
                    }
                }
                new.windows(2).for_each(|w| line(s, w[0].at, w[1].at, 5, BLACK, 0));
                self.rider(s, at);
                Some(all(6.0)?.with(holes[0]).with(holes[1]).with(around(at, r)))
            }
            _ => new.windows(2).map(|w| crate::game::ink(s, w[0].at, w[1].at)).reduce(Rect::with),
        }
    }

    /// What each part came to.
    pub fn said(&self) -> Vec<&str> {
        self.labels.iter().map(|l| l.1.as_str()).collect()
    }

    pub fn hint(&self) -> &str {
        &self.hint
    }

    /// The turn as a line of JSON without its braces, to tune the scoring from.
    pub fn log(&self) -> String {
        let t0 = self.strokes.first().map_or(0, |s| s[0].ms);
        let strokes: Vec<String> = self.strokes.iter().map(|s| {
            let pts: Vec<String> = s.iter().map(|p| {
                let hard = if self.mini == Mini::Squash { format!(",{}", p.pressure) } else { String::new() };
                format!("[{:.1},{:.1},{}{hard}]", p.at.0, p.at.1, p.ms - t0)
            }).collect();
            format!("[{}]", pts.join(","))
        }).collect();
        let score = self.score.as_ref();
        format!(
            "\"mini\":\"{:?}\",\"level\":\"{:?}\",\"points\":{},\"note\":{:?},\"waited\":{},\"xyt\":[{}]",
            self.mini, self.level, score.map_or(0, |s| s.points), score.map_or("", |s| &s.note), t0.saturating_sub(self.began.unwrap_or(t0)), strokes.join(",")
        )
    }
}

/// Ink as wide as the pen is pressed.
fn squash<S: Surface>(s: &mut S, a: &Sample, b: &Sample) {
    let n = (dist(a.at, b.at) / 4.0).ceil().max(1.0);
    for i in 0..=n as usize {
        let t = i as f32 / n;
        let (r0, r1) = (brush(a.pressure) / 2.0, brush(b.pressure) / 2.0);
        ball(s, (a.at.0 + (b.at.0 - a.at.0) * t, a.at.1 + (b.at.1 - a.at.1) * t), r0 + (r1 - r0) * t, BLACK);
    }
}

/// The finish: two columns of squares across the road.
fn flags<S: Surface>(s: &mut S, b: P, half: f32) {
    let (n, step) = (8, half / 4.0);
    for i in 0..n * 2 {
        if (i % 2 + i / 2) % 2 == 0 {
            s.fill(Rect::new((b.0 - step + (i % 2) as f32 * step) as i32, (b.1 - half + (i / 2) as f32 * step) as i32, step as i32 + 1, step as i32 + 1), BLACK);
        }
    }
}

/// How many points of the road a jump may go ahead.
const JUMP: usize = 50;

fn half_at(i: usize, side: f32) -> Vec<Vec<P>> {
    lines(HALVES[i]).into_iter().map(|l| l.into_iter().map(|p| (MID.0 + side * p.0 * 11.6, 290.0 + p.1 * 11.6)).collect()).collect()
}

fn half_mirrored(i: usize) -> Vec<Vec<P>> {
    lines(HALVES[i]).into_iter().map(|l| l.into_iter().map(|p| (-p.0, p.1)).collect()).collect()
}

/// Room for the water on either side, between two cats.
const ROOM: [f32; 3] = [30.0, 28.0, 28.0];

/// How thick a worm is.
const WORM: f32 = 22.0;

fn head<S: Surface>(s: &mut S, c: P) {
    ball(s, c, 34.0, BLACK);
    for dx in [-13.0, 13.0] {
        ball(s, (c.0 + dx, c.1 - 8.0), 10.0, WHITE);
        ball(s, (c.0 + dx + 2.0, c.1 - 7.0), 4.0, BLACK);
    }
    for dx in -11..=11 {
        let y = 14.0 - (dx * dx) as f32 * 0.07;
        s.fill(Rect::new(c.0 as i32 + dx, (c.1 + y) as i32, 2, 4), WHITE);
    }
}

fn worm<S: Surface>(s: &mut S, a: P, b: P) {
    thick(s, &[a, b], WORM, BLACK);
    ball(s, b, WORM / 2.0, BLACK);
    // Rings on its back.
    let n = (dist(a, b) / 42.0) as i32;
    let d = ((b.0 - a.0) / dist(a, b), (b.1 - a.1) / dist(a, b));
    for i in 1..=n {
        let p = (a.0 + d.0 * 42.0 * i as f32, a.1 + d.1 * 42.0 * i as f32);
        if dist(p, b) > 12.0 {
            thick(s, &[(p.0 - d.1 * 9.0, p.1 + d.0 * 9.0), (p.0 + d.1 * 9.0, p.1 - d.0 * 9.0)], 3.0, WHITE);
        }
    }
    head(s, a);
}

/// The end of a worm's body that is not at its head.
fn tail(l: &[P], head: P) -> P {
    let (a, b) = (l[0], l[l.len() - 1]);
    if dist(a, head) > dist(b, head) { a } else { b }
}

/// What to say about a number of points.
pub fn cheer(points: i32) -> &'static str {
    match points {
        95.. => "PERFECT!",
        85.. => "WOW!",
        70.. => "Brilliant!",
        50.. => "Nice one!",
        30.. => "Not bad!",
        _ => "Good try!",
    }
}

/// A page with a perfect go on it, to show how the game works.
pub fn demo(mini: Mini, level: Level, hand: Hand, rng: &mut Rng) -> Turn {
    let mut t = Turn::new(mini, level, hand, rng);
    let secret = t.looking;
    t.looking = false;
    t.strokes = t.ideal().into_iter().map(|l| l.into_iter().map(|at| Sample { at, pressure: t.press(at), ms: 0 }).collect()).collect();
    if matches!(mini, Mini::Munch | Mini::Maze) {
        // Part of the way: the cake would be gone, and the hamster would
        // sit on the sunflower it is looking for.
        let n = t.strokes[0].len() * if mini == Mini::Munch { 9 } else { 12 } / 20;
        t.strokes[0].truncate(n);
    }
    if mini == Mini::Colour {
        // Some is left, to show what the grey is for.
        t.strokes.truncate(t.strokes.len() * 3 / 5);
    }
    if mini == Mini::Kick {
        t.strokes.truncate(1);
    }
    if mini == Mini::Hose {
        // Some have had their water, and one is getting it.
        let i = t.guided().unwrap_or(0);
        t.strokes = vec![t.strokes.swap_remove(i)];
        let Puzzle::Hose { pots, .. } = &t.puzzle else { return t };
        let (at, cat) = (pots[i].at, pots[i].cats[0]);
        // The happy ones are out of the way of what is shown.
        let far = |p: P| dist(p, cat) > 330.0 && dist(p, at) > 260.0 && near(p, &[NOZZLE, at]) > 220.0;
        t.shown = pots.iter().enumerate().map(|(k, p)| if k == i { Look::Thirsty } else if far(p.at) { Look::Happy } else { Look::Gone }).collect();
        // And how not to do it: around the cats.
        let k = 2.6;
        let foot = { let (d, e) = ((at.0 - NOZZLE.0, at.1 - NOZZLE.1), (cat.0 - NOZZLE.0, cat.1 - NOZZLE.1)); let u = (d.0 * e.0 + d.1 * e.1) / (d.0 * d.0 + d.1 * d.1); (NOZZLE.0 + d.0 * u, NOZZLE.1 + d.1 * u) };
        let out = (foot.0 + (cat.0 - foot.0) * k, foot.1 + (cat.1 - foot.1) * k);
        t.not_so = smooth(&[NOZZLE, out, at]);
    }
    t.part = (0..t.strokes.len()).collect();
    if secret {
        // Shown together with what is to be remembered.
        t.looking = mini == Mini::Mines;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays `t` with these lines at a speed in pixels a second.
    fn play(t: &mut Turn, l: Vec<Vec<P>>, speed: f32) -> Score {
        if t.look_ms().is_some() {
            assert!(!t.drawing());
            t.hide();
        }
        t.shown(1000);
        let mut now = 1500.0f32;
        for (k, l) in l.into_iter().enumerate() {
            now = now.max(t.cue(k).unwrap_or(0) as f32);
            let fine = if l.len() > 1 { resample(&l, (length(&l) / 6.0) as usize + 2) } else { l };
            let stroke = fine.iter().map(|p| {
                now += 6.0 / speed * 1000.0;
                Sample { at: *p, pressure: t.press(*p), ms: now as u64 }
            }).collect();
            assert_ne!(t.stroke(stroke), Step::Again, "{:?}: {}", t.mini, t.hint);
        }
        if !t.over() {
            t.finish();
        }
        t.score.clone().unwrap()
    }

    #[test]
    fn a_perfect_go_gets_nearly_everything_and_a_shaky_one_less() {
        for mini in Mini::ALL.into_iter().filter(|m| *m != Mini::Blind) {
            for seed in 1..25 {
                let level = Level::ALL[seed % 3];
                let hand = if seed % 2 == 0 { Hand::Left } else { Hand::Right };
                let new = || Turn::new(mini, level, hand, &mut Rng::new(seed as u64 * 7919));
                let mut t = new();
                let ideal = t.ideal();
                for p in ideal.iter().flatten() {
                    assert!(p.0 > 40.0 && p.0 < 1364.0 && p.1 > 200.0 && p.1 < 1500.0, "{mini:?} {p:?}");
                }
                let good = play(&mut t, ideal.clone(), 1400.0);
                assert!(good.points >= 88 && good.points <= 100, "{mini:?} {level:?} {seed}: {good:?}");
                // The same, drawn by a shaky and slower hand.
                let mut t = new();
                let shaky = ideal.iter().map(|l| {
                    let l = resample(l, (length(l) / 6.0) as usize + 2);
                    l.iter().enumerate().map(|(i, p)| (p.0 + 26.0 * (i as f32 * 0.05).sin(), p.1 + 30.0 * (i as f32 * 0.037).sin() + i as f32 / l.len() as f32 * 25.0)).collect()
                }).collect();
                let bad = play(&mut t, shaky, 350.0);
                // A careful walk past the mines may take its time.
                assert!((bad.points < good.points || matches!(mini, Mini::Mines | Mini::Maze)) && (bad.points >= 3 || mini == Mini::Hose), "{mini:?} {level:?} {seed}: {good:?} {bad:?}");
            }
        }
    }
    #[test]
    fn a_shape_is_judged_by_what_makes_it_that_shape() {
        let p = |i: usize, path: &str| { let (p, _, why) = judge(i, &placed(&lines(path), MID, 4.0)[0], Level::Big); (p, why) };
        // Any triangle will do, and a square may stand on its corner.
        for t in ["M50 0 L80 90 L20 90 Z", "M10 10 L90 90 L10 90 Z", "M50 0 L100 86 L0 86 Z"] {
            assert!(p(2, t).0 > 95.0, "{t} {:?}", p(2, t));
        }
        assert!(p(1, "M50 0 L100 50 L50 100 L0 50 Z").0 > 95.0);
        let long = p(1, "M30 0 L70 0 L70 90 L30 90 Z");
        assert!(long.1 == "more of a rectangle" && (30.0..75.0).contains(&long.0), "{long:?}");
        let egg = p(0, "E 50 50 30 48");
        assert!(egg.1 == "a bit of an egg" && egg.0 > 15.0 && egg.0 < 80.0, "{egg:?}");
        // The wrong shape is not worth much.
        for (i, wrong) in [(1, "E 50 50 50 50"), (2, "E 50 50 50 50"), (0, "M50 0 L100 86 L0 86 Z"), (3, "M0 0 H100 V100 H0 Z")] {
            assert!(p(i, wrong).0 < 66.0, "{i} {:?}", p(i, wrong));
        }
    }
    #[test]
    fn a_worm_is_drawn_as_thick_as_it_stays() {
        use crate::fb::MemSurface;
        let mut t = Turn::new(Mini::Twins, Level::Big, Hand::Right, &mut Rng::new(5));
        t.shown(0);
        let (mut live, mut s) = (MemSurface::new(), MemSurface::new());
        t.draw(&mut live, &Text::default());
        for l in t.ideal() {
            let l: Vec<Sample> = l.into_iter().map(|at| Sample { at, pressure: 1, ms: 0 }).collect();
            for i in 1..l.len() {
                let before = live.pixels.clone();
                let r = t.ink(&mut live, &l[..=i], i - 1).unwrap();
                // All that changed is refreshed.
                for (i, _) in before.iter().zip(&live.pixels).enumerate().filter(|(_, (a, b))| a != b) {
                    let (x, y) = ((i % SCREEN_W as usize) as i32, (i / SCREEN_W as usize) as i32);
                    assert!((r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y), "{x} {y} {r:?}");
                }
            }
            t.stroke(l);
        }
        t.draw(&mut s, &Text::default());
        // Nothing jumps when the turn is drawn again.
        let Puzzle::Twins(w) = &t.puzzle else { panic!() };
        for (_, _, c) in w {
            for y in c.1 as i32 - 40..c.1 as i32 + 40 {
                for x in c.0 as i32 - 40..c.0 as i32 + 150 {
                    let i = y as usize * SCREEN_W as usize + x as usize;
                    assert_eq!(live.pixels[i], s.pixels[i], "{x} {y}");
                }
            }
        }
    }
    #[test]
    fn what_moves_with_the_pen_leaves_the_page_as_it_was() {
        use crate::fb::MemSurface;
        for mini in [Mini::Colour, Mini::Munch, Mini::Maze, Mini::Puddles, Mini::Squash] {
            for seed in [5, 6] {
                let mut t = Turn::new(mini, Level::ALL[seed as usize % 3], Hand::Right, &mut Rng::new(seed * 7919));
                t.shown(0);
                let mut live = MemSurface::new();
                t.draw(&mut live, &Text::default());
                let ideal = t.ideal();
                let last = ideal.len() - 1;
                for (k, l) in ideal.into_iter().enumerate() {
                    // As the pen gives them: some points at a time. Not to the very end.
                    let mut l: Vec<Sample> = resample(&l, (length(&l) / 14.0) as usize + 2).into_iter().map(|at| Sample { at, pressure: t.press(at), ms: 0 }).collect();
                    if k == last && mini != Mini::Squash {
                        l.truncate(l.len() * 2 / 3);
                    }
                    let mut shown = 0;
                    for to in (1..=l.len()).step_by(3).chain([l.len()]) {
                        let before = live.pixels.clone();
                        let r = t.ink(&mut live, &l[..to], shown);
                        shown = to - 1;
                        for (i, _) in before.iter().zip(&live.pixels).enumerate().filter(|(_, (a, b))| a != b) {
                            assert!(r.unwrap().has((i % SCREEN_W as usize) as i32, (i / SCREEN_W as usize) as i32), "{mini:?}: not refreshed");
                        }
                    }
                    if k == last && mini == Mini::Squash {
                        break;
                    }
                    let step = t.stroke(l);
                    if mini == Mini::Colour && step == Step::Over {
                        break; // there is a surprise on it now
                    }
                    assert_eq!(step, Step::More, "{mini:?}");
                    let mut s = MemSurface::new();
                    t.draw(&mut s, &Text::default());
                    let off = s.pixels.iter().zip(&live.pixels).filter(|(a, b)| a != b).count();
                    // A snake's face comes forward again when it is done.
                    assert!(off <= if mini == Mini::Squash { 6000 } else { 0 }, "{mini:?} {k}: {off} differ");
                }
            }
        }
    }
    #[test]
    fn walls_and_mud_cost_points_and_a_heavy_hand_too() {
        for seed in 1..12 {
            let new = |m| Turn::new(m, Level::ALL[seed % 3], Hand::Right, &mut Rng::new(seed as u64 * 104_729));
            let mut t = new(Mini::Maze);
            let way = t.ideal().remove(0);
            let s = play(&mut t, vec![vec![way[0], way[way.len() - 1]]], 900.0);
            assert!(s.note.contains("bump") && !s.note.contains("without") && s.points <= 60, "{s:?}");
            // Walking through the puddles instead of jumping.
            let mut t = new(Mini::Puddles);
            let Puzzle::Puddles { road, at, .. } = &t.puzzle else { panic!() };
            let (road, n) = (road.clone(), at.len());
            let wet = play(&mut t, vec![road], 900.0);
            assert!(wet.note.contains("splats") && t.labels.len() >= n * 2 / 3, "{wet:?}");
            let mut t = new(Mini::Puddles);
            let way = t.ideal();
            let dry = play(&mut t, way, 900.0);
            assert!(dry.note.contains("dry") && dry.points > wet.points + 20, "{dry:?} {wet:?}");
            // The same pressure all along.
            for (hard, most) in [(4095, 60), (1000, 75)] {
                let mut t = new(Mini::Squash);
                t.shown(0);
                for l in t.ideal() {
                    t.stroke(l.into_iter().map(|at| Sample { at, pressure: hard, ms: 0 }).collect());
                }
                let p = t.score.clone().unwrap();
                assert!(p.points < most, "{hard} {p:?}");
            }
        }
    }
    #[test]
    fn flowers_come_and_go_and_want_straight_lines() {
        use crate::fb::MemSurface;
        let mut t = Turn::new(Mini::Hose, Level::Big, Hand::Right, &mut Rng::new(5));
        t.shown(1000);
        let (mut live, mut now) = (MemSurface::new(), 1000);
        t.draw(&mut live, &Text::default());
        let ideal = t.ideal();
        let go = |t: &mut Turn, live: &mut MemSurface, l: &[P], now: u64| {
            let l: Vec<Sample> = l.iter().enumerate().map(|(i, at)| Sample { at: *at, pressure: 1, ms: now + i as u64 * 10 }).collect();
            t.ink(live, &l, 0);
            t.stroke(l)
        };
        let (mut came, mut tried) = (0, 0);
        while now < 31_000 {
            now += t.next_change(now).unwrap_or(1000).clamp(20, 1000);
            let before = live.pixels.clone();
            let r = t.change(&mut live, now, false);
            for (i, _) in before.iter().zip(&live.pixels).enumerate().filter(|(_, (a, b))| a != b) {
                assert!(r.unwrap().0.has((i % SCREEN_W as usize) as i32, (i / SCREEN_W as usize) as i32));
            }
            let mut s = MemSurface::new();
            t.draw(&mut s, &Text::default());
            assert!(s.pixels == live.pixels, "at {now}");
            came = came.max(t.shown.iter().filter(|l| **l == Look::Thirsty).count());
            // The second gets a wobbly line, then none; the third a straight one.
            if t.shown[1] == Look::Thirsty && tried == 0 {
                tried = 1;
                let wobbly: Vec<P> = ideal[1].iter().enumerate().map(|(i, p)| (p.0 + 90.0 * (i as f32 * 0.3).sin(), p.1 + 60.0 * (i as f32 * 0.2).sin())).collect();
                go(&mut t, &mut live, &wobbly, now);
                assert!((t.hint().contains("wobbly") || t.hint().contains("Not around") || t.hint().contains("MIAOW")) && t.wet[1].is_none());
            }
            if t.shown[2] == Look::Thirsty && tried == 1 {
                tried = 2;
                go(&mut t, &mut live, &ideal[2], now);
                assert!(t.wet[2].is_some());
                go(&mut t, &mut live, &ideal[7], now);
                assert!(t.hint().starts_with("No flowers") || t.hint().starts_with("Those are"), "{}", t.hint());
            }
        }
        assert!(came >= 2 && tried == 2 && t.left(now) == Some(0));
        t.finish();
        let s = t.score.clone().unwrap();
        assert!(s.note.starts_with("1 of 10") && (6..11).contains(&s.points), "{s:?}");
    }
    #[test]
    fn a_snake_goes_on_when_the_pen_comes_off() {
        for (seed, level) in (5..).zip(Level::ALL) {
            let mut whole = Turn::new(Mini::Squash, level, Hand::Right, &mut Rng::new(seed));
            let mut bits = Turn::new(Mini::Squash, level, Hand::Right, &mut Rng::new(seed));
            (whole.shown(0), bits.shown(0));
            let ideal = whole.ideal();
            for (k, l) in ideal.iter().enumerate() {
                let l: Vec<Sample> = l.iter().map(|at| Sample { at: *at, pressure: whole.press(*at), ms: 0 }).collect();
                // A tap does no harm, and the pen comes off twice.
                assert_eq!(bits.stroke(l[..1].to_vec()), Step::More);
                assert_eq!(bits.stroke(l[..50].to_vec()), Step::More);
                assert!(bits.hint().contains("Keep going") && !bits.filled(k));
                assert_eq!(bits.stroke(l[51..90].to_vec()), Step::More);
                let end = if k == 2 { Step::Over } else { Step::More };
                assert_eq!(bits.stroke(l[91..].to_vec()), end);
                assert_eq!(whole.stroke(l.clone()), end);
                if k < 2 {
                    assert!(bits.filled(k) && !bits.hint().contains("Keep going"));
                    assert_eq!(bits.stroke(l), Step::Again);
                }
            }
            let (w, b) = (whole.score.unwrap().points, bits.score.unwrap().points);
            assert!(w >= 95 && b >= w - 5, "{w} {b}");
        }
    }
    #[test]
    fn cats_are_in_the_way_but_every_pot_can_be_watered() {
        for seed in 1..40 {
            for level in Level::ALL {
                let mut t = Turn::new(Mini::Hose, level, Hand::Right, &mut Rng::new(seed * 7919));
                t.shown(0);
                let Puzzle::Hose { pots, .. } = &t.puzzle else { panic!() };
                let pots: Vec<_> = pots.iter().map(|p| (p.at, p.from, p.cats.clone())).collect();
                let guarded = pots.iter().filter(|p| !p.2.is_empty()).count();
                assert!(guarded * 10 >= pots.len() * 7, "{level:?} {seed}: {guarded} guarded");
                let line = |to: P, ms: u64| resample(&[NOZZLE, to], 30).into_iter().map(|at| Sample { at, pressure: 1, ms }).collect::<Vec<_>>();
                // Right through one cat, then past them all.
                let i = pots.iter().position(|p| !p.2.is_empty()).unwrap();
                t.stroke(line(pots[i].2[0], pots[i].1 + 10));
                assert!(t.hint().contains("MIAOW") && t.splashed[i][0]);
                // Around both of them is no good either.
                for (at, from, cats) in pots.iter().filter(|p| p.2.len() == 2) {
                    let mid = ((cats[0].0 + cats[1].0) / 2.0, (cats[0].1 + cats[1].1) / 2.0);
                    let out = (mid.0 + (cats[0].0 - mid.0) * 1.75, mid.1 + (cats[0].1 - mid.1) * 1.75);
                    let l = smooth(&[NOZZLE, out, *at]).into_iter().map(|at| Sample { at, pressure: 1, ms: from + 10 }).collect();
                    let before = t.wet.iter().flatten().count();
                    t.stroke(l);
                    assert_eq!(t.wet.iter().flatten().count(), before, "{}", t.hint());
                }
                for s in t.splashed.iter_mut().flatten() {
                    *s = false;
                }
                t.splashed[i][0] = true;
                for (at, from, _) in &pots {
                    t.stroke(line(*at, from + 10));
                }
                let s = t.score.clone().unwrap();
                assert!(s.points == 97 && s.note.contains("1 wet cat!"), "{s:?}");
            }
        }
    }
    #[test]
    fn a_free_kick_has_to_bend_and_be_quick() {
        use crate::fb::MemSurface;
        use crate::kick::End;
        let at = |l: &[P], ms: u64, now: u64| -> Vec<Sample> {
            let l = resample(l, 80);
            l.iter().enumerate().map(|(i, p)| Sample { at: *p, pressure: 1, ms: now + ms * i as u64 / 79 }).collect()
        };
        for seed in 1..40 {
            let level = Level::ALL[seed % 3];
            let mut t = Turn::new(Mini::Kick, level, Hand::Right, &mut Rng::new(seed as u64 * 7919));
            t.shown(0);
            let mut live = MemSurface::new();
            t.draw(&mut live, &Text::default());
            let ideal = t.ideal();
            let (mut now, mut ends) = (100, vec![]);
            for (k, l) in ideal.iter().enumerate() {
                let (a, b) = (l[0], l[l.len() - 1]);
                assert_eq!(t.stroke(at(&l[..30], 300, now)), Step::Again);
                let l = match k { 0 => at(&[a, b], 400, now), 1 => at(l, 6000, now), _ => at(l, 700, now) };
                // In one go or in bits, the same is left on the page.
                if seed < 4 {
                    let mut once = MemSurface::new();
                    t.draw(&mut once, &Text::default());
                    assert!(once.pixels == live.pixels, "{seed} {k}");
                    t.ink(&mut once, &l, 0);
                    let mut shown = 0;
                    for to in (1..=l.len()).step_by(3).chain([l.len()]) {
                        let before = live.pixels.clone();
                        let r = t.ink(&mut live, &l[..to], shown);
                        shown = to - 1;
                        for (i, _) in before.iter().zip(&live.pixels).enumerate().filter(|(_, (a, b))| a != b) {
                            assert!(r.unwrap().has((i % SCREEN_W as usize) as i32, (i / SCREEN_W as usize) as i32));
                        }
                    }
                    assert!(once.pixels == live.pixels, "{seed} {k}");
                }
                now = l[l.len() - 1].ms;
                let step = t.stroke(l.clone());
                ends.push(t.shots[k].end);
                assert_eq!(step, if k == KICKS - 1 { Step::Over } else { Step::More });
                if step == Step::More {
                    // Too soon for another.
                    assert_eq!(t.stroke(at(&ideal[k + 1], 500, now + 300)), Step::More);
                    assert!(t.shots.len() == k + 1 && t.change(&mut live, now + 300, false).is_none());
                    now += 1400;
                    assert!(t.change(&mut live, now, false).is_some() && t.kick == k + 1);
                }
            }
            assert!(ends == [End::Wall, End::Saved, End::Goal, End::Goal, End::Goal], "{seed} {ends:?}");
            let s = t.score.unwrap();
            assert!((60..72).contains(&s.points) && s.note.starts_with("3 goals"), "{s:?}");
        }
    }
    #[test]
    fn no_jumping_to_the_finish() {
        let mut t = Turn::new(Mini::Puddles, Level::Big, Hand::Right, &mut Rng::new(5));
        t.shown(0);
        let way = t.ideal();
        let s = |l: &[P]| l.iter().map(|at| Sample { at: *at, pressure: 1, ms: 0 }).collect::<Vec<_>>();
        assert_eq!(t.stroke(s(&way[0])), Step::More);
        assert_eq!(t.stroke(s(&way[3])), Step::Again);
        assert_eq!(t.stroke(s(&way[1])), Step::More);
    }
    #[test]
    fn half_a_square_gets_another_go() {
        let mut t = Turn::new(Mini::Shapes, Level::Big, Hand::Right, &mut Rng::new(5));
        t.shown(0);
        let c = quarter(1);
        let side = resample(&[(c.0, c.1 - 180.0), (c.0, c.1 + 180.0)], 30).into_iter().map(|at| Sample { at, pressure: 1, ms: 0 }).collect();
        assert_eq!(t.stroke(side), Step::Again);
        assert!(t.hint().contains("whole square") && t.strokes.is_empty());
    }
    #[test]
    fn nothing_drawn_is_no_disaster() {
        for mini in Mini::ALL {
            let mut t = Turn::new(mini, Level::Big, Hand::Right, &mut Rng::new(77));
            t.finish();
            assert_eq!(t.score.as_ref().unwrap().points, 0, "{mini:?}");
            t.draw(&mut crate::fb::MemSurface::new(), &Text::default());
            assert!(t.log().contains("xyt"));
        }
    }
    #[test]
    fn a_straight_dash_through_the_minefield_goes_boom() {
        let mut t = Turn::new(Mini::Mines, Level::Big, Hand::Right, &mut Rng::new(5));
        let s = play(&mut t, vec![vec![START, FLAG]], 900.0);
        assert!(s.note.starts_with("BOOM") && s.points < 60, "{s:?}");
    }
    #[test]
    fn leaving_the_road_costs_and_short_cuts_do_not_count() {
        let new = || Turn::new(Mini::Race, Level::Medium, Hand::Right, &mut Rng::new(5));
        let road = new().ideal().remove(0);
        let clean = play(&mut new(), vec![road.clone()], 400.0);
        let mut wild = road.clone();
        for p in &mut wild[100..110] {
            p.1 += 70.0;
        }
        let crashed = play(&mut new(), vec![wild], 400.0);
        assert!(crashed.note.contains("1 crash") && crashed.points < clean.points, "{clean:?} {crashed:?}");
        let (a, b) = (road[0], road[road.len() - 1]);
        assert!(play(&mut new(), vec![vec![a, b]], 400.0).note.contains("did not reach"));
        // Lifting the pen on the way is fine.
        assert!(play(&mut new(), vec![road[..200].to_vec(), road[200..].to_vec()], 400.0).note.contains("never off"));
    }
    #[test]
    fn the_snail_stops_where_it_bumps() {
        let spiral = |n: f32| -> Vec<P> { (0..=1000).map(|i| i as f32 / 1000.0).map(|t| ((t * n * TAU).sin_cos(), t * 500.0)).map(|((s, c), r)| (MID.0 + c * r, MID.1 + s * r)).collect() };
        let (n, hit) = rings(&spiral(6.0));
        assert!((n - 6.0).abs() < 0.4 && hit.is_none(), "{n}");
        let mut bump = spiral(6.0);
        bump.push(MID);
        let (n, hit) = rings(&bump);
        assert!((n - 6.0).abs() < 0.6 && hit.is_some(), "{n} {hit:?}");
    }
    #[test]
    fn halves_add_up() {
        // As large as on the page.
        let round = &placed(&lines(FOOD[0]), MID, 4.8)[0];
        let half = cut(round, &[(MID.0, MID.1 - 260.0), (MID.0, MID.1 + 260.0)]);
        assert!(half.len() == 2 && (half[0] - 0.5).abs() < 0.01, "{half:?}");
        assert_eq!(cut(round, &[(MID.0, MID.1 - 100.0), (MID.0, MID.1 + 100.0)]).len(), 1);
    }
    #[test]
    fn one_go_for_each_part() {
        let mut t = Turn::new(Mini::Slice, Level::Big, Hand::Right, &mut Rng::new(5));
        t.shown(0);
        let s = |l: &[P]| l.iter().map(|at| Sample { at: *at, pressure: 1, ms: 0 }).collect::<Vec<_>>();
        let cuts = t.ideal();
        assert_eq!(t.stroke(s(&cuts[1])), Step::More);
        assert_eq!(t.stroke(s(&cuts[1])), Step::Again);
        assert_eq!(t.stroke(s(&cuts[0])), Step::More);
        assert_eq!(t.stroke(s(&cuts[2])), Step::Over);
    }
    #[test]
    fn a_missed_star_costs_only_itself() {
        let turn = |skip: &[usize], beside: f32, each: u64| {
            let mut t = Turn::new(Mini::Stars, Level::Big, Hand::Right, &mut Rng::new(7));
            t.shown(0);
            let l: Vec<P> = t.ideal()[0].iter().enumerate().filter(|(i, _)| !skip.contains(i)).map(|(_, p)| (p.0 + beside, p.1)).collect();
            t.stroke(l.iter().enumerate().map(|(i, p)| Sample { at: *p, pressure: 1, ms: each * (i as u64 + 1) }).collect());
            let hint = t.hint.clone();
            if !t.over() {
                t.finish();
            }
            (t.score.clone().unwrap().points as i32, hint)
        };
        let (quick, slow) = (turn(&[], 0.0, 1000).0, turn(&[], 0.0, 9000).0);
        assert!(quick > 95 && slow == 60, "{quick} {slow}");
        assert_eq!(turn(&[], 75.0, 1000).0, quick, "just beside is fine");
        let (one, hint) = turn(&[8], 0.0, 1000);
        assert!((50..60).contains(&one), "{one}");
        assert!(hint.contains("Number 9"), "{hint}");
        assert!(turn(&[5, 6, 7, 8], 0.0, 1000).0 < one);
    }

    #[test]
    fn scribbling_over_the_stars_does_not_pay() {
        let mut t = Turn::new(Mini::Stars, Level::Big, Hand::Right, &mut Rng::new(7));
        t.shown(0);
        // Up and down the page, again and again.
        let l = (0..600).map(|i| Sample { at: (100.0 + (i % 60) as f32 * 20.0, if i % 2 == 0 { 250.0 } else { 1450.0 }), pressure: 1, ms: i * 100 }).collect();
        t.stroke(l);
        if !t.over() {
            t.finish();
        }
        assert!(t.score.clone().unwrap().points <= 30, "{:?}", t.score);
    }

    #[test]
    fn colouring_has_to_be_neat_before_it_is_quick() {
        let new = || Turn::new(Mini::Colour, Level::Big, Hand::Right, &mut Rng::new(3));
        let mut t = new();
        let ideal = t.ideal();
        let neat = play(&mut t, ideal.clone(), 900.0).points;
        // All over the page, very fast.
        let mut t = new();
        let all = (0..40).map(|i| { let y = 300.0 + 29.0 * i as f32; if i % 2 == 0 { vec![(100.0, y), (1300.0, y)] } else { vec![(1300.0, y), (100.0, y)] } }).collect();
        let wild = play(&mut t, all, 6000.0).points;
        let mut t = new();
        let half = play(&mut t, ideal[..ideal.len() / 2].to_vec(), 900.0).points;
        let mut t = new();
        let none = play(&mut t, vec![], 900.0).points;
        assert!(neat > 80 && wild <= 32 && half < neat - 20 && none == 0, "{neat} {wild} {half} {none}");
    }

    #[test]
    fn the_clock_runs_only_while_drawing() {
        let mut t = Turn::new(Mini::Flash, Level::Small, Hand::Right, &mut Rng::new(5));
        t.shown(1000);
        assert!(t.left(2000).is_none());
        t.hide();
        t.shown(4000);
        t.shown(9000);
        assert_eq!((t.left(14_000), t.left(99_000)), (Some(30_000), Some(0)));
    }
}
