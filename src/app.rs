//! Everything on the screen: the way in, the players' profiles, the party
//! and the practice games. Holds the state and draws it; knows nothing of
//! the tablet's devices.

use crate::art::{ball, fill, picture, rays, CROWN, PIECES};
use crate::device::SCREEN_W;
use crate::fb::{Rect, Surface, BLACK, WHITE};
use crate::game::{ink, line, Game, Rng, Tap};
use crate::mini::{demo, Mini};
use crate::party::{Best, Party};
use crate::players::{level_name, write_profiles, Hand, Played, Player, MOST};
use crate::score::{Level, Sample};
use crate::text::Text;

/// What the caller has to do after an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    None,
    /// Draw everything, with a full refresh that clears the panel.
    Full,
    /// Draw everything, without the flash.
    Part,
    /// Draw everything, but only this part has changed, in black and white.
    Fast(Rect),
    /// This part is drawn already, in black and white.
    Ink(Rect),
    /// Something is to be forgotten: all black, then draw everything.
    Blank,
    /// Time is up: hand over the stroke being drawn, with `time_up`.
    TakeStroke,
    Quit,
}

/// Milliseconds.
pub type Wake = u64;

#[derive(Default)]
pub struct Ui {
    pub text: Text,
}

impl Ui {
    /// A button that stands off the page a little.
    pub fn button<S: Surface>(&self, s: &mut S, r: Rect, label: &str) {
        s.fill(Rect::new(r.x + 8, r.y + 8, r.w, r.h), BLACK);
        s.fill(r, BLACK);
        s.fill(r.inset(5), WHITE);
        let px = self.text.fit(label, (r.h as f32 * 0.56).min(96.0), r.w - 30);
        self.text.centred(s, r.x + r.w / 2, r.y + r.h / 2 + (px * 0.32) as i32, label, px, BLACK);
    }

    /// The same, chosen: white on black.
    fn chosen<S: Surface>(&self, s: &mut S, r: Rect, label: &str) {
        s.fill(r, BLACK);
        let px = self.text.fit(label, (r.h as f32 * 0.56).min(96.0), r.w - 30);
        self.text.centred(s, r.x + r.w / 2, r.y + r.h / 2 + (px * 0.32) as i32, label, px, WHITE);
    }
}

enum Screen {
    Home,
    /// The profiles, to change one or add one.
    People,
    Edit(Edit),
    /// Who joins the party.
    Join,
    Length,
    /// One mini-game, chosen by name, on one of several pages.
    Pick(usize),
    Party(Box<Party>),
    Practice(Box<Game>),
}

struct Edit {
    /// Which profile; None for a new one.
    who: Option<usize>,
    draft: Player,
    /// "Remove" was pressed once.
    sure: bool,
    /// Where to go afterwards: into the party, or back to the profiles.
    join: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum B {
    Party,
    Practice,
    People,
    Quit,
    Home,
    Who(usize),
    New,
    Key(char),
    Rub,
    Piece(usize),
    Hand(Hand),
    Level(Level),
    Save,
    Remove,
    Next,
    Games(usize),
    PickOne,
    Mini(usize),
    /// To another page of mini-games.
    Page(usize),
    Back,
}

pub struct App {
    screen: Screen,
    pub people: Vec<Player>,
    /// Who is in, in the order they joined.
    joined: Vec<usize>,
    history: Vec<Played>,
    bests: Vec<Best>,
    rng: Rng,
    ui: Ui,
    /// The profiles have changed and are to be written.
    changed: bool,
    /// Practice games already handed to the caller.
    written: usize,
}

const NAME: Rect = Rect::new(90, 180, SCREEN_W - 180, 150);
const KEYS: [&str; 4] = ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM-", " "];
const LONGEST: usize = 10;
const TOP: Rect = Rect::new(SCREEN_W - 270, 40, 180, 90);

fn key(row: usize, i: usize) -> Rect {
    // Each row half a key further in, as on any keyboard.
    Rect::new(90 + 61 * row as i32 + 123 * i as i32, 360 + 118 * row as i32, 116, 110)
}
fn piece_at(i: usize) -> Rect {
    Rect::new(90 + 176 * (i as i32 % 7), 960 + 204 * (i as i32 / 7), 168, 194)
}
fn tile(i: usize) -> Rect {
    Rect::new(90 + 418 * (i as i32 % 3), 230 + 440 * (i as i32 / 3), 388, 410)
}
/// How many mini-games there are on a page.
const A_PAGE: usize = 12;
fn mini_at(i: usize) -> Rect {
    let i = (i % A_PAGE) as i32;
    Rect::new(90 + 418 * (i % 3), 195 + 372 * (i / 3), 388, 352)
}

impl App {
    pub fn new(seed: u64, people: Vec<Player>, history: Vec<Played>, bests: Vec<Best>) -> App {
        let mut a = App { screen: Screen::Home, people, joined: Vec::new(), written: history.len(), history, bests, rng: Rng::new(seed), ui: Ui::default(), changed: false };
        if a.people.is_empty() {
            // The very first start: someone has to say who they are.
            a.edit(None, false);
        }
        a
    }

