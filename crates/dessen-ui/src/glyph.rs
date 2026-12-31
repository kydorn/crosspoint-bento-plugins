//! Generic built-in glyphs and solid-ink drawing helpers shared by dessen
//! apps: text wrappers, rounded outlines, back arrow, pencil, flame, chevrons,
//! settings gear, shortcut glyphs, sliders, lock and book. Everything is solid
//! black/white only (never grey/dither). Manifest-bound plugin icons and icon
//! caches stay in apps.

use xpui::{Font, Ink, Point, Rect, Renderer, Shape, Size};

use crate::geometry::{RectI, inset_rect, rect, rect_i};

pub fn draw_text(x: i32, y: i32, text: &str, font: Font, max_w: i32, ink: Ink) {
    if text.is_empty() || max_w <= 0 || y < 0 {
        return;
    }
    Renderer::draw_truncated(Point::new(x, y), text, font, max_w, ink);
}

/// Draws text already known to fit its box without a second host measure.
pub fn draw_text_raw(x: i32, y: i32, text: &str, font: Font, ink: Ink) {
    if text.is_empty() || y < 0 {
        return;
    }
    Renderer::draw_text_ink(Point::new(x, y), text, font.id(), font.style(), ink);
}

pub fn bg_for(ink: Ink) -> Ink {
    if ink == Ink::Black {
        Ink::White
    } else {
        Ink::Black
    }
}

/// Rounded outline drawn as two solid fills (outer ink ring, inner paper or
/// card fill) instead of row-by-row stroke spans: two host calls instead of
/// dozens on a 2 px rounded outline.
pub fn outline_rounded(area: RectI, radius: i32, width: i32, outline: Ink, inside: Ink) {
    if area.w <= 0 || area.h <= 0 || width <= 0 {
        return;
    }
    Renderer::fill_shape(rect(area), Shape::Rounded(radius.max(0)), outline);
    if area.w > 2 * width && area.h > 2 * width {
        Renderer::fill_shape(
            rect(inset_rect(area, width, width)),
            Shape::Rounded((radius - width).max(0)),
            inside,
        );
    }
}

pub fn draw_centered_padded(area: RectI, text: &str, font: Font, ink: Ink, side_pad: i32) {
    let room = (area.w - 2 * side_pad).max(0);
    if text.is_empty() || room <= 0 || area.h <= 0 {
        return;
    }
    let natural = font.text_width(text);
    let width = natural.min(room);
    let x = area.x + (area.w - width) / 2;
    let y = area.y + (area.h - font.line_height()).max(0) / 2;
    if natural <= room {
        draw_text_raw(x, y, text, font, ink);
    } else {
        draw_text(x, y, text, font, room, ink);
    }
}

pub fn draw_centered_x(
    origin_x: i32,
    width: i32,
    y: i32,
    text: &str,
    font: Font,
    max_w: i32,
    ink: Ink,
) {
    if text.is_empty() || max_w <= 0 || y < 0 || width <= 0 {
        return;
    }
    let natural = font.text_width(text);
    let drawn_w = natural.min(max_w);
    let x = origin_x + (width - drawn_w) / 2;
    if natural <= max_w {
        draw_text_raw(x, y, text, font, ink);
    } else {
        draw_text(x, y, text, font, max_w, ink);
    }
}

pub fn draw_centered(area: RectI, text: &str, font: Font, ink: Ink) {
    draw_centered_padded(area, text, font, ink, 4);
}

/// Compact finished-book checkmark dimensions (pixels), replacing the wider
/// `Read` text in progress badges and hero corners.
pub const CHECKMARK_W: i32 = 12;
pub const CHECKMARK_H: i32 = 12;

/// Two checkmark strokes `(start, joint, end, width)` centred in `area`; None
/// when the area is too small to draw anything legible.
fn checkmark_strokes(area: RectI) -> Option<(Point, Point, Point, i32)> {
    let s = area.w.min(area.h);
    if area.w <= 0 || area.h <= 0 || s < 6 {
        return None;
    }
    let x = area.x + (area.w - s) / 2;
    let y = area.y + (area.h - s) / 2;
    let at = |gx: i32, gy: i32| Point::new(x + s * gx / 12, y + s * gy / 12);
    let stroke = (s / 6).clamp(2, 3);
    Some((at(2, 6), at(5, 9), at(10, 3), stroke))
}

