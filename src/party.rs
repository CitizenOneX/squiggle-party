//! A party: a run of mini-games for one to eight players, who pass the
//! tablet round. Coins for every place, a board to hop along, and a winner.

use crate::app::{Act, Ui, Wake};
use crate::art::{ball, fill, picture, rays, spikes, thick, CROWN, PIECES};
use crate::device::{SCREEN_H, SCREEN_W};
use crate::fb::{Rect, Surface, BLACK, WHITE};
use crate::game::{line, Rng};
use crate::mini::{cheer, demo, Mini, Step, Turn, CLOCK, DONE};
use crate::players::{level_name, Player};
use crate::score::Sample;

/// Coins for each place, before the last round doubles them.
const COINS: [i32; 8] = [10, 7, 5, 4, 3, 2, 1, 1];
const BONUS: i32 = 3;

struct Seat {
    player: Player,
    coins: i32,
    /// Where the piece stands on the board, on its way to `coins`.
    shown: i32,
    turn: Option<Turn>,
    /// What the page was made from, so that it can be made again.
    seed: u64,
    points: i32,
    gain: i32,
    place: usize,
    /// For the prizes at the end.
    best: i32,
    last_places: usize,
    sum: i32,
    record: bool,
}

/// A mini-game's best result so far at one level.
#[derive(Clone, Debug, PartialEq)]
pub struct Best {
    pub id: String,
    pub mini: String,
    pub level: String,
    pub points: i32,
}

/// Results written as time, player, mini-game, level, points.
pub fn read_scores(text: &str) -> Vec<Best> {
    text.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let [_, id, mini, level, points] = f[..] else { return None };
        Some(Best { id: id.into(), mini: mini.into(), level: level.into(), points: points.parse().ok()? })
    }).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Intro,
    Handover,
    Play,
    /// The points are counted up.
    Scored,
    Vote,
    Ranking,
    Board,
    Prizes,
    Podium,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum B {
    Go,
    Stop,
    Stay,
    Leave,
    Done,
    Pick(usize),
    Again,
}

pub struct Party {
    seats: Vec<Seat>,
    minis: Vec<Mini>,
    round: usize,
    /// Who plays when in this round: indices into `seats`.
    order: Vec<usize>,
    at: usize,
    pub stage: Stage,
    /// "Stop the party?" is showing.
    sure: bool,
    /// What the points or the confetti have got to.
    count: i32,
    seed: u64,
    demo: Turn,
    bests: Vec<Best>,
    prizes: Vec<(String, usize)>,
    rng: Rng,
    /// The names of everybody, by id, for the records.
    names: Vec<(String, String)>,
    /// Lines for the scores file and the strokes file.
    pub scores: Vec<String>,
    pub strokes: Vec<String>,
    over: bool,
}

const GO: Rect = Rect::new(352, 1650, 700, 150);
const NEXT: Rect = Rect::new(SCREEN_W - 490, 1700, 400, 130);
const STOP: Rect = Rect::new(SCREEN_W - 190, 40, 130, 80);
/// The points while they are counted up.
/// For someone whose eyes are shut: where no hand rests, and beside the X
/// that comes next, so that a second tap does not stop the party.
const DONE_BLIND: Rect = Rect::new(SCREEN_W - 530, 30, 320, 120);
/// What to do, or how it is going.
const HINT: Rect = Rect::new(90, 1540, SCREEN_W - 180, 96);
const COUNT: Rect = Rect::new(90, 1510, 1224, 130);

fn vote_tile(i: usize, n: usize) -> Rect {
    let (cols, h) = if n <= 4 { (2, 640) } else { (3, 440) };
    let w = 1224 / cols;
    Rect::new(90 + w * (i as i32 % cols), 340 + h * (i as i32 / cols), w - 20, h - 20)
}

/// Draws everything smaller and somewhere else.
struct Small<'a, S: Surface> {
    s: &'a mut S,
    to: Rect,
    k: f32,
}

impl<S: Surface> Surface for Small<'_, S> {
    fn fill(&mut self, r: Rect, colour: u16) {
        let x = |v: i32| self.to.x + (v as f32 * self.k) as i32;
        let y = |v: i32| self.to.y + ((v - 200) as f32 * self.k) as i32;
        let (x0, y0) = (x(r.x).max(self.to.x), y(r.y).max(self.to.y));
        // Thin lines stay visible.
        let least = if colour == WHITE { 0 } else { 2 };
        let (x1, y1) = (x(r.x + r.w).max(x0 + least).min(self.to.x + self.to.w), y(r.y + r.h).max(y0 + least).min(self.to.y + self.to.h));
        if x1 > x0 && y1 > y0 {
            self.s.fill(Rect::new(x0, y0, x1 - x0, y1 - y0), colour);
        }
    }
    fn set(&mut self, x: i32, y: i32, colour: u16) {
        let (x, y) = (self.to.x + (x as f32 * self.k) as i32, self.to.y + ((y - 200) as f32 * self.k) as i32);
        if x >= self.to.x && y >= self.to.y && x < self.to.x + self.to.w && y < self.to.y + self.to.h {
            self.s.set(x, y, colour);
        }
    }
}

