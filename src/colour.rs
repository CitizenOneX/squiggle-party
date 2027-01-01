//! Colouring in: pictures with grey parts to fill with a fat felt-tip pen,
//! and how well that was done.

use crate::art::{ball, fill, lines, picture, thick};
use crate::device::SCREEN_W;
use crate::fb::{MemSurface, Rect, Surface, BLACK};
use crate::score::{dist, resample, Sample, P};
use crate::text::Text;

pub struct Picture {
    /// What is drawn in any case. In percent of the width, as all of these.
    art: &'static str,
    /// The parts to colour in. A second outline in one is a hole in it.
    parts: &'static [&'static str],
    /// A surprise in white on each part, once it is coloured in.
    treat: &'static [&'static str],
}

pub const PICTURES: [Picture; 5] = [
    Picture { // A fish.
        art: "s0.9 M6 50 C14 20 56 12 76 50 C56 88 14 80 6 50 Z
            s0.9 E 22 43 5.5 5.5
            k E 21 43 2.3 2.3
            s0.9 M9 58 Q15 63 21 58
            s0.7 E 8 20 3 3
            s0.7 E 15 9 2 2",
        parts: &[
            "M37 24.5 C44 24.5 52 26 58 30 C64 42 64 58 58 70 C52 74 44 75.5 37 75.5 C44 60 44 40 37 24.5 Z",
            "M74 50 C80 38 86 26 95 22 C99 24 91 42 91 50 C91 58 99 76 95 78 C86 74 80 62 74 50 Z",
            "M34 23 C36 8 56 4 62 12 C61 20 60 26 58 30 C52 26 44 24.5 34 23 Z",
        ],
        treat: &[
            "w E 50 34 2.5 2.5\nw E 56 44 2.5 2.5\nw E 48 46 2.5 2.5\nw E 56 56 2.5 2.5\nw E 48 58 2.5 2.5\nw E 50 68 2.5 2.5",
            "w M82 47 L90 33 L91 35 L83 49 Z\nw M82 53 L90 67 L91 65 L83 51 Z",
            "w M44 20 L46 11 L48 11 L46 20 Z\nw M51 22 L54 12 L56 12 L53 22 Z",
        ],
    },
    Picture { // A butterfly.
        art: "k E 50 54 3 23
            k E 50 29 4.5 4.5
            s0.7 M49 27 Q45 14 37 11 M51 27 Q55 14 63 11",
        parts: &[
            "M46 46 C40 18 14 6 6 18 C0 34 18 54 46 51 Z E 24 29 6.5 6.5",
            "M54 46 C60 18 86 6 94 18 C100 34 82 54 54 51 Z E 76 29 6.5 6.5",
            "M46 56 C28 54 12 64 15 80 C20 94 42 88 46 62 Z",
            "M54 56 C72 54 88 64 85 80 C80 94 58 88 54 62 Z",
        ],
        treat: &[
            "w E 12 22 2 2\nw E 13 32 2 2\nw E 36 42 2 2\nw E 37 32 2 2",
            "w E 88 22 2 2\nw E 87 32 2 2\nw E 64 42 2 2\nw E 63 32 2 2",
            "w M28 66 C34 62 38 70 28 80 C18 70 22 62 28 66 Z",
            "w M72 66 C66 62 62 70 72 80 C82 70 78 62 72 66 Z",
        ],
    },
    Picture { // A hot-air balloon.
        art: "s0.9 M50 4 C40 4 28 8 22 18 C15 27 13 40 18 52 C23 60 36 68 42 76 L58 76 C64 68 77 60 82 52 C87 40 85 27 78 18 C72 8 60 4 50 4 Z
            s0.7 M43 76 L42 85 M57 76 L58 85
            s0.7 M2 74 C2 68 10 68 11 72 C16 68 22 74 17 78 L4 78 C1 78 0 75 2 74 Z
            s0.7 M80 90 C80 84 88 84 89 88 C94 84 100 90 95 94 L82 94 C79 94 78 91 80 90 Z",
        parts: &[
            "M22 18 C28 8 40 4 50 4 C60 4 72 8 78 18 C60 27 40 27 22 18 Z",
            "M15.5 34 C38 44 62 44 84.5 34 C85.3 39.800 84.5 46 82 52 C62 62 38 62 18 52 C15.5 46 14.800 39.800 15.5 34 Z",
            "M40 85 L60 85 L58 96 C56 98 44 98 42 96 Z",
        ],
        treat: &[
            "w E 38 14 2 2\nw E 50 12 2 2\nw E 62 14 2 2\nw E 44 19 2 2\nw E 56 19 2 2",
            "w M26 42 L32 48 L26 54 L20 48 Z\nw M42 45 L48 51 L42 57 L36 51 Z\nw M58 45 L64 51 L58 57 L52 51 Z\nw M74 42 L80 48 L74 54 L68 48 Z",
            "w M44 88 H56 V89.5 H44 Z\nw M44 92 H56 V93.5 H44 Z",
        ],
    },
    Picture { // A rocket.
        art: "s0.9 M32 30 C28 48 30 64 34 76 L66 76 C70 64 72 48 68 30 Z
            s0.9 E 50 49 10 10
            k E 46.5 47 1.5 2
            k E 53.5 47 1.5 2
            s0.8 M46 52 Q50 56 54 52
            k M84 12 L85.5 16 L89.5 16 L86.5 18.5 L87.5 22.5 L84 20 L80.5 22.5 L81.5 18.5 L78.5 16 L82.5 16 Z
            k M12 32 L13.5 36 L17.5 36 L14.5 38.5 L15.5 42.5 L12 40 L8.5 42.5 L9.5 38.5 L6.5 36 L10.5 36 Z",
        parts: &[
            "M46 5 C48 3 52 3 54 5 C62 12 66 20 68 30 L32 30 C34 20 38 12 46 5 Z",
            "M30.5 52 C18 58 10 72 12 86 C14 89 24 82 34 76 C32 68 30.5 62 30.5 52 Z",
            "M69.5 52 C82 58 90 72 88 86 C86 89 76 82 66 76 C68 68 69.5 62 69.5 52 Z",
            "M39 79 L61 79 C64 87 58 93 53 97 C51 99 49 99 47 97 C42 93 36 87 39 79 Z",
        ],
        treat: &[
            "w M50 10 L52 15 L57 15 L53 18.5 L54.5 24 L50 21 L45.5 24 L47 18.5 L43 15 L48 15 Z",
            "w M18 78 C19 70 23 64 27 60 L27 63 C24 67 21 72 20 78 Z",
            "w M82 78 C81 70 77 64 73 60 L73 63 C76 67 79 72 80 78 Z",
            "w M50 82 C56 86 52 90 50 93 C48 90 44 86 50 82 Z",
        ],
    },
    Picture { // A tortoise.
        art: "s0.9 M72 58 C76 54 76 46 78 40 C82 30 98 32 97 44 C96 52 88 52 86 58 C85 62 80 66 74 66
            k E 88 41 1.8 2.2
            s0.8 M90 47 Q93 48 95 45
            s0.9 M14 62 L5 68 L15 68
            s0.7 M2 84 H98",
        parts: &[
            "M13 62 C12 18 76 18 76 62 C76 67 13 67 13 62 Z E 44 46 9 7.5",
            "M20 69 L37 69 L37 80 C36 84 21 84 20 80 Z",
            "M53 69 L70 69 L70 80 C69 84 54 84 53 80 Z",
        ],
        treat: &[
            "w M44 30 L50 33 L44 36 L38 33 Z\nw M26 42 L31 47 L26 52 L21 47 Z\nw M62 42 L67 47 L62 52 L57 47 Z\nw M44 56 L50 59 L44 62 L38 59 Z",
            "w E 24 79 1.5 2\nw E 28.5 80 1.5 2\nw E 33 79 1.5 2",
            "w E 57 79 1.5 2\nw E 61.5 80 1.5 2\nw E 66 79 1.5 2",
        ],
    },
];

