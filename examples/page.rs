//! Saves the pages of one mini-game as pictures, as they would be on the
//! tablet: the instructions, the page before any ink, and the page after a
//! perfect, a hasty and a shaky go. For looking at a game without a tablet.
//! Usage: cargo run --example page -- Mini folder [Big|Medium|Small] [seed]

use linedraw::{device::*, fb::{MemSurface, Rect, Surface, BLACK}, game::Rng, mini::{Mini, Turn}, party::{Party, Stage}, app::Ui, players::{read_profiles, Hand}, score::{resample, Level, Sample}};

fn save(s: &MemSurface, path: String) {
    let grey: Vec<u8> = s.pixels.iter().map(|p| ((p & 31) * 255 / 31) as u8).collect();
    let mut e = png::Encoder::new(std::fs::File::create(&path).unwrap(), SCREEN_W as u32, SCREEN_H as u32);
    e.set_color(png::ColorType::Grayscale);
    e.write_header().unwrap().write_image_data(&grey).unwrap();
    println!("{path}");
}

fn main() {
    let arg = |n| std::env::args().nth(n);
    let (name, dir) = (arg(1).expect("a mini-game, such as Munch"), arg(2).expect("a folder"));
    let mini = Mini::ALL.into_iter().find(|m| format!("{m:?}") == name).expect("no such mini-game");
    let level = arg(3).map_or(Level::Big, |l| Level::ALL.into_iter().find(|v| format!("{v:?}") == l).expect("Big, Medium or Small"));
    let seed = arg(4).map_or(5, |s| s.parse().expect("a number"));
    let (ui, mut s) = (Ui::default(), MemSurface::new());

    // As in a party, up to the page to draw on.
    let who = read_profiles(&format!("a\tright\t{level:?}\tduck\tIvy\nb\tright\t{level:?}\tdino\tMax\nc\tright\t{level:?}\that\tPip\n"));
    let mut p = Party::new(who.clone(), vec![mini], vec![], &who, seed);
    for k in 0.. {
        p.draw(&mut s, &ui, 0);
        save(&s, format!("{dir}/{k}-{}.png", if p.stage == Stage::Play { "page" } else { "before" }));
        if p.stage == Stage::Play {
            break;
        }
        let (x, y) = p.forward();
        p.tap(x, y);
    }

    for (k, name, speed, shake) in [(7, "perfect", 1200.0, 0.0), (8, "hasty", 3000.0, 14.0), (9, "shaky", 500.0, 26.0)] {
        let mut t = Turn::new(mini, level, Hand::Right, &mut Rng::new(seed));
        t.ride(linedraw::art::PIECES[9].1);
        t.hide();
        t.shown(0);
        let mut now = 500.0f32;
        for (k, l) in t.ideal().into_iter().enumerate() {
            now = now.max(t.cue(k).unwrap_or(0) as f32);
            let long: f32 = l.windows(2).map(|w| (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1)).sum();
            let l = resample(&l, (long / 6.0) as usize + 2);
            t.stroke(l.iter().enumerate().map(|(i, at)| {
                now += 6.0 / speed * 1000.0;
                let at = (at.0 + shake * (i as f32 * 0.05).sin(), at.1 + shake * (i as f32 * 0.037).cos());
                Sample { at, pressure: t.press(at), ms: now as u64 }
            }).collect());
        }
        if !t.over() {
            t.finish();
        }
        s.fill(Rect::SCREEN, linedraw::fb::WHITE);
        t.draw(&mut s, &ui.text);
        let score = t.score.clone().unwrap();
        ui.text.draw(&mut s, 90, 1640, &format!("{name}: {} points. {}", score.points, score.note), 56.0, BLACK);
        println!("{name}: {} points. {}", score.points, score.note);
        save(&s, format!("{dir}/{k}-{name}.png"));
    }
}
