//! Native CrossPoint status-label glyphs: the fixed `SMALL_FONT_ID` (Ubuntu 8)
//! face used by `BaseTheme::drawHeader` for the clock and battery percent.
//! Its slot is not exposed through XPUI's font roles, so the 12 status
//! characters are embedded as 1-bit masks copied from CrossPoint's
//! `ubuntu_8_regular.h`. Each glyph is drawn at its native `ascender - top` /
//! `left` position and fixed-point advance.

use xpui::{Point, Renderer, Size};

/// Ubuntu 8 `advanceY`, `ascender` and the ink height of digits and `%`.
pub const LINE_H: i32 = 20;
pub const ASCENDER: i32 = 16;

struct Glyph {
    ch: u8,
    width: i32,
    height: i32,
    left: i32,
    top: i32,
    advance_fp: i32,
    mask: &'static [u8],
}

static D0: [u8; 12] = [
    0xc3, 0x81, 0x18, 0x3c, 0x3c, 0x3c, 0x3c, 0x3c, 0x3c, 0x18, 0x81, 0xc3,
];

static D1: [u8; 12] = [
    0xe7, 0xc7, 0x07, 0x27, 0xe7, 0xe7, 0xe7, 0xe7, 0xe7, 0xe7, 0xe7, 0xe7,
];

static D2: [u8; 12] = [
    0xc1, 0x80, 0xbc, 0xfc, 0xf8, 0xf9, 0xf1, 0xe3, 0xc7, 0x8f, 0x80, 0x80,
];

static D3: [u8; 24] = [
    0xc1, 0xff, 0x80, 0xff, 0xfc, 0xff, 0xfc, 0xff, 0xf8, 0xff, 0xe1, 0xff, 0xe0, 0xff, 0xfc, 0x7f,
    0xfe, 0x7f, 0xfc, 0x7f, 0x80, 0xff, 0x81, 0xff,
];

static D4: [u8; 12] = [
    0xf1, 0xf1, 0xe1, 0xc9, 0xc9, 0x99, 0x39, 0x00, 0x00, 0xf9, 0xf9, 0xf9,
];

static D5: [u8; 24] = [
    0xc0, 0xff, 0xc0, 0xff, 0xcf, 0xff, 0xcf, 0xff, 0xc7, 0xff, 0xc1, 0xff, 0xf0, 0xff, 0xfc, 0xff,
    0xfc, 0xff, 0xf8, 0xff, 0x80, 0xff, 0x83, 0xff,
];

static D6: [u8; 12] = [
    0xf1, 0xc1, 0x8f, 0x9f, 0x03, 0x01, 0x38, 0x3c, 0x3c, 0x18, 0x81, 0xc3,
];

static D7: [u8; 12] = [
    0x00, 0x00, 0xf9, 0xf1, 0xf3, 0xe3, 0xe7, 0xe7, 0xc7, 0xcf, 0xcf, 0xcf,
];

static D8: [u8; 12] = [
    0xc1, 0x00, 0x18, 0x3c, 0x18, 0x81, 0x81, 0x18, 0x3c, 0x18, 0x00, 0x83,
];

static D9: [u8; 12] = [
    0xc3, 0x81, 0x18, 0x3c, 0x3c, 0x1c, 0x80, 0xc0, 0xf8, 0xf1, 0x83, 0x8f,
];

static COLON: [u8; 9] = [0x3f, 0x3f, 0x3f, 0xff, 0xff, 0xff, 0x3f, 0x3f, 0x3f];

static PERCENT: [u8; 24] = [
    0x87, 0x9f, 0x03, 0x9f, 0x33, 0x3f, 0x32, 0x7f, 0x32, 0x7f, 0x00, 0xff, 0x84, 0x87, 0xf9, 0x03,
    0xf9, 0x33, 0xf3, 0x33, 0xe7, 0x03, 0xe7, 0x87,
];