const SIZE: f32 = 1130.0;
const MID: P = (SCREEN_W as f32 / 2.0, 868.0);

const CELL: i32 = 8;
const ACROSS: i32 = SCREEN_W / CELL;
const DOWN: i32 = 1560 / CELL;

/// What a small square of the page is.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    Paper,
    /// Near enough to a part: ink does no harm.
    Edge,
    Part(u8),
}

pub struct Page {
    which: usize,
    /// The outlines of each part, on the page.
    parts: Vec<Vec<Vec<P>>>,
    cells: Vec<Is>,
    /// What lies inside the lines of some part.
    inner: Vec<bool>,
    /// Half the width of the pen.
    pub r: f32,
}

/// What came of it, as parts of the whole.
pub struct Done {
    pub parts: Vec<f32>,
    pub all: f32,
    /// Ink where there should be none, against what there was to colour.
    pub spilt: f32,
}

/// Lets through every other small square, which looks grey.
struct Checks<'a, S: Surface>(&'a mut S);

const CHECK: i32 = 5;

impl<S: Surface> Surface for Checks<'_, S> {
    fn fill(&mut self, r: Rect, colour: u16) {
        for y in r.y..r.y + r.h {
            let mut x = r.x;
            while x < r.x + r.w {
                let end = ((x.div_euclid(CHECK) + 1) * CHECK).min(r.x + r.w);
                if (x.div_euclid(CHECK) + y.div_euclid(CHECK)) % 2 == 0 {
                    self.0.fill(Rect::new(x, y, end - x, 1), colour);
                }
                x = end;
            }
        }
    }
    fn set(&mut self, x: i32, y: i32, colour: u16) {
        self.fill(Rect::new(x, y, 1, 1), colour);
    }
}