    fn edit(&mut self, who: Option<usize>, join: bool) {
        let taken = |i: usize| self.people.iter().any(|p| p.piece == Some(i));
        let mut draft = who.map_or_else(|| Player::new("", Hand::Right), |i| self.people[i].clone());
        if draft.piece.is_none() {
            draft.piece = (0..PIECES.len()).find(|i| !taken(*i));
        }
        self.screen = Screen::Edit(Edit { who, draft, sure: false, join });
    }

    fn taken(&self, piece: usize, e: &Edit) -> bool {
        self.people.iter().enumerate().any(|(i, p)| Some(i) != e.who && p.piece == Some(piece))
    }

    fn buttons(&self) -> Vec<(Rect, String, B)> {
        let b = |r, l: &str, b| (r, l.to_string(), b);
        match &self.screen {
            Screen::Home => vec![
                b(Rect::new(90, 1080, 1224, 260), "PARTY!", B::Party),
                b(Rect::new(90, 1400, 595, 150), "Practice", B::Practice),
                b(Rect::new(719, 1400, 595, 150), "Players", B::People),
                b(Rect::new(502, 1640, 400, 110), "Quit", B::Quit),
            ],
            Screen::People | Screen::Join => {
                let join = matches!(self.screen, Screen::Join);
                let mut out: Vec<_> = (0..self.people.len()).map(|i| (tile(i), String::new(), B::Who(i))).collect();
                if self.people.len() < MOST {
                    out.push((tile(self.people.len()), String::new(), B::New));
                }
                out.push(b(TOP, "Home", B::Home));
                if join && !self.joined.is_empty() {
                    let n = self.joined.len();
                    out.push((Rect::new(252, 1630, 900, 170), if n == 1 { "Play alone".into() } else { format!("{n} players: start!") }, B::Next));
                }
                out
            }
            Screen::Edit(e) => {
                let mut out = Vec::new();
                for (row, keys) in KEYS.iter().enumerate() {
                    for (i, c) in keys.chars().enumerate() {
                        out.push(if c == ' ' { b(Rect::new(212, key(3, 0).y, 608, 110), "space", B::Key(' ')) } else { (key(row, i), c.to_string(), B::Key(c)) });
                    }
                }
                out.push(b(Rect::new(827, key(3, 0).y, 362, 110), "rub out", B::Rub));
                out.extend((0..PIECES.len()).map(|i| (piece_at(i), String::new(), B::Piece(i))));
                for (i, h) in [Hand::Left, Hand::Right].into_iter().enumerate() {
                    out.push((Rect::new(430 + 300 * i as i32, 1400, 280, 110), h.name().to_string(), B::Hand(h)));
                }
                for (i, l) in Level::ALL.into_iter().enumerate() {
                    out.push((Rect::new(430 + 300 * i as i32, 1535, 280, 110), level_name(l).to_string(), B::Level(l)));
                }
                if !e.draft.name.trim().is_empty() {
                    out.push(b(Rect::new(754, 1700, 560, 130), "That's me!", B::Save));
                }
                if let (Some(_), false) = (e.who, e.join) {
                    out.push(b(Rect::new(90, 1715, 400, 100), if e.sure { "Really remove?" } else { "Remove" }, B::Remove));
                }
                if !self.people.is_empty() {
                    out.push(b(TOP, "Back", B::Back));
                }
                out
            }
            Screen::Length => {
                let mut out: Vec<_> = [(3, "Quick: 3 games"), (5, "Party: 5 games"), (8, "Big night: 8 games")].into_iter().enumerate()
                    .map(|(i, (n, l))| (Rect::new(152, 400 + 280 * i as i32, 1100, 220), l.to_string(), B::Games(n))).collect();
                out.push(b(Rect::new(152, 1330, 1100, 160), "Choose one game", B::PickOne));
                out.push(b(TOP, "Back", B::Back));
                out
            }
            Screen::Pick(page) => {
                let n = Mini::ALL.len();
                let mut out: Vec<_> = (page * A_PAGE..n.min((page + 1) * A_PAGE)).map(|i| (mini_at(i), String::new(), B::Mini(i))).collect();
                if *page > 0 {
                    out.push(b(Rect::new(90, 1705, 420, 120), "Page before", B::Page(page - 1)));
                }
                if (page + 1) * A_PAGE < n {
                    out.push(b(Rect::new(SCREEN_W - 510, 1705, 420, 120), "More games", B::Page(page + 1)));
                }
                out.push(b(TOP, "Back", B::Back));
                out
            }
            Screen::Party(_) | Screen::Practice(_) => vec![],
        }
    }