/// Small solid-vector checkmark in `ink` (finished/"Read" mark): two 2-3 px
/// strokes that read clearly at badge size and invert cleanly on black.
pub fn draw_checkmark(area: RectI, ink: Ink) {
    if let Some((start, joint, end, stroke)) = checkmark_strokes(area) {
        Renderer::draw_thick_line(start, joint, stroke, ink);
        Renderer::draw_thick_line(joint, end, stroke, ink);
    }
}

/// Horizontal vector dash centred in `area` (unknown value placeholder).
pub fn draw_dash(area: RectI, ink: Ink) {
    let width = 20.min((area.w - 4).max(6));
    let cx = area.x + area.w / 2;
    let cy = area.y + area.h / 2;
    Renderer::draw_thick_line(
        Point::new(cx - width / 2, cy),
        Point::new(cx + width / 2, cy),
        3,
        ink,
    );
}

/// Stats/Preview/Customize leading back arrow: three 3 px strokes, drawn in
/// `ink` (white when inverted on a focused black target). Geometry matches
/// XPUI/dessen's native bar arrow (original for dessen apps, from Bento
/// Home's stats/preview/customize screens).
pub fn draw_back_arrow(square: RectI, ink: Ink) {
    let edge = square.w.min(square.h);
    if edge < 8 {
        return;
    }
    let width = ((edge + 4) / 9).max(if edge >= 12 { 3 } else { 2 });
    let shaft = edge * 3 / 4;
    let head = shaft / 2;
    let inset = (edge - shaft) / 2 + width / 2;
    let tip = Point::new(square.x + inset, square.y + edge / 2);
    let tail = Point::new(tip.x + shaft - width / 2, tip.y);
    Renderer::draw_thick_line(tip, tail, width, ink);
    Renderer::draw_thick_line(tip, Point::new(tip.x + head, tip.y - head), width, ink);
    Renderer::draw_thick_line(tip, Point::new(tip.x + head, tip.y + head), width, ink);
}

/// Open circular-arrow refresh glyph: a 2 px arc around most of the ring with
/// a gap at the right and a clear arrowhead pointing clockwise at the
/// upper-right end.
pub fn draw_refresh_icon(bounds: RectI) {
    const ARC: [(i32, i32); 19] = [
        (9, 7),
        (7, 9),
        (4, 10),
        (1, 11),
        (-2, 11),
        (-4, 10),
        (-7, 9),
        (-9, 6),
        (-10, 4),
        (-11, 1),
        (-11, -2),
        (-10, -5),
        (-8, -7),
        (-6, -9),
        (-4, -10),
        (-1, -11),
        (2, -11),
        (5, -10),
        (7, -8),
    ];
    let edge = bounds.w.min(bounds.h).max(8);
    let cx = bounds.x + bounds.w / 2;
    let cy = bounds.y + bounds.h / 2;
    let at = |dx: i32, dy: i32| Point::new(cx + dx * edge / 32, cy + dy * edge / 32);
    for pair in ARC.windows(2) {
        Renderer::draw_thick_line(
            at(pair[0].0, pair[0].1),
            at(pair[1].0, pair[1].1),
            2,
            Ink::Black,
        );
    }
    Renderer::fill_triangle(at(11, -5), at(9, -13), at(3, -6), Ink::Black);
}

