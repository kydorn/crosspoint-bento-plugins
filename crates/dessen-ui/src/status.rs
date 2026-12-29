//! Shared top status line: 24-hour time top-left, battery percent + 1-bit
//! glyph top-right.
//!
//! Geometry and type match CrossPoint's native header status strip
//! (`BaseTheme::HEADER_STATUS_TOP/HEIGHT/EDGE_INSET` and the fixed Ubuntu 8
//! `SMALL_FONT_ID` label face): ink rows 14..25, clock at the 22 px status
//! inset, percent right-aligned 4 px left of a 16×12 + 2×6 nub battery glyph.
//! Solid black/white only.

use xpui::{Ink, Rect, Renderer, Shape};

use crate::geometry::{RectI, inset_rect, rect};
use crate::status_font;
use crate::text::{Buf, Clock};

/// Native CrossPoint header status strip (`BaseTheme` constants): top 10 from
/// the panel edge, 20 px tall, 22 px edge inset. The app's safe area starts
/// `inset_top` below the panel edge, so its own y is 10 - inset_top.
pub const STATUS_TOP: i32 = 10;
pub const STATUS_HEIGHT: i32 = 20;
pub const STATUS_INSET: i32 = 22;

/// Shared status-strip rect for Home, Customize, Stats and the skeleton:
/// native 22 px side inset, strip top at native `STATUS_TOP` in panel space.
pub fn status_rect(screen_w: i32, inset_top: i32) -> RectI {
    let screen_w = screen_w.max(0);
    let inset = STATUS_INSET.min(screen_w / 2).max(0);
    RectI::new(
        inset,
        (STATUS_TOP - inset_top.max(0)).max(0),
        (screen_w - 2 * inset).max(0),
        STATUS_HEIGHT,
    )
}

/// Structured home status line: 24-hour clock and optional battery charge.
/// Unknown battery hides both percent and glyph; an invalid/unset clock leaves
/// the left slot blank.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub time: Option<(u8, u8)>,
    pub battery: Option<u8>,
    /// External power is charging the battery (native header bolt overlay).
    pub charging: bool,
}

/// 1-bit battery glyph geometry: 16x12 body outline plus a 2x6 terminal nub
/// (18 px total). The label sits left of the glyph with a 4 px gap.
pub const BATTERY_BODY_W: i32 = 16;
pub const BATTERY_BODY_H: i32 = 12;
pub const BATTERY_NUB_W: i32 = 2;
pub const BATTERY_NUB_H: i32 = 6;
pub const BATTERY_TOTAL_W: i32 = BATTERY_BODY_W + BATTERY_NUB_W;
pub const BATTERY_CAVITY_INSET: i32 = 2;
pub const BATTERY_GAP: i32 = 4;

/// Native solid fill width inside the battery cavity (floored, like
/// `batteryIndicator`): 0 stays empty, 100 fills it.
pub fn battery_fill_width(percent: u8, cavity_w: i32) -> i32 {
    if cavity_w <= 0 {
        return 0;
    }
    let p = i32::from(percent.min(100));
    ((cavity_w * p) / 100).clamp(0, cavity_w)
}

impl Status {
    /// Builds a status line from the firmware clock/battery values: a negative
    /// `battery_raw` means unknown (no percent, glyph or bolt); otherwise the
    /// low byte is the percent clamped to 100 and `charging` shows the native
    /// bolt overlay. `clock` contributes its hour/minute when present.
    pub fn from_device(clock: Option<Clock>, battery_raw: i32, charging: bool) -> Status {
        let battery = (battery_raw >= 0).then(|| (battery_raw & 0xff).min(100) as u8);
        Status {
            time: clock.map(|c| (c.hour, c.minute)),
            battery,
            charging,
        }
    }

