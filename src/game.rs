//! Ten lines between pairs of dots, then a summary. Holds the state and
//! draws it; knows nothing of the tablet's devices.

use crate::device::{SCREEN_H, SCREEN_W};
use crate::fb::{grey16, Rect, Surface, BLACK, WHITE};
use crate::players::{Hand, Played, Player, MOST};
use crate::score::{score, way, Exercise, Level, Result, Sample, P};
use crate::text::Text;

pub const ROUNDS: usize = 10;
/// Where lines are drawn; text and buttons stay outside it.
const FIELD: Rect = Rect::new(90, 190, SCREEN_W - 180, 1310);
const QUIT: Rect = Rect::new(SCREEN_W - 210, 30, 180, 90);
const HAND: Rect = Rect::new(SCREEN_W - 620, 30, 380, 90);
/// Top left, on the screen after the players.
const CHANGE: Rect = Rect::new(90, 30, 300, 90);
const BACK: Rect = Rect::new(SCREEN_W - 420, 30, 180, 90);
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
    /// The first try: the truest measure of skill.
    pub first: Option<Result>,
    pub tries: usize,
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
    /// A ghost line's dots are showing, and the pen does nothing yet.
    looking: bool,
    players: Vec<Player>,
    /// Which of them is playing; None while choosing.
    player: Option<usize>,
    /// The hand in use: the player's own to begin with, but either can be trained.
    pub hand: Hand,
    /// Every finished game, oldest first.
    history: Vec<Played>,
    /// The best earlier game like the one just finished.
    best_before: Option<usize>,
    /// These two are None while the player is choosing.
    pub exercise: Option<Exercise>,
    pub level: Option<Level>,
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

