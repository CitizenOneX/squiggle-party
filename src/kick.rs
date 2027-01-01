//! Free kicks: a line from the ball into the goal, bent around a wall of
//! players and away from the keeper.

use crate::art::{ball, thick};
use crate::critters::{within, Sprite};
use crate::device::SCREEN_W;
use crate::fb::{Rect, Surface, BLACK, WHITE};
use crate::game::Rng;
use crate::score::{dist, resample, scale, Level, Sample, P};

/// The mouth of the goal.
pub const GOAL: Rect = Rect::new(252, 290, 900, 290);
const AIM: f32 = 430.0;
/// How far the keeper reaches without moving.
const KEEPER: f32 = 110.0;
/// Half a player of the wall, as far as the ball is concerned.
const MAN: P = (44.0, 96.0);
const APART: f32 = 86.0;
pub const KICKS: usize = 5;
/// All that changes from one kick to the next.
pub const FIELD: Rect = Rect::new(10, 212, SCREEN_W - 20, 1290);

pub const BALL: &str = "o5 E 50 50 45 45
    k M50 32 L67 44 L60 64 L40 64 L33 44 Z
    k M50 5 L62 12 L50 20 L38 12 Z
    k M93 38 L95 54 L84 50 L82 38 Z
    k M7 38 L5 54 L16 50 L18 38 Z
    k M76 87 L64 93 L66 80 L76 76 Z
    k M24 87 L36 93 L34 80 L24 76 Z";

/// One of the wall, holding on to what is dear.
const PLAYER: &str = "k M33 92 L47 92 L49 66 L51 66 L53 92 L67 92 L66 56 L34 56 Z
    o3 M30 30 C40 26 60 26 70 30 L68 60 L32 60 Z
    s5 M31 33 C24 46 32 54 48 57 M69 33 C76 46 68 54 52 57
    o3 E 50 15 12 13
    k M37 13 C37 -2 63 -2 63 13 C56 7 44 7 37 13 Z
    k E 46 16 1.8 2.2
    k E 54 16 1.8 2.2
    s2 M46 23 C48 21 52 21 54 23";

const GOALIE: &str = "s8 M50 46 L10 18 M50 46 L90 18
    o3 E 9 15 9 9
    o3 E 91 15 9 9
    k M36 38 L64 38 L62 72 L38 72 Z
    s8 M43 70 L34 96 M57 70 L66 96
    o3 E 50 22 13 14
    k M36 20 C36 2 64 2 64 20 C56 13 44 13 36 20 Z
    k E 45 23 2 2.5
    k E 55 23 2 2.5
    o2 E 50 30 3.5 2.5";

pub struct Art {
    man: Sprite,
    goalie: Sprite,
    ball: Sprite,
}

impl Default for Art {
    fn default() -> Art {
        Art { man: Sprite::new(PLAYER, 200.0), goalie: Sprite::new(GOALIE, 220.0), ball: Sprite::new(BALL, 46.0) }
    }
}

/// How a kick ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Goal,
    Saved,
    Wall,
    Over,
    Wide,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub end: End,
    /// Where the ball stopped, and where the keeper went.
    pub at: P,
    pub keeper: f32,
    /// How smooth the line was, 0 to 100, and how long it took (ms).
    pub smooth: f32,
    pub ms: u64,
}

impl Shot {
    pub fn points(&self) -> f32 {
        match self.end {
            End::Goal => 60.0 + 0.4 * self.smooth,
            End::Saved => 25.0,
            End::Over | End::Wide => 15.0,
            End::Wall => 5.0,
        }
    }
    pub fn said(&self) -> &'static str {
        match self.end {
            End::Goal if self.smooth >= 85.0 => "GOAL! What a curve! That was a Messi!",
            End::Goal if self.smooth < 35.0 => "GOAL! More messy than Messi, but it's in!",
            End::Goal => "GOAL!",
            End::Saved if self.ms > 900 => "Saved! A faster kick would beat the keeper.",
            End::Saved => "Saved! Aim further from the keeper.",
            End::Wall => "Bonk! Bend it around the wall.",
            End::Over => "Over the bar!",
            End::Wide => "Just wide!",
        }
    }
    pub fn word(&self) -> &'static str {
        match self.end {
            End::Goal => "GOAL!",
            End::Saved => "SAVED!",
            End::Wall => "BONK!",
            _ => "OOPS!",
        }
    }
}