    /// Whether enough have joined: with fewer than three there is no vote.
    fn enough(&self, mini: Mini) -> bool {
        mini != Mini::Blind || self.joined.len() >= 3
    }

    pub fn on_button(&self, x: i32, y: i32) -> bool {
        match &self.screen {
            Screen::Party(p) => p.on_button(x, y),
            Screen::Practice(g) => g.on_button(x, y),
            _ => self.buttons().iter().any(|b| b.0.has(x, y)),
        }
    }

    pub fn tap(&mut self, x: i32, y: i32) -> Act {
        match &mut self.screen {
            Screen::Party(p) => {
                let act = p.tap(x, y);
                if p.over() {
                    self.screen = Screen::Home;
                    return Act::Full;
                }
                return act;
            }
            Screen::Practice(g) => {
                return match g.tap(x, y) {
                    Tap::Nothing => Act::None,
                    Tap::Redraw => Act::Full,
                    Tap::Quit => {
                        self.history = g.history().to_vec();
                        self.screen = Screen::Home;
                        Act::Full
                    }
                }
            }
            _ => {}
        }
        let Some((r, _, b)) = self.buttons().into_iter().find(|b| b.0.has(x, y)) else { return Act::None };
        if let Screen::Edit(_) = self.screen {
            return self.tap_edit(b);
        }
        match b {
            B::Quit => return Act::Quit,
            B::Home => self.screen = Screen::Home,
            B::Party => {
                self.joined.retain(|i| self.people.get(*i).is_some_and(|p| p.piece.is_some()));
                self.screen = Screen::Join;
            }
            B::Practice => {
                let seed = (self.rng.next() * 1e9) as u64;
                self.screen = Screen::Practice(Box::new(Game::new(seed, self.people.clone(), self.history.clone())));
            }
            B::People => self.screen = Screen::People,
            B::New => self.edit(None, matches!(self.screen, Screen::Join)),
            B::Who(i) if matches!(self.screen, Screen::People) => self.edit(Some(i), false),
            B::Who(i) => {
                if let Some(j) = self.joined.iter().position(|k| *k == i) {
                    self.joined.remove(j);
                } else if self.people[i].piece.is_none() {
                    // The first time: choose a piece.
                    self.edit(Some(i), true);
                    return Act::Full;
                } else {
                    self.joined.push(i);
                }
                // The start button may have to come or go.
                return Act::Fast(r.with(Rect::new(240, 1620, 930, 190)));
            }
            B::Next => self.screen = Screen::Length,
            B::PickOne => self.screen = Screen::Pick(0),
            B::Page(page) => self.screen = Screen::Pick(page),
            B::Games(n) => {
                let games = Party::mix(n, self.joined.len(), &mut self.rng);
                self.start(games);
            }
            B::Mini(i) if !self.enough(Mini::ALL[i]) => return Act::None,
            B::Mini(i) => self.start(vec![Mini::ALL[i]]),
            B::Back => self.screen = if matches!(self.screen, Screen::Pick(_)) { Screen::Length } else { Screen::Join },
            _ => return Act::None,
        }
        Act::Full
    }

    fn start(&mut self, minis: Vec<Mini>) {
        let seed = (self.rng.next() * 1e9) as u64;
        let who = self.joined.iter().map(|i| self.people[*i].clone()).collect();
        self.screen = Screen::Party(Box::new(Party::new(who, minis, self.bests.clone(), &self.people, seed)));
    }

