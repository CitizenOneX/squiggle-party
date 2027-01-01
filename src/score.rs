//! How well a stroke joins two dots. Two separate skills are measured:
//! aim (did it start and end on the dots) and straightness (how far it
//! strays from the straight line between its own two ends).

use crate::device::PX_PER_MM;

pub type P = (f32, f32);

/// One pen sample: position in pixels, pressure 0-4095, time in ms.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub at: P,
    pub pressure: i32,
    pub ms: u64,
}

#[derive(Clone, Debug)]
pub struct Result {
    /// 0 to 100.
    pub aim: f32,
    pub straight: f32,
    pub note: String,
    /// All in mm. `start` and `end`: distance from the dots. `over`: how far
    /// past the second dot (negative: short). `bow`: height of the overall
    /// curve. `wobble`: what is left once the curve is taken out.
    pub start: f32,
    pub end: f32,
    pub over: f32,
    pub bow: f32,
    pub wobble: f32,
    pub mm_per_s: f32,
}

impl Result {
    /// One star for any finished line, three for a clean one.
    pub fn stars(&self) -> usize {
        if self.aim >= CLEAN && self.straight >= CLEAN {
            3
        } else if self.aim + self.straight >= 120.0 {
            2
        } else {
            1
        }
    }

    /// What went well, to say before what to work on.
    pub fn praise(&self, before: Option<&Result>) -> &'static str {
        match (self.stars(), before) {
            (3, _) => "Lovely line!",
            (_, Some(b)) if self.straight >= b.straight + 5.0 => "Straighter than last time!",
            (_, Some(b)) if self.aim >= b.aim + 5.0 => "Closer to the dots than last time!",
            _ if self.aim >= CLEAN => "Great aim!",
            _ if self.straight >= CLEAN => "Nice and straight!",
            (2, _) => "Good line!",
            _ => "Good start!",
        }
    }
}

/// Both scores at or above this make a clean line.
const CLEAN: f32 = 85.0;

fn dist(a: P, b: P) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// `n` points evenly spaced along the path, so that slow parts, which have
/// more samples, do not count for more.
fn resample(pts: &[P], n: usize) -> Vec<P> {
    let total: f32 = pts.windows(2).map(|w| dist(w[0], w[1])).sum();
    let (mut out, mut seg, mut before) = (Vec::with_capacity(n), 0, 0.0);
    for i in 0..n {
        let want = total * i as f32 / (n - 1) as f32;
        while seg + 2 < pts.len() && before + dist(pts[seg], pts[seg + 1]) < want {
            before += dist(pts[seg], pts[seg + 1]);
            seg += 1;
        }
        let (a, b) = (pts[seg], pts[seg + 1]);
        let t = ((want - before) / dist(a, b).max(1e-6)).clamp(0.0, 1.0);
        out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
    }
    out
}

/// 100 at `best` or less, 0 at `worst` or more.
fn scale(v: f32, best: f32, worst: f32) -> f32 {
    100.0 * (1.0 - (v - best) / (worst - best)).clamp(0.0, 1.0)
}

