//! Draws every screen of the party to PNG files on the Mac, with made-up
//! players and strokes. Usage: tools/check.sh <folder> party

use linedraw::app::App;
use linedraw::art::PIECES;
use linedraw::device::{SCREEN_H, SCREEN_W};
use linedraw::fb::{MemSurface, Rect, Surface, BLACK};
use linedraw::game::Rng;
use linedraw::mini::{Mini, DONE};
use linedraw::party::{read_scores, Party, Stage};
use linedraw::players::{players, read_profiles, Player};
use linedraw::score::Sample;
use linedraw::app::Ui;

fn png(s: &MemSurface, path: String) {
    let grey: Vec<u8> = s.pixels.iter().map(|p| ((p & 31) * 255 / 31) as u8).collect();
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), SCREEN_W as u32, SCREEN_H as u32);
    e.set_color(png::ColorType::Grayscale);
    e.write_header().unwrap().write_image_data(&grey).unwrap();
}

fn main() {
    let dir = std::env::args().nth(1).expect("a folder for the pictures");
    let save = |a: &App, name: &str| {
        let mut s = MemSurface::new();
        a.draw(&mut s, 0);
        png(&s, format!("{dir}/{name}.png"));
    };
    let mut s = MemSurface::new();
    for (i, p) in PIECES.iter().map(|p| p.1).chain([linedraw::art::SHEEP, linedraw::art::WOLF, linedraw::art::CROWN, linedraw::art::MINE]).enumerate() {
        linedraw::art::picture(&mut s, p, (190.0 + 340.0 * (i % 4) as f32, 230.0 + 450.0 * (i / 4) as f32), 300.0);
    }
    png(&s, format!("{dir}/a-pieces.png"));

    let mut a = App::new(5, vec![], vec![], vec![]);
    a.tap(100, 370);
    save(&a, "b-first-start");
    let mut a = App::new(5, players("P left\nQ right\nR right\nS right\nT left\nU right\nW right"), vec![], vec![]);
    save(&a, "b-home-new");
    a.tap(700, 1200);
    save(&a, "b-join-new");
    let who = "P\tleft\tSmall\trocket\tPaul\nQ\tright\tMedium\tunicorn\tQuentina\nR\tright\tBig\tdino\tRo\nS\tright\tBig\toctopus\tSam\nT\tleft\tBig\tduck\tTilda\nU\tright\tBig\tghost\tUwe\nW\tright\tBig\tcar\tW\n";
    let everybody = read_profiles(who);
    let mut a = App::new(5, everybody.clone(), vec![], vec![]);
    save(&a, "b-home");
    a.tap(900, 1470);
    a.tap(200, 300);
    save(&a, "b-edit");
    a.tap(1250, 80);
    a.tap(1250, 80);
    a.tap(700, 1200);
    for i in [0, 1, 4] {
        a.tap(200 + 418 * (i % 3), 400 + 440 * (i / 3));
    }
    save(&a, "b-join");
    a.tap(700, 1700);
    save(&a, "b-length");
    a.tap(700, 1400);
    save(&a, "b-pick");
    a.tap(1100, 1760);
    save(&a, "b-pick2");

    // Every game, then the screens after it, with a few players.
    let ui = Ui::default();
    let old = read_scores(&Mini::ALL.iter().map(|m| format!("1\tQ\t{m:?}\tBig\t72\n")).collect::<String>());
    for (k, mini) in Mini::ALL.into_iter().enumerate() {
        let n = [3, 7, 4, 2][k % 4].max(if mini == Mini::Blind { 7 } else { 0 });
        let who: Vec<Player> = everybody.iter().rev().take(n).cloned().collect();
        let mut p = Party::new(who, vec![mini, Mini::Race], old.clone(), &everybody, 77 + k as u64);
        let mut shot = 0;
        let mut out = |p: &Party, what: &str| {
            let mut s = MemSurface::new();
            p.draw(&mut s, &ui, 9000);
            png(&s, format!("{dir}/{}{k:02}-{mini:?}-{shot}-{what}.png", if what == "play" || what == "scored" { "c" } else { "d" }));
            shot += 1;
        };
        let (mut rng, mut now, mut turns) = (Rng::new(k as u64 + 3), 1000, 0);
        let mut last = None;
        for _ in 0..200 {
            let stage = p.stage;
            let new = last != Some(stage);
            last = Some(stage);
            if stage == Stage::Play {
                p.shown(now);
                if !p.drawing() {
                    let mut s = MemSurface::new();
                    if turns == 0 { out(&p, "look"); }
                    p.tick(&mut s, &ui, now, false);
                    p.shown(now);
                }
                if turns == 0 { out(&p, "play"); }
                turns += 1;
                let shake = rng.between(5.0, 40.0);
                for (k, l) in p.ideal().into_iter().enumerate() {
                    now = now.max(p.cue(k).unwrap_or(0));
                    p.tick(&mut s, &ui, now, false);
                    let m = l.len();
                    let (a, b) = (rng.between(0.02, 0.05), rng.between(-1.0, 1.0));
                    // An even pace in distance, more or less.
                    let mut d = 0.0f32;
                    let mut before = l[0];
                    let st = l.iter().enumerate().map(|(i, q)| {
                        d += (q.0 - before.0).hypot(q.1 - before.1);
                        before = *q;
                        now += 2;
                        let u = i as f32 / m as f32;
                        Sample { at: (q.0 + shake * (d * a * 0.4).sin(), q.1 + shake * b * u + shake * 0.6 * (d * a * 0.27).cos()), pressure: p.press(*q), ms: now + (d * 1.6) as u64 }
                    }).collect();
                    now += 1500;
                    p.stroke(st);
                }
                if p.stage == Stage::Play {
                    now += 90_000;
                    if p.wake(now).is_some() { p.time_up(vec![]); } else { p.tap(DONE.x + 5, DONE.y + 5); }
                }
                if turns == 1 {
                    let mut s = MemSurface::new();
                    while p.wake(now).is_some() { p.tick(&mut s, &ui, now, false); }
                    out(&p, "scored");
                }
                continue;
            }
            let mut s = MemSurface::new();
            if stage == Stage::Board { for _ in 0..3 { p.tick(&mut s, &ui, now, false); } }
            if new && stage != Stage::Scored { out(&p, &format!("{stage:?}")); }
            if stage == Stage::Podium {
                p.draw(&mut s, &ui, now);
                while p.wake(now).is_some() { p.tick(&mut s, &ui, now, false); }
                s.fill(Rect::new(0, 0, 1, 1), BLACK);
                png(&s, format!("{dir}/e-{k:02}-podium.png"));
                break;
            }
            let (x, y) = p.forward();
            p.tap(x, y);
        }
    }
}
