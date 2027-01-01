//! How well a stroke joins two dots. Two separate skills are measured:
//! aim (did it start and end on the dots) and straightness (how far it
//! strays from the straight line between its own two ends).

use crate::device::PX_PER_MM;

pub type P = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exercise {
    /// Join two dots.
    Dots,
    /// The dots show for a moment, then the line is drawn from memory.
    Ghost,
    /// Fit a number of bumps between two dots: see `bumps`.
    Bumps,
}

impl Exercise {
    pub const ALL: [Exercise; 3] = [Exercise::Dots, Exercise::Ghost, Exercise::Bumps];

    pub fn name(self) -> &'static str {
        match self { Exercise::Dots => "Dot to dot", Exercise::Ghost => "Ghost lines", Exercise::Bumps => "Roller coaster" }
    }
    /// How many lines a game has.
    pub fn rounds(self) -> usize {
        if self == Exercise::Bumps { crate::bumps::RIDES } else { 10 }
    }
}

/// How big the dots are, and with that how much is asked of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Big,
    Medium,
    Small,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Big, Level::Medium, Level::Small];

    /// Radius of a dot in pixels. Three stars need both ends of the line in
    /// the dots as they are drawn, so those to be remembered are larger.
    pub fn radius(self, exercise: Exercise) -> i32 {
        match (exercise, self) {
            (Exercise::Bumps, Level::Big) => 36,
            (Exercise::Bumps, Level::Medium) => 26,
            (Exercise::Bumps, Level::Small) => 18,
            (_, Level::Big) => 45,
            (Exercise::Dots, Level::Medium) => 20,
            (Exercise::Dots, Level::Small) => 7,
            (Exercise::Ghost, Level::Medium) => 36,
            (Exercise::Ghost, Level::Small) => 27,
        }
    }
    pub fn name(self, exercise: Exercise) -> &'static str {
        if exercise == Exercise::Bumps {
            return match self { Level::Big => "Big", Level::Medium => "Medium", Level::Small => "Small" };
        }
        match self { Level::Big => "Big dots", Level::Medium => "Medium dots", Level::Small => "Small dots" }
    }
    /// How far from the middle of a dot (mm) aim is still perfect, and
    /// where it falls to nothing.
    fn aim(self, exercise: Exercise) -> (f32, f32) {
        let dot = self.radius(exercise) as f32 / PX_PER_MM;
        match (exercise, self) {
            (Exercise::Dots, Level::Big) => (dot, dot + 12.0),
            (Exercise::Dots, Level::Medium) => (dot, dot + 6.0),
            (Exercise::Dots, Level::Small) => (dot, dot + 2.5),
            (Exercise::Ghost, Level::Big) => (dot, 45.0),
            (Exercise::Ghost, Level::Medium) => (dot, 32.0),
            (Exercise::Ghost, Level::Small) => (dot, 21.0),
            (Exercise::Bumps, _) => (dot, dot + 10.0), // has its own scoring
        }
    }
    /// How long a ghost line's dots stay.
    pub fn look_ms(self) -> u64 {
        match self { Level::Big => 3000, Level::Medium => 2300, Level::Small => 1500 }
    }
    /// Straying, as a percentage of the length, that is still perfect, and
    /// that scores nothing.
    fn stray(self) -> (f32, f32) {
        match self { Level::Big => (1.0, 12.0), Level::Medium => (0.5, 8.0), Level::Small => (0.2, 6.0) }
    }
}

/// One pen sample: position in pixels, pressure 0-4095, time in ms.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub at: P,
    pub pressure: i32,
    pub ms: u64,
}

#[derive(Clone, Debug)]
pub struct Result {
    /// 0 to 100. For bumps, `straight` is how even and well sized they are.
    pub aim: f32,
    pub straight: f32,
    /// Both ends are in the dots, or at least their ink touches them.
    pub inside: bool,
    /// It only just missed three stars.
    pub close: bool,
    pub note: String,
    /// All in mm. `start` and `end`: distance from the dots. `over`: how far
    /// past the middle of the second dot (negative: short). `bow`: height of
    /// the overall curve, towards the side it bulges to on the screen. `wobble`: what is left once the curve is taken out.
    pub start: f32,
    pub end: f32,
    pub over: f32,
    pub bow: P,
    pub wobble: f32,
    /// How the whole line sits against the true one: how far its middle is
    /// moved, how much too long it is (mm), and how far it is turned
    /// (degrees, clockwise).
    pub moved: P,
    pub longer: f32,
    pub turned: f32,
    pub mm_per_s: f32,
    pub bumps: Option<crate::bumps::Seen>,
}

