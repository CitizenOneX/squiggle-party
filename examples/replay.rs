//! Scores kept turns again with the scoring as it is now, to tune it from
//! real drawings. Usage: cargo run --example replay -- party.jsonl [Mini [folder for pictures]]
//! Turns kept before the seed was written down can only be done for Shapes.

use linedraw::{device::*, fb::MemSurface, game::Rng, mini::{Mini, Turn}, players::Hand, score::{Level, Sample}, text::Text};

fn field<'a>(l: &'a str, name: &str) -> Option<&'a str> {
    let rest = &l[l.find(&format!("\"{name}\":"))? + name.len() + 3..];
    Some(rest.split([',', '}']).next()?.trim_matches('"'))
}

fn main() {
    let arg = |n| std::env::args().nth(n);
    let text = std::fs::read_to_string(arg(1).expect("a file of turns")).unwrap();
    for (n, l) in text.lines().enumerate() {
        let (Some(mini), Some(level)) = (field(l, "mini"), field(l, "level")) else { continue };
        let Some(mini) = Mini::ALL.into_iter().find(|m| format!("{m:?}") == mini) else { continue };
        let Some(level) = Level::ALL.into_iter().find(|v| format!("{v:?}") == level) else { continue };
        let seed = field(l, "seed").and_then(|s| s.parse::<u64>().ok());
        if arg(2).is_some_and(|m| !m.is_empty() && m != format!("{mini:?}")) || (seed.is_none() && mini != Mini::Shapes) {
            continue;
        }
        let hand = if field(l, "hand") == Some("left") { Hand::Left } else { Hand::Right };
        let mut t = Turn::new(mini, level, hand, &mut Rng::new(seed.unwrap_or(1)));
        if t.look_ms().is_some() {
            t.hide();
        }
        let waited = field(l, "waited").and_then(|w| w.parse::<u64>().ok()).unwrap_or(0);
        t.shown(0);
        let xyt = l.split("\"xyt\":[").nth(1).unwrap_or("").trim_end_matches('}').trim_end_matches(']');
        let each = if mini == Mini::Squash { 4 } else { 3 };
        for s in xyt.split("]],").filter(|s| !s.is_empty()) {
            let v: Vec<f32> = s.split(['[', ']', ',']).filter_map(|v| v.parse().ok()).collect();
            t.stroke(v.chunks_exact(each).map(|p| Sample { at: (p[0], p[1]), pressure: p.get(3).map_or(1, |p| *p as i32), ms: waited + p[2] as u64 }).collect());
        }
        if !t.over() {
            t.finish();
        }
        let score = t.score.clone().unwrap();
        println!("{n} {} {mini:?} {level:?}: {} -> {} {} {:?}", field(l, "player").unwrap_or(""), field(l, "points").unwrap_or(""), score.points, score.note, t.said());
        if let Some(dir) = arg(3) {
            let mut s = MemSurface::new();
            t.draw(&mut s, &Text::default());
            let grey: Vec<u8> = s.pixels.iter().map(|p| ((p & 31) * 255 / 31) as u8).collect();
            let mut e = png::Encoder::new(std::fs::File::create(format!("{dir}/{n:03}.png")).unwrap(), SCREEN_W as u32, SCREEN_H as u32);
            e.set_color(png::ColorType::Grayscale);
            e.write_header().unwrap().write_image_data(&grey).unwrap();
        }
    }
}