fn targets(rng: &mut Rng, hand: Hand, level: Level) -> Vec<Round> {
    let (shortest, step) = match level { Level::Big => (320.0, 35.0), Level::Medium => (380.0, 50.0), Level::Small => (380.0, 70.0) };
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
        let length = shortest + step * i as f32;
        let (dx, dy) = (angle.cos() * length, angle.sin() * length);
        let x = FIELD.x as f32 + dx.abs() / 2.0 + rng.next() * (FIELD.w as f32 - dx.abs());
        let y = FIELD.y as f32 + dy.abs() / 2.0 + rng.next() * (FIELD.h as f32 - dy.abs());
        Round { from: (x - dx / 2.0, y - dy / 2.0), to: (x + dx / 2.0, y + dy / 2.0), first: None, tries: 0, best: None, before: None, done: None }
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

/// One end of a line: a target to land in, or at the small size a point.
fn dot<S: Surface>(s: &mut S, c: P, exercise: Exercise, level: Level) {
    let r = level.radius(exercise);
    if r < 10 {
        return disc(s, c, r, BLACK);
    }
    // A ring, so that the ink inside it stays visible.
    for i in 0..r * 8 {
        let a = i as f32 * std::f32::consts::TAU / (r * 8) as f32;
        s.fill(Rect::new((c.0 + a.cos() * r as f32) as i32 - 2, (c.1 + a.sin() * r as f32) as i32 - 2, 4, 4), BLACK);
    }
}

fn player_button(i: usize) -> Rect {
    Rect::new(90 + 627 * (i as i32 % 2), 340 + 330 * (i as i32 / 2), 597, 290)
}

/// The big buttons of the two choosing screens.
fn choice(i: usize) -> Rect {
    Rect::new(90, 380 + 420 * i as i32, SCREEN_W - 180, 360)
}

/// A piece of live ink. Returns the area touched.
pub fn ink<S: Surface>(s: &mut S, a: P, b: P) -> Rect {
    line(s, a, b, PEN_W, BLACK, 0);
    let (x0, y0) = (a.0.min(b.0) as i32 - PEN_W, a.1.min(b.1) as i32 - PEN_W);
    Rect::new(x0, y0, (a.0 - b.0).abs() as i32 + 2 * PEN_W + 1, (a.1 - b.1).abs() as i32 + 2 * PEN_W + 1)
}

impl Game {
    /// Without players, one right-handed player without a name.
    pub fn new(seed: u64, mut players: Vec<Player>, history: Vec<Played>) -> Self {
        if players.is_empty() {
            players.push(Player { name: String::new(), hand: Hand::Right });
        }
        players.truncate(MOST);
        let player = (players.len() == 1).then_some(0);
        let hand = players[0].hand;
        Game { rounds: Vec::new(), at: 0, hint: "", looking: false, players, player, hand, history, best_before: None, exercise: None, level: None, rng: Rng::new(seed), text: Text::default() }
    }

    fn restart(&mut self) {
        self.rounds = self.level.map_or(Vec::new(), |l| targets(&mut self.rng, self.hand, l));
        self.at = 0;
        self.hint = "Join the dots in one stroke. Start at either one.";
        self.look();
    }

    pub fn player_name(&self) -> &str {
        self.player.map_or("", |i| &self.players[i].name)
    }

    /// Games like the one being chosen or played, for comparing.
    fn like(&self, level: Level) -> impl Iterator<Item = &Played> {
        let like = self.exercise.map(|exercise| Played { player: self.player_name().to_string(), hand: self.hand, exercise, level, stars: 0, first: 0 });
        self.history.iter().filter(move |g| like.as_ref().is_some_and(|l| l.like(g)))
    }

    /// Put the game just finished in the history.
    fn record(&mut self) {
        let (Some(exercise), Some(level)) = (self.exercise, self.level) else { return };
        self.best_before = self.like(level).map(|g| g.first).max();
        let stars = self.rounds.iter().filter_map(|r| r.best.as_ref()).map(|(_, b)| b.stars()).sum();
        let first = self.rounds.iter().filter(|r| r.first.as_ref().is_some_and(|f| f.stars() == 3)).count();
        self.history.push(Played { player: self.player_name().to_string(), hand: self.hand, exercise, level, stars, first });
    }

    /// The finished games, for the caller to keep the new ones.
    pub fn history(&self) -> &[Played] {
        &self.history
    }

    /// A ghost line starts with a look at its dots.
    fn look(&mut self) {
        self.looking = self.exercise == Some(Exercise::Ghost) && self.at < ROUNDS;
        if self.looking {
            self.hint = "Look where the dots are. They will disappear...";
        }
    }

    /// How long the dots now on the screen stay, if they are to disappear.
    pub fn look_ms(&self) -> Option<u64> {
        self.level.filter(|_| self.looking).map(Level::look_ms)
    }

    pub fn hide(&mut self) {
        self.looking = false;
        self.hint = "Now draw the line that joined them.";
    }

    fn choosing_level(&self) -> bool {
        self.exercise.is_some() && self.level.is_none()
    }

    /// The result of a line, or the summary, is showing.
    fn finished(&self) -> bool {
        self.level.is_some() && self.rounds.get(self.at).is_none_or(|r| r.done.is_some())
    }

    /// Whether the pen leaves ink now.
    pub fn drawing(&self) -> bool {
        !self.looking && self.rounds.get(self.at).is_some_and(|r| r.done.is_none())
    }

    pub fn on_button(&self, x: i32, y: i32) -> bool {
        if inside(QUIT, x, y) {
            return true;
        }
        if self.choosing_level() {
            return inside(BACK, x, y) || (0..3).any(|i| inside(choice(i), x, y));
        }
        if self.player.is_none() {
            return (0..self.players.len()).any(|i| inside(player_button(i), x, y));
        }
        if self.exercise.is_none() {
            return inside(HAND, x, y) || (self.players.len() > 1 && inside(CHANGE, x, y)) || (0..2).any(|i| inside(choice(i), x, y));
        }
        self.finished() && (inside(AGAIN, x, y) || inside(NEXT, x, y))
    }

    /// The pen was lifted after drawing `stroke`. True if it was scored.
    pub fn stroke(&mut self, stroke: Vec<Sample>) -> bool {
        let Some(r) = self.rounds.get_mut(self.at) else { return false };
        let (Some(exercise), Some(level)) = (self.exercise, self.level) else { return false };
        match score(&stroke, r.from, r.to, exercise, level) {
            Some(result) => {
                r.tries += 1;
                r.first.get_or_insert_with(|| result.clone());
                if r.best.as_ref().is_none_or(|(_, b)| (result.stars(), result.straight + result.aim) > (b.stars(), b.straight + b.aim)) {
                    r.best = Some((stroke.clone(), result.clone()));
                }
                r.done = Some((stroke, result));
                true
            }
            None => {
                self.hint = "Too short: draw the whole line in one stroke.";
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
        if self.player.is_none() {
            self.player = (0..self.players.len()).find(|i| inside(player_button(*i), x, y));
            self.hand = self.player.map_or(self.hand, |i| self.players[i].hand);
            return Tap::Redraw;
        }
        if self.exercise.is_none() {
            if inside(HAND, x, y) {
                self.hand = self.hand.other();
            } else if inside(CHANGE, x, y) {
                self.player = None;
            } else {
                self.exercise = (0..2).find(|i| inside(choice(*i), x, y)).map(|i| Exercise::ALL[i]);
            }
            return Tap::Redraw;
        }
        if self.level.is_none() {
            if inside(BACK, x, y) {
                self.exercise = None;
            } else {
                self.level = (0..3).find(|i| inside(choice(*i), x, y)).map(|i| Level::ALL[i]);
                self.restart();
            }
            return Tap::Redraw;
        }
        let over = self.at == ROUNDS;
        match (over, inside(AGAIN, x, y)) {
            (true, true) => {
                (self.exercise, self.level) = (None, None);
                return Tap::Redraw;
            }
            (true, false) => {
                self.restart();
                return Tap::Redraw;
            }
            (false, true) => {
                let r = &mut self.rounds[self.at];
                r.before = r.done.take().map(|d| d.1);
            }
            (false, false) => {
                self.at += 1;
                if self.at == ROUNDS {
                    self.record();
                }
            }
        }
        self.hint = "";
        self.look();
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
        let Some(player) = self.player else {
            self.text.draw(s, 90, 260, "Who is drawing?", 90.0, BLACK);
            for (i, p) in self.players.iter().enumerate() {
                let r = player_button(i);
                self.button(s, r, "");
                let px = self.text.fit(&p.name, 150.0, r.w - 40);
                self.text.centred(s, r.x + r.w / 2, r.y + r.h / 2 + (px / 3.0) as i32, &p.name, px, BLACK);
            }
            return;
        };
        let player = &self.players[player];
        let Some(exercise) = self.exercise else {
            self.text.draw(s, 90, 260, "What shall we draw?", 90.0, BLACK);
            self.button(s, HAND, if self.hand == Hand::Left { "Left hand" } else { "Right hand" });
            if self.players.len() > 1 {
                let label = format!("Not {}?", player.name);
                self.button(s, CHANGE, "");
                self.text.centred(s, CHANGE.x + CHANGE.w / 2, 92, &label, self.text.fit(&label, 54.0, CHANGE.w - 30), BLACK);
            }
            if self.hand != player.hand {
                self.text.draw(s, 90, 335, "Training the other hand: take it slowly.", 48.0, BLACK);
            }
            for (i, e) in Exercise::ALL.iter().enumerate() {
                let r = choice(i);
                let y = (r.y + r.h / 2) as f32;
                self.button(s, r, "");
                self.text.draw(s, r.x + 60, y as i32 + 22, e.name(), 72.0, BLACK);
                match e {
                    Exercise::Dots => line(s, (760.0, y), (1180.0, y), PEN_W, BLACK, 0),
                    Exercise::Ghost => line(s, (760.0, y), (1180.0, y), 4, grey16(9), 16),
                }
                for x in [760.0, 1180.0] {
                    disc(s, (x, y), 12, if *e == Exercise::Dots { BLACK } else { grey16(9) });
                }
            }
            return;
        };
        let Some(level) = self.level else {
            self.text.draw(s, 90, 95, exercise.name(), 60.0, BLACK);
            self.text.draw(s, 90, 260, "Choose your dots", 90.0, BLACK);
            self.button(s, BACK, "Back");
            let last = Level::ALL.into_iter().filter(|l| self.like(*l).next().is_some()).max_by_key(|l| {
                self.history.iter().rposition(|g| self.like(*l).any(|h| std::ptr::eq(h, g)))
            });
            for (i, l) in Level::ALL.iter().enumerate() {
                let r = choice(i);
                self.button(s, r, "");
                self.text.draw(s, r.x + 60, r.y + r.h / 2 + 22, l.name(), 72.0, BLACK);
                if let Some(best) = self.like(*l).map(|g| g.first).max() {
                    self.text.draw(s, r.x + 60, r.y + r.h / 2 + 85, &format!("Best first time: {best} of {ROUNDS}"), 44.0, BLACK);
                }
                if last == Some(*l) {
                    self.text.draw(s, r.x + 60, r.y + 75, "Last played", 44.0, BLACK);
                }
                let (y, x0, x1) = ((r.y + r.h / 2) as f32, 760.0, 1180.0);
                line(s, (x0, y), (x1, y), PEN_W, BLACK, 0);
                dot(s, (x0, y), exercise, *l);
                dot(s, (x1, y), exercise, *l);
            }
            return;
        };
        let Some(r) = self.rounds.get(self.at) else { return self.draw_summary(s) };
        self.text.draw(s, 90, 95, &format!("Line {} of {ROUNDS}", self.at + 1), 60.0, BLACK);
        if let Some((stroke, result)) = &r.done {
            for w in stroke.windows(2) {
                line(s, w[0].at, w[1].at, PEN_W, BLACK, 0);
            }
            // The true line goes on top, in grey, so that both stay visible.
            line(s, r.from, r.to, 3, grey16(9), 0);
            let praise = if r.tries >= 4 && result.stars() < 3 { "Good practice! Ready for the next one?" } else { result.praise(r.before.as_ref()) };
            // Beside the stars, so with less room.
            self.text.draw(s, 90, 1590, praise, self.text.fit(praise, 72.0, 920), BLACK);
            self.text.draw(s, 90, 1665, &result.note, self.text.fit(&result.note, 54.0, 920), BLACK);
            stars(s, 1210, 1585, 48, result.stars());
            self.button(s, AGAIN, "Try again");
            self.button(s, NEXT, if self.at + 1 == ROUNDS { "Results" } else { "Next" });
        } else {
            self.text.draw(s, 90, 1665, self.hint, self.text.fit(self.hint, 54.0, SCREEN_W - 180), BLACK);
        }
        // A ghost line's dots are gone while it is being drawn.
        let hidden = exercise == Exercise::Ghost && self.drawing();
        for p in [r.from, r.to].into_iter().filter(|_| !hidden) {
            dot(s, p, exercise, level);
        }
    }

    /// What the whole game says about the player's lines, going by the first
    /// try at each: later ones show patience more than habit.
    pub fn advice(&self) -> Vec<String> {
        let done: Vec<_> = self.rounds.iter().filter_map(|r| r.first.as_ref().map(|d| (direction(r.from, r.to), d))).collect();
        let mean = |v: Vec<f32>| v.iter().sum::<f32>() / v.len().max(1) as f32;
        let mut out = Vec::new();
        let by: Vec<(f32, usize)> = (0..4)
            .filter(|d| done.iter().any(|(e, _)| e == d))
            .map(|d| (mean(done.iter().filter(|(e, _)| *e == d).map(|(_, r)| r.straight).collect()), d))
            .collect();
        let best = by.iter().copied().fold((f32::MIN, 0), |a, b| if b.0 > a.0 { b } else { a });
        let worst = by.iter().copied().fold((f32::MAX, 0), |a, b| if b.0 < a.0 { b } else { a });
        if best.0 - worst.0 >= 10.0 {
            out.push(format!("Straightest: {}. To practise: {}.", DIRECTIONS[best.1], DIRECTIONS[worst.1]));
        } else {
            out.push("Just as straight in every direction!".to_string());
        }
        // A habit: lines in one direction that bow to the same side.
        let habit = (0..4).filter_map(|d| {
            let bows: Vec<P> = done.iter().filter(|(e, _)| *e == d).map(|(_, r)| r.bow).collect();
            let v = (mean(bows.iter().map(|b| b.0).collect()), mean(bows.iter().map(|b| b.1).collect()));
            let (size, loose) = (v.0.hypot(v.1), mean(bows.iter().map(|b| b.0.hypot(b.1)).collect()));
            (bows.len() >= 2 && size >= 1.0 && size >= 0.7 * loose).then_some((size, d, v))
        }).fold(None, |a: Option<(f32, usize, P)>, b| if a.is_some_and(|a| a.0 >= b.0) { a } else { Some(b) });
        if let Some((size, d, v)) = habit {
            out.push(format!("Lines {} tend to bow {} by {size:.0} mm.", DIRECTIONS[d], way(v)));
        }
        if self.exercise == Some(Exercise::Ghost) {
            // From memory, what matters is where the lines sit and how long they are.
            let mut first = Vec::new();
            let v = (mean(done.iter().map(|(_, r)| r.moved.0).collect()), mean(done.iter().map(|(_, r)| r.moved.1).collect()));
            if v.0.hypot(v.1) >= 4.0 {
                first.push(format!("Your lines tend to sit too far {}, by {:.0} mm.", way(v), v.0.hypot(v.1)));
            }
            let longer = mean(done.iter().map(|(_, r)| r.longer).collect());
            if longer.abs() >= 4.0 {
                first.push(format!("You remember lines as {} than they are, by {:.0} mm.", if longer > 0.0 { "longer" } else { "shorter" }, longer.abs()));
            }
            first.append(&mut out);
            first.truncate(3); // the room on the page
            return first;
        }
        let dot = self.level.map_or(0.0, |l| l.radius(Exercise::Dots) as f32 / crate::device::PX_PER_MM);
        let over = mean(done.iter().map(|(_, r)| r.over).collect());
        if over.abs() >= dot + 1.0 {
            out.push(format!("Your lines tend to {} by {:.0} mm.", if over > 0.0 { "run past the dot" } else { "stop short" }, over.abs() - dot));
        }
        out
    }

    fn draw_summary<S: Surface>(&self, s: &mut S) {
        let done: Vec<_> = self.rounds.iter().filter_map(|r| r.best.as_ref().map(|d| (r, d))).collect();
        let total: usize = done.iter().map(|(_, d)| d.1.stars()).sum();
        let mut title = self.exercise.map_or("", Exercise::name).to_string();
        if !self.player_name().is_empty() {
            title = format!("{}: {title}, {} hand", self.player_name(), self.hand.name());
        }
        self.text.draw(s, 90, 95, &title, self.text.fit(&title, 60.0, QUIT.x - 120), BLACK);
        self.text.draw(s, 90, 230, &format!("{total} stars out of {}", 3 * ROUNDS), 90.0, BLACK);
        let clean = self.rounds.iter().filter(|r| r.first.as_ref().is_some_and(|f| f.stars() == 3)).count();
        let mut first = format!("Three stars first time: {clean} of {ROUNDS}");
        match self.best_before {
            Some(b) if clean > b => first += ". Your best yet!",
            Some(b) if clean == b && b > 0 => first += ". Same as your best!",
            Some(b) if b > 0 => first += &format!(" (your best: {b})"),
            _ => {}
        }
        self.text.draw(s, 90, 310, &first, self.text.fit(&first, 64.0, SCREEN_W - 180), BLACK);
        for (i, line) in self.advice().iter().enumerate() {
            self.text.draw(s, 90, 390 + 65 * i as i32, line, self.text.fit(line, 54.0, SCREEN_W - 180), BLACK);
        }
        let (w, h) = (408, 285);
        for (i, (r, (stroke, result))) in done.iter().enumerate() {
            let (x, y) = (90 + (i as i32 % 3) * w, 560 + (i as i32 / 3) * h);
            // Each line on the same scale, centred in its cell.
            let k = 0.17;
            let mid = ((r.from.0 + r.to.0) / 2.0, (r.from.1 + r.to.1) / 2.0);
            let to = |p: P| (x as f32 + w as f32 / 2.0 + (p.0 - mid.0) * k, y as f32 + 110.0 + (p.1 - mid.1) * k);
            line(s, to(r.from), to(r.to), 3, grey16(10), 0);
            for p in stroke.windows(2) {
                line(s, to(p[0].at), to(p[1].at), 2, BLACK, 0);
            }
            stars(s, x + w / 2, y + 240, 22, result.stars());
        }
        self.button(s, AGAIN, "Change game");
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
            let t = targets(&mut Rng::new(seed * 7919), hand, Level::ALL[seed as usize % 3]);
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
        let mut g = Game::new(5, crate::players::players("P left\nQ right"), Vec::new());
        assert!(!g.drawing() && g.player.is_none());
        let who = player_button(0);
        assert_eq!(g.tap(who.x + 5, who.y + 5), Tap::Redraw);
        assert!(g.player_name() == "P" && g.hand == Hand::Left && !g.drawing());
        // Someone else, then back; the other hand is for this turn only.
        assert_eq!(g.tap(HAND.x + 5, HAND.y + 5), Tap::Redraw);
        assert_eq!(g.hand, Hand::Right);
        assert_eq!(g.tap(CHANGE.x + 5, CHANGE.y + 5), Tap::Redraw);
        assert!(g.player.is_none());
        g.tap(who.x + 5, who.y + 5);
        assert_eq!(g.hand, Hand::Left);
        let pick = choice(0);
        assert_eq!(g.tap(pick.x + 5, pick.y + 5), Tap::Redraw);
        assert!(g.exercise == Some(Exercise::Dots) && g.choosing_level());
        assert_eq!(g.tap(BACK.x + 5, BACK.y + 5), Tap::Redraw);
        assert!(g.exercise.is_none());
        g.tap(pick.x + 5, pick.y + 5);
        let pick = choice(2);
        assert_eq!(g.tap(pick.x + 5, pick.y + 5), Tap::Redraw);
        assert!(g.level == Some(Level::Small) && g.drawing());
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
        let played = Played { player: "P".into(), hand: Hand::Left, exercise: Exercise::Dots, level: Level::Small, stars: 30, first: 10 };
        assert!(g.history() == [played] && g.best_before.is_none());
        assert_eq!(g.advice(), ["Just as straight in every direction!"]);
        assert_eq!(g.tap(NEXT.x + 5, NEXT.y + 5), Tap::Redraw);
        assert!(g.at == 0 && g.drawing());
        assert_eq!(g.tap(QUIT.x + 5, QUIT.y + 5), Tap::Quit);
        g.at = ROUNDS;
        assert_eq!(g.tap(AGAIN.x + 5, AGAIN.y + 5), Tap::Redraw);
        assert!(g.exercise.is_none() && g.level.is_none() && !g.drawing());
    }
    #[test]
    fn ghost_dots_show_then_hide_then_show_again() {
        let mut g = Game::new(9, Vec::new(), Vec::new());
        for i in [1, 0] {
            g.tap(choice(i).x + 5, choice(i).y + 5);
        }
        let ink = |g: &Game, p: P| {
            let mut s = crate::fb::MemSurface::new();
            g.draw(&mut s);
            (-50..50).any(|d| s.get(p.0 as i32 + d, p.1 as i32) != WHITE)
        };
        let (a, b) = (g.rounds[0].from, g.rounds[0].to);
        assert!(g.look_ms() == Some(4000) && !g.drawing() && ink(&g, a));
        // Nothing but Quit answers while looking.
        assert_eq!(g.tap(NEXT.x + 5, NEXT.y + 5), Tap::Nothing);
        g.hide();
        assert!(g.look_ms().is_none() && g.drawing() && !ink(&g, a));
        let s = |at, ms| Sample { at, pressure: 1, ms };
        assert!(g.stroke(vec![s(a, 0), s(b, 500)]) && ink(&g, a));
        assert_eq!(g.tap(AGAIN.x + 5, AGAIN.y + 5), Tap::Redraw);
        assert!(g.look_ms().is_some() && ink(&g, a));
        g.hide();
        g.stroke(vec![s(a, 0), s(b, 500)]);
        g.tap(NEXT.x + 5, NEXT.y + 5);
        assert!(g.at == 1 && g.look_ms().is_some());
        g.at = ROUNDS;
        g.looking = false;
        g.tap(NEXT.x + 5, NEXT.y + 5);
        assert!(g.at == 0 && g.look_ms().is_some());
    }
    #[test]
    fn the_longest_advice_fits_without_shrinking() {
        let t = Text::default();
        for a in DIRECTIONS {
            for b in DIRECTIONS {
                let line = format!("Straightest: {a}. To practise: {b}.");
                assert_eq!(t.fit(&line, 54.0, SCREEN_W - 180), 54.0, "{line}");
            }
        }
        let long = "far too long ".repeat(6);
        assert!(t.width(&long, t.fit(&long, 54.0, 900)) <= 900);
    }
    #[test]
    fn games_are_compared_only_with_their_like() {
        let old = |hand, level, first| Played { player: "P".into(), hand, exercise: Exercise::Dots, level, stars: 20, first };
        let mut g = Game::new(5, crate::players::players("P left\nQ right"), vec![
            old(Hand::Left, Level::Big, 4),
            old(Hand::Left, Level::Big, 2),
            old(Hand::Right, Level::Big, 9),
            old(Hand::Left, Level::Small, 8),
        ]);
        g.player = Some(0);
        g.hand = Hand::Left;
        (g.exercise, g.level) = (Some(Exercise::Dots), Some(Level::Big));
        g.restart();
        g.record();
        assert_eq!(g.best_before, Some(4));
        g.player = Some(1);
        g.record();
        assert_eq!(g.best_before, None);
    }
    #[test]
    fn a_habit_is_named() {
        let mut g = Game::new(5, Vec::new(), Vec::new());
        g.exercise = Some(Exercise::Dots);
        g.level = Some(Level::Small);
        g.restart();
        for i in 0..ROUNDS {
            let (a, b) = (g.rounds[i].from, g.rounds[i].to);
            // Only lines going up to the right bow, to their upper left.
            let h = if direction(a, b) == 3 { -25.0 } else { 0.0 };
            let s = (0..=50).map(|j| {
                let t = j as f32 / 50.0;
                let o = h * 4.0 * t * (1.0 - t);
                Sample { at: (a.0 + (b.0 - a.0) * t + o * 0.7, a.1 + (b.1 - a.1) * t + o * 0.7), pressure: 1, ms: j }
            }).collect();
            g.at = i;
            g.stroke(s);
        }
        assert_eq!(g.advice()[1], "Lines up to the right tend to bow up and left by 3 mm.");
    }
}