/// A page of a game, as large as fits in `r`.
pub(crate) fn thumbnail<S: Surface>(s: &mut S, ui: &Ui, turn: &Turn, r: Rect) {
    let k = (r.w as f32 / SCREEN_W as f32).min(r.h as f32 / 1310.0);
    let w = (SCREEN_W as f32 * k) as i32;
    turn.draw(&mut Small { s, to: Rect::new(r.x + (r.w - w) / 2, r.y, w, (1310.0 * k) as i32), k }, &ui.text);
}

impl Party {
    pub fn new(players: Vec<Player>, minis: Vec<Mini>, bests: Vec<Best>, everybody: &[Player], seed: u64) -> Party {
        let mut rng = Rng::mixed(seed);
        let mut order: Vec<usize> = (0..players.len()).collect();
        rng.shuffle(&mut order);
        let seats = players.into_iter().map(|player| Seat { player, coins: 0, shown: 0, turn: None, seed: 0, points: 0, gain: 0, place: 0, best: 0, last_places: 0, sum: 0, record: false }).collect();
        let first = minis[0];
        let mut p = Party {
            seats, minis, round: 0, order, at: 0, stage: Stage::Intro, sure: false, count: 0, seed, bests, prizes: Vec::new(), rng, over: false,
            demo: Turn::new(first, crate::score::Level::Big, crate::players::Hand::Right, &mut Rng::new(1)),
            names: everybody.iter().map(|p| (p.id.clone(), p.name.clone())).collect(), scores: Vec::new(), strokes: Vec::new(),
        };
        p.begin_round();
        p
    }

    /// Games for a party of `players`, in random order; none comes twice
    /// before all have been played.
    pub fn mix(n: usize, players: usize, rng: &mut Rng) -> Vec<Mini> {
        let mut out = Vec::new();
        while out.len() < n {
            let mut all: Vec<Mini> = Mini::ALL.into_iter().filter(|m| *m != Mini::Blind || players >= 3).collect();
            rng.shuffle(&mut all);
            if all.first() == out.last() {
                all.rotate_left(1);
            }
            out.extend(all);
        }
        out.truncate(n);
        out
    }

    fn alone(&self) -> bool {
        self.seats.len() == 1
    }
    fn mini(&self) -> Mini {
        self.minis[self.round]
    }
    fn last_round(&self) -> bool {
        self.round + 1 == self.minis.len()
    }
    fn doubled(&self) -> bool {
        self.last_round() && self.minis.len() > 1
    }
    fn seat(&self) -> &Seat {
        &self.seats[self.order[self.at]]
    }
    fn seat_mut(&mut self) -> &mut Seat {
        &mut self.seats[self.order[self.at]]
    }
    /// The stop button was used, or the party came to its end.
    pub fn over(&self) -> bool {
        self.over
    }

    fn begin_round(&mut self) {
        self.stage = Stage::Intro;
        self.at = 0;
        self.seed = (self.rng.next() * 1e9) as u64;
        for s in &mut self.seats {
            (s.turn, s.points, s.record) = (None, 0, false);
        }
        let hand = self.seats[self.order[0]].player.hand;
        self.demo = demo(self.mini(), crate::score::Level::Big, hand, &mut self.rng);
    }

    fn handover(&mut self) {
        self.stage = Stage::Handover;
        self.deal();
        if self.alone() {
            self.play();
        }
    }

    fn play(&mut self) {
        self.stage = Stage::Play;
    }

    /// Get the page ready for whoever is next.
    fn deal(&mut self) {
        let (mini, at) = (self.mini(), self.order[self.at]);
        let p = &self.seats[at].player;
        // The same page for everyone, unless seeing it before would help.
        let seed = self.seed + if mini.own_page() { at as u64 * 7907 } else { 0 };
        let seed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut turn = Turn::new(mini, p.level, p.hand, &mut Rng::new(seed));
        if let Some(i) = p.piece.filter(|_| mini != Mini::Maze) {
            turn.ride(PIECES[i].1);
        }
        (self.seats[at].turn, self.seats[at].seed) = (Some(turn), seed);
    }

    fn record(&self, mini: Mini, level: crate::score::Level) -> Option<&Best> {
        let (m, l) = (format!("{mini:?}"), format!("{level:?}"));
        self.bests.iter().filter(|b| b.mini == m && b.level == l).fold(None, |a: Option<&Best>, b| if a.is_some_and(|a| a.points >= b.points) { a } else { Some(b) })
    }

    /// The turn is over: keep it, and show the points.
    fn turn_over(&mut self) {
        let mini = self.mini();
        let level = self.seat().player.level;
        let before = self.record(mini, level).map(|b| b.points);
        let seat = self.seat_mut();
        let Some(turn) = &seat.turn else { return };
        seat.points = turn.score.as_ref().map_or(0, |s| s.points);
        let id = seat.player.id.clone();
        let (points, log) = (seat.points, format!("\"player\":{id:?},\"hand\":\"{}\",\"seed\":{},{}", seat.player.hand.name(), seat.seed, turn.log()));
        self.strokes.push(log);
        self.stage = Stage::Scored;
        self.count = 0;
        if mini != Mini::Blind {
            self.seat_mut().record = before.is_some_and(|b| points > b);
            self.scores.push(format!("{id}\t{mini:?}\t{level:?}\t{points}"));
            self.bests.push(Best { id, mini: format!("{mini:?}"), level: format!("{level:?}"), points });
        }
    }