fn middle(i: usize) -> P {
    ((i as i32 % ACROSS * CELL + CELL / 2) as f32, (i as i32 / ACROSS * CELL + CELL / 2) as f32)
}

/// The squares whose middle is within `r` of `p`.
fn under(p: P, r: f32) -> impl Iterator<Item = usize> {
    let (x0, x1) = (((p.0 - r) as i32 / CELL).max(0), ((p.0 + r) as i32 / CELL).min(ACROSS - 1));
    let (y0, y1) = (((p.1 - r) as i32 / CELL).max(0), ((p.1 + r) as i32 / CELL).min(DOWN - 1));
    (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (y * ACROSS + x) as usize)).filter(move |i| dist(middle(*i), p) <= r)
}

impl Page {
    /// `slack` is how far over the edge does no harm.
    pub fn new(which: usize, r: f32, slack: f32) -> Page {
        let k = SIZE / 100.0;
        let parts: Vec<Vec<Vec<P>>> = PICTURES[which].parts.iter().map(|p| {
            lines(p).into_iter().map(|l| l.into_iter().map(|p| (MID.0 + (p.0 - 50.0) * k, MID.1 + (p.1 - 50.0) * k)).collect()).collect()
        }).collect();
        let mut cells = vec![Is::Paper; (ACROSS * DOWN) as usize];
        for (n, part) in parts.iter().enumerate() {
            let mut s = MemSurface::new();
            fill(&mut s, part, BLACK);
            for (i, c) in cells.iter_mut().enumerate() {
                let m = middle(i);
                if s.get(m.0 as i32, m.1 as i32) == BLACK {
                    *c = Is::Part(n as u8);
                }
            }
        }
        // Where a round pen cannot get without going over the lines, such as
        // into a sharp corner, nobody has to.
        let inner = cells.iter().map(|c| *c != Is::Paper).collect();
        let mut page = Page { which, parts, cells, inner, r };
        let mut reached = vec![false; page.cells.len()];
        for i in 0..page.cells.len() {
            if matches!(page.cells[i], Is::Part(_)) && page.neat(middle(i)) {
                under(middle(i), r).for_each(|j| reached[j] = true);
            }
        }
        for (c, _) in page.cells.iter_mut().zip(reached).filter(|(c, r)| !r && **c != Is::Paper) {
            *c = Is::Edge;
        }
        // All around the edges, measured from the outlines themselves.
        for p in page.parts.iter().flatten().flat_map(|l| closed(l, 6.0)) {
            for i in under(p, slack) {
                if page.cells[i] == Is::Paper {
                    page.cells[i] = Is::Edge;
                }
            }
        }
        page
    }

