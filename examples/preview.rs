//! Draws the game's screens to PNG files on the Mac, with made-up strokes.
//! Usage: tools/check.sh <folder>

use linedraw::device::{SCREEN_H, SCREEN_W};
use linedraw::fb::MemSurface;
use linedraw::game::{Game, ROUNDS};
use linedraw::score::Sample;

fn save(g: &Game, path: String) {
    let mut s = MemSurface::new();
    g.draw(&mut s);
    let grey: Vec<u8> = s.pixels.iter().map(|p| ((p & 31) * 255 / 31) as u8).collect();
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), SCREEN_W as u32, SCREEN_H as u32);
    e.set_color(png::ColorType::Grayscale);
    e.write_header().unwrap().write_image_data(&grey).unwrap();
}

fn main() {
    let dir = std::env::args().nth(1).expect("a folder for the pictures");
    let who = linedraw::players::players("P left\nQ right\nR right\nS right\nT left\nU right\nW right");
    let old = linedraw::players::history("1\tP\tleft\tDots\tBig\t24\t2\n2\tP\tleft\tGhost\tBig\t24\t2\n3\tP\tleft\tGhost\tMedium\t20\t1\n");
    let mut g = Game::new(20270101, who, old);
    save(&g, format!("{dir}/0-who.png"));
    g.tap(200, 400);
    g.tap(900, 80);
    save(&g, format!("{dir}/0-other-hand.png"));
    g.tap(900, 80);
    save(&g, format!("{dir}/0-game.png"));
    let arg = |n: usize| std::env::args().nth(n).and_then(|l| l.parse::<usize>().ok()).unwrap_or(0);
    let ghost = arg(3) == 1;
    g.tap(200, 500 + 420 * ghost as i32);
    save(&g, format!("{dir}/0-level.png"));
    g.tap(200, 500 + 420 * arg(2) as i32);
    save(&g, format!("{dir}/1-start.png"));
    if ghost {
        g.hide();
        save(&g, format!("{dir}/1-hidden.png"));
    }
    for i in 0..ROUNDS {
        g.hide();
        let (a, b) = (g.rounds[i].from, g.rounds[i].to);
        let n = 150;
        let stroke = (0..=n).map(|j| {
            let t = j as f32 / n as f32;
            let off = [20.0, -12.0, 3.0][i % 3] * 4.0 * t * (1.0 - t) + [1.0, 5.0][i % 2] * (t * 37.0).sin();
            let u = t * 1.03;
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            // From memory the line lands low and to the left.
            let (mx, my) = if ghost { (-60.0, 90.0) } else { (0.0, 0.0) };
            let at = (mx + a.0 + (b.0 - a.0) * u - (b.1 - a.1) / len * off, my + a.1 + (b.1 - a.1) * u + (b.0 - a.0) / len * off);
            Sample { at, pressure: 2000, ms: j * 6 }
        }).collect();
        g.stroke(stroke);
        if i == 0 {
            save(&g, format!("{dir}/2-result.png"));
        }
        g.tap(1000, 1760);
    }
    save(&g, format!("{dir}/3-summary.png"));
}