    /// Places and coins for the round that was just played.
    fn rank(&mut self) {
        let points: Vec<i32> = self.seats.iter().map(|s| s.points).collect();
        let n = self.seats.len();
        let (twice, alone) = (self.doubled(), self.alone());
        for s in &mut self.seats {
            s.place = points.iter().filter(|p| **p > s.points).count();
            s.gain = if alone { (s.points + 5) / 10 } else { COINS[s.place.min(7)] } * if twice { 2 } else { 1 };
            s.coins += s.gain;
            s.best = s.best.max(s.points);
            s.sum += s.points;
            if n > 1 && s.place + points.iter().filter(|p| **p == s.points).count() == n {
                s.last_places += 1;
            }
        }
        self.stage = Stage::Ranking;
    }

    /// One prize each for the best single turn, for the best average, and
    /// for not giving up. Different people win them if at all possible.
    fn give_prizes(&mut self) {
        let mut given: Vec<usize> = Vec::new();
        type Value = fn(&Seat) -> i32;
        let prizes: [(&str, Value); 3] = [
            ("Never gives up", |s| s.last_places as i32 * 1000 - s.coins),
            ("Best single turn", |s| s.best),
            ("Steady hand", |s| s.sum),
        ];
        for (name, value) in prizes {
            let who = (0..self.seats.len()).filter(|i| !given.contains(i)).max_by_key(|i| value(&self.seats[*i]));
            if let Some(i) = who {
                given.push(i);
                self.seats[i].coins += BONUS;
                self.prizes.push((name.to_string(), i));
            }
        }
        self.stage = Stage::Prizes;
    }

