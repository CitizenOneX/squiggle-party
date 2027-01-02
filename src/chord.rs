//! Left and Right held together for 2 seconds end the game, as they do other
//! apps on this tablet. Starting it is rM1-launcher's business.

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
}
