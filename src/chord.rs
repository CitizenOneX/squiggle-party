//! The two button gestures: Left and Right pressed together twice, quickly,
//! starts the game; held together for 2 seconds, they end it. That hold also
//! starts and leaves rM1cc, which is why starting here must differ from it.

const HOLD_MS: u64 = 2000;

#[derive(Default)]
pub struct Hold {
    left: bool,
    right: bool,
    since: Option<u64>,
}

impl Hold {
    pub fn key(&mut self, is_left: bool, down: bool, now_ms: u64) {
        if is_left { self.left = down } else { self.right = down }
        self.since = if self.left && self.right { self.since.or(Some(now_ms)) } else { None };
    }

    /// Both are down: `done` must be asked again soon.
    pub fn timing(&self) -> bool {
        self.since.is_some()
    }

    pub fn done(&self, now_ms: u64) -> bool {
        self.since.is_some_and(|t| now_ms - t >= HOLD_MS)
    }
}

/// Longest a press may last, and longest time from the first press to the second.
const PRESS_MS: u64 = 600;
const WITHIN_MS: u64 = 1200;

#[derive(Default)]
pub struct DoublePress {
    left: bool,
    right: bool,
    both_at: Option<u64>,
    first_at: Option<u64>,
}

impl DoublePress {
    pub fn all_up(&self) -> bool {
        !self.left && !self.right
    }

    /// Feed a button change. True when the second press is let go.
    pub fn key(&mut self, is_left: bool, down: bool, now_ms: u64) -> bool {
        if is_left { self.left = down } else { self.right = down }
        if self.left && self.right {
            self.both_at = Some(now_ms);
            return false;
        }
        if !self.all_up() {
            return false;
        }
        // Both are up. A press of one button alone starts the count again.
        let Some(at) = self.both_at.take() else {
            self.first_at = None;
            return false;
        };
        if now_ms - at > PRESS_MS {
            self.first_at = None;
            return false;
        }
        match self.first_at {
            Some(first) if at - first <= WITHIN_MS => {
                self.first_at = None;
                true
            }
            _ => {
                self.first_at = Some(at);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_both_for_two_seconds() {
        let mut h = Hold::default();
        h.key(true, true, 0);
        assert!(!h.done(5000) && !h.timing());
        h.key(false, true, 5000);
        assert!(h.timing() && !h.done(6999) && h.done(7000));
        h.key(true, false, 6000);
        assert!(!h.done(9000));
        h.key(true, true, 9000);
        assert!(!h.done(10000) && h.done(11000));
    }

    fn run(events: &[(bool, bool, u64)]) -> bool {
        let mut d = DoublePress::default();
        events.iter().fold(false, |hit, &(l, down, t)| d.key(l, down, t) | hit)
    }
    fn press(at: u64, held: u64) -> [(bool, bool, u64); 4] {
        [(true, true, at), (false, true, at + 30), (false, false, at + 30 + held), (true, false, at + 50 + held)]
    }

    #[test]
    fn two_quick_presses() {
        assert!(run(&[press(0, 100), press(400, 100)].concat()));
    }
    #[test]
    fn not_one_press_nor_a_long_hold_nor_two_slow_ones() {
        assert!(!run(&press(0, 100)));
        assert!(!run(&[press(0, 2000), press(2300, 100)].concat()));
        assert!(!run(&[press(0, 100), press(2000, 100)].concat()));
    }
    #[test]
    fn not_page_turning() {
        let taps: Vec<_> = (0..6).flat_map(|i| [(i % 2 == 0, true, i * 200), (i % 2 == 0, false, i * 200 + 80)]).collect();
        assert!(!run(&taps));
    }
}
