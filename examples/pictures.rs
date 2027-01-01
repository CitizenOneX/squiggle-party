//! Makes the pictures in the README, with an invented family.
//! Usage: cargo run --release --example pictures -- docs/img

use linedraw::app::{App, Ui};
use linedraw::art::lines;
use linedraw::device::{SCREEN_H, SCREEN_W};
use linedraw::fb::MemSurface;
use linedraw::game::Rng;
use linedraw::mini::{Mini, DONE};
use linedraw::party::{Party, Stage};
use linedraw::players::{read_profiles, Player};
use linedraw::score::{Sample, P};

const FAMILY: &str = "1\tright\tSmall\trocket\tMum\n2\tleft\tMedium\that\tGrandpa\n3\tright\tBig\tunicorn\tIvy\n4\tright\tBig\tdino\tMax\n5\tright\tBig\tduck\tPip\n";
/// How unsteady each of them is.
const SHAKE: [(&str, f32); 5] = [("1", 11.0), ("2", 15.0), ("3", 17.0), ("4", 23.0), ("5", 30.0)];
const K: usize = 3;

/// A third of the size, in greys.
fn small(s: &MemSurface) -> Vec<u8> {
    let (w, h) = (SCREEN_W as usize, SCREEN_H as usize);
    (0..h / K).flat_map(|y| (0..w / K).map(move |x| (x, y))).map(|(x, y)| {
        let sum: u32 = (0..K * K).map(|i| (s.pixels[(y * K + i / K) * w + x * K + i % K] & 31) as u32).sum();
        (sum * 255 / 31 / (K * K) as u32) as u8
    }).collect()
}

fn png(s: &MemSurface, path: String) {
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), (SCREEN_W as usize / K) as u32, (SCREEN_H as usize / K) as u32);
    e.set_color(png::ColorType::Grayscale);
    e.set_compression(png::Compression::Best);
    e.write_header().unwrap().write_image_data(&small(s)).unwrap();
}

struct Film {
    out: gif::Encoder<std::fs::File>,
}

impl Film {
    fn new(path: String) -> Film {
        let greys: Vec<u8> = (0..16).flat_map(|i| [i * 17; 3]).collect();
        let mut out = gif::Encoder::new(std::fs::File::create(path).unwrap(), (SCREEN_W as usize / K) as u16, (SCREEN_H as usize / K) as u16, &greys).unwrap();
        out.set_repeat(gif::Repeat::Infinite).unwrap();
        Film { out }
    }
    /// Show this for so many hundredths of a second.
    fn show(&mut self, s: &MemSurface, time: u16) {
        let px: Vec<u8> = small(s).iter().map(|v| (*v as u16 * 15 / 255) as u8).collect();
        let mut f = gif::Frame::from_indexed_pixels((SCREEN_W as usize / K) as u16, (SCREEN_H as usize / K) as u16, px, None);
        f.delay = time;
        self.out.write_frame(&f).unwrap();
    }
}

/// A line as a hand would draw it: it drifts and shakes, a little
/// differently every time, and does not quite end where it should.
fn by_hand(l: &[P], shake: f32, rng: &mut Rng) -> Vec<P> {
    let wave: Vec<(f32, f32, f32)> = (0..8).map(|i| (rng.between(0.6, 1.0) / (140.0 + 90.0 * (i / 2) as f32), rng.between(0.0, 6.3), rng.between(0.2, 0.6))).collect();
    let (dx, dy) = (rng.between(-0.5, 0.5) * shake, rng.between(-0.5, 0.5) * shake);
    let (mut d, mut out) = (0.0f32, Vec::new());
    for w in l.windows(2) {
        let len = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        for i in 0..(len / 7.0).ceil().max(1.0) as usize {
            let t = i as f32 / (len / 7.0).ceil().max(1.0);
            let at = d + len * t;
            let off = |k: usize| wave.iter().skip(k).step_by(2).map(|(f, p, a)| a * (at * f * 6.3 + p).sin()).sum::<f32>();
            out.push((w[0].0 + (w[1].0 - w[0].0) * t + shake * off(0) + dx, w[0].1 + (w[1].1 - w[0].1) * t + shake * off(1) + dy));
        }
        d += len;
    }
    out
}

/// A house drawn with the eyes shut: every part is near where it belongs.
fn blind(shake: f32, rng: &mut Rng) -> Vec<Vec<P>> {
    ["M20 45 L50 14 L80 45", "M22 46 L22 92 L78 92 L78 46", "M44 92 L44 66 L58 66 L58 92", "M28 54 L40 54 L40 64 L28 64 Z", "M64 54 L74 54 L74 64 L64 64 Z", "M66 28 L66 12 L74 12 L74 36"].iter().map(|p| {
        let (k, x, y) = (rng.between(7.5, 10.5), rng.between(-5.0, 5.0) * shake, rng.between(-5.0, 5.0) * shake);
        let l: Vec<P> = lines(p)[0].iter().map(|p| (702.0 + (p.0 - 50.0) * k + x, 880.0 + (p.1 - 50.0) * k + y)).collect();
        by_hand(&l, shake * 1.6, rng)
    }).collect()
}

