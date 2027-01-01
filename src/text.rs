//! Text in Patrick Hand at any size, pure black and white.

use crate::fb::Surface;
use fontdue::{Font, FontSettings};

static FONT: &[u8] = include_bytes!("../assets/fonts/PatrickHand-Regular.ttf");

pub struct Text {
    font: Font,
}

impl Default for Text {
    fn default() -> Self {
        Text { font: Font::from_bytes(FONT, FontSettings::default()).expect("bundled font") }
    }
}

impl Text {
    pub fn width(&self, text: &str, px: f32) -> i32 {
        text.chars().map(|c| self.font.metrics(c, px).advance_width).sum::<f32>().round() as i32
    }

    /// Draw `text` with its left edge at `x` and its baseline at `y`.
    pub fn draw<S: Surface>(&self, s: &mut S, x: i32, y: i32, text: &str, px: f32, colour: u16) {
        let mut pen = x as f32;
        for c in text.chars() {
            let (m, bits) = self.font.rasterize(c, px);
            let (gx, gy) = (pen.round() as i32 + m.xmin, y - m.ymin - m.height as i32);
            for (i, v) in bits.iter().enumerate() {
                if *v >= 110 {
                    s.set(gx + (i % m.width) as i32, gy + (i / m.width) as i32, colour);
                }
            }
            pen += m.advance_width;
        }
    }

    /// `px`, or as much smaller as it takes for `text` to be at most `room` wide.
    pub fn fit(&self, text: &str, px: f32, room: i32) -> f32 {
        let mut px = px;
        while px > 20.0 && self.width(text, px) > room {
            px -= 1.0;
        }
        px
    }

    pub fn centred<S: Surface>(&self, s: &mut S, cx: i32, y: i32, text: &str, px: f32, colour: u16) {
        self.draw(s, cx - self.width(text, px) / 2, y, text, px, colour);
    }
}
