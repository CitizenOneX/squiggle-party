//! Small pictures as vector paths, drawn at any size in black and white:
//! the players' pieces, and the things in the mini-games.
//!
//! A picture is one layer a line: how to paint, then a path as in SVG with
//! absolute M L H V C Q Z, and E for an ellipse (centre, radii). Paints are
//! k (fill black), w (fill white), sN (a line N thick) and oN (white inside,
//! with a line N thick around it). A picture is 100 by 100.

use crate::fb::{Rect, Surface, BLACK, WHITE};
use crate::score::P;

/// The lines of a path, curves made into short straight pieces.
pub fn lines(path: &str) -> Vec<Vec<P>> {
    let mut out: Vec<Vec<P>> = Vec::new();
    let spaced: String = path.chars().flat_map(|c| if c.is_ascii_alphabetic() { vec![' ', c, ' '] } else if c == ',' { vec![' '] } else { vec![c] }).collect();
    let mut t = spaced.split_whitespace().peekable();
    let mut cmd = 'M';
    while let Some(next) = t.peek() {
        if next.starts_with(|c: char| c.is_ascii_alphabetic()) {
            cmd = next.chars().next().unwrap_or('M');
            t.next();
            if cmd == 'Z' {
                if let Some(l) = out.last_mut() {
                    l.push(l[0]);
                }
                continue;
            }
        }
        let mut n = || t.next().and_then(|v| v.parse::<f32>().ok()).expect("a number in a picture's path");
        let at = out.last().and_then(|l| l.last().copied()).unwrap_or((0.0, 0.0));
        let curve = |to: &mut Vec<P>, a: P, b: P, c: P| {
            for i in 1..=14 {
                let (t, u) = (i as f32 / 14.0, 1.0 - i as f32 / 14.0);
                let f = |p0: f32, p1: f32, p2: f32, p3: f32| u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3;
                to.push((f(at.0, a.0, b.0, c.0), f(at.1, a.1, b.1, c.1)));
            }
        };
        match cmd {
            'M' => {
                let p = (n(), n());
                out.push(vec![p]);
                cmd = 'L';
            }
            'E' => {
                let (x, y, rx, ry) = (n(), n(), n(), n());
                out.push((0..=40).map(|i| (i as f32 / 40.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| (x + rx * s, y - ry * c)).collect());
            }
            _ => {
                let l = out.last_mut().expect("a path starts with M");
                match cmd {
                    'L' => l.push((n(), n())),
                    'H' => l.push((n(), at.1)),
                    'V' => l.push((at.0, n())),
                    'C' => {
                        let (a, b, c) = ((n(), n()), (n(), n()), (n(), n()));
                        curve(l, a, b, c);
                    }
                    'Q' => {
                        let (q, c) = ((n(), n()), (n(), n()));
                        let pull = |p: P| (p.0 + (q.0 - p.0) * 2.0 / 3.0, p.1 + (q.1 - p.1) * 2.0 / 3.0);
                        curve(l, pull(at), pull(c), c);
                    }
                    _ => panic!("{cmd} in a picture's path"),
                }
            }
        }
    }
    out
}

/// Fill what the lines enclose.
pub fn fill<S: Surface>(s: &mut S, shape: &[Vec<P>], colour: u16) {
    let ys = || shape.iter().flatten().map(|p| p.1);
    let (top, bottom) = (ys().fold(f32::MAX, f32::min).floor() as i32, ys().fold(f32::MIN, f32::max).ceil() as i32);
    let mut cuts: Vec<f32> = Vec::new();
    for y in top..=bottom {
        let mid = y as f32 + 0.5;
        cuts.clear();
        for l in shape {
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                if (a.1 <= mid) != (b.1 <= mid) {
                    cuts.push(a.0 + (mid - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
        }
        cuts.sort_by(f32::total_cmp);
        for c in cuts.chunks_exact(2) {
            let (x0, x1) = (c[0].round() as i32, c[1].round() as i32);
            s.fill(Rect::new(x0, y, x1 - x0, 1), colour);
        }
    }
}

/// A line of round dabs, for thick lines at any slant.
pub fn thick<S: Surface>(s: &mut S, line: &[P], w: f32, colour: u16) {
    let r = w / 2.0;
    for p in line.windows(2) {
        let (dx, dy) = (p[1].0 - p[0].0, p[1].1 - p[0].1);
        let len = dx.hypot(dy);
        if len > 0.01 && w > 3.0 {
            let (nx, ny) = (-dy / len * r, dx / len * r);
            fill(s, &[vec![(p[0].0 + nx, p[0].1 + ny), (p[1].0 + nx, p[1].1 + ny), (p[1].0 - nx, p[1].1 - ny), (p[0].0 - nx, p[0].1 - ny)]], colour);
        } else if w <= 4.0 {
            crate::game::line(s, p[0], p[1], w.round().max(1.0) as i32, colour, 0);
        }
    }
    if w > 4.0 {
        for p in line {
            ball(s, *p, r, colour);
        }
    }
}

pub fn ball<S: Surface>(s: &mut S, c: P, r: f32, colour: u16) {
    for dy in -(r.ceil() as i32)..=r.ceil() as i32 {
        let half = r * r - (dy * dy) as f32;
        if half >= 0.0 {
            let half = half.sqrt();
            s.fill(Rect::new((c.0 - half).round() as i32, c.1.round() as i32 + dy, (2.0 * half).round().max(1.0) as i32, 1), colour);
        }
    }
}

/// A picture `size` pixels wide with its middle at `c`.
pub fn picture<S: Surface>(s: &mut S, picture: &str, c: P, size: f32) {
    let k = size / 100.0;
    for layer in picture.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (paint, path) = layer.split_once(' ').expect("a paint and a path");
        let mut shape = lines(path);
        for p in shape.iter_mut().flatten() {
            *p = (c.0 + (p.0 - 50.0) * k, c.1 + (p.1 - 50.0) * k);
        }
        let (kind, w) = paint.split_at(1);
        match kind {
            "k" => fill(s, &shape, BLACK),
            "w" | "o" => fill(s, &shape, WHITE),
            _ => {}
        }
        if let Ok(w) = w.parse::<f32>() {
            for l in &shape {
                thick(s, l, (w * k).max(1.5), BLACK);
            }
        }
    }
}

/// Rays from a point to the edges of the screen, black and white in turn.
pub fn rays<S: Surface>(s: &mut S, c: P, n: usize) {
    s.fill(Rect::SCREEN, BLACK);
    let at = |i: f32| {
        let a = i / n as f32 * std::f32::consts::PI;
        (c.0 + a.cos() * 2600.0, c.1 + a.sin() * 2600.0)
    };
    for i in 0..n {
        fill(s, &[vec![c, at(2.0 * i as f32), at(2.0 * i as f32 + 0.5)]], WHITE);
    }
}

/// A star with `points` points; `deep` is how far in the dents go.
pub fn spikes(c: P, r: f32, points: usize, deep: f32) -> Vec<P> {
    (0..=points * 2).map(|i| {
        let a = (i as f32 / points as f32 - 0.5) * std::f32::consts::PI;
        let d = if i % 2 == 0 { r } else { r * deep };
        (c.0 + a.cos() * d, c.1 + a.sin() * d)
    }).collect()
}

/// The pieces to choose from. The names are what the profiles file holds.
pub const PIECES: [(&str, &str); 14] = [
    ("dog", "k M26 24 C4 24 4 66 18 76 C30 74 32 46 36 34 Z
        k M74 24 C96 24 96 66 82 76 C70 74 68 46 64 34 Z
        o4 M50 16 C74 16 78 36 76 54 C74 78 64 88 50 88 C36 88 26 78 24 54 C22 36 26 16 50 16 Z
        k M54 20 C74 20 76 40 73 50 C64 56 54 50 54 40 Z
        k E 38 44 4.5 5.5
        w E 63 42 4.5 5.5
        k E 50 60 9 6.5
        s3 M50 64 C50 76 36 77 35 69
        s3 M50 64 C50 76 64 77 65 69
        k M45 75 L55 75 C56 86 44 86 45 75 Z"),
    ("cat", "k M14 8 L40 26 Q50 23 60 26 L86 8 L87 50 Q84 88 50 90 Q16 88 13 50 Z
        w M21 20 L33 29 L22 38 Z
        w M79 20 L67 29 L78 38 Z
        w E 34 50 9 10
        w E 66 50 9 10
        k E 34 50 3 9
        k E 66 50 3 9
        w M44 64 L56 64 L50 71 Z
        w E 41 76 9 6
        w E 59 76 9 6
        s2.5 M2 62 L24 67 M2 78 L24 75 M98 62 L76 67 M98 78 L76 75"),
    ("car", "k M4 68 C2 54 8 50 28 47 L42 30 L68 30 L80 47 C94 49 98 56 96 68 Z
        w M45 36 L54 36 L54 47 L36 47 Z
        w M59 36 L65 36 L73 47 L59 47 Z
        w E 91 56 3 3
        w E 25 70 15 15
        w E 75 70 15 15
        k E 25 70 12 12
        k E 75 70 12 12
        w E 25 70 5 5
        w E 75 70 5 5"),
    ("ship", "k M3 60 L97 60 L84 82 L14 82 Z
        k M36 60 V44 H43 V30 H57 V44 H66 V60 Z
        s3 M50 30 V8
        k M50 8 L68 14 L50 20 Z
        k M16 60 L18 50 L31 50 L31 60 Z
        k M70 60 L70 50 L83 50 L85 60 Z
        s4 M20 53 L4 44 M80 53 L96 44
        w E 46 37 2.5 2.5
        w E 54 37 2.5 2.5
        w E 28 70 3 3
        w E 42 70 3 3
        w E 56 70 3 3
        w E 70 70 3 3
        s3 M2 92 Q9 84 18 91 Q26 98 34 91 Q42 84 50 91 Q58 98 66 91 Q74 84 82 91 Q90 98 98 90"),
    ("hat", "k M27 14 C40 18 60 18 73 14 L69 72 L31 72 Z
        k M4 66 C14 74 86 74 96 66 C96 90 4 90 4 66 Z
        w M30 54 C42 58 58 58 70 54 L69.500 64 C58 68 42 68 30.500 64 Z"),
    ("rocket", "k M34 48 L14 80 L36 72 Z
        k M66 48 L86 80 L64 72 Z
        k M38 76 L42 98 L50 86 L58 98 L62 76 Z
        o4 M50 3 C72 22 72 54 65 76 L35 76 C28 54 28 22 50 3 Z
        k M50 3 C58 10 62 17 64 24 L36 24 C38 17 42 10 50 3 Z
        k E 50 43 10 10
        w E 50 43 5.5 5.5"),
    ("dino", "k M2 74 C16 70 20 52 34 46 C46 41 54 46 60 41 C65 35 62 24 66 13 C70 3 86 4 94 12 C99 19 92 25 81 25 C79 38 84 52 77 64 L78 92 L65 92 L63 74 L46 74 L44 92 L31 92 L30 70 C22 76 12 80 2 74 Z
        w E 80 13 3 3
        w E 40 56 3 3
        w E 51 60 3.5 3.5
        w E 62 54 3 3
        s2 M84 20 L93 18"),
    ("robot", "s4 M50 28 V14
        k E 50 10 6 6
        k M8 46 H18 V66 H8 Z
        k M82 46 H92 V66 H82 Z
        o5 M20 28 H80 V86 H20 Z
        k E 37 48 10 10
        k E 63 48 10 10
        w E 37 48 4 4
        w E 63 48 4 4
        k M30 66 H70 V78 H30 Z
        w M37 66 H40 V78 H37 Z
        w M48.500 66 H51.500 V78 H48.500 Z
        w M60 66 H63 V78 H60 Z"),
    ("octopus", "k M20 50 C14 -6 86 -6 80 50 C82 66 98 62 97 78 C92 90 76 84 71 68 C70 80 78 94 64 96 C54 94 58 80 56 70 L44 70 C42 80 46 94 36 96 C22 94 30 80 29 68 C24 84 8 90 3 78 C2 62 18 66 20 50 Z
        w E 37 38 9 11
        w E 63 38 9 11
        k E 39 41 4 5
        k E 61 41 4 5
        w M40 57 Q50 66 60 57 Q50 61 40 57 Z"),
    ("duck", "o4 M46 50 C30 42 30 12 54 10 C76 10 80 34 70 46 C82 46 90 48 97 36 C100 66 90 90 56 90 C24 90 10 74 16 56 C26 46 40 56 46 50 Z
        k M35 22 C22 22 14 28 8 34 C16 42 26 40 36 38 Z
        k E 50 25 4.5 4.5
        s4 M44 64 C50 80 72 78 76 62"),
    ("ghost", "o5 M18 92 V46 C18 -6 82 -6 82 46 V92 L71 80 L61 92 L50 80 L39 92 L29 80 Z
        k E 38 40 6 9
        k E 62 40 6 9
        k E 50 62 7 9"),
    ("unicorn", "k M56 24 L74 -2 L66 30 Z
        k M44 24 C22 16 8 42 14 62 C18 74 8 82 6 92 C28 92 38 76 36 60 Z
        o4 M40 24 L46 10 L56 22 C66 26 72 38 78 50 C84 60 94 66 92 76 C90 86 76 86 68 78 C62 72 58 72 54 70 C52 80 54 88 58 96 L20 96 C26 78 22 66 26 48 C28 34 34 28 40 24 Z
        k M40 24 C28 30 22 44 25 58 C32 54 34 44 42 42 C38 36 42 30 48 26 Z
        k E 62 44 4 5
        k E 84 74 2.5 2.5"),
    // Of league: plump, with bands and seams, and no laces.
    ("rugby", "o5 M88.3 17.9 L89.8 20.4 L91.1 24.4 L91.9 29.2 L92.1 34.7 L91.4 40.6 L90.0 46.8 L87.8 53.0 L84.8 59.1 L80.9 65.0 L76.4 70.4 L71.2 75.3 L65.5 79.5 L59.4 83.1 L52.9 85.8 L46.4 87.7 L39.9 88.9 L33.5 89.2 L27.6 88.8 L22.2 87.7 L17.6 86.0 L13.9 84.0 L11.7 82.1 L10.2 79.6 L8.9 75.6 L8.1 70.8 L7.9 65.3 L8.6 59.4 L10.0 53.2 L12.2 47.0 L15.2 40.9 L19.1 35.0 L23.6 29.6 L28.8 24.7 L34.5 20.5 L40.6 16.9 L47.1 14.2 L53.6 12.3 L60.1 11.1 L66.5 10.8 L72.4 11.2 L77.8 12.3 L82.4 14.0 L86.1 16.0 Z
        k M38.3 89.0 L33.4 85.8 L28.9 82.4 L24.7 78.6 L20.9 74.4 L17.5 70.0 L14.5 65.2 L11.8 60.1 L9.6 54.7 L10.6 51.3 L11.8 48.0 L13.1 45.0 L14.6 42.0 L17.9 48.7 L21.6 55.0 L25.6 61.0 L30.1 66.7 L34.9 72.1 L40.1 77.1 L45.7 81.8 L51.7 86.2 L48.6 87.2 L45.3 88.0 L41.9 88.6 Z
        k M85.4 58.0 L82.1 51.3 L78.4 45.0 L74.4 39.0 L69.9 33.3 L65.1 27.9 L59.9 22.9 L54.3 18.2 L48.3 13.8 L51.4 12.8 L54.7 12.0 L58.1 11.4 L61.7 11.0 L66.6 14.2 L71.1 17.6 L75.3 21.4 L79.1 25.6 L82.5 30.0 L85.5 34.8 L88.2 39.9 L90.4 45.3 L89.4 48.7 L88.2 52.0 L86.9 55.0 Z
        s3.5 M30.6 54.8 L34.7 50.5 L39.1 46.3 L43.6 42.3 L48.3 38.6 L53.1 35.0 L58.1 31.7 M41.9 68.3 L46.9 65.0 L51.7 61.4 L56.4 57.7 L60.9 53.7 L65.3 49.5 L69.4 45.2"),
    // Three coils, each with a white edge where it lies on the one below.
    ("poo", "k M20 64 C2 64 0 94 20 95 L80 95 C100 94 98 64 80 64 Z
        w M26 36 C6 38 6 73 26 73 L74 73 C94 73 94 38 74 36 Z
        k M27 40 C11 42 11 69 27 69 L73 69 C89 69 89 42 73 40 Z
        w M36 15 C20 24 20 45 37 45 L63 45 C82 44 78 22 62 17 Z
        k M46 3 C50 14 30 16 29 30 C28 38 33 41 38 41 L62 41 C76 40 74 24 64 18 C60 10 54 5 46 3 Z
        w E 37 54 8 10
        w E 63 54 8 10
        k E 39 55 3.5 5
        k E 61 55 3.5 5
        w M32 76 Q50 83 68 76 C64 94 36 94 32 76 Z"),
];

pub fn piece(name: &str) -> Option<&'static str> {
    PIECES.iter().find(|p| p.0 == name).map(|p| p.1)
}

pub const SHEEP: &str = "s6 M36 66 V90 M50 68 V92 M66 66 V90 M76 62 V86
    k E 32 52 19 18
    k E 50 36 20 18
    k E 70 38 20 18
    k E 78 56 17 17
    k E 56 62 26 18
    w E 32 52 15 14
    w E 50 36 16 14
    w E 70 38 16 14
    w E 78 56 13 13
    w E 56 58 26 18
    k E 20 46 13 16
    k E 34 36 7 4
    w E 16 43 3 3.5
    w E 25 43 3 3.5";
pub const WOLF: &str = "k M14 2 L36 24 L64 24 L86 2 L92 46 L74 70 L62 78 L50 98 L38 78 L26 70 L8 46 Z
    w M24 40 L44 52 L30 56 Z
    w M76 40 L56 52 L70 56 Z
    w M36 72 L41 84 L45 74 Z
    w M64 72 L59 84 L55 74 Z";
pub const CROWN: &str = "k M8 84 L4 30 L28 54 L50 14 L72 54 L96 30 L92 84 Z
    k E 4 26 6 6
    k E 50 10 6 6
    k E 96 26 6 6
    w E 50 66 6 7
    w E 28 69 4 5
    w E 72 69 4 5";
pub const MINE: &str = "s6 M50 2 V98 M2 50 H98 M16 16 L84 84 M84 16 L16 84
    k E 50 50 34 34
    w E 39 38 8 7";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::MemSurface;

    #[test]
    fn every_picture_can_be_drawn() {
        for (name, art) in PIECES.into_iter().chain([("sheep", SHEEP), ("wolf", WOLF), ("crown", CROWN), ("mine", MINE)]) {
            let mut s = MemSurface::new();
            picture(&mut s, art, (700.0, 900.0), 400.0);
            let ink = s.pixels.iter().filter(|p| **p == BLACK).count();
            assert!((9_000..120_000).contains(&ink), "{name}: {ink}");
        }
    }
    #[test]
    fn a_pen_that_rests_leaves_a_round_dot() {
        let (mut still, mut dot) = (MemSurface::new(), MemSurface::new());
        thick(&mut still, &[(500.0, 500.0), (500.0, 500.0)], 54.0, BLACK);
        ball(&mut dot, (500.0, 500.0), 27.0, BLACK);
        assert!(still.pixels == dot.pixels);
    }
    #[test]
    fn a_filled_square_has_its_area() {
        let mut s = MemSurface::new();
        fill(&mut s, &lines("M100 100 H200 V300 H100 Z"), BLACK);
        assert_eq!(s.pixels.iter().filter(|p| **p == BLACK).count(), 20_000);
    }
}