static GLYPHS: [Glyph; 12] = [
    Glyph {
        ch: b'0',
        width: 8,
        height: 12,
        left: 1,
        top: 12,
        advance_fp: 150,
        mask: &D0,
    },
    Glyph {
        ch: b'1',
        width: 6,
        height: 12,
        left: 1,
        top: 12,
        advance_fp: 150,
        mask: &D1,
    },
    Glyph {
        ch: b'2',
        width: 8,
        height: 12,
        left: 0,
        top: 12,
        advance_fp: 150,
        mask: &D2,
    },
    Glyph {
        ch: b'3',
        width: 9,
        height: 12,
        left: 0,
        top: 12,
        advance_fp: 150,
        mask: &D3,
    },
    Glyph {
        ch: b'4',
        width: 8,
        height: 12,
        left: 1,
        top: 12,
        advance_fp: 150,
        mask: &D4,
    },
    Glyph {
        ch: b'5',
        width: 9,
        height: 12,
        left: 0,
        top: 12,
        advance_fp: 150,
        mask: &D5,
    },
    Glyph {
        ch: b'6',
        width: 8,
        height: 12,
        left: 1,
        top: 12,
        advance_fp: 150,
        mask: &D6,
    },
    Glyph {
        ch: b'7',
        width: 8,
        height: 12,
        left: 1,
        top: 12,
        advance_fp: 150,
        mask: &D7,
    },
    Glyph {
        ch: b'8',
        width: 8,
        height: 12,
        left: 1,
        top: 12,
        advance_fp: 150,
        mask: &D8,
    },
    Glyph {
        ch: b'9',
        width: 8,
        height: 12,
        left: 1,
        top: 12,
        advance_fp: 150,
        mask: &D9,
    },
    Glyph {
        ch: b':',
        width: 3,
        height: 9,
        left: 1,
        top: 9,
        advance_fp: 66,
        mask: &COLON,
    },
    Glyph {
        ch: b'%',
        width: 15,
        height: 12,
        left: 1,
        top: 12,
        advance_fp: 238,
        mask: &PERCENT,
    },
];

fn glyph(ch: u8) -> Option<&'static Glyph> {
    GLYPHS.iter().find(|g| g.ch == ch)
}

/// Width the firmware measures for `text` in this face (ink extents, scaled
/// advances with differential rounding; no kerning pairs exist among these
/// digits, `:` and `%`).
pub fn text_width(text: &str) -> i32 {
    let mut x = 0;
    let mut max_x = 0;
    let mut prev_advance = 0;
    let mut first = true;
    for &ch in text.as_bytes() {
        let Some(g) = glyph(ch) else {
            continue;
        };
        if !first {
            x += (prev_advance + 8) >> 4;
        }
        max_x = max_x.max(x + g.left + g.width);
        prev_advance = g.advance_fp;
        first = false;
    }
    max_x.max(0)
}

/// Draws `text` with its line-box top-left at `(x, y)` in native ink.
pub fn draw_text(x: i32, y: i32, text: &str) {
    let mut cursor = x;
    let mut prev_advance = 0;
    let mut first = true;
    for &ch in text.as_bytes() {
        let Some(g) = glyph(ch) else {
            continue;
        };
        if !first {
            cursor += (prev_advance + 8) >> 4;
        }
        let gx = cursor + g.left;
        let gy = y + ASCENDER - g.top;
        Renderer::draw_image(Point::new(gx, gy), g.mask, Size::new(g.width, g.height));
        prev_advance = g.advance_fp;
        first = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_width_status_labels_and_unknown_chars() {
        assert_eq!(text_width("16:00"), 40);
        assert_eq!(text_width("80%"), 34);
        assert_eq!(text_width("100%"), 43);
        assert_eq!(text_width(""), 0);
        assert_eq!(text_width("x16:00?"), text_width("16:00"));
        assert_eq!(text_width("1a6:b0?0"), text_width("16:00"));
        assert_eq!(text_width("12:3456"), 58);
    }

    #[test]
    fn glyph_masks_match_width_height() {
        assert_eq!(LINE_H, 20);
        assert_eq!(ASCENDER, 16);
        for (index, g) in GLYPHS.iter().enumerate() {
            let stride = (g.width + 7) / 8;
            assert_eq!(
                g.mask.len(),
                (stride * g.height) as usize,
                "glyph {:?} mask length",
                char::from(g.ch)
            );
            assert!(g.width > 0 && g.height > 0);
            assert!(g.top >= g.height);
            assert!(!g.mask.is_empty());
            assert!(
                GLYPHS
                    .iter()
                    .enumerate()
                    .all(|(other, glyph)| other == index || glyph.ch != g.ch),
                "duplicate glyph {:?}",
                char::from(g.ch)
            );
        }
    }
}