impl Result {
    /// A clean line: ends in the dots, straight, and no visible wobble.
    fn clean(&self) -> bool {
        self.inside && self.straight >= CLEAN && self.wobble <= STEADY
    }

    /// One star for any finished line, three for a clean one.
    pub fn stars(&self) -> usize {
        if self.clean() {
            3
        } else if self.aim + self.straight >= 120.0 {
            2
        } else {
            1
        }
    }

    /// What went well, to say before what to work on.
    pub fn praise(&self, before: Option<&Result>) -> &'static str {
        if let Some(b) = &self.bumps {
            return match (self.stars(), before) {
                (3, _) => "What a ride!",
                _ if self.close => "So close!",
                (_, Some(o)) if self.straight >= o.straight + 5.0 => "Smoother than last time!",
                _ if b.count == b.want => "Right number!",
                (2, _) => "Good ride!",
                _ => "Good start!",
            };
        }
        match (self.stars(), before) {
            (3, _) => "Lovely line!",
            _ if self.close => "So close!",
            (_, Some(b)) if self.straight >= b.straight + 5.0 => "Straighter than last time!",
            (_, Some(b)) if self.aim >= b.aim + 5.0 => "Closer than last time!",
            _ if self.inside => "Great aim!",
            _ if self.straight >= CLEAN => "Nice and straight!",
            (2, _) => "Good line!",
            _ => "Good start!",
        }
    }
}

/// Straightness at or above this is good enough for three stars.
pub(crate) const CLEAN: f32 = 85.0;
/// Wobble (mm) that hardly shows. Straightness alone lets more through in a
/// long line, as it goes by the length.
const STEADY: f32 = 0.65;
/// Half the thickness of the pen's line, in pixels.
pub(crate) const HALF_PEN: f32 = 2.5;

/// A direction on the screen in words, such as "left" or "up and left".
pub fn way(v: P) -> String {
    let (x, y) = (if v.0 > 0.0 { "right" } else { "left" }, if v.1 > 0.0 { "down" } else { "up" });
    let (w, h) = (v.0.abs(), v.1.abs());
    if w < 0.5 * h { y.into() } else if h < 0.5 * w { x.into() } else { format!("{y} and {x}") }
}

