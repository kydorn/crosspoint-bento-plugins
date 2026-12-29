//! Shared top status line for Home, Customize, Reading Stats and the inspect
//! skeleton: 24-hour time top-left, battery percent + 1-bit glyph top-right.
//!
//! Geometry and type match CrossPoint's native header status strip
//! (`BaseTheme::HEADER_STATUS_TOP/HEIGHT/EDGE_INSET` and the fixed Ubuntu 8
//! `SMALL_FONT_ID` label face): ink rows 14..25, clock at the 22 px status
//! inset, percent right-aligned 4 px left of a 16×12 + 2×6 nub battery glyph.
//! Solid black/white only.

use xpui::{Ink, Rect, Renderer, Shape};

use crate::layout::RectI;
use crate::status_font;
use crate::text::{self, Status};

/// Native battery bolt mask (5×8, drawn white over the fill while charging).
const BOLT_5X8: [u8; 8] = [0x18, 0x30, 0x60, 0xF8, 0x30, 0x60, 0xC0, 0x80];

fn rect(r: RectI) -> Rect {
    Rect::new(r.x, r.y, r.w.max(0), r.h.max(0))
}

fn inset_rect(r: RectI, dx: i32, dy: i32) -> RectI {
    RectI::new(
        r.x + dx,
        r.y + dy,
        (r.w - 2 * dx).max(0),
        (r.h - 2 * dy).max(0),
    )
}

pub fn draw_battery_glyph(x: i32, y: i32, status: &Status) {
    let body = RectI::new(x, y, text::BATTERY_BODY_W, text::BATTERY_BODY_H);
    // Native 1 px square outline: 16×12 black frame, 14×10 paper inside.
    Renderer::fill_shape(rect(body), Shape::Rect, Ink::Black);
    Renderer::fill_shape(rect(inset_rect(body, 1, 1)), Shape::Rect, Ink::White);
    let cavity = inset_rect(body, text::BATTERY_CAVITY_INSET, text::BATTERY_CAVITY_INSET);
    let fill = status.battery_fill(cavity.w);
    if fill > 0 {
        Renderer::fill_shape(
            Rect::new(cavity.x, cavity.y, fill, cavity.h),
            Shape::Rect,
            Ink::Black,
        );
    }
    if status.charging && status.battery.is_some() {
        // Native charging overlay: 5×8 bolt centered in the cavity, white over
        // the fill; its nibbles are pixels erased back to paper.
        let bx = cavity.x + (cavity.w - 5) / 2;
        let by = cavity.y + (cavity.h - 8) / 2;
        for (row, byte) in BOLT_5X8.iter().enumerate() {
            for col in 0..5 {
                if byte & (0x80 >> col) != 0 {
                    Renderer::fill_shape(
                        Rect::new(bx + col, by + row as i32, 1, 1),
                        Shape::Rect,
                        Ink::White,
                    );
                }
            }
        }
    }
    let nub = RectI::new(
        body.right(),
        y + (text::BATTERY_BODY_H - text::BATTERY_NUB_H) / 2,
        text::BATTERY_NUB_W,
        text::BATTERY_NUB_H,
    );
    Renderer::fill_shape(rect(nub), Shape::Rect, Ink::Black);
}

/// Draws the status line inside `area` (native strip height 20; line-box top
/// at `area.y`). `area` is the app-coordinate wrap around the status strip.
pub fn draw_status_bar(area: RectI, status: &Status) {
    if area.w <= 0 || area.h <= 0 {
        return;
    }
    let mut time_buf = text::Buf::<8>::new();
    let mut time_w = 0;
    if status.time_text(&mut time_buf) {
        let value = time_buf.as_str();
        time_w = status_font::text_width(value).min(area.w);
        if time_w > 0 {
            status_font::draw_text(area.x, area.y, value);
            #[cfg(feature = "inspect")]
            xpui::describe!(
                "text",
                Rect::new(area.x, area.y, time_w, status_font::LINE_H),
                value,
                "font" => "small",
                "bold" => "no",
                "ink_height" => "12"
            );
        }
    }
    let mut pct_buf = text::Buf::<8>::new();
    if !status.battery_text(&mut pct_buf) {
        return;
    }
    let label = pct_buf.as_str();
    let natural = status_font::text_width(label);
    let room = text::status_label_room(area.w, time_w);
    if room > 0 && natural > 0 && natural <= room {
        let label_x = text::status_label_x(area.x, area.w, natural);
        status_font::draw_text(label_x, area.y, label);
        #[cfg(feature = "inspect")]
        xpui::describe!(
            "text",
            Rect::new(label_x, area.y, natural, status_font::LINE_H),
            label,
            "font" => "small",
            "bold" => "no",
            "ink_height" => "12"
        );
    }
    let glyph_x = area.x + area.w - text::BATTERY_TOTAL_W;
    let body_y = area.y + (status_font::LINE_H - text::BATTERY_BODY_H).max(0) / 2;
    draw_battery_glyph(glyph_x, body_y, status);
}