    /// Writes "HH:MM" (24h) and returns false when the clock is unset/invalid.
    pub fn time_text(&self, out: &mut Buf<8>) -> bool {
        out.clear();
        let Some((hour, minute)) = self.time else {
            return false;
        };
        if hour >= 24 || minute >= 60 {
            return false;
        }
        if hour < 10 {
            out.push_char('0');
        }
        out.push_u32(u32::from(hour));
        out.push_char(':');
        if minute < 10 {
            out.push_char('0');
        }
        out.push_u32(u32::from(minute));
        true
    }

    /// Writes "NN%" and returns false when the battery is unknown.
    pub fn battery_text(&self, out: &mut Buf<8>) -> bool {
        out.clear();
        let Some(percent) = self.battery else {
            return false;
        };
        out.push_u32(u32::from(percent.min(100)));
        out.push_char('%');
        true
    }

    pub fn battery_fill(&self, cavity_w: i32) -> i32 {
        match self.battery {
            Some(percent) => {
                let mut fill = battery_fill_width(percent, cavity_w);
                if self.charging && cavity_w > 0 {
                    // Native charging reserve keeps the bolt legible over the
                    // fill: cavity/2 + boltHalf + 1.
                    let min = (cavity_w / 2 + 4).min(cavity_w);
                    fill = fill.max(min);
                }
                fill
            }
            None => 0,
        }
    }
}

/// Horizontal room left for the battery percent label in a status area after
/// the clock text (6 px gap) and the right-aligned glyph cluster.
pub fn status_label_room(area_w: i32, time_w: i32) -> i32 {
    (area_w - time_w - 6 - BATTERY_TOTAL_W - BATTERY_GAP).max(0)
}

/// Left edge of a battery label of `label_w` px right-aligned before the glyph.
pub fn status_label_x(area_x: i32, area_w: i32, label_w: i32) -> i32 {
    area_x + area_w - BATTERY_TOTAL_W - BATTERY_GAP - label_w
}

/// Native CrossPoint battery bolt mask (5×8, drawn white over the fill while
/// charging).
const BOLT_5X8: [u8; 8] = [0x18, 0x30, 0x60, 0xF8, 0x30, 0x60, 0xC0, 0x80];

pub fn draw_battery_glyph(x: i32, y: i32, status: &Status) {
    let body = RectI::new(x, y, BATTERY_BODY_W, BATTERY_BODY_H);
    // Native 1 px square outline: 16×12 black frame, 14×10 paper inside.
    Renderer::fill_shape(rect(body), Shape::Rect, Ink::Black);
    Renderer::fill_shape(rect(inset_rect(body, 1, 1)), Shape::Rect, Ink::White);
    let cavity = inset_rect(body, BATTERY_CAVITY_INSET, BATTERY_CAVITY_INSET);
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
        y + (BATTERY_BODY_H - BATTERY_NUB_H) / 2,
        BATTERY_NUB_W,
        BATTERY_NUB_H,
    );
    Renderer::fill_shape(rect(nub), Shape::Rect, Ink::Black);
}