    fn tap_edit(&mut self, b: B) -> Act {
        let pieces = (1..PIECES.len()).map(piece_at).fold(piece_at(0), Rect::with);
        let lower = |e: &Edit| e.draft.name.ends_with(|c: char| c.is_alphabetic());
        if let (B::Piece(i), Screen::Edit(e)) = (b, &self.screen) {
            if self.taken(i, e) {
                return Act::None;
            }
        }
        let Screen::Edit(e) = &mut self.screen else { return Act::None };
        let sure = std::mem::take(&mut e.sure);
        match b {
            B::Key(c) => {
                if e.draft.name.chars().count() < LONGEST && !(c == ' ' && e.draft.name.is_empty()) {
                    e.draft.name.push(if lower(e) { c.to_ascii_lowercase() } else { c });
                }
                // "That's me!" appears with the first letter.
                if e.draft.name.chars().count() == 1 { Act::Part } else { Act::Fast(NAME) }
            }
            B::Rub => {
                e.draft.name.pop();
                if e.draft.name.is_empty() { Act::Part } else { Act::Fast(NAME) }
            }
            B::Piece(i) => {
                e.draft.piece = Some(i);
                Act::Fast(pieces)
            }
            B::Hand(h) => {
                e.draft.hand = h;
                Act::Fast(Rect::new(430, 1400, 600, 120))
            }
            B::Level(l) => {
                e.draft.level = l;
                Act::Fast(Rect::new(430, 1535, 890, 120))
            }
            B::Remove if !sure => {
                e.sure = true;
                Act::Part
            }
            B::Remove => {
                if let Some(i) = e.who {
                    self.people.remove(i);
                    self.joined.clear();
                    self.changed = true;
                }
                self.screen = Screen::People;
                if self.people.is_empty() {
                    self.edit(None, false);
                }
                Act::Full
            }
            B::Save => {
                let (mut p, who, join) = (e.draft.clone(), e.who, e.join);
                p.name = p.name.trim().to_string();
                let first = self.people.is_empty();
                let i = match who {
                    Some(i) => {
                        self.people[i] = p;
                        i
                    }
                    None => {
                        // Two people may share a name, but not their results.
                        p.id = p.name.clone();
                        let mut n = 2;
                        while self.people.iter().any(|q| q.id == p.id) || self.history.iter().any(|h| h.player == p.id) || self.bests.iter().any(|b| b.id == p.id) {
                            p.id = format!("{} {n}", p.name);
                            n += 1;
                        }
                        self.people.push(p);
                        self.people.len() - 1
                    }
                };
                if join {
                    self.joined.push(i);
                }
                self.changed = true;
                self.screen = if join { Screen::Join } else if first { Screen::Home } else { Screen::People };
                Act::Full
            }
            B::Back => {
                self.screen = if e.join { Screen::Join } else { Screen::People };
                Act::Full
            }
            _ => Act::None,
        }
    }

    /// Whether the pen leaves ink now.
    pub fn drawing(&self) -> bool {
        match &self.screen {
            Screen::Party(p) => p.drawing(),
            Screen::Practice(g) => g.drawing(),
            _ => false,
        }
    }

    /// Draws what the pen has just drawn, and says what to refresh.
    /// That is, what the stroke has gained since its point `from` was shown.
    pub fn ink<S: Surface>(&self, s: &mut S, stroke: &[Sample], from: usize) -> Option<Rect> {
        match &self.screen {
            Screen::Party(p) => p.ink(s, stroke, from),
            _ => stroke.get(from..)?.windows(2).map(|w| ink(s, w[0].at, w[1].at)).reduce(Rect::with),
        }
    }

    /// The pen came down while something was there to be looked at. True if
    /// that ends the looking, and the stroke counts.
    pub fn start_early(&mut self) -> bool {
        match &mut self.screen {
            Screen::Practice(g) if g.look_ms().is_some() => {
                g.start_early();
                true
            }
            _ => false,
        }
    }

    pub fn stroke(&mut self, stroke: Vec<Sample>) -> Act {
        match &mut self.screen {
            Screen::Party(p) => p.stroke(stroke),
            Screen::Practice(g) => {
                g.stroke(stroke);
                Act::Part
            }
            _ => Act::None,
        }
    }

