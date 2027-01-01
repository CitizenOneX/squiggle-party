//! How long the heaviest screens take to draw, in memory. For the tablet,
//! which is some thirty times slower than a Mac.
use linedraw::{app::App, fb::MemSurface, players::read_profiles};
use std::time::Instant;
fn main() {
    let who: String = linedraw::art::PIECES.iter().take(7).enumerate().map(|(i, p)| format!("{i}\tright\tBig\t{}\tPlayer {i}\n", p.0)).collect();
    let mut a = App::new(5, read_profiles(&who), vec![], vec![]);
    let mut s = MemSurface::new();
    let mut time = |a: &App, what: &str| { let t = Instant::now(); a.draw(&mut s, 0); println!("{what}: {} ms", t.elapsed().as_millis()); };
    time(&a, "home");
    a.tap(700, 1200);
    for i in 0..7 { a.tap(200 + 418 * (i % 3), 400 + 440 * (i / 3)); }
    time(&a, "join");
    a.tap(700, 1700);
    time(&a, "length");
    a.tap(700, 1400);
    time(&a, "pick");
    for i in 0..13 {
        let t = Instant::now();
        a.tap(200 + 418 * (i % 3), 300 + 325 * (i / 3));
        println!("game {i} made in {} ms", t.elapsed().as_millis());
        time(&a, "  intro");
        a.tap(700, 1720);
        time(&a, "  handover");
        a.tap(700, 1720);
        time(&a, "  page");
        a.tap(1275, 80); a.tap(700, 1290); // stop, yes
        a.tap(700, 1200); a.tap(700, 1700); a.tap(700, 1400);
    }
}