    fn standing(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.seats.len()).collect();
        v.sort_by_key(|i| -self.seats[*i].coins);
        v
    }
    fn place(&self, i: usize) -> usize {
        self.seats.iter().filter(|s| s.coins > self.seats[i].coins).count()
    }

    fn next(&mut self) {
        match self.stage {
            Stage::Intro => self.handover(),
            Stage::Handover => self.play(),
            Stage::Play => {}
            Stage::Scored => {
                if self.at + 1 < self.seats.len() {
                    self.at += 1;
                    self.handover();
                } else if self.mini() == Mini::Blind && !self.alone() {
                    self.stage = Stage::Vote;
                } else {
                    self.rank();
                    if self.alone() {
                        self.after_board();
                    }
                }
            }
            Stage::Vote => {}
            Stage::Ranking if self.minis.len() == 1 => self.podium(),
            Stage::Ranking => self.stage = Stage::Board,
            Stage::Board => {
                for s in &mut self.seats {
                    s.shown = s.coins;
                }
                self.after_board();
            }
            Stage::Prizes => self.podium(),
            Stage::Podium => self.over = true,
        }
    }

    fn after_board(&mut self) {
        if !self.last_round() {
            self.round += 1;
            self.order.rotate_left(1);
            self.begin_round();
        } else if self.seats.len() >= 3 {
            self.give_prizes();
        } else {
            self.podium();
        }
    }

    fn podium(&mut self) {
        self.stage = Stage::Podium;
        self.count = 0;
    }

    fn buttons(&self) -> Vec<(Rect, &'static str, B)> {
        if self.sure {
            return vec![(Rect::new(252, 1000, 900, 170), "Keep playing!", B::Stay), (Rect::new(252, 1230, 900, 130), "Stop the party", B::Leave)];
        }
        let mut out = match self.stage {
            Stage::Intro => vec![(GO, if self.alone() { "Ready!" } else { "Let's go!" }, B::Go)],
            Stage::Handover => vec![(GO, "Ready!", B::Go)],
            Stage::Play => {
                if self.mini() == Mini::Blind {
                    vec![(DONE_BLIND, "Done!", B::Done)]
                } else if self.seat().turn.as_ref().is_some_and(Turn::has_done) { vec![(DONE, "Done!", B::Done)] } else { vec![] }
            }
            Stage::Scored | Stage::Ranking | Stage::Board | Stage::Prizes => vec![(NEXT, "Next", B::Go)],
            Stage::Vote => (0..self.seats.len()).map(|i| (vote_tile(i, self.seats.len()), "", B::Pick(i))).collect(),
            Stage::Podium => vec![(Rect::new(90, 1700, 560, 130), "Play again!", B::Again), (Rect::new(754, 1700, 560, 130), "Home", B::Go)],
        };
        // Not under the hand of someone whose eyes are shut.
        if self.stage != Stage::Podium && !(self.stage == Stage::Play && self.mini() == Mini::Blind) {
            out.push((STOP, "X", B::Stop));
        }
        out
    }

    pub fn on_button(&self, x: i32, y: i32) -> bool {
        self.buttons().iter().any(|b| b.0.has(x, y))
    }

    pub fn tap(&mut self, x: i32, y: i32) -> Act {
        let Some((_, _, b)) = self.buttons().into_iter().find(|b| b.0.has(x, y)) else { return Act::None };
        match b {
            B::Go => self.next(),
            B::Stop => self.sure = true,
            B::Stay => self.sure = false,
            B::Leave => self.over = true,
            // Nothing drawn yet: a slip, with the eyes shut.
            B::Done if self.mini() == Mini::Blind && self.turn().is_none_or(|t| !t.begun()) => return Act::None,
            B::Done => {
                if let Some(t) = &mut self.seat_mut().turn {
                    t.finish();
                }
                self.turn_over();
                return Act::Part;
            }
            B::Pick(i) => {
                let i = self.order[i];
                for (j, s) in self.seats.iter_mut().enumerate() {
                    s.points = if i == j { 100 } else { 60 };
                }
                self.rank();
            }
            B::Again => {
                let mut everybody = Vec::new();
                for (id, name) in &self.names {
                    let mut p = self.seats[0].player.clone();
                    (p.id, p.name) = (id.clone(), name.clone());
                    everybody.push(p);
                }
                let minis = if self.minis.len() == 1 { self.minis.clone() } else { Party::mix(self.minis.len(), self.seats.len(), &mut self.rng) };
                let (scores, strokes) = (std::mem::take(&mut self.scores), std::mem::take(&mut self.strokes));
                let seed = (self.rng.next() * 1e9) as u64;
                *self = Party::new(self.seats.iter().map(|s| s.player.clone()).collect(), minis, std::mem::take(&mut self.bests), &everybody, seed);
                (self.scores, self.strokes) = (scores, strokes);
            }
        }
        Act::Full
    }

    fn turn(&self) -> Option<&Turn> {
        self.seat().turn.as_ref().filter(|_| self.stage == Stage::Play && !self.sure)
    }
    fn turn_mut(&mut self) -> Option<&mut Turn> {
        if self.stage != Stage::Play || self.sure {
            return None;
        }
        self.seat_mut().turn.as_mut()
    }

    pub fn drawing(&self) -> bool {
        self.turn().is_some_and(Turn::drawing)
    }

    pub fn ink<S: Surface>(&self, s: &mut S, stroke: &[Sample], from: usize) -> Option<Rect> {
        self.turn().and_then(|t| t.ink(s, stroke, from))
    }

    pub fn stroke(&mut self, stroke: Vec<Sample>) -> Act {
        let hint = self.turn().map(|t| t.hint().to_string());
        match self.turn_mut().map(|t| t.stroke(stroke)) {
            Some(Step::Over) => {
                self.turn_over();
                Act::Part
            }
            Some(Step::Again) => Act::Part,
            Some(Step::More) if self.turn().map(Turn::hint) != hint.as_deref() => {
                let moved = self.turn().and_then(Turn::moved);
                Act::Fast(moved.map_or(HINT, |m| m.with(HINT)))
            }
            _ => Act::None,
        }
    }

    pub fn shown(&mut self, now: u64) {
        if let Some(t) = self.turn_mut() {
            t.shown(now);
        }
    }

    /// When to call `tick` next.
    pub fn wake(&self, now: u64) -> Option<Wake> {
        if self.sure {
            return None;
        }
        match self.stage {
            Stage::Play => {
                let t = self.turn()?;
                // Something to look at stays from when it can be seen.
                t.look_ms().or_else(|| t.left(now).map(|l| l.min(t.next_change(now).unwrap_or(1000)).clamp(30, 1000)))
            }
            Stage::Scored if self.mini() != Mini::Blind && self.count < self.seat().points => Some(90),
            Stage::Board if self.seats.iter().any(|s| s.shown < s.coins) => Some(if self.count == 0 { 700 } else { 260 }),
            Stage::Podium if self.count < 24 => Some(200),
            _ => None,
        }
    }

    /// Time has passed. `busy`: the pen is down.
    pub fn tick<S: Surface>(&mut self, s: &mut S, ui: &Ui, now: u64, busy: bool) -> Act {
        match self.stage {
            Stage::Play => {
                let Some(t) = self.turn_mut() else { return Act::None };
                if t.look_ms().is_some() {
                    t.hide();
                    return Act::Blank;
                }
                let Some(left) = t.left(now) else { return Act::None };
                if left == 0 {
                    if busy {
                        return Act::TakeStroke;
                    }
                    if t.drawing() {
                        t.finish();
                    }
                    self.turn_over();
                    return Act::Part;
                }
                if let Some((r, said)) = t.change(s, now, busy) {
                    if !said {
                        return Act::Ink(r);
                    }
                    s.fill(HINT, WHITE);
                    ui.text.draw(s, HINT.x, HINT.y + 70, t.hint(), ui.text.fit(t.hint(), 72.0, 1224), BLACK);
                    return Act::Ink(r.with(HINT));
                }
                self.draw_clock(s, now);
                Act::Ink(CLOCK)
            }
            Stage::Scored => {
                let points = self.seat().points;
                self.count = (self.count + 4 + points / 20).min(points);
                if self.count == points {
                    return Act::Part; // with all that is said about it
                }
                self.draw_count(s, ui);
                Act::Ink(COUNT)
            }
            Stage::Board => {
                self.count += 1;
                for s in &mut self.seats {
                    s.shown = (s.shown + 1).min(s.coins);
                }
                if self.seats.iter().all(|s| s.shown == s.coins) {
                    return Act::Part;
                }
                let r = self.lanes();
                s.fill(r, WHITE);
                self.draw_lanes(s, ui);
                Act::Ink(r)
            }
            Stage::Podium => {
                self.count += 1;
                let mut r: Option<Rect> = None;
                for _ in 0..7 {
                    let c = (self.rng.between(60.0, 1344.0), self.rng.between(60.0, 560.0));
                    let size = self.rng.between(9.0, 24.0);
                    if (300.0..1100.0).contains(&c.0) && c.1 > 110.0 {
                        continue;
                    }
                    confetti(s, c, size, self.rng.below(4));
                    let b = Rect::new((c.0 - size) as i32 - 3, (c.1 - size) as i32 - 3, 2 * size as i32 + 6, 2 * size as i32 + 6);
                    r = Some(r.map_or(b, |a| a.with(b)));
                }
                r.map_or(Act::None, Act::Ink)
            }
            _ => Act::None,
        }
    }

    /// The time limit passed while the pen was down.
    pub fn time_up(&mut self, stroke: Vec<Sample>) -> Act {
        if let Some(t) = self.turn_mut() {
            t.stroke(stroke);
            if !t.over() {
                t.finish();
            }
            self.turn_over();
        }
        Act::Part
    }

    /// A perfect go at the page on show, and the way on: for tests and previews.
    pub fn ideal(&self) -> Vec<Vec<(f32, f32)>> {
        self.turn().map_or(Vec::new(), Turn::ideal)
    }
    /// When to begin a stroke of the `ideal`, if that matters.
    pub fn cue(&self, i: usize) -> Option<u64> {
        self.turn()?.cue(i)
    }
    pub fn press(&self, at: (f32, f32)) -> i32 {
        self.turn().map_or(1, |t| t.press(at))
    }
    /// Whose turn it is.
    pub fn playing(&self) -> &Player {
        &self.seat().player
    }
    pub fn forward(&self) -> (i32, i32) {
        self.buttons().iter().find(|b| matches!(b.2, B::Go | B::Pick(0))).map_or((0, 0), |b| (b.0.x + 9, b.0.y + 9))
    }

    fn draw_clock<S: Surface>(&self, s: &mut S, now: u64) {
        let Some(part) = self.turn().and_then(|t| t.part_left(now)) else { return };
        let w = (CLOCK.w as f32 * part) as i32;
        s.fill(CLOCK, BLACK);
        s.fill(Rect::new(CLOCK.x + w.max(3), CLOCK.y + 3, CLOCK.w - w.max(3) - 3, CLOCK.h - 6), WHITE);
    }

    fn draw_count<S: Surface>(&self, s: &mut S, ui: &Ui) {
        s.fill(COUNT, WHITE);
        ui.text.draw(s, COUNT.x, COUNT.y + 108, &self.count.to_string(), 150.0, BLACK);
        let (x, w) = (COUNT.x + 250, COUNT.w - 250);
        s.fill(Rect::new(x, COUNT.y + 30, w, 70), BLACK);
        s.fill(Rect::new(x + 5, COUNT.y + 35, w - 10, 60), WHITE);
        s.fill(Rect::new(x + 12, COUNT.y + 42, (w - 24) * self.count / 100, 46), BLACK);
    }

    fn piece<S: Surface>(&self, s: &mut S, i: usize, c: (f32, f32), size: f32) {
        picture(s, PIECES[self.seats[i].player.piece.unwrap_or(0)].1, c, size);
    }

    fn lane_h(&self) -> i32 {
        (1260 / self.seats.len() as i32).min(240)
    }
    fn lanes(&self) -> Rect {
        Rect::new(40, 330, SCREEN_W - 80, self.lane_h() * self.seats.len() as i32 + 10)
    }

    fn draw_lanes<S: Surface>(&self, s: &mut S, ui: &Ui) {
        let h = self.lane_h();
        // Room for the most anyone can have at the end.
        let most = if self.alone() { 10 } else { COINS[0] } * (self.minis.len() as i32 + 1);
        let step = 1010.0 / most as f32;
        let size = (h as f32 * 0.66).min(130.0);
        for i in 0..self.seats.len() {
            let seat = &self.seats[i];
            let y = 340 + h * i as i32 + h / 2;
            let ground = (y as f32 + size / 2.0 + 4.0) as i32;
            ui.text.draw(s, 90, ground - 6, &seat.player.name.chars().take(1).collect::<String>(), 50.0, BLACK);
            s.fill(Rect::new(150, ground, 1040, 5), BLACK);
            for c in (0..=most).step_by(5) {
                let x = 180 + (c as f32 * step) as i32;
                s.fill(Rect::new(x - 2, ground, 5, if c % 10 == 0 { 20 } else { 11 }), BLACK);
            }
            let hop = if seat.shown < seat.coins && seat.shown % 2 == 1 { 12.0 } else { 0.0 };
            self.piece(s, i, (180.0 + seat.shown as f32 * step, ground as f32 - size / 2.0 - hop), size);
            let n = seat.shown.to_string();
            ui.text.centred(s, 1275, ground, &n, 84.0, BLACK);
        }
    }

    fn header<S: Surface>(&self, s: &mut S, ui: &Ui, title: &str) {
        ui.text.draw(s, 90, 150, title, ui.text.fit(title, 110.0, 1050), BLACK);
    }

    pub fn draw<S: Surface>(&self, s: &mut S, ui: &Ui, now: u64) {
        s.fill(Rect::SCREEN, WHITE);
        if self.sure {
            ui.text.centred(s, SCREEN_W / 2, 780, "Stop the party?", 150.0, BLACK);
            ui.text.centred(s, SCREEN_W / 2, 880, "Everyone's coins will be lost.", 64.0, BLACK);
        } else {
            self.draw_stage(s, ui, now);
        }
        for (r, label, b) in self.buttons() {
            match b {
                B::Pick(_) => {}
                B::Stop => ui.text.centred(s, r.x + r.w / 2, r.y + 58, label, 60.0, if self.stage == Stage::Handover { WHITE } else { BLACK }),
                _ => ui.button(s, r, label),
            }
        }
    }

    fn draw_stage<S: Surface>(&self, s: &mut S, ui: &Ui, now: u64) {
        let (text, mid) = (&ui.text, SCREEN_W / 2);
        match self.stage {
            Stage::Intro => {
                let top = if self.doubled() && !self.alone() { "LAST GAME: DOUBLE COINS!".to_string() } else { format!("Game {} of {}", self.round + 1, self.minis.len()) };
                if self.minis.len() > 1 {
                    text.centred(s, mid, 130, &top, 64.0, BLACK);
                }
                // The name on a ribbon.
                fill(s, &[vec![(60.0, 200.0), (1344.0, 170.0), (1310.0, 275.0), (1344.0, 380.0), (60.0, 410.0), (94.0, 305.0)]], BLACK);
                let name = self.mini().name();
                text.centred(s, mid, 345, name, text.fit(name, 190.0, 1100), WHITE);
                let frame = Rect::new(277, 470, 850, 794);
                s.fill(frame, BLACK);
                s.fill(frame.inset(6), WHITE);
                thumbnail(s, ui, &self.demo, frame.inset(10));
                for (i, l) in self.mini().rules().iter().enumerate() {
                    text.centred(s, mid, 1370 + 84 * i as i32, l, text.fit(l, 76.0, 1224), BLACK);
                }
            }
            Stage::Handover => {
                let seat = self.seat();
                rays(s, (mid as f32, 900.0), 12);
                ball(s, (mid as f32, 900.0), 330.0, BLACK);
                ball(s, (mid as f32, 900.0), 312.0, WHITE);
                self.piece(s, self.order[self.at], (mid as f32, 900.0), 400.0);
                s.fill(Rect::new(0, 170, SCREEN_W, 320), BLACK);
                s.fill(Rect::new(0, 184, SCREEN_W, 6), WHITE);
                s.fill(Rect::new(0, 470, SCREEN_W, 6), WHITE);
                text.centred(s, mid, 270, if self.at == 0 { "First up..." } else { "Now it's..." }, 80.0, WHITE);
                let turn = format!("{}'s turn!", seat.player.name);
                text.centred(s, mid, 435, &turn, text.fit(&turn, 190.0, 1320), WHITE);
                s.fill(Rect::new(0, 0, SCREEN_W, 170), BLACK);
                text.centred(s, mid, 110, self.mini().name(), 72.0, WHITE);
                s.fill(Rect::new(0, 1330, SCREEN_W, 220), BLACK);
                let pass = format!("Pass the tablet to {}!", seat.player.name);
                text.centred(s, mid, 1425, &pass, text.fit(&pass, 90.0, 1300), WHITE);
                let (record, level) = (self.record(self.mini(), seat.player.level), level_name(seat.player.level));
                let line = if self.mini() == Mini::Blind {
                    seat.turn.as_ref().map_or("", Turn::hint).to_string()
                } else { match record.and_then(|b| self.names.iter().find(|n| n.0 == b.id).map(|n| (&n.1, b.points))) {
                    Some((name, points)) => format!("{level} level. Record: {name}, {points} points"),
                    None => format!("{level} level"),
                } };
                text.centred(s, mid, 1510, &line, text.fit(&line, if self.mini() == Mini::Blind { 80.0 } else { 60.0 }, 1300), WHITE);
            }
            Stage::Play | Stage::Scored => {
                let i = self.order[self.at];
                let Some(turn) = &self.seats[i].turn else { return };
                self.piece(s, i, (135.0, 85.0), 105.0);
                let title = format!("{}: {}", self.seats[i].player.name, self.mini().name());
                text.draw(s, 215, 110, &title, text.fit(&title, 72.0, if self.mini() == Mini::Blind { 630 } else { 950 }), BLACK);
                turn.draw(s, text);
                if self.stage == Stage::Play {
                    self.draw_clock(s, now);
                    if self.turn().is_some_and(|t| t.left(now).is_none() && t.drawing()) && matches!(self.mini(), Mini::Mirror | Mini::Flash | Mini::Snail | Mini::Blind | Mini::Munch | Mini::Hose | Mini::Kick | Mini::Colour) {
                        s.fill(CLOCK, BLACK); // full until the page is on view
                    }
                    if self.mini() != Mini::Blind {
                        text.draw(s, HINT.x, HINT.y + 70, turn.hint(), text.fit(turn.hint(), 72.0, 1224), BLACK);
                    }
                    return;
                }
                let Some(score) = &turn.score else { return };
                if self.mini() == Mini::Blind {
                    text.draw(s, 90, 1620, &score.note, text.fit(&score.note, 90.0, 1224), BLACK);
                    return;
                }
                self.draw_count(s, ui);
                if self.count >= self.seats[i].points {
                    let cheer = if self.seats[i].record { "NEW FAMILY RECORD!" } else { cheer(self.seats[i].points) };
                    text.draw(s, 90, 1735, cheer, text.fit(cheer, 104.0, 790), BLACK);
                    text.draw(s, 90, 1815, &score.note, text.fit(&score.note, 56.0, 800), BLACK);
                }
            }
            Stage::Vote => {
                self.header(s, ui, "3, 2, 1... POINT!");
                let what = self.seats[0].turn.as_ref().and_then(|t| t.score.as_ref()).map_or("", |s| s.note.as_str()).trim_start_matches("It's ").split('!').next().unwrap_or("").to_string();
                let ask = format!("Who drew the best {}? Everyone point, then tap it!", what.split_once(' ').map_or("", |w| w.1));
                text.draw(s, 90, 240, &ask, text.fit(&ask, 66.0, 1224), BLACK);
                for (k, i) in self.order.iter().enumerate() {
                    let r = vote_tile(k, self.seats.len());
                    s.fill(r, BLACK);
                    s.fill(r.inset(5), WHITE);
                    if let Some(t) = &self.seats[*i].turn {
                        thumbnail(s, ui, t, Rect::new(r.x + 10, r.y + 10, r.w - 20, r.h - 80));
                        let label = &self.seats[*i].player.name;
                        text.centred(s, r.x + r.w / 2, r.y + r.h - 24, label, text.fit(label, 56.0, r.w - 20), BLACK);
                    }
                }
            }
            Stage::Ranking => {
                self.header(s, ui, self.mini().name());
                let mut order: Vec<usize> = (0..self.seats.len()).collect();
                order.sort_by_key(|i| self.seats[*i].place);
                let h = (1430 / order.len() as i32).min(300);
                for (row, i) in order.into_iter().enumerate() {
                    let (seat, y) = (&self.seats[i], 220 + h * row as i32);
                    let base = y + h / 2 + 30;
                    let px = (h as f32 * 0.42).min(110.0);
                    if seat.place == 0 {
                        fill(s, &[spikes((145.0, (y + h / 2) as f32), (h as f32 * 0.45).min(85.0), 12, 0.78)], BLACK);
                    }
                    text.centred(s, 145, base, &(seat.place + 1).to_string(), px, if seat.place == 0 { WHITE } else { BLACK });
                    self.piece(s, i, (310.0, (y + h / 2) as f32), (h as f32 * 0.75).min(170.0));
                    text.draw(s, 420, base, &seat.player.name, text.fit(&seat.player.name, px, 260), BLACK);
                    if self.mini() != Mini::Blind {
                        text.centred(s, 770, base, &seat.points.to_string(), px, BLACK);
                    }
                    if let Some(t) = &seat.turn {
                        thumbnail(s, ui, t, Rect::new(860, y + 8, 230, h - 16));
                    }
                    coin(s, (1140.0, (y + h / 2) as f32), (h as f32 * 0.2).min(34.0));
                    text.draw(s, 1185, base, &format!("+{}", seat.gain), px, BLACK);
                    line(s, (90.0, (y + h) as f32), (1314.0, (y + h) as f32), 2, BLACK, 10);
                }
            }
            Stage::Board => {
                let left = self.minis.len() - self.round - 1;
                self.header(s, ui, "The big race");
                let leaders: Vec<&str> = (0..self.seats.len()).filter(|i| self.place(*i) == 0).map(|i| self.seats[i].player.name.as_str()).collect();
                let lead = format!("{} {} in front. {}", leaders.join(" and "), if leaders.len() == 1 { "is" } else { "are" }, match left { 0 => "That was the last game!".to_string(), 1 => "One game left, for DOUBLE coins!".to_string(), n => format!("{n} games to go.") });
                text.draw(s, 90, 250, &lead, text.fit(&lead, 66.0, 1224), BLACK);
                self.draw_lanes(s, ui);
            }
            Stage::Prizes => {
                self.header(s, ui, "Bonus prizes!");
                for (k, (name, i)) in self.prizes.iter().enumerate() {
                    let y = 250 + 460 * k as i32;
                    fill(s, &[spikes((310.0, y as f32 + 200.0), 215.0, 16, 0.84)], BLACK);
                    ball(s, (310.0, y as f32 + 200.0), 165.0, WHITE);
                    self.piece(s, *i, (310.0, y as f32 + 200.0), 210.0);
                    text.draw(s, 570, y + 150, name, 88.0, BLACK);
                    let who = format!("{}: +{BONUS}", self.seats[*i].player.name);
                    text.draw(s, 570, y + 275, &who, text.fit(&who, 120.0, 600), BLACK);
                    coin(s, (620.0 + text.width(&who, text.fit(&who, 120.0, 600)) as f32, y as f32 + 240.0), 34.0);
                }
            }
            Stage::Podium => self.draw_podium(s, ui),
        }
    }

    fn draw_podium<S: Surface>(&self, s: &mut S, ui: &Ui) {
        let (text, mid) = (&ui.text, SCREEN_W / 2);
        let order = self.standing();
        if self.alone() {
            let seat = &self.seats[0];
            picture(s, CROWN, (mid as f32, 330.0), 260.0);
            self.piece(s, 0, (mid as f32, 720.0), 460.0);
            text.centred(s, mid, 1160, &format!("Well played, {}!", seat.player.name), 130.0, BLACK);
            let sum = format!("{} points in {} games. Best turn: {}", seat.sum, self.minis.len(), seat.best);
            text.centred(s, mid, 1270, &sum, text.fit(&sum, 72.0, 1224), BLACK);
            text.centred(s, mid, 1420, "Now who dares to play against you?", 72.0, BLACK);
            return;
        }
        let winners: Vec<&str> = order.iter().filter(|i| self.place(**i) == 0).map(|i| self.seats[*i].player.name.as_str()).collect();
        let title = if winners.len() == 1 { format!("{} WINS!", winners[0]) } else { format!("{} WIN!", winners.join(" & ")) };
        text.centred(s, mid, 250, &title, text.fit(&title, 200.0, 800), BLACK);
        for (k, i) in order.iter().take(3).enumerate() {
            // Those who share a place stand equally high.
            let (x, top) = ([mid, mid - 410, mid + 410][k] as f32, [800, 950, 1060][self.place(*i).min(2)]);
            s.fill(Rect::new(x as i32 - 200, top, 400, 1330 - top), BLACK);
            s.fill(Rect::new(x as i32 - 192, top + 8, 384, 1330 - top - 8), WHITE);
            let place = self.place(*i);
            text.centred(s, x as i32, top + 150, &(place + 1).to_string(), 160.0, BLACK);
            self.piece(s, *i, (x, top as f32 - 130.0), 240.0);
            if place == 0 {
                picture(s, CROWN, (x, top as f32 - 310.0), 130.0);
            }
            let name = &self.seats[*i].player.name;
            text.centred(s, x as i32, top + 220, name, text.fit(name, 72.0, 370), BLACK);
        }
        s.fill(Rect::new(90, 1326, 1224, 8), BLACK);
        // Everyone is on the picture, and everyone's coins are counted.
        for (k, i) in order.iter().enumerate() {
            let (col, row) = (k as i32 % 4, k as i32 / 4);
            let (x, y) = (110 + 306 * col, 1430 + 120 * row);
            self.piece(s, *i, (x as f32 + 35.0, y as f32 - 22.0), 80.0);
            coin(s, (x as f32 + 115.0, y as f32 - 20.0), 24.0);
            text.draw(s, x + 155, y, &self.seats[*i].coins.to_string(), 72.0, BLACK);
        }
    }
}