/// One free kick: who stands where.
pub struct Scene {
    pub ball: P,
    keeper: f32,
    /// How far the keeper gets in a millisecond.
    fast: f32,
    pub wall: Vec<P>,
    /// A line that goes in.
    pub ideal: Vec<P>,
}

fn hits(wall: &[P], p: P, room: f32) -> bool {
    wall.iter().any(|m| ((p.0 - m.0) / (MAN.0 + room)).powi(2) + ((p.1 - m.1) / (MAN.1 + room)).powi(2) < 1.0)
}

impl Scene {
    /// The `i`th kick. No straight line goes in, and a bent one does.
    pub fn new(level: Level, i: usize, rng: &mut Rng) -> Scene {
        let fast = [0.20, 0.24, 0.28][level as usize] * (1.0 + 0.08 * i as f32);
        loop {
            let from = (rng.between(430.0, 974.0), 1330.0);
            // The side that the keeper leaves open.
            let open = if rng.below(2) == 0 { 1.0 } else { -1.0 };
            let mid = SCREEN_W as f32 / 2.0;
            let keeper = mid - open * rng.between(255.0, 310.0);
            let f = rng.between(0.42, 0.55);
            let y = from.1 + (AIM - from.1) * f;
            let (near, far) = (keeper + open * KEEPER, mid + open * 450.0);
            let [a, b] = [near, far].map(|x| from.0 + (x - from.0) * f);
            let n = (((a - b).abs() + 20.0) / APART).ceil();
            let mut wall: Vec<P> = (0..n as usize).map(|k| ((a + b) / 2.0 + (k as f32 - (n - 1.0) / 2.0) * APART, y)).collect();
            // And later one more, by himself.
            if i + level as usize >= 3 {
                let x = far + open * rng.between(-330.0, 120.0);
                wall.push((x, from.1 + (AIM - from.1) * 0.71));
                if wall[..n as usize].iter().any(|m| (m.0 - x).abs() < 130.0) {
                    continue;
                }
            }
            if wall.iter().any(|m| !(90.0..1314.0).contains(&m.0)) {
                continue;
            }
            let straight = |x: f32| (0..=100).map(|k| k as f32 / 100.0).any(|t| hits(&wall, (from.0 + (x - from.0) * t, from.1 + (AIM - from.1) * t), 0.0));
            if (0..=90).map(|k| 252.0 + 10.0 * k as f32).any(|x| (x - keeper).abs() > KEEPER + fast * 450.0 && !straight(x)) {
                continue;
            }
            let to = (mid + open * 375.0, AIM);
            let bent = |c: f32| -> Vec<P> {
                let via = ((from.0 + to.0) / 2.0 + c, (from.1 + to.1) / 2.0);
                (0..=60).map(|k| k as f32 / 60.0).map(|t| {
                    let q = |a: f32, b: f32, c: f32| a * (1.0 - t) * (1.0 - t) + 2.0 * b * t * (1.0 - t) + c * t * t;
                    (q(from.0, via.0, to.0), q(from.1, via.1, to.1))
                }).collect()
            };
            let ideal = (4..32).flat_map(|k| [25.0 * k as f32, -25.0 * k as f32]).map(bent)
                .find(|l| l.iter().all(|p| !hits(&wall, *p, 34.0) && (90.0..1314.0).contains(&p.0)));
            if let Some(ideal) = ideal {
                return Scene { ball: from, keeper, fast, wall, ideal };
            }
        }
    }

