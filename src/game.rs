//! Ten lines between pairs of dots, then a summary. Holds the state and
//! draws it; knows nothing of the tablet's devices.

use crate::device::{SCREEN_H, SCREEN_W};
use crate::fb::{grey16, Rect, Surface, BLACK, WHITE};
use crate::score::{score, Result, Sample, P};
use crate::text::Text;

pub const ROUNDS: usize = 10;
/// Where lines are drawn; text and buttons stay outside it.
const FIELD: Rect = Rect::new(90, 190, SCREEN_W - 180, 1310);
const QUIT: Rect = Rect::new(SCREEN_W - 210, 30, 180, 90);
const AGAIN: Rect = Rect::new(90, 1710, 560, 120);
const NEXT: Rect = Rect::new(754, 1710, 560, 120);
const PEN_W: i32 = 5;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }
    /// 0 up to but not including 1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

pub struct Round {
    pub from: P,
    pub to: P,
    pub done: Option<(Vec<Sample>, Result)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    Nothing,
    /// The screen must be drawn again.
    Redraw,
    Quit,
}

pub struct Game {
    pub rounds: Vec<Round>,
    /// `ROUNDS` once the summary is showing.
    pub at: usize,
    hint: &'static str,
    rng: Rng,
    text: Text,
}

const DIRECTIONS: [&str; 4] = ["across", "falling", "down", "rising"];

/// Which of the four directions a line runs in, as seen on the screen.
fn direction(from: P, to: P) -> usize {
    let deg = (to.1 - from.1).atan2(to.0 - from.0).to_degrees().rem_euclid(180.0);
    ((deg + 22.5) / 45.0) as usize % 4
}

fn targets(rng: &mut Rng) -> Vec<Round> {
    // Every direction comes up at least twice, in random order, each a
    // little off true; the lines get longer as the game goes on.
    let mut dirs: Vec<usize> = (0..ROUNDS).map(|i| i % 4).collect();
    for i in (1..dirs.len()).rev() {
        dirs.swap(i, (rng.next() * (i + 1) as f32) as usize);
    }
    dirs.iter().enumerate().map(|(i, d)| {
        let angle = (*d as f32 * 45.0 + rng.next() * 30.0 - 15.0).to_radians();
        let length = 380.0 + 70.0 * i as f32;
        let (dx, dy) = (angle.cos() * length, angle.sin() * length);
        let x = FIELD.x as f32 + dx.abs() / 2.0 + rng.next() * (FIELD.w as f32 - dx.abs());
        let y = FIELD.y as f32 + dy.abs() / 2.0 + rng.next() * (FIELD.h as f32 - dy.abs());
        Round { from: (x - dx / 2.0, y - dy / 2.0), to: (x + dx / 2.0, y + dy / 2.0), done: None }
    }).collect()
}

fn inside(r: Rect, x: i32, y: i32) -> bool {
    x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}

/// A line of square dabs; `dash` is the length of dashes and gaps (0: solid).
fn line<S: Surface>(s: &mut S, a: P, b: P, w: i32, colour: u16, dash: i32) {
    let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil().max(1.0) as i32;
    for i in (0..=n).filter(|i| dash == 0 || i / dash % 2 == 0) {
        let t = i as f32 / n as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        s.fill(Rect::new(x.round() as i32 - w / 2, y.round() as i32 - w / 2, w, w), colour);
    }
}

fn disc<S: Surface>(s: &mut S, c: P, r: i32, colour: u16) {
    for dy in -r..=r {
        let half = ((r * r - dy * dy) as f32).sqrt() as i32;
        s.fill(Rect::new(c.0 as i32 - half, c.1 as i32 + dy, 2 * half + 1, 1), colour);
    }
}

