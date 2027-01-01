//! Roller coaster: a row of bumps to trace, then a different number of them
//! to fit in the same space. The shapes are those that letters are made of,
//! but no letters: what is practised is planning the space and keeping an
//! even size between two lines.

use crate::device::PX_PER_MM;
use crate::score::{dist, resample, scale, Exercise, Level, Result, Sample, CLEAN, HALF_PEN, P};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Round on top, as in n and m.
    Hills,
    /// Round at the bottom, as in u.
    Bowls,
    Waves,
    /// As in a joined-up e or l.
    Loops,
}

impl Shape {
    pub const ALL: [Shape; 4] = [Shape::Hills, Shape::Bowls, Shape::Waves, Shape::Loops];

    pub fn name(self) -> &'static str {
        match self { Shape::Hills => "hills", Shape::Bowls => "bowls", Shape::Waves => "waves", Shape::Loops => "loops" }
    }

    /// `n` of them from one dot to the other, `height` tall.
    pub fn path(self, n: usize, from: P, to: P, height: f32) -> Vec<P> {
        use std::f32::consts::{PI, TAU};
        const STEPS: usize = 48;
        (0..=n * STEPS).map(|i| {
            let t = i as f32 / STEPS as f32;
            let wave = (1.0 - (TAU * t).cos()) / 2.0;
            let (x, up) = match self {
                Shape::Hills => (t, (PI * t).sin().abs()),
                // These start at the top.
                Shape::Bowls => (t, -(PI * t).sin().abs()),
                Shape::Waves => (t, wave),
                Shape::Loops => (t + 0.3 * (TAU * t).sin(), wave),
            };
            (from.0 + (to.0 - from.0) * x / n as f32, from.1 - up * height)
        }).collect()
    }
}

/// Where the lines to write on are: the baselines of the track to trace and
/// of the empty one.
pub const TRACE_Y: f32 = 620.0;
pub const EMPTY_Y: f32 = 1230.0;
pub const RIDES: usize = 6;

#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub shape: Shape,
    /// How many to trace, and how many to fit in.
    pub trace: usize,
    pub want: usize,
    /// From the baseline to the middle line; tall bumps go to the top line, twice as high.
    pub unit: f32,
    pub tall: bool,
}

impl Track {
    pub fn height(&self) -> f32 {
        self.unit * if self.tall { 2.0 } else { 1.0 }
    }
    /// How far above the baseline the dots are.
    pub fn dots_up(&self) -> f32 {
        if self.shape == Shape::Bowls { self.height() } else { 0.0 }
    }
    /// Above this a stroke belongs to the track to trace.
    pub fn split(&self) -> f32 {
        (TRACE_Y + EMPTY_Y - 2.0 * self.unit) / 2.0
    }
}

/// (height of a small bump, width of the whole track), in pixels.
pub fn size(level: Level) -> (f32, f32) {
    match level { Level::Big => (135.0, 1050.0), Level::Medium => (90.0, 850.0), Level::Small => (58.0, 640.0) }
}

/// The rides of one game. `random` gives a number from 0 up to 1.
pub fn tracks(level: Level, mut random: impl FnMut() -> f32) -> Vec<Track> {
    let more = match level { Level::Big => 0, Level::Medium => 1, Level::Small => 2 };
    // Hills come first, as the easiest, then the others in any order.
    let mut shapes = Shape::ALL.to_vec();
    for i in (2..shapes.len()).rev() {
        shapes.swap(i, 1 + (random() * i as f32) as usize);
    }
    shapes.push(if random() < 0.5 { Shape::Hills } else { Shape::Loops }); // the tall ones
    shapes.push(Shape::ALL[(random() * 4.0) as usize % 4]);
    let counts = [(4, 3), (3, 4), (4, 5), (5, 4), (4, 6), (5, 7)];
    shapes.iter().zip(counts).enumerate().map(|(i, (shape, (trace, want)))| Track {
        shape: *shape, trace: trace + more, want: want + more, unit: size(level).0, tall: i == 4,
    }).collect()
}

/// What was seen in a row of bumps.
#[derive(Clone, Debug)]
pub struct Seen {
    pub count: usize,
    pub want: usize,
    /// Width of the last bump, against the mean.
    pub last: f32,
    /// How far the tops are over (or under) the line, as a part of the height.
    pub top: f32,
}

/// The highest points, and the lowest between them, as positions in `up`.
/// Anything that moves less than 0.3 is not a bump.
fn bumps(up: &[f32]) -> (Vec<usize>, Vec<usize>) {
    const LEAST: f32 = 0.3;
    let (mut tops, mut lows) = (Vec::new(), Vec::new());
    let (mut rising, mut top, mut low) = (true, 0, 0);
    for (i, v) in up.iter().enumerate() {
        if rising {
            if *v > up[top] {
                top = i;
            } else if up[top] - v >= LEAST && up[top] - up[low] >= LEAST {
                tops.push(top);
                (rising, low) = (false, i);
            } else if *v < up[low] {
                (top, low) = (i, i);
            }
        } else if *v < up[low] {
            low = i;
        } else if v - up[low] >= LEAST {
            lows.push(low);
            (rising, top) = (true, i);
        }
    }
    lows.truncate(tops.len().saturating_sub(1));
    (tops, lows)
}