/// Compact 24 px pencil/edit glyph centred in a 56x56 Customize action.
/// Original for dessen apps (Bento Home Customize rename action).
pub fn pencil_glyph(area: RectI, ink: Ink) {
    let x = area.x + (area.w - 24) / 2;
    let y = area.y + (area.h - 24) / 2;
    // Diagonal pencil body, eraser end and tip in crisp solid strokes.
    Renderer::draw_thick_line(Point::new(x + 7, y + 18), Point::new(x + 18, y + 7), 3, ink);
    Renderer::draw_thick_line(Point::new(x + 5, y + 20), Point::new(x + 7, y + 18), 3, ink);
    Renderer::draw_thick_line(Point::new(x + 4, y + 21), Point::new(x + 6, y + 21), 2, ink);
    Renderer::draw_thick_line(Point::new(x + 16, y + 4), Point::new(x + 20, y + 8), 3, ink);
    Renderer::draw_thick_line(
        Point::new(x + 10, y + 14),
        Point::new(x + 15, y + 9),
        1,
        ink,
    );
}

/// 20x26 1-bit flame glyph for the unified reading-pulse strip: 0 = ink,
/// 1 = paper, 3 bytes per row (24-bit padded). Flame is slightly taller than
/// the body-font numeral ink so it never looks dwarfed. Original for dessen
/// apps (Bento Home reading pulse).
pub const FLAME_W: i32 = 20;
pub const FLAME_H: i32 = 26;
const FLAME_ICON: [u8; 78] = [
    0xff, 0x9f, 0xff, 0xff, 0x1f, 0xff, 0xff, 0x0f, 0xff, 0xfe, 0x0f, 0xff, 0xfc, 0x07, 0xff, 0xf8,
    0x03, 0xff, 0xf8, 0x01, 0xff, 0xf0, 0x00, 0xff, 0xe0, 0x00, 0xff, 0xe0, 0x00, 0x7f, 0xc0, 0x00,
    0x7f, 0xc0, 0x40, 0x3f, 0xc0, 0x60, 0x3f, 0x80, 0x60, 0x3f, 0x80, 0xe0, 0x1f, 0x80, 0xe0, 0x1f,
    0x80, 0xf0, 0x1f, 0x80, 0xf0, 0x1f, 0x80, 0xf0, 0x3f, 0x80, 0xf0, 0x3f, 0xc0, 0xe0, 0x3f, 0xc0,
    0xe0, 0x3f, 0xc0, 0x60, 0x7f, 0xe0, 0x40, 0xff, 0xf8, 0x01, 0xff, 0xfe, 0x07, 0xff,
];

pub fn draw_flame(x: i32, y: i32, ink: Ink) {
    if ink != Ink::White {
        Renderer::draw_image(Point::new(x, y), &FLAME_ICON, Size::new(FLAME_W, FLAME_H));
        return;
    }
    for row in 0..FLAME_H as usize {
        let bits = &FLAME_ICON[row * 3..row * 3 + 3];
        let is_ink = |col: usize| ((bits[col / 8] >> (7 - (col % 8))) & 1) == 0;
        let mut col = 0usize;
        while col < FLAME_W as usize {
            while col < FLAME_W as usize && !is_ink(col) {
                col += 1;
            }
            let start = col;
            while col < FLAME_W as usize && is_ink(col) {
                col += 1;
            }
            if col > start {
                Renderer::fill_shape(
                    Rect::new(x + start as i32, y + row as i32, (col - start) as i32, 1),
                    Shape::Rect,
                    Ink::White,
                );
            }
        }
    }
}

/// Solid up/down chevron centred in `rect`; original for dessen apps (Bento
/// Home Customize reorder actions).
pub fn chevron_up(rect: RectI, ink: Ink, down: bool) {
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2;
    let half = (rect.w.min(rect.h) / 5).max(4);
    if down {
        Renderer::draw_thick_line(
            Point::new(cx - half, cy - half / 2),
            Point::new(cx, cy + half / 2),
            3,
            ink,
        );
        Renderer::draw_thick_line(
            Point::new(cx, cy + half / 2),
            Point::new(cx + half, cy - half / 2),
            3,
            ink,
        );
    } else {
        Renderer::draw_thick_line(
            Point::new(cx - half, cy + half / 2),
            Point::new(cx, cy - half / 2),
            3,
            ink,
        );
        Renderer::draw_thick_line(
            Point::new(cx, cy - half / 2),
            Point::new(cx + half, cy + half / 2),
            3,
            ink,
        );
    }
}