    pub fn time_up(&mut self, stroke: Vec<Sample>) -> Act {
        match &mut self.screen {
            Screen::Party(p) => p.time_up(stroke),
            _ => Act::None,
        }
    }

    /// The whole screen has finished appearing.
    pub fn shown(&mut self, now: u64) {
        if let Screen::Party(p) = &mut self.screen {
            p.shown(now);
        }
    }

    /// In how long to call `tick`, if at all.
    pub fn wake(&self, now: u64) -> Option<Wake> {
        match &self.screen {
            Screen::Party(p) => p.wake(now),
            Screen::Practice(g) => g.look_ms(),
            _ => None,
        }
    }

    pub fn tick<S: Surface>(&mut self, s: &mut S, now: u64, busy: bool) -> Act {
        match &mut self.screen {
            Screen::Party(p) => p.tick(s, &self.ui, now, busy),
            Screen::Practice(g) if g.look_ms().is_some() => {
                g.hide();
                Act::Blank
            }
            _ => Act::None,
        }
    }

    /// The practice game, for keeping its strokes.
    pub fn practice(&self) -> Option<&Game> {
        match &self.screen { Screen::Practice(g) => Some(g), _ => None }
    }

    /// Practice games finished since the last call.
    pub fn take_games(&mut self) -> Vec<Played> {
        let all = match &self.screen { Screen::Practice(g) => g.history(), _ => &self.history };
        let new = all[self.written.min(all.len())..].to_vec();
        self.written = all.len();
        new
    }
    /// Lines for the files of party results and of party strokes.
    pub fn take_party(&mut self) -> (Vec<String>, Vec<String>) {
        let Screen::Party(p) = &mut self.screen else { return Default::default() };
        let scores = std::mem::take(&mut p.scores);
        self.bests.extend(crate::party::read_scores(&scores.iter().map(|l| format!("0\t{l}\n")).collect::<String>()));
        (scores, std::mem::take(&mut p.strokes))
    }
    /// The profiles, if they have to be written again.
    pub fn take_profiles(&mut self) -> Option<String> {
        std::mem::take(&mut self.changed).then(|| write_profiles(&self.people))
    }