/// None if the stroke does not get far enough to be an attempt.
pub fn score(stroke: &[Sample], from: P, to: P, track: &Track, level: Level) -> Option<Result> {
    let pts: Vec<P> = stroke.iter().map(|s| s.at).collect();
    let (first, last) = (*pts.first()?, *pts.last()?);
    if (last.0 - first.0).abs() < 0.4 * dist(from, to) {
        return None;
    }
    let (from, to) = if (last.0 > first.0) == (to.0 > from.0) { (from, to) } else { (to, from) };
    let forward = (to.0 - from.0).signum();
    let pts = resample(&pts, 800);
    let h = track.height();
    // Bowls are hills upside down, counted from the line they hang from.
    let flip = if track.shape == Shape::Bowls { -1.0 } else { 1.0 };
    let up: Vec<f32> = pts.iter().map(|p| flip * (from.1 - p.1) / h).collect();
    let (tops, lows) = bumps(&up);
    let (count, want) = (tops.len(), track.want);

    let mut edges = vec![0];
    edges.extend(&lows);
    edges.push(pts.len() - 1);
    let widths: Vec<f32> = edges.windows(2).map(|w| (pts[w[1]].0 - pts[w[0]].0) * forward).collect();
    let mean = (widths.iter().sum::<f32>() / widths.len() as f32).max(1.0);
    let uneven = (widths.iter().map(|w| (w / mean - 1.0).powi(2)).sum::<f32>() / widths.len() as f32).sqrt();
    let average = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    let over: Vec<f32> = tops.iter().map(|i| up[*i] - 1.0).collect();
    let under: Vec<f32> = lows.iter().map(|i| up[*i]).collect();
    let off: Vec<f32> = over.iter().chain(&under).map(|v| v * v).collect();
    let off_lines = average(&off).sqrt();
    // A loop goes back on itself at the top.
    let looped = edges.windows(2).filter(|w| {
        let back: f32 = pts[w[0]..=w[1]].windows(2).map(|p| ((p[0].0 - p[1].0) * forward).max(0.0)).sum();
        back > 0.05 * mean
    }).count();
    let round = track.shape != Shape::Loops || looped + 1 >= want;

    let (even_best, even_worst, size_best, size_worst, near) = match level {
        Level::Big => (0.14, 0.70, 0.14, 0.80, 12.0),
        Level::Medium => (0.11, 0.55, 0.11, 0.65, 8.0),
        Level::Small => (0.10, 0.48, 0.11, 0.60, 6.0),
    };
    let even = scale(uneven, even_best, even_worst);
    let sized = scale(off_lines, size_best, size_worst);
    let mut shape = even.min(sized);
    if !round {
        shape = shape.min(75.0);
    }
    shape = match count.abs_diff(want) { 0 => shape, 1 => shape.min(70.0), _ => shape.min(15.0) };

    let dot = level.radius(Exercise::Bumps) as f32 / PX_PER_MM;
    let (start, end) = (dist(first, from) / PX_PER_MM, dist(last, to) / PX_PER_MM);
    let past = (last.0 - to.0) * forward / PX_PER_MM;
    let reach = dot + HALF_PEN / PX_PER_MM;
    let inside = start <= reach && end <= reach;
    let aim = (scale(start, dot, dot + near) + scale(end, dot, dot + near)) / 2.0;
    let close = count == want && round && start.max(end) <= 1.5 * reach + 0.5 && shape >= CLEAN - 10.0;

    let name = track.shape.name();
    let last_width = widths[widths.len() - 1] / mean;
    let top = average(&over);
    let edge = |mm: f32| (mm - dot).max(0.5).ceil();
    let note = if count != want {
        format!("That was {count}. Can you fit {want} {name}?")
    } else if !round {
        "Go right round at the top, like a loop-the-loop.".into()
    } else if !inside {
        if start > reach {
            "Start inside the first dot.".into()
        } else if past > 0.5 * end {
            format!("You went {:.0} mm past the dot.", edge(end))
        } else if past < -0.5 * end {
            format!("You stopped {:.0} mm before the dot.", edge(end))
        } else {
            format!("Finish in the dot: you were {:.0} mm away.", edge(end))
        }
    } else if shape >= CLEAN {
        format!("{want} even {name}, and they all fit.")
    } else if even <= sized {
        if last_width < 0.75 {
            "The last one got squashed: make the others narrower.".into()
        } else if last_width > 1.3 {
            "The last one got stretched: make the others wider.".into()
        } else {
            "Some are wider than others: keep a steady beat.".into()
        }
    } else {
        // Tops and bottoms as they are seen on the page.
        let bottom = average(&under);
        match (top.abs() >= bottom.abs(), (top > 0.0), track.shape == Shape::Bowls) {
            (true, true, false) => "A bit too tall: turn at the line.",
            (true, false, false) => "Reach right up to the line.",
            (true, true, true) => "A bit too deep: turn at the line.",
            (true, false, true) => "Go right down to the line.",
            (false, _, false) => "Come back to the bottom line every time.",
            (false, _, true) => "Come back up to the line every time.",
        }.into()
    };
    let secs = (stroke[stroke.len() - 1].ms.saturating_sub(stroke[0].ms) as f32 / 1000.0).max(0.001);
    Some(Result {
        aim, straight: shape, inside, close, note, start, end, over: past,
        bow: (0.0, 0.0), wobble: 0.0, moved: (0.0, 0.0), longer: 0.0, turned: 0.0,
        mm_per_s: dist(first, last) / PX_PER_MM / secs,
        bumps: Some(Seen { count, want, last: last_width, top }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: P = (177.0, 1230.0);
    const B: P = (1227.0, 1230.0);

    fn track(shape: Shape, want: usize) -> Track {
        Track { shape, trace: 4, want, unit: 135.0, tall: false }
    }
    fn pen(pts: Vec<P>) -> Vec<Sample> {
        pts.into_iter().enumerate().map(|(i, at)| Sample { at, pressure: 2000, ms: 5 * i as u64 }).collect()
    }
    fn judge(pts: Vec<P>, t: &Track) -> Result {
        score(&pen(pts), A, B, t, Level::Big).unwrap()
    }

    #[test]
    fn the_right_number_evenly_gets_three_stars() {
        for shape in Shape::ALL {
            for want in 3..=9 {
                for level in Level::ALL {
                    let t = track(shape, want);
                    let path = shape.path(want, A, B, 135.0);
                    let r = score(&pen(path.clone()), A, B, &t, level).unwrap();
                    assert!(r.stars() == 3 && r.bumps.as_ref().unwrap().count == want, "{shape:?} {want} {r:?}");
                    // From the other side too.
                    let back = score(&pen(path.into_iter().rev().collect()), A, B, &t, level).unwrap();
                    assert_eq!(back.stars(), 3, "{shape:?} {want} {back:?}");
                }
            }
        }
    }
    #[test]
    fn a_shaky_hand_still_makes_the_same_number() {
        let path = Shape::Hills.path(5, A, B, 135.0).into_iter().enumerate();
        let r = judge(path.map(|(i, p)| (p.0, p.1 + 9.0 * (i as f32 * 1.3).sin())).collect(), &track(Shape::Hills, 5));
        assert_eq!(r.stars(), 3, "{r:?}");
    }
    #[test]
    fn what_is_wrong_is_said() {
        let t = track(Shape::Hills, 5);
        let r = judge(Shape::Hills.path(4, A, B, 135.0), &t);
        assert!(r.stars() == 2 && r.note == "That was 4. Can you fit 5 hills?", "{r:?}");
        assert_eq!(judge(Shape::Hills.path(2, A, B, 135.0), &t).stars(), 1);
        assert_eq!(judge(vec![A, B], &t).stars(), 1);

        let r = judge(Shape::Hills.path(5, A, B, 60.0), &t);
        assert!(r.stars() < 3 && r.note.starts_with("Reach"), "{r:?}");
        let r = judge(Shape::Hills.path(5, A, B, 210.0), &t);
        assert!(r.stars() < 3 && r.note.starts_with("A bit too tall"), "{r:?}");

        // Four take up nearly all the room, and the fifth gets what is left.
        let mut pts = Shape::Hills.path(4, A, (1137.0, 1230.0), 135.0);
        pts.extend(Shape::Hills.path(1, (1137.0, 1230.0), B, 135.0));
        let r = judge(pts, &t);
        assert!(r.stars() == 2 && r.note.starts_with("The last one got squashed"), "{r:?}");

        let r = judge(Shape::Hills.path(5, A, (1127.0, 1230.0), 135.0), &t);
        assert!(r.stars() == 2 && r.note.starts_with("You stopped 8 mm before"), "{r:?}");
        let r = judge(Shape::Waves.path(5, A, B, 135.0), &track(Shape::Loops, 5));
        assert!(r.stars() == 2 && r.note.starts_with("Go right round"), "{r:?}");
        assert!(score(&pen(vec![A, (400.0, 1100.0)]), A, B, &t, Level::Big).is_none());
    }
    #[test]
    fn a_game_has_every_shape_and_always_another_number() {
        let mut n = 0.0f32;
        for level in Level::ALL {
            for _ in 0..200 {
                let t = tracks(level, || { n = (n + 0.377).fract(); n });
                assert!(t.len() == RIDES && t[0].shape == Shape::Hills);
                assert!(Shape::ALL.iter().all(|s| t[..4].iter().any(|t| t.shape == *s)), "{t:?}");
                assert!(t.iter().all(|t| t.trace != t.want));
            }
        }
    }
}