/// Solid right chevron centred in `rect`; original for dessen apps (Bento
/// Home row affordance).
pub fn chevron_right(rect: RectI, ink: Ink) {
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2;
    let half = (rect.w.min(rect.h) / 5).max(4);
    Renderer::draw_thick_line(
        Point::new(cx - half / 2, cy - half),
        Point::new(cx + half / 2, cy),
        3,
        ink,
    );
    Renderer::draw_thick_line(
        Point::new(cx + half / 2, cy),
        Point::new(cx - half / 2, cy + half),
        3,
        ink,
    );
}

/// 32x32 firmware settings gear bitmap (CrossPoint `icon_settings_32`,
/// lucide settings) shared by the Firmware and Library apps via
/// [`draw_settings_gear`]. 0 = ink, 1 = paper; 4 bytes per row.
const SETTINGS_ICON: [u8; 128] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xf8, 0x1f, 0xff, 0xff, 0xf0, 0x0f, 0xff,
    0xff, 0xf1, 0x8f, 0xff, 0xff, 0xf3, 0xcf, 0xff, 0xff, 0xe3, 0xc7, 0xff, 0xf0, 0x03, 0xc0, 0x0f,
    0xf0, 0x07, 0xe0, 0x0f, 0xe3, 0x9f, 0xf9, 0xc7, 0xe7, 0xff, 0xff, 0xe7, 0xe7, 0xf8, 0x1f, 0xe7,
    0xe3, 0xf0, 0x0f, 0xc7, 0xf1, 0xe1, 0x87, 0x8f, 0xf8, 0xe3, 0xc7, 0x1f, 0xf8, 0xe7, 0xe7, 0x1f,
    0xf8, 0xe7, 0xe7, 0x1f, 0xf8, 0xe3, 0xc7, 0x1f, 0xf1, 0xe1, 0x87, 0x8f, 0xe3, 0xf0, 0x0f, 0xc7,
    0xe7, 0xf8, 0x1f, 0xe7, 0xe7, 0xff, 0xff, 0xe7, 0xe3, 0x9f, 0xf9, 0xc7, 0xf0, 0x07, 0xe0, 0x0f,
    0xf0, 0x03, 0xc0, 0x1f, 0xff, 0xe3, 0xc7, 0xff, 0xff, 0xf3, 0xcf, 0xff, 0xff, 0xf1, 0x8f, 0xff,
    0xff, 0xf0, 0x0f, 0xff, 0xff, 0xf8, 0x1f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];

/// Draws the native 32x32 settings gear (CrossPoint `icon_settings_32`,
/// lucide settings) at `(x, y)`: `Renderer::draw_image` paints its mask bit-0
/// ink in black only, so a focused tile's white ink is drawn as the same
/// bitmap's ink runs in white 1 px fills. A caller with a 56 px touch row/pill
/// centres it at `(area.x + (area.w - 32) / 2, area.y + (area.h - 32) / 2)`,
/// or uses `draw_builtin(BuiltinGlyph::Settings, area, ink)`.
pub fn draw_settings_gear(x: i32, y: i32, ink: Ink) {
    if ink != Ink::White {
        Renderer::draw_image(Point::new(x, y), &SETTINGS_ICON, Size::new(32, 32));
        return;
    }
    for row in 0..32 {
        let bits = &SETTINGS_ICON[row * 4..row * 4 + 4];
        let is_ink = |col: usize| ((bits[col / 8] >> (7 - (col % 8))) & 1) == 0;
        let mut col = 0usize;
        while col < 32 {
            while col < 32 && !is_ink(col) {
                col += 1;
            }
            let start = col;
            while col < 32 && is_ink(col) {
                col += 1;
            }
            if col > start {
                Renderer::fill_shape(
                    Rect::new(x + start as i32, y + row as i32, (col - start) as i32, 1),
                    Shape::Rect,
                    Ink::White,
                );
            }
        }
    }
}