    pub fn draw<S: Surface>(&self, s: &mut S, now: u64) {
        let (ui, text, mid) = (&self.ui, &self.ui.text, SCREEN_W / 2);
        match &self.screen {
            Screen::Party(p) => return p.draw(s, ui, now),
            Screen::Practice(g) => return g.draw(s),
            _ => s.fill(Rect::SCREEN, WHITE),
        }
        let title = |s: &mut S, t: &str| text.draw(s, 90, 150, t, text.fit(t, 110.0, 1000), BLACK);
        match &self.screen {
            Screen::Home => {
                rays(s, (mid as f32, 560.0), 14);
                s.fill(Rect::new(0, 1000, SCREEN_W, 900), WHITE);
                s.fill(Rect::new(0, 1000, SCREEN_W, 8), BLACK);
                // A banner for the name.
                let (a, b) = (300.0, 690.0);
                fill(s, &[vec![(40.0, a + 40.0), (1364.0, a - 20.0), (1330.0, (a + b) / 2.0), (1364.0, b - 20.0), (40.0, b + 40.0), (74.0, (a + b) / 2.0 + 10.0)]], WHITE);
                fill(s, &[vec![(60.0, a + 54.0), (1340.0, a - 4.0), (1310.0, (a + b) / 2.0), (1340.0, b - 34.0), (60.0, b + 24.0), (92.0, (a + b) / 2.0 + 10.0)]], BLACK);
                text.centred(s, mid, 510, "SQUIGGLE", 220.0, WHITE);
                text.centred(s, mid, 670, "PARTY", 170.0, WHITE);
                // The family along the bottom of the rays.
                let pieces: Vec<usize> = self.people.iter().filter_map(|p| p.piece).collect();
                let pieces = if pieces.is_empty() { vec![0, 5, 11, 6] } else { pieces };
                let step = (1260 / pieces.len() as i32).min(230);
                for (i, p) in pieces.iter().enumerate() {
                    let x = mid as f32 + (i as f32 - (pieces.len() - 1) as f32 / 2.0) * step as f32;
                    let r = step as f32 * 0.47;
                    ball(s, (x, 880.0), r, BLACK);
                    ball(s, (x, 880.0), r - 5.0, WHITE);
                    picture(s, PIECES[*p].1, (x, 880.0), step as f32 * 0.62);
                }
            }
            Screen::People | Screen::Join => {
                title(s, if matches!(self.screen, Screen::Join) { "Who's in?" } else { "Players" });
                for (i, p) in self.people.iter().enumerate() {
                    let (r, on) = (tile(i), matches!(self.screen, Screen::Join) && self.joined.contains(&i));
                    s.fill(r, BLACK);
                    if !on {
                        s.fill(r.inset(4), WHITE);
                    }
                    let c = ((r.x + r.w / 2) as f32, r.y as f32 + 165.0);
                    if on {
                        ball(s, c, 145.0, WHITE);
                    }
                    match p.piece {
                        Some(piece) => picture(s, PIECES[piece].1, c, 190.0),
                        None => text.centred(s, c.0 as i32, c.1 as i32 + 60, "?", 200.0, BLACK),
                    }
                    let colour = if on { WHITE } else { BLACK };
                    text.centred(s, c.0 as i32, r.y + 365, &p.name, text.fit(&p.name, 84.0, r.w - 30), colour);
                    if on {
                        text.draw(s, r.x + 18, r.y + 54, "IN!", 56.0, WHITE);
                    }
                }
                if self.people.len() < MOST {
                    let r = tile(self.people.len());
                    for (a, b) in [((r.x, r.y), (r.x + r.w, r.y)), ((r.x, r.y + r.h), (r.x + r.w, r.y + r.h)), ((r.x, r.y), (r.x, r.y + r.h)), ((r.x + r.w, r.y), (r.x + r.w, r.y + r.h))] {
                        line(s, (a.0 as f32, a.1 as f32), (b.0 as f32, b.1 as f32), 4, BLACK, 16);
                    }
                    text.centred(s, r.x + r.w / 2, r.y + 235, "+", 200.0, BLACK);
                    text.centred(s, r.x + r.w / 2, r.y + 365, "New player", 64.0, BLACK);
                }
            }
            Screen::Edit(e) => {
                title(s, if e.join && e.who.is_some() { "Choose your piece!" } else { "Who are you?" });
                s.fill(NAME, BLACK);
                s.fill(NAME.inset(5), WHITE);
                text.draw(s, NAME.x + 40, NAME.y + 112, &e.draft.name, 120.0, BLACK);
                let end = NAME.x + 46 + text.width(&e.draft.name, 120.0);
                s.fill(Rect::new(end, NAME.y + 24, 6, 102), BLACK);
                text.draw(s, 90, 925, "Your piece:", 72.0, BLACK);
                text.draw(s, 90, 1475, "I draw with my", 50.0, BLACK);
                text.draw(s, 90, 1610, "Make it", 50.0, BLACK);
            }
            Screen::Length => {
                title(s, "How long?");
                text.draw(s, 90, 260, "A surprise mix of mini-games. The last one counts double!", 56.0, BLACK);
            }
            Screen::Pick(page) => {
                title(s, "Pick a game");
                let of = format!("{} of {}", page + 1, Mini::ALL.len().div_ceil(A_PAGE));
                text.centred(s, mid, 1785, &of, 60.0, BLACK);
            }
            Screen::Party(_) | Screen::Practice(_) => {}
        }
        for (r, label, b) in self.buttons() {
            let on = match (&self.screen, b) {
                (Screen::Edit(e), B::Hand(h)) => e.draft.hand == h,
                (Screen::Edit(e), B::Level(l)) => e.draft.level == l,
                _ => false,
            };
            match (&self.screen, b) {
                (_, B::Who(_) | B::New) => {}
                (Screen::Edit(e), B::Piece(i)) => {
                    let c = ((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32);
                    if self.taken(i, e) {
                        // Someone else's: shown small, with whose it is.
                        picture(s, PIECES[i].1, (c.0, c.1 - 15.0), 80.0);
                        let name = self.people.iter().find(|p| p.piece == Some(i)).map_or("", |p| &p.name);
                        text.centred(s, c.0 as i32, r.y + r.h - 20, name, text.fit(name, 44.0, r.w - 10), BLACK);
                        continue;
                    }
                    if e.draft.piece == Some(i) {
                        s.fill(r, BLACK);
                        s.fill(r.inset(14), WHITE);
                    }
                    picture(s, PIECES[i].1, c, 140.0);
                }
                (_, B::Mini(i)) => {
                    let mini = Mini::ALL[i];
                    if !self.enough(mini) {
                        // Still there, so that nobody has to look for it.
                        let (x, y, x1, y1) = (r.x as f32, r.y as f32, (r.x + r.w) as f32, (r.y + r.h) as f32);
                        for (a, b) in [((x, y), (x1, y)), ((x, y1), (x1, y1)), ((x, y), (x, y1)), ((x1, y), (x1, y1))] {
                            line(s, a, b, 4, BLACK, 16);
                        }
                        text.centred(s, r.x + r.w / 2, r.y + 140, "Needs 3", 64.0, BLACK);
                        text.centred(s, r.x + r.w / 2, r.y + 210, "players", 64.0, BLACK);
                        text.centred(s, r.x + r.w / 2, r.y + r.h - 20, mini.name(), text.fit(mini.name(), 54.0, r.w - 20), BLACK);
                        continue;
                    }
                    s.fill(r, BLACK);
                    s.fill(r.inset(4), WHITE);
                    let d = demo(mini, Level::Big, Hand::Right, &mut Rng::new(11));
                    crate::party::thumbnail(s, ui, &d, Rect::new(r.x + 10, r.y + 10, r.w - 20, r.h - 80));
                    text.centred(s, r.x + r.w / 2, r.y + r.h - 20, mini.name(), text.fit(mini.name(), 54.0, r.w - 20), BLACK);
                }
                (_, B::Party) => {
                    ui.chosen(s, r, "");
                    text.centred(s, mid, r.y + 180, &label, 180.0, WHITE);
                    for x in [-430.0, 430.0] {
                        ball(s, (mid as f32 + x, (r.y + r.h / 2) as f32), 88.0, WHITE);
                        picture(s, CROWN, (mid as f32 + x, (r.y + r.h / 2) as f32), 110.0);
                    }
                }
                _ if on => ui.chosen(s, r, &label),
                _ => ui.button(s, r, &label),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::MemSurface;
    use crate::party::Stage;

    fn press(a: &mut App, b: B) -> Act {
        let r = a.buttons().into_iter().find(|x| x.2 == b).unwrap_or_else(|| panic!("no {b:?}")).0;
        a.tap(r.x + r.w / 2, r.y + r.h / 2)
    }

    #[test]
    fn the_first_start_asks_for_a_name_and_keeps_it() {
        let mut a = App::new(3, vec![], vec![], vec![]);
        assert!(!a.buttons().iter().any(|b| b.2 == B::Save || b.2 == B::Back));
        for c in "ANN".chars() {
            press(&mut a, B::Key(c));
        }
        press(&mut a, B::Rub);
        press(&mut a, B::Piece(4));
        press(&mut a, B::Hand(Hand::Left));
        press(&mut a, B::Level(Level::Medium));
        assert!(a.take_profiles().is_none());
        press(&mut a, B::Save);
        let kept = a.take_profiles().unwrap();
        assert_eq!(kept, "An\tleft\tMedium\that\tAn\n");
        assert!(matches!(a.screen, Screen::Home));
        // The next start goes straight in.
        let a = App::new(3, crate::players::read_profiles(&kept), vec![], vec![]);
        assert!(matches!(a.screen, Screen::Home));
    }

    #[test]
    fn old_players_choose_a_piece_once_and_keep_their_id() {
        let mut a = App::new(3, crate::players::players("P left\nQ right"), vec![], vec![]);
        press(&mut a, B::Party);
        press(&mut a, B::Who(1));
        assert!(matches!(&a.screen, Screen::Edit(e) if e.join));
        press(&mut a, B::Key('U'));
        press(&mut a, B::Save);
        assert!(a.joined == [1] && a.people[1].id == "Q" && a.people[1].name == "Qu");
        press(&mut a, B::Who(1));
        assert!(a.joined.is_empty());
        press(&mut a, B::Who(1));
        assert!(a.joined == [1], "no second time");
        // A piece belongs to one player.
        press(&mut a, B::Who(0));
        let hers = a.people[1].piece.unwrap();
        assert_eq!(press(&mut a, B::Piece(hers)), Act::None);
    }

    #[test]
    fn eyes_shut_is_always_on_the_page_but_needs_three() {
        let who: String = (0..3).map(|i| format!("{i}\tright\tBig\t{}\tP{i}\n", PIECES[i].0)).collect();
        let blind = Mini::ALL.iter().position(|m| *m == Mini::Blind).unwrap();
        for n in 1..=3 {
            let mut a = App::new(3, crate::players::read_profiles(&who), vec![], vec![]);
            press(&mut a, B::Party);
            for i in 0..n {
                press(&mut a, B::Who(i));
            }
            press(&mut a, B::Next);
            press(&mut a, B::PickOne);
            for page in 1..=blind / A_PAGE {
                press(&mut a, B::Page(page));
            }
            assert_eq!(press(&mut a, B::Mini(blind)) == Act::Full, n == 3);
        }
    }

    #[test]
    fn every_game_is_on_one_of_the_pages() {
        let mut a = App::new(3, crate::players::read_profiles("0\tright\tBig\tdog\tP\n"), vec![], vec![]);
        for b in [B::Party, B::Who(0), B::Next, B::PickOne] {
            press(&mut a, b);
        }
        let mut seen = Vec::new();
        for page in 0.. {
            let buttons = a.buttons();
            for (i, x) in buttons.iter().enumerate() {
                assert_eq!(x.0.clipped(), Some(x.0));
                // None over another.
                for y in &buttons[..i] {
                    let both = x.0.with(y.0);
                    assert!(both.w >= x.0.w + y.0.w || both.h >= x.0.h + y.0.h, "{:?} {:?}", x.2, y.2);
                }
            }
            seen.extend(buttons.iter().filter_map(|b| if let B::Mini(i) = b.2 { Some(i) } else { None }));
            if !buttons.iter().any(|b| b.2 == B::Page(page + 1)) {
                break;
            }
            press(&mut a, B::Page(page + 1));
        }
        assert_eq!(seen, (0..Mini::ALL.len()).collect::<Vec<_>>());
        // And back the same way.
        press(&mut a, B::Page(0));
        press(&mut a, B::Mini(0));
        assert!(matches!(a.screen, Screen::Party(_)));
    }

    /// Plays whole parties by tapping what is there and drawing perfectly or not at all.
    #[test]
    fn parties_of_every_size_reach_the_end() {
        for n in 1..=8usize {
            let who: String = (0..n).map(|i| format!("{}\tright\tBig\t{}\tP{i}\n", i, PIECES[i].0)).collect();
            let mut a = App::new(n as u64 * 31, crate::players::read_profiles(&who), vec![], vec![]);
            press(&mut a, B::Party);
            for i in 0..n {
                press(&mut a, B::Who(i));
            }
            press(&mut a, B::Next);
            press(&mut a, B::Games(if n == 3 { 8 } else { 3 }));
            let (mut s, mut now, mut turns) = (MemSurface::new(), 0, 0);
            for step in 0..4000 {
                now += 50;
                let Screen::Party(p) = &a.screen else { break };
                assert!(step < 3999, "stuck in {:?}", p.stage);
                if p.stage == Stage::Play {
                    a.shown(now);
                    if !a.drawing() {
                        assert_eq!(a.tick(&mut s, now, false), Act::Blank);
                        a.shown(now);
                    }
                    turns += 1;
                    let Screen::Party(p) = &a.screen else { break };
                    for l in p.ideal() {
                        now += 900;
                        a.stroke(l.into_iter().map(|at| Sample { at, pressure: 1, ms: now }).collect());
                    }
                    let Screen::Party(p) = &a.screen else { break };
                    if p.stage == Stage::Play {
                        now += 60_000;
                        if a.wake(now).is_some() {
                            assert_eq!(a.tick(&mut s, now, true), Act::TakeStroke);
                            a.time_up(vec![Sample { at: (500.0, 500.0), pressure: 1, ms: now }]);
                        } else {
                            a.tap(crate::mini::DONE.x + 9, crate::mini::DONE.y + 9);
                        }
                    }
                    continue;
                }
                while a.wake(now).is_some() {
                    a.tick(&mut s, now, false);
                }
                let (x, y) = { let Screen::Party(p) = &a.screen else { break }; p.forward() };
                a.tap(x, y);
            }
            assert!(matches!(a.screen, Screen::Home), "{n}");
            assert_eq!(turns, n * if n == 3 { 8 } else { 3 });
        }
    }
}