/// None if the stroke is too short to be an attempt at the line.
pub fn score(stroke: &[Sample], from: P, to: P) -> Option<Result> {
    let mut pts: Vec<P> = stroke.iter().map(|s| s.at).collect();
    let (first, last) = (*pts.first()?, *pts.last()?);
    if dist(first, last) < 0.4 * dist(from, to) {
        return None;
    }
    // Drawing from the second dot to the first is fine too.
    let (from, to) = if dist(first, from) + dist(last, to) <= dist(first, to) + dist(last, from) { (from, to) } else { (to, from) };
    let length = dist(from, to);
    let along = ((to.0 - from.0) / length, (to.1 - from.1) / length);
    let over = ((last.0 - to.0) * along.0 + (last.1 - to.1) * along.1) / PX_PER_MM;
    let (start, end) = (dist(first, from) / PX_PER_MM, dist(last, to) / PX_PER_MM);

    pts = resample(&pts, 101);
    let chord = dist(first, last);
    let normal = (-(last.1 - first.1) / chord, (last.0 - first.0) / chord);
    let off: Vec<f32> = pts.iter().map(|p| ((p.0 - first.0) * normal.0 + (p.1 - first.1) * normal.1) / PX_PER_MM).collect();
    // The overall curve: the best-fitting arch k*4t(1-t), k being its height.
    let arch = |i: usize| { let t = i as f32 / 100.0; 4.0 * t * (1.0 - t) };
    let k = off.iter().enumerate().map(|(i, o)| o * arch(i)).sum::<f32>() / (0..101).map(|i| arch(i) * arch(i)).sum::<f32>();
    let rms = |it: &mut dyn Iterator<Item = f32>| (it.map(|v| v * v).sum::<f32>() / 101.0).sqrt();
    let wobble = rms(&mut off.iter().enumerate().map(|(i, o)| o - k * arch(i)));
    let stray = rms(&mut off.iter().copied());

    // Straightness is judged against the length: a 1 mm bow in a 3 cm line
    // is plain to see, in a 15 cm one it is hardly there.
    let straight = scale(100.0 * stray / (length / PX_PER_MM), 0.2, 6.0);
    let aim = scale((start + end) / 2.0, 0.7, 8.0);

    let side = (normal.0 * k.signum(), normal.1 * k.signum());
    let way = if side.1.abs() >= side.0.abs() { if side.1 > 0.0 { "down" } else { "up" } } else if side.0 > 0.0 { "right" } else { "left" };
    let note = if aim >= CLEAN && straight >= CLEAN {
        "Straight, and right on the dots.".to_string()
    } else if straight <= aim {
        if k.abs() * 0.73 >= wobble { format!("It bows {way} by {:.1} mm.", k.abs()) } else { "A bit wobbly: try one quicker sweep from the arm.".to_string() }
    } else if over >= 1.5 && end >= start {
        format!("It runs {over:.0} mm past the dot.")
    } else if over <= -1.5 && end >= start {
        format!("It stops {:.0} mm before the dot.", -over)
    } else if start > end {
        format!("It starts {start:.0} mm from the dot.")
    } else {
        format!("It ends {end:.0} mm to the side of the dot.")
    };
    let secs = (stroke[stroke.len() - 1].ms.saturating_sub(stroke[0].ms) as f32 / 1000.0).max(0.001);
    Some(Result { aim, straight, note, start, end, over, bow: k, wobble, mm_per_s: chord / PX_PER_MM / secs })
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: P = (200.0, 800.0);
    const B: P = (1100.0, 800.0);

    fn stroke(f: impl Fn(f32) -> P) -> Vec<Sample> {
        (0..=200).map(|i| Sample { at: f(i as f32 / 200.0), pressure: 2000, ms: i * 4 }).collect()
    }
    fn line(t: f32) -> P {
        (A.0 + 900.0 * t, 800.0)
    }

    #[test]
    fn a_perfect_line_either_way() {
        for s in [stroke(line), stroke(|t| line(1.0 - t))] {
            let r = score(&s, A, B).unwrap();
            assert!(r.aim > 99.9 && r.straight > 99.9, "{r:?}");
            assert!(r.stars() == 3 && r.praise(None) == "Lovely line!");
        }
    }
    #[test]
    fn a_bow_is_named_by_its_side() {
        // y grows downwards, so adding to y sags. The same whichever way it is drawn.
        let sag = |t: f32| (line(t).0, 800.0 + 36.0 * 4.0 * t * (1.0 - t));
        for s in [stroke(sag), stroke(|t| sag(1.0 - t))] {
            let r = score(&s, A, B).unwrap();
            assert!((r.bow.abs() - 36.0 / PX_PER_MM).abs() < 0.1 && r.wobble < 0.1, "{r:?}");
            assert_eq!(r.note, "It bows down by 4.0 mm.");
        }
        let r = score(&stroke(|t| (500.0 - 40.0 * 4.0 * t * (1.0 - t), 300.0 + 900.0 * t)), (500.0, 300.0), (500.0, 1200.0)).unwrap();
        assert!(r.note.starts_with("It bows left"), "{r:?}");
    }
    #[test]
    fn wobble_is_not_bow() {
        let r = score(&stroke(|t| (line(t).0, 800.0 + 20.0 * (t * 40.0).sin())), A, B).unwrap();
        assert!(r.wobble > r.bow.abs() && r.note.starts_with("A bit wobbly"), "{r:?}");
    }
    #[test]
    fn a_straight_line_that_misses_keeps_its_straightness() {
        let long = score(&stroke(|t| (200.0 + 960.0 * t, 800.0)), A, B).unwrap();
        assert!(long.straight > 99.0 && long.aim < 90.0 && long.over > 6.0, "{long:?}");
        let tilted = score(&stroke(|t| (line(t).0, 800.0 + 90.0 * t)), A, B).unwrap();
        assert!(tilted.straight > 99.0 && tilted.note.contains("to the side"), "{tilted:?}");
    }
    #[test]
    fn a_dab_is_not_an_attempt() {
        assert!(score(&stroke(|t| (200.0 + 50.0 * t, 800.0)), A, B).is_none());
        assert!(score(&[], A, B).is_none());
    }
}