/// Generic built-in shortcut glyph set. Apps keep their own manifest-bound
/// glyph enum and map it to these shared icons. All are original Bento Home
/// solid-stroke drawings except `Settings`, which is CrossPoint's
/// `icon_settings_32` (lucide settings) gear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinGlyph {
    Settings,
    Transfer,
    Explorer,
    Plugins,
    Library,
    Stats,
    Plugin,
}

pub fn draw_builtin(glyph: BuiltinGlyph, area: RectI, ink: Ink) {
    let cx = area.x + area.w / 2;
    let cy = area.y + area.h / 2;
    let s = area.w.min(area.h).clamp(12, 32);
    let h = s / 2;
    match glyph {
        BuiltinGlyph::Settings => {
            // Canonical CrossPoint firmware settings gear (`icon_settings_32`,
            // lucide settings), copied from the Library plugin; 32x32 at the
            // deck's icon box, inverted by run for a solid-black focused tile.
            draw_settings_gear(cx - 16, cy - 16, ink);
        }
        BuiltinGlyph::Transfer => {
            Renderer::draw_thick_line(
                Point::new(cx - h / 2, cy - h),
                Point::new(cx - h / 2, cy + h),
                2,
                ink,
            );
            Renderer::fill_triangle(
                Point::new(cx - h / 2 - 4, cy - h + 4),
                Point::new(cx - h / 2 + 4, cy - h + 4),
                Point::new(cx - h / 2, cy - h - 2),
                ink,
            );
            Renderer::draw_thick_line(
                Point::new(cx + h / 2, cy - h),
                Point::new(cx + h / 2, cy + h),
                2,
                ink,
            );
            Renderer::fill_triangle(
                Point::new(cx + h / 2 - 4, cy + h - 4),
                Point::new(cx + h / 2 + 4, cy + h - 4),
                Point::new(cx + h / 2, cy + h + 2),
                ink,
            );
        }
        BuiltinGlyph::Explorer => {
            outline_rounded(rect_i(cx - h, cy - h + 3, s, s - 6), 3, 2, ink, bg_for(ink));
            Renderer::draw_thick_line(
                Point::new(cx - h + 2, cy - h + 3),
                Point::new(cx - h + s / 2 - 1, cy - h + 3),
                2,
                ink,
            );
            Renderer::draw_thick_line(
                Point::new(cx - h + s / 2 - 1, cy - h + 3),
                Point::new(cx - h + s / 2 + 2, cy - h + 6),
                2,
                ink,
            );
            Renderer::draw_thick_line(
                Point::new(cx - h + s / 2 + 2, cy - h + 6),
                Point::new(cx + h, cy - h + 6),
                2,
                ink,
            );
        }
        BuiltinGlyph::Plugins => {
            let cell = (s - 4) / 2;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                outline_rounded(
                    rect_i(
                        cx - h + dx * (cell + 2),
                        cy - h + dy * (cell + 2),
                        cell,
                        cell,
                    ),
                    3,
                    2,
                    ink,
                    bg_for(ink),
                );
            }
        }
        BuiltinGlyph::Library => {
            outline_rounded(rect_i(cx - h + 2, cy - h, s - 4, s), 2, 2, ink, bg_for(ink));
            Renderer::draw_thick_line(
                Point::new(cx - h + 2 + s / 4, cy - h),
                Point::new(cx - h + 2 + s / 4, cy + h),
                2,
                ink,
            );
            Renderer::draw_thick_line(
                Point::new(cx - h + 2 + s / 2, cy - h + s / 3),
                Point::new(cx + h - 5, cy - h + s / 3),
                2,
                ink,
            );
        }
        BuiltinGlyph::Stats => {
            let base = cy + h;
            let bar_w = (s / 4).max(4);
            for (i, height) in [s / 2, s * 3 / 4, s].into_iter().enumerate() {
                let x = cx - h + i as i32 * (bar_w + 2);
                Renderer::fill_shape(
                    Rect::new(x, base - height, bar_w, height),
                    Shape::Rounded(1),
                    ink,
                );
            }
        }
        BuiltinGlyph::Plugin => {
            outline_rounded(
                rect_i(cx - h + 2, cy - h + 2, s - 4, s - 4),
                4,
                2,
                ink,
                bg_for(ink),
            );
            Renderer::fill_shape(Rect::new(cx - 3, cy - 3, 6, 6), Shape::Circle, ink);
        }
    }
}