    /// How much there is to colour, in square centimetres or so.
    pub fn much(&self) -> f32 {
        self.cells.iter().filter(|c| matches!(c, Is::Part(_))).count() as f32 * (CELL * CELL) as f32 / 7900.0
    }

    fn done_by<'a>(&self, dabs: impl Iterator<Item = (P, P)> + 'a) -> Done {
        let mut inked = vec![false; self.cells.len()];
        for (a, b) in dabs {
            let n = (dist(a, b) / 8.0).ceil().max(1.0);
            for i in 0..=n as usize {
                let t = i as f32 / n;
                under((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), self.r).for_each(|i| inked[i] = true);
            }
        }
        let (mut of, mut got, mut spilt) = (vec![0.0; self.parts.len()], vec![0.0; self.parts.len()], 0.0);
        for (c, ink) in self.cells.iter().zip(inked) {
            match c {
                Is::Part(n) => {
                    of[*n as usize] += 1.0;
                    got[*n as usize] += ink as u8 as f32;
                }
                Is::Paper if ink => spilt += 1.0,
                _ => {}
            }
        }
        let whole: f32 = of.iter().sum();
        Done { all: got.iter().sum::<f32>() / whole, spilt: spilt / whole, parts: got.iter().zip(of).map(|(g, o)| g / o).collect() }
    }

    pub fn done(&self, strokes: &[Vec<Sample>]) -> Done {
        // A dab of a single point counts too.
        self.done_by(strokes.iter().flat_map(|s| s.iter().zip(s.iter().skip(1).chain(s.last()))).map(|(a, b)| (a.at, b.at)))
    }

    /// The page before any ink.
    pub fn draw<S: Surface>(&self, s: &mut S) {
        picture(s, PICTURES[self.which].art, MID, SIZE);
        for part in &self.parts {
            fill(&mut Checks(s), part, BLACK);
            for l in part {
                thick(s, &closed(l, 1e9), 9.0, BLACK);
            }
        }
    }

    /// How big a dab of this pen is, to see before the first one.
    pub fn sample<S: Surface>(&self, s: &mut S, text: &Text) {
        text.draw(s, 90, 1785, "Your pen:", 60.0, BLACK);
        ball(s, (90.0 + text.width("Your pen:", 60.0) as f32 + 60.0, 1766.0), self.r, BLACK);
    }

    /// The surprise on the parts that are coloured in.
    pub fn treat<S: Surface>(&self, s: &mut S, done: &Done) {
        for (t, _) in PICTURES[self.which].treat.iter().zip(&done.parts).filter(|(_, d)| **d >= FULL) {
            picture(s, t, MID, SIZE);
        }
    }

    pub fn ink<S: Surface>(&self, s: &mut S, l: &[P]) {
        thick(s, l, 2.0 * self.r, BLACK);
        if let [p] = l {
            ball(s, *p, self.r, BLACK);
        }
    }

    /// Whether the pen can be here and hardly touch the lines.
    fn neat(&self, p: P) -> bool {
        under(p, 0.88 * self.r).all(|i| self.inner[i])
    }

    /// How a careful person does it: once around the inside of each part,
    /// and then to and fro.
    pub fn ideal(&self) -> Vec<Vec<P>> {
        let mut out: Vec<Vec<P>> = Vec::new();
        for (n, part) in self.parts.iter().enumerate() {
            let inside = |p: P| matches!(self.cells.get((p.1 as i32 / CELL * ACROSS + p.0 as i32 / CELL) as usize), Some(Is::Part(m)) if *m as usize == n);
            for l in part {
                let l = closed(l, 8.0);
                let mut run: Vec<P> = Vec::new();
                for i in 0..l.len() {
                    let (a, b) = (l[i.saturating_sub(1)], l[(i + 1).min(l.len() - 1)]);
                    let d = dist(a, b).max(0.1);
                    let at = |by: f32| (l[i].0 - (b.1 - a.1) / d * by, l[i].1 + (b.0 - a.0) / d * by);
                    let side = if inside(at(16.0)) { 1.0 } else { -1.0 };
                    // As near to the edge as will go.
                    let p = (0..6).map(|k| at(side * self.r * (0.88 + 0.08 * k as f32))).find(|p| self.neat(*p));
                    if p.is_none_or(|p| run.last().is_some_and(|q| dist(p, *q) > 60.0)) && !run.is_empty() {
                        out.push(std::mem::take(&mut run));
                    }
                    run.extend(p);
                }
                out.extend(Some(run).filter(|r| !r.is_empty()));
            }
            let ys = || part.iter().flatten().map(|p| p.1);
            let (top, bottom) = (ys().fold(f32::MAX, f32::min), ys().fold(0.0, f32::max));
            let (mut y, mut back) = (top + self.r * 0.7, false);
            while y < bottom {
                let mut runs: Vec<Vec<P>> = vec![vec![]];
                for x in (0..SCREEN_W / 8).map(|x| (x * 8) as f32) {
                    if inside((x, y)) && self.neat((x, y)) {
                        runs.last_mut().unwrap().push((x, y));
                    } else if !runs.last().unwrap().is_empty() {
                        runs.push(vec![]);
                    }
                }
                runs.retain(|r| !r.is_empty());
                for mut r in runs {
                    if back {
                        r.reverse();
                    }
                    match out.last_mut().and_then(|l| l.last().copied().map(|p| (l, p))) {
                        // On without lifting the pen, if nothing is in the way.
                        Some((l, p)) if dist(p, r[0]) < 3.0 * self.r && self.neat(((p.0 + r[0].0) / 2.0, (p.1 + r[0].1) / 2.0)) => l.extend(r),
                        _ => out.push(r),
                    }
                }
                back = !back;
                y += 1.5 * self.r;
            }
        }
        // A dab is a very short line.
        for l in out.iter_mut().filter(|l| l.len() == 1) {
            l.push((l[0].0 + 1.0, l[0].1));
        }
        out
    }
}