/// Draws the status line inside `area` (native strip height 20; line-box top
/// at `area.y`). `area` is the app-coordinate wrap around the status strip.
pub fn draw_status_bar(area: RectI, status: &Status) {
    if area.w <= 0 || area.h <= 0 {
        return;
    }
    let mut time_buf = Buf::<8>::new();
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
    let mut pct_buf = Buf::<8>::new();
    if !status.battery_text(&mut pct_buf) {
        return;
    }
    let label = pct_buf.as_str();
    let natural = status_font::text_width(label);
    let room = status_label_room(area.w, time_w);
    if room > 0 && natural > 0 && natural <= room {
        let label_x = status_label_x(area.x, area.w, natural);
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
    let glyph_x = area.x + area.w - BATTERY_TOTAL_W;
    let body_y = area.y + (status_font::LINE_H - BATTERY_BODY_H).max(0) / 2;
    draw_battery_glyph(glyph_x, body_y, status);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_fill_charging_and_unknown_rules() {
        assert_eq!(battery_fill_width(0, 12), 0);
        assert_eq!(battery_fill_width(7, 12), 0);
        assert_eq!(battery_fill_width(80, 12), 9);
        assert_eq!(battery_fill_width(100, 12), 12);
        assert_eq!(battery_fill_width(150, 12), 12);
        assert_eq!(battery_fill_width(80, 0), 0);
        let known = Status {
            time: None,
            battery: Some(7),
            charging: true,
        };
        assert_eq!(known.battery_fill(12), 10);
        assert_eq!(known.battery_fill(0), 0);
        let unknown = Status {
            time: None,
            battery: None,
            charging: true,
        };
        assert_eq!(unknown.battery_fill(12), 0);
        let plain = Status {
            time: None,
            battery: Some(7),
            charging: false,
        };
        assert_eq!(plain.battery_fill(12), 0);
        let full = Status {
            time: None,
            battery: Some(100),
            charging: false,
        };
        assert_eq!(full.battery_fill(12), 12);
    }

    #[test]
    fn status_time_and_battery_text() {
        let mut buf = Buf::<8>::new();
        let status = Status {
            time: Some((16, 0)),
            battery: Some(80),
            charging: false,
        };
        assert!(status.time_text(&mut buf));
        assert_eq!(buf.as_str(), "16:00");
        assert!(status.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "80%");
        let early = Status {
            time: Some((7, 5)),
            battery: Some(0),
            charging: false,
        };
        assert!(early.time_text(&mut buf));
        assert_eq!(buf.as_str(), "07:05");
        assert!(early.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "0%");
        let seven = Status {
            time: None,
            battery: Some(7),
            charging: false,
        };
        assert!(!seven.time_text(&mut buf));
        assert_eq!(buf.as_str(), "");
        assert!(seven.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "7%");
        let unknown = Status::default();
        assert!(!unknown.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "");
        let invalid = Status {
            time: Some((24, 60)),
            battery: Some(120),
            charging: false,
        };
        assert!(!invalid.time_text(&mut buf));
        assert!(invalid.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "100%");
    }

    #[test]
    fn status_from_device_maps_clock_battery_and_charging() {
        let clock = Clock {
            year: 2025,
            month: 11,
            day: 24,
            hour: 16,
            minute: 0,
        };
        let status = Status::from_device(Some(clock), 80, false);
        assert_eq!(
            status,
            Status {
                time: Some((16, 0)),
                battery: Some(80),
                charging: false,
            }
        );
        // The low byte is the percent; high power bits are ignored here.
        let charging = Status::from_device(None, 0x0207, true);
        assert_eq!(charging.time, None);
        assert_eq!(charging.battery, Some(7));
        assert!(charging.charging);
        assert_eq!(Status::from_device(None, 0xff, false).battery, Some(100));
        assert_eq!(Status::from_device(None, 150, false).battery, Some(100));
        let unknown = Status::from_device(Some(clock), -1, true);
        assert_eq!(unknown.time, Some((16, 0)));
        assert_eq!(unknown.battery, None);
        assert!(unknown.charging);
        assert_eq!(unknown.battery_fill(12), 0);
        let full_charging = Status::from_device(None, 100 | (2 << 8), true);
        assert_eq!(full_charging.battery, Some(100));
        assert!(full_charging.charging);
        assert_eq!(full_charging.battery_fill(12), 12);
    }

    #[test]
    fn status_label_room_centering_and_rect() {
        let content_w = 466 - 40;
        let time_w = 70;
        let label_w = 60;
        assert!(status_label_room(content_w, time_w) >= label_w);
        let label_x = status_label_x(20, content_w, label_w);
        assert!(label_x >= 20 + time_w + 6);
        assert_eq!(
            label_x + label_w + BATTERY_GAP + BATTERY_TOTAL_W,
            20 + content_w
        );
        assert_eq!(status_label_room(10, 70), 0);
        assert_eq!(BATTERY_TOTAL_W, 18);
        assert_eq!(BATTERY_BODY_H, 12);
        assert_eq!(status_rect(466, 9), RectI::new(22, 1, 422, 20));
        assert_eq!(status_rect(480, 0), RectI::new(22, 10, 436, 20));
    }
}