/// Three horizontal sliders with round knobs; original for dessen apps
/// (Bento Home Customize affordance).
pub fn sliders_glyph(area: RectI, ink: Ink) {
    let x0 = area.x + 14;
    let x1 = area.x + area.w - 14;
    let cy = area.y + area.h / 2;
    for (i, offset) in [-10i32, 0, 10].into_iter().enumerate() {
        let y = cy + offset;
        Renderer::draw_thick_line(Point::new(x0, y), Point::new(x1, y), 2, ink);
        let knob_x = if i == 0 {
            x0 + (x1 - x0) / 4
        } else if i == 1 {
            x0 + (x1 - x0) * 3 / 4
        } else {
            x0 + (x1 - x0) / 2
        };
        Renderer::fill_shape(Rect::new(knob_x - 3, y - 3, 6, 6), Shape::Circle, ink);
    }
}

/// Padlock glyph; original for dessen apps (Bento Home entry lock marker).
pub fn lock_glyph(area: RectI, ink: Ink) {
    let cx = area.x + area.w / 2;
    let cy = area.y + area.h / 2;
    Renderer::fill_shape(Rect::new(cx - 6, cy - 1, 12, 9), Shape::Rounded(2), ink);
    Renderer::draw_thick_line(
        Point::new(cx - 4, cy - 1),
        Point::new(cx - 4, cy - 5),
        2,
        ink,
    );
    Renderer::draw_thick_line(
        Point::new(cx + 4, cy - 1),
        Point::new(cx + 4, cy - 5),
        2,
        ink,
    );
    Renderer::draw_thick_line(
        Point::new(cx - 4, cy - 5),
        Point::new(cx + 4, cy - 5),
        2,
        ink,
    );
}

/// Small 1-bit closed-book glyph for shelf rows: 2 px rounded cover outline
/// with a spine line and a short page line, inverting cleanly on black.
/// Original for dessen apps (Bento Home shelf rows).
pub fn draw_book_glyph(area: RectI, ink: Ink) {
    if area.w <= 2 || area.h <= 4 {
        return;
    }
    let body = RectI::new(area.x + 1, area.y, area.w - 2, area.h);
    outline_rounded(body, 3, 2, ink, bg_for(ink));
    Renderer::fill_shape(
        Rect::new(body.x + 5, body.y + 3, 2, (body.h - 6).max(0)),
        Shape::Rounded(1),
        ink,
    );
    let line_w = (body.w - 12).clamp(0, 5);
    if line_w > 0 {
        Renderer::fill_shape(
            Rect::new(body.x + 9, body.y + 6, line_w, 2),
            Shape::Rounded(1),
            ink,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkmark_geometry_scales_and_rejects_tiny_areas() {
        assert_eq!(CHECKMARK_W, 12);
        assert_eq!(CHECKMARK_H, 12);
        assert!(checkmark_strokes(rect_i(0, 0, 0, 12)).is_none());
        assert!(checkmark_strokes(rect_i(0, 0, 12, 5)).is_none());
        let (start, joint, end, stroke) = checkmark_strokes(rect_i(10, 20, 12, 12)).unwrap();
        assert_eq!((start.x, start.y), (12, 26));
        assert_eq!((joint.x, joint.y), (15, 29));
        assert_eq!((end.x, end.y), (20, 23));
        assert_eq!(stroke, 2);
        // Wider than tall: the glyph centres horizontally and caps its stroke.
        let (start, _, _, stroke) = checkmark_strokes(rect_i(0, 0, 30, 20)).unwrap();
        assert_eq!((start.x, start.y), (8, 10));
        assert_eq!(stroke, 3);
    }
}