fn speed(mini: Mini) -> f32 {
    match mini { Mini::Race | Mini::Puddles => 380.0, Mini::Maze => 300.0, Mini::Munch | Mini::Colour => 1100.0, Mini::Hose => 900.0, Mini::Kick => 1500.0, Mini::Stars => 800.0, _ => 620.0 }
}

/// Plays the turn on the page, filming it if asked to.
fn play(p: &mut Party, ui: &Ui, mini: Mini, who: &str, now: &mut u64, rng: &mut Rng, mut film: Option<&mut Film>, half: Option<String>) {
    let shake = SHAKE.iter().find(|s| s.0 == who).map_or(10.0, |s| s.1);
    let mut s = MemSurface::new();
    p.draw(&mut s, ui, *now);
    p.shown(*now);
    if !p.drawing() {
        if let Some(f) = film.as_deref_mut() {
            f.show(&s, 220);
        }
        p.tick(&mut s, ui, *now, false);
        p.shown(*now);
        p.draw(&mut s, ui, *now);
    }
    if let Some(f) = film.as_deref_mut() {
        f.show(&s, 90);
    }
    let strokes = if mini == Mini::Blind { blind(shake * 0.7, rng)
    } else if mini == Mini::Mines && who == "4" {
        vec![vec![(702.0, 1420.0), (702.0, 300.0)]] // Max does not look where he is going
    } else if mini == Mini::Puddles && who == "4" {
        vec![p.ideal().into_iter().flatten().collect()] // nor here
    } else {
        p.ideal()
    };
    for (k, l) in strokes.into_iter().enumerate() {
        // Flowers come and go meanwhile.
        while p.cue(k).is_some_and(|cue| cue > *now) {
            *now += p.wake(*now).unwrap_or(1000);
            p.tick(&mut s, ui, *now, false);
            if let Some(f) = film.as_deref_mut() {
                f.show(&s, 30);
            }
        }
        // Counting corners and keeping to a road take more care.
        let care = match mini { Mini::Snail => 0.13, Mini::Race => 1.2, Mini::Maze => 1.3, Mini::Puddles => 0.9, Mini::Squash | Mini::Colour => 0.5, Mini::Hose => 1.2, Mini::Kick => 0.6, Mini::Mines => 0.5, Mini::Mirror | Mini::Flash | Mini::Twins => 2.2, Mini::Tightrope | Mini::Slice => 1.5, _ => 1.0 };
        let start = l[0];
        let mut l = if mini == Mini::Blind { l } else { by_hand(&l, shake * care, rng) };
        if mini == Mini::Twins {
            l.insert(0, start); // a body begins at its head
        }
        let slow = speed(mini) * if shake > 20.0 { 0.75 } else { 1.0 };
        *now += 400;
        let mut stroke: Vec<Sample> = Vec::new();
        let mut t = *now as f32;
        let every = (l.len() / 14).max(1);
        for (i, at) in l.iter().enumerate() {
            if let Some(b) = stroke.last() {
                t += (at.0 - b.at.0).hypot(at.1 - b.at.1) / slow * 1000.0;
            }
            stroke.push(Sample { at: *at, pressure: p.press(*at), ms: t as u64 });
            p.ink(&mut s, &stroke, stroke.len().saturating_sub(2));
            if let Some(path) = half.as_ref().filter(|_| i == l.len() * 9 / 20) {
                png(&s, path.clone());
            }
            if i % every == every - 1 {
                if let Some(f) = film.as_deref_mut() {
                    f.show(&s, 9);
                }
            }
        }
        *now = t as u64;
        p.stroke(stroke);
    }
    if p.stage == Stage::Play {
        if p.wake(*now).is_some() {
            *now += 90_000;
            p.time_up(vec![]);
        } else {
            p.tap(DONE.x + 5, DONE.y + 5);
        }
    }
}

