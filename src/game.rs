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
const HAND: Rect = Rect::new(SCREEN_W - 620, 30, 380, 90);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
}

pub struct Round {
    pub from: P,
    pub to: P,
    /// The best try so far; the summary shows this one.
    pub best: Option<(Vec<Sample>, Result)>,
    /// The try before this one.
    before: Option<Result>,
    /// The try on the screen.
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
    /// Not known yet: the player is asked first.
    pub hand: Option<Hand>,
    rng: Rng,
    text: Text,
}

const DIRECTIONS: [&str; 4] = ["across", "down to the right", "up and down", "up to the right"];

/// Which of the four directions a line runs in, as seen on the screen.
fn direction(from: P, to: P) -> usize {
    let deg = (to.1 - from.1).atan2(to.0 - from.0).to_degrees().rem_euclid(180.0);
    ((deg + 22.5) / 45.0) as usize % 4
}

/// The slant that suits a hand: the one the forearm swings along, which
/// rises towards the right for a right hand and is its mirror for a left.
fn easy_slant(hand: Hand) -> usize {
    if hand == Hand::Right { 3 } else { 1 }
}

fn targets(rng: &mut Rng, hand: Hand) -> Vec<Round> {
    // Every direction comes up at least twice, in random order, each a
    // little off true; the lines get longer as the game goes on.
    let mut dirs: Vec<usize> = (0..ROUNDS).map(|i| i % 4).collect();
    for i in (1..dirs.len()).rev() {
        dirs.swap(i, (rng.next() * (i + 1) as f32) as usize);
    }
    // Open with the slant that suits the hand, and keep the opposite one,
    // the hardest, out of the first three lines.
    let easy = easy_slant(hand);
    let first = dirs.iter().position(|d| *d == easy).unwrap_or(0);
    dirs.swap(0, first);
    for i in 1..3 {
        if dirs[i] == 4 - easy {
            let j = (3..ROUNDS).find(|j| dirs[*j] != 4 - easy).unwrap_or(i);
            dirs.swap(i, j);
        }
    }
    dirs.iter().enumerate().map(|(i, d)| {
        let angle = (*d as f32 * 45.0 + rng.next() * 30.0 - 15.0).to_radians();
        let length = 380.0 + 70.0 * i as f32;
        let (dx, dy) = (angle.cos() * length, angle.sin() * length);
        let x = FIELD.x as f32 + dx.abs() / 2.0 + rng.next() * (FIELD.w as f32 - dx.abs());
        let y = FIELD.y as f32 + dy.abs() / 2.0 + rng.next() * (FIELD.h as f32 - dy.abs());
        Round { from: (x - dx / 2.0, y - dy / 2.0), to: (x + dx / 2.0, y + dy / 2.0), best: None, before: None, done: None }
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

/// Three stars in a row centred on (cx, cy), `n` of them filled.
fn stars<S: Surface>(s: &mut S, cx: i32, cy: i32, r: i32, n: usize) {
    for i in 0..3 {
        let c = (cx as f32 + (i as f32 - 1.0) * r as f32 * 2.2, cy as f32);
        let tip = |k: usize| {
            let a = (k as f32 * 36.0 - 90.0).to_radians();
            let d = r as f32 * if k % 2 == 0 { 1.0 } else { 0.42 };
            (c.0 + a.cos() * d, c.1 + a.sin() * d)
        };
        for k in 0..10 {
            let (a, b) = (tip(k), tip(k + 1));
            line(s, a, b, 3, BLACK, 0);
            if i < n {
                // Lines from the middle to every point of the edge fill it.
                for j in 0..=2 * r {
                    let t = j as f32 / (2 * r) as f32;
                    line(s, c, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), 2, BLACK, 0);
                }
            }
        }
    }
}

/// A piece of live ink. Returns the area touched.
pub fn ink<S: Surface>(s: &mut S, a: P, b: P) -> Rect {
    line(s, a, b, PEN_W, BLACK, 0);
    let (x0, y0) = (a.0.min(b.0) as i32 - PEN_W, a.1.min(b.1) as i32 - PEN_W);
    Rect::new(x0, y0, (a.0 - b.0).abs() as i32 + 2 * PEN_W + 1, (a.1 - b.1).abs() as i32 + 2 * PEN_W + 1)
}

impl Game {
    pub fn new(seed: u64, hand: Option<Hand>) -> Self {
        let mut g = Game { rounds: Vec::new(), at: 0, hint: "", hand, rng: Rng::new(seed), text: Text::default() };
        g.restart();
        g
    }

    fn restart(&mut self) {
        self.rounds = self.hand.map_or(Vec::new(), |h| targets(&mut self.rng, h));
        self.at = 0;
        self.hint = "Join the dots in one stroke. Start at either one.";
    }

    /// Before the first line and at the end, the hand can be changed.
    fn hand_shown(&self) -> bool {
        self.hand.is_some() && (self.at == ROUNDS || (self.at == 0 && self.rounds[0].best.is_none()))
    }

    /// Whether the pen leaves ink now.
    pub fn drawing(&self) -> bool {
        self.rounds.get(self.at).is_some_and(|r| r.done.is_none())
    }

    pub fn on_button(&self, x: i32, y: i32) -> bool {
        inside(QUIT, x, y) || (self.hand_shown() && inside(HAND, x, y)) || (!self.drawing() && (inside(AGAIN, x, y) || inside(NEXT, x, y)))
    }

    /// The pen was lifted after drawing `stroke`. True if it was scored.
    pub fn stroke(&mut self, stroke: Vec<Sample>) -> bool {
        let Some(r) = self.rounds.get_mut(self.at) else { return false };
        match score(&stroke, r.from, r.to) {
            Some(result) => {
                if r.best.as_ref().is_none_or(|(_, b)| result.straight + result.aim > b.straight + b.aim) {
                    r.best = Some((stroke.clone(), result.clone()));
                }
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
        if !self.on_button(x, y) {
            return Tap::Nothing;
        }
        if self.hand.is_none() || inside(HAND, x, y) {
            let left = if self.hand.is_none() { inside(AGAIN, x, y) } else { self.hand == Some(Hand::Right) };
            self.hand = Some(if left { Hand::Left } else { Hand::Right });
            self.restart();
            return Tap::Redraw;
        }
        let over = self.at == ROUNDS;
        match (over, inside(AGAIN, x, y)) {
            (true, true) => return Tap::Quit,
            (true, false) => {
                self.restart();
                return Tap::Redraw;
            }
            (false, true) => {
                let r = &mut self.rounds[self.at];
                r.before = r.done.take().map(|d| d.1);
            }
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
        if self.hand.is_none() {
            self.text.centred(s, SCREEN_W / 2, 800, "Which hand do you draw with?", 80.0, BLACK);
            self.button(s, AGAIN, "Left");
            self.button(s, NEXT, "Right");
            return;
        }
        if self.hand_shown() {
            self.button(s, HAND, if self.hand == Some(Hand::Left) { "Left-handed" } else { "Right-handed" });
        }
        let Some(r) = self.rounds.get(self.at) else { return self.draw_summary(s) };
        self.text.draw(s, 90, 95, &format!("Line {} of {ROUNDS}", self.at + 1), 60.0, BLACK);
        if let Some((stroke, result)) = &r.done {
            for w in stroke.windows(2) {
                line(s, w[0].at, w[1].at, PEN_W, BLACK, 0);
            }
            // The true line goes on top, in grey, so that both stay visible.
            line(s, r.from, r.to, 3, grey16(9), 0);
            self.text.draw(s, 90, 1590, result.praise(r.before.as_ref()), 72.0, BLACK);
            self.text.draw(s, 90, 1665, &result.note, 54.0, BLACK);
            stars(s, 1210, 1585, 48, result.stars());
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
        let done: Vec<_> = self.rounds.iter().filter_map(|r| r.best.as_ref().map(|d| (direction(r.from, r.to), &d.1))).collect();
        let mean = |v: Vec<f32>| v.iter().sum::<f32>() / v.len().max(1) as f32;
        let mut out = Vec::new();
        let by: Vec<(f32, usize)> = (0..4)
            .filter(|d| done.iter().any(|(e, _)| e == d))
            .map(|d| (mean(done.iter().filter(|(e, _)| *e == d).map(|(_, r)| r.straight).collect()), d))
            .collect();
        let best = by.iter().copied().fold((f32::MIN, 0), |a, b| if b.0 > a.0 { b } else { a });
        let worst = by.iter().copied().fold((f32::MAX, 0), |a, b| if b.0 < a.0 { b } else { a });
        if best.0 - worst.0 >= 10.0 {
            out.push(format!("Your straightest lines go {}. To practise: {}.", DIRECTIONS[best.1], DIRECTIONS[worst.1]));
        } else {
            out.push("Just as straight in every direction!".to_string());
        }
        let over = mean(done.iter().map(|(_, r)| r.over).collect());
        if over.abs() >= 1.0 {
            out.push(format!("They tend to {} by {:.0} mm.", if over > 0.0 { "run past the dot" } else { "stop short" }, over.abs()));
        }
        out
    }

    fn draw_summary<S: Surface>(&self, s: &mut S) {
        let done: Vec<_> = self.rounds.iter().filter_map(|r| r.best.as_ref().map(|d| (r, d))).collect();
        let total: usize = done.iter().map(|(_, d)| d.1.stars()).sum();
        self.text.draw(s, 90, 95, "Your ten lines", 60.0, BLACK);
        self.text.draw(s, 90, 230, &format!("{total} stars out of {}", 3 * ROUNDS), 90.0, BLACK);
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
            stars(s, x + w / 2, y + 255, 22, result.stars());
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
            let hand = if seed % 2 == 0 { Hand::Left } else { Hand::Right };
            let t = targets(&mut Rng::new(seed * 7919), hand);
            assert_eq!(direction(t[0].from, t[0].to), easy_slant(hand));
            assert!(t[..3].iter().all(|r| direction(r.from, r.to) != 4 - easy_slant(hand)));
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
        let mut g = Game::new(5, None);
        assert!(!g.drawing());
        assert_eq!(g.tap(AGAIN.x + 5, AGAIN.y + 5), Tap::Redraw);
        assert!(g.hand == Some(Hand::Left) && g.drawing());
        assert_eq!(g.tap(HAND.x + 5, HAND.y + 5), Tap::Redraw);
        assert!(g.hand == Some(Hand::Right) && g.drawing());
        assert_eq!(g.tap(NEXT.x + 5, NEXT.y + 5), Tap::Nothing); // nothing drawn yet
        for i in 0..ROUNDS {
            assert_eq!(g.at, i);
            let (a, b) = (g.rounds[i].from, g.rounds[i].to);
            let s = |at, ms| Sample { at, pressure: 1, ms };
            assert!(!g.stroke(vec![s(a, 0), s((a.0 + 5.0, a.1), 9)]) && g.drawing());
            assert!(g.stroke(vec![s(a, 0), s(b, 500)]) && !g.drawing());
            if i == 0 {
                assert_eq!(g.tap(AGAIN.x + 5, AGAIN.y + 5), Tap::Redraw);
                // A worse second try does not replace the first.
                assert!(g.drawing() && g.stroke(vec![s(a, 0), s((b.0, b.1 + 60.0), 500)]));
                assert!(g.rounds[0].best.as_ref().unwrap().1.stars() == 3 && g.rounds[0].done.as_ref().unwrap().1.stars() < 3);
            }
            assert_eq!(g.tap(NEXT.x + 5, NEXT.y + 5), Tap::Redraw);
        }
        assert_eq!(g.advice(), ["Just as straight in every direction!"]);
        assert_eq!(g.tap(NEXT.x + 5, NEXT.y + 5), Tap::Redraw);
        assert!(g.at == 0 && g.drawing());
        assert_eq!(g.tap(QUIT.x + 5, QUIT.y + 5), Tap::Quit);
    }
}