    /// What becomes of a kick. None if it stops short of the goal.
    pub fn kick(&self, l: &[Sample]) -> Option<Shot> {
        let pts: Vec<P> = l.iter().map(|s| s.at).collect();
        // The pen may rest on the ball before the run.
        let off = l.iter().position(|s| dist(s.at, pts[0]) > 30.0).unwrap_or(0);
        let ms = l[l.len() - 1].ms.saturating_sub(l[off.saturating_sub(1)].ms);
        // A quick line of the family is off by 0.3 to 0.7, a wandering one by 2.
        let smooth = scale(rough(&pts), 0.25, 1.8);
        let shot = |end, at, keeper| Some(Shot { end, at, keeper, smooth, ms });
        for w in pts.windows(2) {
            let n = (dist(w[0], w[1]) / 8.0).ceil().max(1.0);
            for k in 0..=n as usize {
                let t = k as f32 / n;
                let p = (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
                if hits(&self.wall, p, 0.0) {
                    return shot(End::Wall, p, self.keeper);
                }
            }
        }
        let at = pts[pts.len() - 1];
        if at.1 > (GOAL.y + GOAL.h) as f32 {
            return None;
        }
        let way = at.0 - self.keeper;
        let reach = self.fast * ms as f32;
        let keeper = self.keeper + way.clamp(-reach, reach);
        if at.0 < GOAL.x as f32 || at.0 > (GOAL.x + GOAL.w) as f32 {
            shot(End::Wide, at, keeper)
        } else if at.1 < GOAL.y as f32 - 15.0 {
            shot(End::Over, at, keeper)
        } else if way.abs() < KEEPER + reach {
            shot(End::Saved, at, keeper)
        } else {
            shot(End::Goal, at, keeper)
        }
    }

    /// All but the ball, as far as it is in `part`.
    pub fn draw<S: Surface>(&self, s: &mut S, art: &Art, shot: Option<&Shot>, part: Rect) {
        let (x0, y0, x1, y1) = (GOAL.x, GOAL.y, GOAL.x + GOAL.w, GOAL.y + GOAL.h);
        if part.y < y1 + 20 && part.y + part.h > y0 - 20 {
            for x in (x0 + 45..x1).step_by(45) {
                s.fill(Rect::new(x, y0, 2, y1 - y0), BLACK);
            }
            for y in (y0 + 41..y1).step_by(41) {
                s.fill(Rect::new(x0, y, x1 - x0, 2), BLACK);
            }
            for r in [Rect::new(x0 - 12, y0 - 12, 12, y1 - y0 + 12), Rect::new(x1, y0 - 12, 12, y1 - y0 + 12), Rect::new(x0 - 12, y0 - 12, x1 - x0 + 24, 12)] {
                s.fill(r, BLACK);
            }
            s.fill(Rect::new(60, y1, SCREEN_W - 120, 4), BLACK);
        }
        for (p, sprite) in std::iter::once((shot.map_or(self.keeper, |s| s.keeper), AIM + 45.0)).map(|p| (p, &art.goalie)).chain(self.wall.iter().map(|m| (*m, &art.man))) {
            if within(part, p, 125.0) {
                sprite.draw(s, p);
            }
        }
    }
}

/// How the kicks went so far: a ball for a goal, a cross for none.
pub fn tally<S: Surface>(s: &mut S, art: &Art, shots: &[Shot]) {
    for i in 0..KICKS {
        let (x, y) = (SCREEN_W as f32 / 2.0 + (i as f32 - 2.0) * 84.0, 1462.0);
        match shots.get(i).map(|s| s.end) {
            Some(End::Goal) => art.ball.draw(s, (x, y)),
            Some(_) => [-1.0, 1.0].into_iter().for_each(|k| thick(s, &[(x - 15.0, y - 15.0 * k), (x + 15.0, y + 15.0 * k)], 6.0, BLACK)),
            None => {
                ball(s, (x, y), 9.0, BLACK);
                ball(s, (x, y), 6.0, WHITE);
            }
        }
    }
}

/// How far a line is from the nearest smooth one, in percent of its length.
/// Smooth is what a cubic can follow: one bend, or two gentle ones.
pub fn rough(pts: &[P]) -> f32 {
    const N: usize = 60;
    let long: f32 = pts.windows(2).map(|w| dist(w[0], w[1])).sum();
    if long < 1.0 {
        return 100.0;
    }
    let pts = resample(pts, N);
    let n = pts.len();
    // Polynomials that do not overlap, so that each can be taken out by itself.
    let mut basis: Vec<Vec<f32>> = Vec::new();
    for e in 0..4 {
        let mut v: Vec<f32> = (0..n).map(|i| (2.0 * i as f32 / (n - 1) as f32 - 1.0).powi(e)).collect();
        for b in &basis {
            let k: f32 = v.iter().zip(b).map(|(x, y)| x * y).sum();
            v.iter_mut().zip(b).for_each(|(x, y)| *x -= k * y);
        }
        let size = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        v.iter_mut().for_each(|x| *x /= size);
        basis.push(v);
    }
    let left = |mut v: Vec<f32>| -> f32 {
        for b in &basis {
            let k: f32 = v.iter().zip(b).map(|(x, y)| x * y).sum();
            v.iter_mut().zip(b).for_each(|(x, y)| *x -= k * y);
        }
        v.iter().map(|x| x * x).sum()
    };
    let off = left(pts.iter().map(|p| p.0).collect()) + left(pts.iter().map(|p| p.1).collect());
    100.0 * (off / n as f32).sqrt() / long
}