/// A piece of live ink. Returns the area touched.
pub fn ink<S: Surface>(s: &mut S, a: P, b: P) -> Rect {
    line(s, a, b, PEN_W, BLACK, 0);
    let (x0, y0) = (a.0.min(b.0) as i32 - PEN_W, a.1.min(b.1) as i32 - PEN_W);
    Rect::new(x0, y0, (a.0 - b.0).abs() as i32 + 2 * PEN_W + 1, (a.1 - b.1).abs() as i32 + 2 * PEN_W + 1)
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Game { rounds: targets(&mut rng), at: 0, hint: "Join the dots in one stroke.", rng, text: Text::default() }
    }

    /// Whether the pen leaves ink now.
    pub fn drawing(&self) -> bool {
        self.rounds.get(self.at).is_some_and(|r| r.done.is_none())
    }

    pub fn on_button(&self, x: i32, y: i32) -> bool {
        inside(QUIT, x, y) || (!self.drawing() && (inside(AGAIN, x, y) || inside(NEXT, x, y)))
    }

    /// The pen was lifted after drawing `stroke`. True if it was scored.
    pub fn stroke(&mut self, stroke: Vec<Sample>) -> bool {
        let Some(r) = self.rounds.get_mut(self.at) else { return false };
        match score(&stroke, r.from, r.to) {
            Some(result) => {
                r.done = Some((stroke, result));
                true
            }
            None => {
                self.hint = "Too short: go from one dot to the other in one stroke.";
                false
            }
        }
    }

    pub fn tap(&mut self, x: i32, y: i32) -> Tap {
        if inside(QUIT, x, y) {
            return Tap::Quit;
        }
        if self.drawing() || !self.on_button(x, y) {
            return Tap::Nothing;
        }
        let over = self.at == ROUNDS;
        match (over, inside(AGAIN, x, y)) {
            (true, true) => return Tap::Quit,
            (true, false) => {
                self.rounds = targets(&mut self.rng);
                self.at = 0;
            }
            (false, true) => self.rounds[self.at].done = None,
            (false, false) => self.at += 1,
        }
        self.hint = "";
        Tap::Redraw
    }

    fn button<S: Surface>(&self, s: &mut S, r: Rect, label: &str) {
        s.fill(r, BLACK);
        s.fill(Rect::new(r.x + 3, r.y + 3, r.w - 6, r.h - 6), WHITE);
        self.text.centred(s, r.x + r.w / 2, r.y + r.h / 2 + 17, label, 54.0, BLACK);
    }

    pub fn draw<S: Surface>(&self, s: &mut S) {
        s.fill(Rect::new(0, 0, SCREEN_W, SCREEN_H), WHITE);
        self.button(s, QUIT, "Quit");
        let Some(r) = self.rounds.get(self.at) else { return self.draw_summary(s) };
        self.text.draw(s, 90, 95, &format!("Line {} of {ROUNDS}", self.at + 1), 60.0, BLACK);
        if let Some((stroke, result)) = &r.done {
            for w in stroke.windows(2) {
                line(s, w[0].at, w[1].at, PEN_W, BLACK, 0);
            }
            // The true line goes on top, in grey, so that both stay visible.
            line(s, r.from, r.to, 3, grey16(9), 0);
            self.text.draw(s, 90, 1590, &result.note, 64.0, BLACK);
            let scores = format!("Straight {:.0}     Aim {:.0}     {:.0} mm/s", result.straight, result.aim, result.mm_per_s);
            self.text.draw(s, 90, 1665, &scores, 54.0, BLACK);
            self.button(s, AGAIN, "Try again");
            self.button(s, NEXT, if self.at + 1 == ROUNDS { "Results" } else { "Next" });
        } else {
            self.text.draw(s, 90, 1665, self.hint, 54.0, BLACK);
        }
        for p in [r.from, r.to] {
            disc(s, p, 11, BLACK);
        }
    }

    /// What the whole game says about the player's lines.
    pub fn advice(&self) -> Vec<String> {
        let done: Vec<_> = self.rounds.iter().filter_map(|r| r.done.as_ref().map(|d| (direction(r.from, r.to), &d.1))).collect();
        let mean = |v: Vec<f32>| v.iter().sum::<f32>() / v.len().max(1) as f32;
        let mut out = Vec::new();
        let by: Vec<(f32, usize)> = (0..4)
            .filter(|d| done.iter().any(|(e, _)| e == d))
            .map(|d| (mean(done.iter().filter(|(e, _)| *e == d).map(|(_, r)| r.straight).collect()), d))
            .collect();
        let best = by.iter().copied().fold((f32::MIN, 0), |a, b| if b.0 > a.0 { b } else { a });
        let worst = by.iter().copied().fold((f32::MAX, 0), |a, b| if b.0 < a.0 { b } else { a });
        if best.0 - worst.0 >= 10.0 {
            out.push(format!("Straightest: {}. Practise: {}.", DIRECTIONS[best.1], DIRECTIONS[worst.1]));
        } else {
            out.push("Equally straight in every direction.".to_string());
        }
        let over = mean(done.iter().map(|(_, r)| r.over).collect());
        if over.abs() >= 1.0 {
            out.push(format!("Your lines tend to end {:.0} mm too {}.", over.abs(), if over > 0.0 { "long" } else { "short" }));
        }
        out
    }

    fn draw_summary<S: Surface>(&self, s: &mut S) {
        let done: Vec<_> = self.rounds.iter().filter_map(|r| r.done.as_ref().map(|d| (r, d))).collect();
        let n = done.len().max(1) as f32;
        let straight = done.iter().map(|(_, d)| d.1.straight).sum::<f32>() / n;
        let aim = done.iter().map(|(_, d)| d.1.aim).sum::<f32>() / n;
        self.text.draw(s, 90, 95, "Your ten lines", 60.0, BLACK);
        self.text.draw(s, 90, 230, &format!("Straight {straight:.0}     Aim {aim:.0}"), 90.0, BLACK);
        for (i, line) in self.advice().iter().enumerate() {
            self.text.draw(s, 90, 320 + 70 * i as i32, line, 54.0, BLACK);
        }
        let (w, h) = (408, 300);
        for (i, (r, (stroke, result))) in done.iter().enumerate() {
            let (x, y) = (90 + (i as i32 % 3) * w, 440 + (i as i32 / 3) * h);
            // Each line on the same scale, centred in its cell.
            let k = 0.2;
            let mid = ((r.from.0 + r.to.0) / 2.0, (r.from.1 + r.to.1) / 2.0);
            let to = |p: P| (x as f32 + w as f32 / 2.0 + (p.0 - mid.0) * k, y as f32 + 120.0 + (p.1 - mid.1) * k);
            line(s, to(r.from), to(r.to), 3, grey16(10), 0);
            for p in stroke.windows(2) {
                line(s, to(p[0].at), to(p[1].at), 2, BLACK, 0);
            }
            self.text.centred(s, x + w / 2, y + 270, &format!("straight {:.0}, aim {:.0}", result.straight, result.aim), 40.0, BLACK);
        }
        self.button(s, AGAIN, "Quit");
        self.button(s, NEXT, "Play again");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_fit_the_field_and_cover_every_direction() {
        for seed in 1..500 {
            let t = targets(&mut Rng::new(seed * 7919));
            for d in 0..4 {
                assert!(t.iter().filter(|r| direction(r.from, r.to) == d).count() >= 2);
            }
            for p in t.iter().flat_map(|r| [r.from, r.to]) {
                assert!(inside(Rect::new(FIELD.x - 1, FIELD.y - 1, FIELD.w + 2, FIELD.h + 2), p.0 as i32, p.1 as i32), "{p:?}");
            }
        }
    }
    #[test]
    fn a_game_from_start_to_finish() {
        let mut g = Game::new(5);
        assert_eq!(g.tap(NEXT.x + 5, NEXT.y + 5), Tap::Nothing); // nothing drawn yet
        for i in 0..ROUNDS {
            assert_eq!(g.at, i);
            let (a, b) = (g.rounds[i].from, g.rounds[i].to);
            let s = |at, ms| Sample { at, pressure: 1, ms };
            assert!(!g.stroke(vec![s(a, 0), s((a.0 + 5.0, a.1), 9)]) && g.drawing());
            assert!(g.stroke(vec![s(a, 0), s(b, 500)]) && !g.drawing());
            if i == 0 {
                assert_eq!(g.tap(AGAIN.x + 5, AGAIN.y + 5), Tap::Redraw);
                assert!(g.drawing() && g.stroke(vec![s(a, 0), s(b, 500)]));
            }
            assert_eq!(g.tap(NEXT.x + 5, NEXT.y + 5), Tap::Redraw);
        }
        assert_eq!(g.advice(), ["Equally straight in every direction."]);
        assert_eq!(g.tap(NEXT.x + 5, NEXT.y + 5), Tap::Redraw);
        assert!(g.at == 0 && g.drawing());
        assert_eq!(g.tap(QUIT.x + 5, QUIT.y + 5), Tap::Quit);
    }
}