fn main() {
    let dir = std::env::args().nth(1).expect("a folder for the pictures");
    let family = read_profiles(FAMILY);
    let ui = Ui::default();
    let save = |a: &App, name: &str| {
        let mut s = MemSurface::new();
        a.draw(&mut s, 0);
        png(&s, format!("{dir}/{name}.png"));
    };
    let mut film = Film::new(format!("{dir}/party.gif"));

    let mut a = App::new(5, family.clone(), vec![], vec![]);
    save(&a, "home");
    let mut s = MemSurface::new();
    a.draw(&mut s, 0);
    film.show(&s, 160);
    a.tap(700, 1200);
    for i in [2, 3, 0] {
        a.draw(&mut s, 0);
        film.show(&s, 45);
        a.tap(200 + 418 * (i % 3), 400 + 440 * (i / 3));
    }
    a.draw(&mut s, 0);
    film.show(&s, 120);
    a.tap(200 + 418, 400 + 440);
    save(&a, "join");
    let mut a = App::new(5, family[..4].to_vec(), vec![], vec![]);
    a.tap(900, 1470);
    a.tap(200 + 418, 400 + 440);
    for i in [9, 7, 9] {
        a.tap(148 + 123 * i, 415); // P, I, P
    }
    a.tap(90 + 204 * 3 + 90, 960 + 204 + 90); // the duck
    save(&a, "player");
    let mut a = App::new(5, family.clone(), vec![], vec![]);
    a.tap(700, 1200);
    for i in 0..3 {
        a.tap(200 + 418 * i, 400);
    }
    a.tap(700, 1700);
    a.tap(700, 1400);
    save(&a, "games");

    // One turn of every game.
    for (k, mini) in Mini::ALL.into_iter().enumerate() {
        let who: Vec<Player> = if mini == Mini::Blind { family.clone() } else { vec![family[2].clone(), family[3].clone()] };
        let mut p = Party::new(who, vec![mini, Mini::Race], vec![], &family, 400 + k as u64);
        let (mut rng, mut now, mut turns) = (Rng::new(90 + k as u64), 1000, 0);
        for _ in 0..40 {
            match p.stage {
                Stage::Play => {
                    let id = p.playing().id.clone();
                    play(&mut p, &ui, mini, &id, &mut now, &mut rng, None, (mini == Mini::Munch && turns == 0).then(|| format!("{dir}/munch.png")));
                    turns += 1;
                    while p.wake(now).is_some() {
                        p.tick(&mut s, &ui, now, false);
                    }
                    if turns == 1 {
                        p.draw(&mut s, &ui, now);
                        // An empty plate says little: that one was taken half way.
                        if mini != Mini::Munch {
                            png(&s, format!("{dir}/{}.png", format!("{mini:?}").to_lowercase()));
                        }
                        if mini != Mini::Blind {
                            break;
                        }
                    }
                }
                Stage::Vote => {
                    p.draw(&mut s, &ui, now);
                    png(&s, format!("{dir}/blind.png"));
                    break;
                }
                _ => {
                    let (x, y) = p.forward();
                    p.tap(x, y);
                }
            }
        }
    }

    // A short party, filmed.
    let who = vec![family[2].clone(), family[3].clone(), family[0].clone()];
    let minis = vec![Mini::Munch, Mini::Maze, Mini::Puddles];
    let mut p = Party::new(who, minis.clone(), vec![], &family, 29);
    let (mut rng, mut now, mut turns) = (Rng::new(12), 1000, 0);
    for _ in 0..200 {
        let mini = minis[turns / 3 % 3];
        // All of the first turn in each game; the others go by quickly.
        let filmed = turns % 3 == 0;
        match p.stage {
            Stage::Play => {
                let id = p.playing().id.clone();
                play(&mut p, &ui, mini, &id, &mut now, &mut rng, filmed.then_some(&mut film), None);
                turns += 1;
                p.draw(&mut s, &ui, now);
                while p.wake(now).is_some() {
                    p.tick(&mut s, &ui, now, false);
                    if filmed {
                        film.show(&s, 8);
                    }
                }
                p.draw(&mut s, &ui, now);
                film.show(&s, if filmed { 190 } else { 110 });
            }
            stage => {
                p.draw(&mut s, &ui, now);
                if stage == Stage::Handover && turns == 1 {
                    png(&s, format!("{dir}/turn.png"));
                }
                if stage == Stage::Ranking && turns == 6 {
                    png(&s, format!("{dir}/places.png"));
                }
                let skipped = stage == Stage::Handover && !filmed && turns > 2;
                if stage != Stage::Podium && !skipped {
                    film.show(&s, match stage { Stage::Intro => 190, Stage::Handover => 100, Stage::Ranking | Stage::Prizes => 220, _ => 60 });
                }
                while p.wake(now).is_some() {
                    p.tick(&mut s, &ui, now, false);
                    film.show(&s, if stage == Stage::Board { 14 } else { 10 });
                }
                if stage == Stage::Board {
                    p.draw(&mut s, &ui, now);
                    film.show(&s, 120);
                    if turns == 6 {
                        png(&s, format!("{dir}/board.png"));
                    }
                }
                if stage == Stage::Podium {
                    png(&s, format!("{dir}/podium.png"));
                    film.show(&s, 400);
                    break;
                }
                let (x, y) = p.forward();
                p.tap(x, y);
            }
        }
    }
}