pub(crate) fn dist(a: P, b: P) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// `n` points evenly spaced along the path, so that slow parts, which have
/// more samples, do not count for more.
pub(crate) fn resample(pts: &[P], n: usize) -> Vec<P> {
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
pub(crate) fn scale(v: f32, best: f32, worst: f32) -> f32 {
    100.0 * (1.0 - (v - best) / (worst - best)).clamp(0.0, 1.0)
}

/// None if the stroke is too short to be an attempt at the line.
pub fn score(stroke: &[Sample], from: P, to: P, exercise: Exercise, level: Level) -> Option<Result> {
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

    let dot = level.radius(exercise) as f32 / PX_PER_MM;
    let off_dot = |mm: f32| scale(mm, level.aim(exercise).0, level.aim(exercise).1);
    // Straightness is judged against the length: a 1 mm bow in a 3 cm line
    // is plain to see, in a 15 cm one it is hardly there.
    let straight = scale(100.0 * stray / (length / PX_PER_MM), level.stray().0, level.stray().1);
    let aim = (off_dot(start) + off_dot(end)) / 2.0;

    let bow = (normal.0 * k, normal.1 * k);
    // Misses are told from the edge of the dot.
    let edge = |mm: f32| (mm - dot).max(0.5).ceil();
    let moved = (((first.0 + last.0) - (from.0 + to.0)) / 2.0 / PX_PER_MM, ((first.1 + last.1) - (from.1 + to.1)) / 2.0 / PX_PER_MM);
    let longer = (chord - length) / PX_PER_MM;
    let turned = ((last.1 - first.1).atan2(last.0 - first.0) - along.1.atan2(along.0)).to_degrees();
    let turned = (turned + 180.0).rem_euclid(360.0) - 180.0;
    let reach = dot + HALF_PEN / PX_PER_MM;
    let inside = start <= reach && end <= reach;
    // Just outside: by half a dot, and a little.
    let near = reach + dot / 2.0 + 0.5;
    let close = start <= near && end <= near && straight >= CLEAN - 7.0 && wobble <= STEADY + 0.15;
    // From memory, where the line went matters before how straight it is.
    let place_first = !inside && (exercise == Exercise::Ghost || straight >= CLEAN || aim < straight);
    let note = if inside && straight >= CLEAN && wobble <= STEADY {
        if exercise == Exercise::Ghost { "Straight, and just where it was." } else { "Straight, and right on the dots." }.to_string()
    } else if !place_first {
        if straight < CLEAN && k.abs() * 0.73 >= wobble { format!("It bows {} by {:.1} mm.", way(bow), k.abs()) } else { "A bit wobbly: try one quicker sweep from the arm.".to_string() }
    } else if exercise == Exercise::Ghost {
        // The biggest of the three ways to miss, by how far each moves the ends.
        let by = [moved.0.hypot(moved.1), longer.abs() / 2.0, (turned.to_radians().abs() / 2.0).sin() * length / PX_PER_MM];
        if by[0] >= by[1] && by[0] >= by[2] {
            format!("It sits {:.0} mm too far {}.", by[0], way(moved))
        } else if by[1] >= by[2] {
            format!("It is {:.0} mm too {}.", longer.abs(), if longer > 0.0 { "long" } else { "short" })
        } else {
            // Said as a tilt of the line on the page, whichever way it was drawn.
            let steep = |v: P| v.1.abs().atan2(v.0.abs());
            let drawn = (last.0 - first.0, last.1 - first.1);
            format!("It is {:.0} degrees too {}.", turned.abs(), if steep(drawn) > steep(along) { "steep" } else { "flat" })
        }
    } else if over >= 0.8 * end && end >= start {
        format!("It runs {:.0} mm past the dot.", edge(over))
    } else if over <= -0.8 * end && end >= start {
        format!("It stops {:.0} mm before the dot.", edge(-over))
    } else if start > end {
        format!("It starts {:.0} mm from the dot.", edge(start))
    } else {
        format!("It ends {:.0} mm to the side of the dot.", edge(end))
    };
    let secs = (stroke[stroke.len() - 1].ms.saturating_sub(stroke[0].ms) as f32 / 1000.0).max(0.001);
    Some(Result { aim, straight, inside, close, note, start, end, over, bow, wobble, moved, longer, turned, mm_per_s: chord / PX_PER_MM / secs, bumps: None })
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
            let r = score(&s, A, B, Exercise::Dots, Level::Small).unwrap();
            assert!(r.aim > 99.9 && r.straight > 99.9, "{r:?}");
            assert!(r.stars() == 3 && r.praise(None) == "Lovely line!");
        }
    }
    #[test]
    fn a_bow_is_named_by_its_side() {
        // y grows downwards, so adding to y sags. The same whichever way it is drawn.
        let sag = |t: f32| (line(t).0, 800.0 + 36.0 * 4.0 * t * (1.0 - t));
        for s in [stroke(sag), stroke(|t| sag(1.0 - t))] {
            let r = score(&s, A, B, Exercise::Dots, Level::Small).unwrap();
            assert!((r.bow.0.hypot(r.bow.1) - 36.0 / PX_PER_MM).abs() < 0.1 && r.wobble < 0.1, "{r:?}");
            assert_eq!(r.note, "It bows down by 4.0 mm.");
        }
        let r = score(&stroke(|t| (500.0 - 40.0 * 4.0 * t * (1.0 - t), 300.0 + 900.0 * t)), (500.0, 300.0), (500.0, 1200.0), Exercise::Dots, Level::Small).unwrap();
        assert!(r.note.starts_with("It bows left"), "{r:?}");
    }
    #[test]
    fn wobble_is_not_bow() {
        let r = score(&stroke(|t| (line(t).0, 800.0 + 20.0 * (t * 40.0).sin())), A, B, Exercise::Dots, Level::Small).unwrap();
        assert!(r.wobble > r.bow.0.hypot(r.bow.1) && r.note.starts_with("A bit wobbly"), "{r:?}");
    }
    #[test]
    fn a_straight_line_that_misses_keeps_its_straightness() {
        let long = score(&stroke(|t| (200.0 + 960.0 * t, 800.0)), A, B, Exercise::Dots, Level::Small).unwrap();
        assert!(long.straight > 99.0 && long.aim < 60.0 && long.over > 6.0, "{long:?}");
        let tilted = score(&stroke(|t| (line(t).0, 800.0 + 90.0 * t)), A, B, Exercise::Dots, Level::Small).unwrap();
        assert!(tilted.straight > 99.0 && tilted.note.contains("to the side"), "{tilted:?}");
    }
    #[test]
    fn bigger_dots_forgive_more() {
        // 3 mm past the dot's middle, with a 1.5 mm bow.
        let s = stroke(|t| (200.0 + 927.0 * t, 800.0 + 13.0 * 4.0 * t * (1.0 - t)));
        let [big, medium, small] = Level::ALL.map(|l| score(&s, A, B, Exercise::Dots, l).unwrap());
        assert!(big.aim > 99.9 && medium.aim < big.aim && small.aim < medium.aim);
        assert!(big.straight > medium.straight && medium.straight > small.straight);
        assert!(small.note.contains("past the dot"), "{small:?}");
    }
    #[test]
    fn a_line_from_memory_is_judged_as_a_whole() {
        let ghost = |f: &dyn Fn(f32) -> P| score(&stroke(f), A, B, Exercise::Ghost, Level::Small).unwrap();
        assert_eq!(ghost(&line).stars(), 3);
        // 100 px is 11 mm; 900 px is 101 mm.
        assert_eq!(ghost(&|t| (line(t).0, 900.0)).note, "It sits 11 mm too far down.");
        assert_eq!(ghost(&|t| (100.0 + 1100.0 * t, 800.0)).note, "It is 22 mm too long.");
        let low_and_bowed = ghost(&|t| (line(t).0, 870.0 + 50.0 * 4.0 * t * (1.0 - t)));
        assert!(low_and_bowed.straight < low_and_bowed.aim && low_and_bowed.note.starts_with("It sits"), "{low_and_bowed:?}");
        let tilt = |t: f32| (200.0 + 900.0 * t, 650.0 + 300.0 * t);
        for r in [ghost(&tilt), ghost(&|t| tilt(1.0 - t))] {
            assert_eq!(r.note, "It is 18 degrees too steep.");
            assert!((r.turned - 18.4).abs() < 0.1, "{r:?}");
        }
    }
    #[test]
    fn three_stars_mean_what_the_screen_shows() {
        for e in [Exercise::Dots, Exercise::Ghost] {
            for l in Level::ALL {
                let r = l.radius(e) as f32;
                let miss = |px: f32| score(&stroke(|t| (200.0 + (900.0 + px) * t, 800.0)), A, B, e, l).unwrap();
                assert_eq!(miss(r).stars(), 3);
                // One end outside is enough to lose a star, and the tip is about that.
                let out = miss(r + 5.0);
                assert!(out.stars() == 2 && (out.note.contains("dot") || out.note.contains("mm too")), "{e:?} {l:?} {out:?}");
                assert_eq!(out.praise(None), "So close!");
                assert!(!miss(r * 2.0 + 20.0).close);
                let shaky = score(&stroke(|t| (line(t).0, 800.0 + 9.0 * (t * 40.0).sin())), A, B, e, l).unwrap();
                assert!(shaky.stars() == 2 && shaky.note.starts_with("A bit wobbly"), "{e:?} {l:?} {shaky:?}");
            }
        }
    }
    #[test]
    fn ways_in_words() {
        assert_eq!([way((-3.0, 0.5)), way((0.1, 2.0)), way((-1.0, -1.2))], ["left", "down", "up and left"]);
    }
    #[test]
    fn a_dab_is_not_an_attempt() {
        assert!(score(&stroke(|t| (200.0 + 50.0 * t, 800.0)), A, B, Exercise::Dots, Level::Small).is_none());
        assert!(score(&[], A, B, Exercise::Dots, Level::Small).is_none());
    }
}