fn coin<S: Surface>(s: &mut S, c: (f32, f32), r: f32) {
    ball(s, c, r, BLACK);
    ball(s, c, r * 0.78, WHITE);
    fill(s, &[spikes(c, r * 0.62, 5, 0.45)], BLACK);
}

fn confetti<S: Surface>(s: &mut S, c: (f32, f32), r: f32, kind: usize) {
    match kind {
        0 => ball(s, c, r * 0.7, BLACK),
        1 => fill(s, &[spikes(c, r, 5, 0.45)], BLACK),
        2 => thick(s, &[(c.0 - r, c.1), (c.0 - r / 3.0, c.1 - r * 0.6), (c.0 + r / 3.0, c.1 + r * 0.6), (c.0 + r, c.1)], 6.0, BLACK),
        _ => {
            ball(s, c, r * 0.8, BLACK);
            ball(s, c, r * 0.8 - 5.0, WHITE);
        }
    }
}

const _: () = assert!(NEXT.y + NEXT.h < SCREEN_H);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_shut_ends_with_done_but_not_before_a_line() {
        use crate::fb::MemSurface;
        let all: Vec<Player> = (0..3).map(|i| Player::new(&i.to_string(), crate::players::Hand::Right)).collect();
        let mut p = Party::new(all.clone(), vec![Mini::Blind], vec![], &all, 5);
        let (x, y) = (DONE_BLIND.x + 9, DONE_BLIND.y + 9);
        for _ in 0..4 {
            if p.stage == Stage::Play {
                break;
            }
            p.next();
        }
        assert!(p.stage == Stage::Play && p.on_button(x, y));
        p.shown(0);
        p.draw(&mut MemSurface::new(), &Ui::default(), 0);
        assert_eq!(p.tap(x, y), Act::None);
        assert!(p.stage == Stage::Play);
        let l = (0..40).map(|i| Sample { at: (400.0 + 9.0 * i as f32, 700.0), pressure: 1, ms: i }).collect();
        p.stroke(l);
        p.tap(x, y);
        assert!(p.stage == Stage::Scored);
        // A second tap does nothing.
        assert!(!p.on_button(x, y));
    }
    #[test]
    fn everybody_is_as_likely_to_go_first() {
        let mut app = Rng::new(1_798_804_543_000_000_000);
        for n in [2, 3, 7] {
            let all: Vec<Player> = (0..n).map(|i| Player::new(&i.to_string(), crate::players::Hand::Right)).collect();
            let mut first = vec![0; n];
            for _ in 0..700 * n {
                let p = Party::new(all.clone(), vec![Mini::Race], vec![], &all, (app.next() * 1e9) as u64);
                first[p.order[0]] += 1;
            }
            assert!(first.iter().all(|c| (600..800).contains(c)), "{first:?}");
        }
    }
}