/// From here on a part counts as coloured in.
pub const FULL: f32 = 0.9;

/// The line with its start at the end as well, in steps of `step`.
fn closed(l: &[P], step: f32) -> Vec<P> {
    let mut l = l.to_vec();
    l.push(l[0]);
    let long: f32 = l.windows(2).map(|w| dist(w[0], w[1])).sum();
    if long < 2.0 * step { l } else { resample(&l, (long / step) as usize + 1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_can_be_coloured_in_neatly() {
        for which in 0..PICTURES.len() {
            assert_eq!(PICTURES[which].parts.len(), PICTURES[which].treat.len());
            for (r, slack) in PENS {
                let page = Page::new(which, r, slack);
                let strokes: Vec<Vec<Sample>> = page.ideal().into_iter().map(|l| l.into_iter().map(|at| Sample { at, pressure: 1, ms: 0 }).collect()).collect();
                let d = page.done(&strokes);
                assert!(d.all > 0.975 && d.parts.iter().all(|p| *p >= FULL) && d.spilt < 0.01, "{which} {r}: {} {:?} {}", d.all, d.parts, d.spilt);
                assert_eq!(page.done(&[]).all, 0.0);
            }
        }
    }
}

/// Half the width of the pen, and how far over the edge does no harm, for
/// each level: a fat pen is quick, and a forgiving edge makes up for it.
pub const PENS: [(f32, f32); 3] = [(27.0, 18.0), (24.0, 14.0), (21.0, 10.0)];
