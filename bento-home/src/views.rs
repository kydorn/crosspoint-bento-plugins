//! Custom XPUI `Node` views for Bento Home, the Customize sheet and their
//! shared ink/paper drawing helpers. Everything is solid black/white (never
//! grey/dither/scrim), 2 px outlines, rounded cards, 56 px touch targets, with
//! descriptions for the test build.

#[cfg(feature = "inspect")]
use alloc::string::String;

use xpui::{
    Font, Ink, InputMask, Interactions, Key, Node, Point, Rect, Renderer, Seal, Shape, Size,
    Trigger, View,
};

use crate::adapter::{CurrentBook, ShelfRow, Shelves};
use crate::device::Cover;
use crate::entries::{Entry, Glyph};
use crate::layout::{
    self, COVER_FRAME, HERO_COVER_W, HomeLayout, HomeSpec, MODULE_BOOK, MODULE_LIBRARY,
    MODULE_STATS, Metrics, RectI,
};
use crate::stats_view::StatsState;
use crate::text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Customize,
    Hero,
    StatsStrip,
    ShelfTab(u8),
    ShelfRow(usize),
    DeckEntry(usize), // visible index
    Done,
    CustomizeTab(u8),
    ModuleToggle(usize),
    EntryToggle(usize),
    EntryRename(usize),
    EntryUp(usize),
    EntryDown(usize),
    Preview,
    CustomizeBack,
}

#[derive(Clone, Debug)]
pub enum Msg {
    Key(Key),
    CustomizeTap,
    DoneTap,
    ShelfTabTap(u8),
    HeroTap,
    StatsStripTap,
    RowTap(usize),
    DeckTap(usize),
    CustomizeTabTap(u8),
    ModuleToggleTap(usize),
    EntryToggleTap(usize),
    EntryRenameTap(usize),
    EntryMoveTap { index: usize, up: bool },
    PreviewTap,
    PreviewBackTap,
    BackTap,
    LoadCore,
    LoadStats,
    LoadCover,
    PrepareIcons,
    OpenStatsReady,
    Swipe(i32),
}

pub const TABS: [&str; 3] = ["Recently Added", "Recent", "Pinned"];
pub const MODULE_LABELS: [&str; 3] = ["Current book", "Reading stats strip", "Built-in library"];
pub const MODULE_HINTS: [&str; 3] = [
    "Now reading tile and cover",
    "Streak, today and this week",
    "Recently Added, Recent and Pinned",
];

pub fn rect(r: RectI) -> Rect {
    Rect::new(r.x, r.y, r.w.max(0), r.h.max(0))
}

fn rect_i(x: i32, y: i32, w: i32, h: i32) -> RectI {
    RectI::new(x, y, w, h)
}

fn inset_rect(r: RectI, dx: i32, dy: i32) -> RectI {
    RectI::new(
        r.x + dx,
        r.y + dy,
        (r.w - 2 * dx).max(0),
        (r.h - 2 * dy).max(0),
    )
}

fn draw_text(x: i32, y: i32, text: &str, font: Font, max_w: i32, ink: Ink) {
    if text.is_empty() || max_w <= 0 || y < 0 {
        return;
    }
    Renderer::draw_truncated(Point::new(x, y), text, font, max_w, ink);
}

/// Draws text already known to fit its box without a second host measure.
fn draw_text_raw(x: i32, y: i32, text: &str, font: Font, ink: Ink) {
    if text.is_empty() || y < 0 {
        return;
    }
    Renderer::draw_text_ink(Point::new(x, y), text, font.id(), font.style(), ink);
}

fn bg_for(ink: Ink) -> Ink {
    if ink == Ink::Black {
        Ink::White
    } else {
        Ink::Black
    }
}

/// Rounded outline drawn as two solid fills (outer ink ring, inner paper or
/// card fill) instead of row-by-row stroke spans: two host calls instead of
/// dozens on a 2 px rounded outline.
fn outline_rounded(area: RectI, radius: i32, width: i32, outline: Ink, inside: Ink) {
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

fn draw_centered_padded(area: RectI, text: &str, font: Font, ink: Ink, side_pad: i32) {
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

fn draw_centered_x(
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

fn draw_centered(area: RectI, text: &str, font: Font, ink: Ink) {
    draw_centered_padded(area, text, font, ink, 4);
}

/// Chooses the full label when it fits, otherwise a short clear built-in
/// label (and regular weight if the bold one is still too wide). The full
/// label stays in the inspect descriptions and wide host-font goldens.
fn fitted_label(label: &str, bold: Font, room: i32) -> (&str, Font) {
    if bold.text_width(label) <= room {
        return (label, bold);
    }
    if let Some(compact) = text::compact_label(label)
        && bold.text_width(compact) <= room
    {
        return (compact, bold);
    }
    for word in label.split_whitespace() {
        if word.len() < label.len() && bold.text_width(word) <= room {
            return (word, bold);
        }
    }
    // Never fall back to regular/medium weight: draw_truncated keeps the bold
    // face and appends an ellipsis within the available room.
    (label, bold)
}

/// Stats/Preview/Customize leading back arrow: three 3 px strokes, drawn in
/// `ink` (white when inverted on a focused black target).
fn draw_back_arrow(square: RectI, ink: Ink) {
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

/// Compact 24 px pencil/edit glyph centred in a 56x56 Customize action.
fn pencil_glyph(area: RectI, ink: Ink) {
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

/// Draws `left`, a small vector dot, then `right`, truncating cleanly inside
/// `width` without relying on non-ASCII glyphs in the golden fonts.
const META_DOT: &str = " · ";

fn split_meta_right(right: &str) -> (&str, &str) {
    if let Some(at) = right.find(META_DOT) {
        let first = &right[..at];
        let second = &right[at + META_DOT.len()..];
        if !first.is_empty() && !second.is_empty() {
            return (first, second);
        }
    }
    (right, "")
}

fn meta_right_natural(font: Font, right: &str) -> i32 {
    if right.is_empty() {
        return 0;
    }
    let (first, second) = split_meta_right(right);
    if second.is_empty() {
        font.text_width(first).max(0)
    } else {
        font.text_width(first).max(0) + 13 + font.text_width(second).max(0)
    }
}

fn draw_meta_dot(dot_x: i32, y: i32, font: Font, ink: Ink) {
    let dot_side = 5;
    let cy = y + font.line_height() / 2 - dot_side / 2;
    Renderer::fill_shape(Rect::new(dot_x, cy, dot_side, dot_side), Shape::Circle, ink);
}

fn draw_meta_segment(x: i32, y: i32, width: i32, text: &str, font: Font, ink: Ink) {
    if text.is_empty() || width <= 0 {
        return;
    }
    if font.text_width(text) <= width {
        draw_text_raw(x, y, text, font, ink);
    } else {
        draw_text(x, y, text, font, width, ink);
    }
}

/// Draws one right-hand meta segment (`Series` or `Series · Book N`) with a
/// drawn vector dot for any internal separator so golden fonts never render
/// a missing-glyph box; keeps the compact `Book N` suffix when it fits.
fn draw_meta_right(x: i32, y: i32, width: i32, right: &str, font: Font, ink: Ink) {
    let (first, second) = split_meta_right(right);
    if second.is_empty() {
        draw_meta_segment(x, y, width, first, font, ink);
        return;
    }
    let first_w = font.text_width(first).max(0);
    let second_w = font.text_width(second).max(0);
    let full = first_w + 13 + second_w;
    if full <= width {
        draw_text_raw(x, y, first, font, ink);
        draw_meta_dot(x + first_w + 4, y, font, ink);
        draw_text_raw(x + first_w + 13, y, second, font, ink);
    } else if second_w + 13 + 12 <= width {
        let room_first = width - 13 - second_w;
        draw_meta_segment(x, y, room_first, first, font, ink);
        draw_meta_dot(x + room_first + 4, y, font, ink);
        draw_text_raw(x + room_first + 13, y, second, font, ink);
    } else {
        draw_meta_segment(x, y, width, first, font, ink);
    }
}

/// Draws `left`, a small vector dot, then `right`, truncating cleanly inside
/// `width` without relying on non-ASCII glyphs in the golden fonts.
fn draw_meta_line(x: i32, y: i32, width: i32, left: &str, right: &str, font: Font, ink: Ink) {
    if width <= 0 {
        return;
    }
    let right_natural = meta_right_natural(font, right);
    let right_w = right_natural.min(width / 2).max(0);
    let left_room = if right.is_empty() {
        width
    } else {
        (width - right_w - 13).max(0)
    };
    let left_width = font.text_width(left).max(0);
    let left_natural = left_width.min(left_room);
    if left_width <= left_room {
        draw_text_raw(x, y, left, font, ink);
    } else {
        draw_text(x, y, left, font, left_room, ink);
    }
    if right.is_empty() {
        return;
    }
    if left.is_empty() {
        draw_meta_right(x, y, width, right, font, ink);
        return;
    }
    let dot_x = x + left_natural + 4;
    let dot_side = 5;
    if dot_x + dot_side + 4 + 8 > x + width {
        return;
    }
    draw_meta_dot(dot_x, y, font, ink);
    let right_x = dot_x + dot_side + 4;
    let remaining = (x + width - right_x).max(0);
    draw_meta_right(right_x, y, remaining, right, font, ink);
}

/// 20x26 1-bit flame glyph for the unified reading-pulse strip: 0 = ink,
/// 1 = paper, 3 bytes per row (24-bit padded). Flame is slightly taller than
/// the body-font numeral ink so it never looks dwarfed.
const FLAME_W: i32 = 20;
const FLAME_H: i32 = crate::layout::PULSE_FLAME_H;
const FLAME_ICON: [u8; 78] = [
    0xff, 0x9f, 0xff, 0xff, 0x1f, 0xff, 0xff, 0x0f, 0xff, 0xfe, 0x0f, 0xff, 0xfc, 0x07, 0xff, 0xf8,
    0x03, 0xff, 0xf8, 0x01, 0xff, 0xf0, 0x00, 0xff, 0xe0, 0x00, 0xff, 0xe0, 0x00, 0x7f, 0xc0, 0x00,
    0x7f, 0xc0, 0x40, 0x3f, 0xc0, 0x60, 0x3f, 0x80, 0x60, 0x3f, 0x80, 0xe0, 0x1f, 0x80, 0xe0, 0x1f,
    0x80, 0xf0, 0x1f, 0x80, 0xf0, 0x1f, 0x80, 0xf0, 0x3f, 0x80, 0xf0, 0x3f, 0xc0, 0xe0, 0x3f, 0xc0,
    0xe0, 0x3f, 0xc0, 0x60, 0x7f, 0xe0, 0x40, 0xff, 0xf8, 0x01, 0xff, 0xfe, 0x07, 0xff,
];

fn draw_flame(x: i32, y: i32, ink: Ink) {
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

fn centered_room(zone: RectI, max_room: i32) -> RectI {
    let w = max_room.min((zone.w - 4).max(0)).max(0);
    rect_i(zone.x + (zone.w - w) / 2, zone.y, w, zone.h)
}

fn pulse_value_text(text: &str, zone: RectI, y: i32, line_h: i32, ink: Ink, max_room: i32) {
    let body_bold = Font::ui().bold();
    let small_bold = Font::ui_small().bold();
    let room = max_room.min((zone.w - 4).max(0));
    let font = if body_bold.text_width(text) <= room {
        body_bold
    } else {
        small_bold
    };
    let natural = font.text_width(text);
    let w = natural.min(room);
    let x = zone.x + (zone.w - w) / 2;
    let ty = y + (line_h - font.line_height()).max(0) / 2;
    if natural <= room {
        draw_text_raw(x, ty, text, font, ink);
    } else {
        draw_text(x, ty, text, font, w, ink);
    }
}

/// Draws the unified full-width reading-pulse strip: one outlined paper card
/// with three equal zones (STREAK / TODAY / WEEK), inset 2 px ink rules
/// at 1/3 and 2/3, bold numeral + flame in zone 1, formatted durations in
/// zones 2/3, and a right-edge chevron. Focused state inverts to solid black
/// with white ink. Non-ready states show honest vector dashes, never numbers.
fn draw_reading_pulse_strip(area: RectI, state: &StatsState, focused: bool) {
    let ink = if focused { Ink::White } else { Ink::Black };
    if focused {
        Renderer::fill_shape(rect(area), Shape::Rounded(15), Ink::Black);
    } else {
        Renderer::fill_shape(rect(area), Shape::Rounded(15), Ink::White);
        outline_rounded(area, 15, 2, Ink::Black, Ink::White);
    }
    let pulse = layout::pulse_strip_geometry(area);
    for divider in pulse.dividers {
        Renderer::fill_shape(rect(divider), Shape::Rect, ink);
    }
    let body_bold = Font::ui().bold();
    let small_bold = Font::ui_small().bold();
    let value_line_h = body_bold.line_height().max(FLAME_H);
    let caption_h = small_bold.line_height();
    let block_h = value_line_h + caption_h;
    let top_y = area.y + (area.h - block_h).max(0) / 2;
    let caption_y = top_y + value_line_h;

    // Zone 1: numeral + flame, STREAK caption.
    let z0 = pulse.zones[0];
    let room0 = (z0.w - 12).max(0);
    if let StatsState::Ready(summary) = state {
        let mut num = text::Buf::<16>::new();
        num.push_u32(summary.streak);
        let num_str = num.as_str();
        let num_font = if body_bold.text_width(num_str) + 4 + FLAME_W <= room0 {
            body_bold
        } else {
            small_bold
        };
        let num_w = num_font.text_width(num_str);
        let group_w = num_w + 4 + FLAME_W;
        let gx = z0.x + (z0.w - group_w) / 2;
        let ny = top_y + (value_line_h - num_font.line_height()).max(0) / 2;
        draw_text_raw(gx, ny, num_str, num_font, ink);
        let fy = top_y + (value_line_h - FLAME_H).max(0) / 2;
        draw_flame(gx + num_w + 4, fy, ink);
    } else {
        draw_dash(rect_i(z0.x, top_y, z0.w, value_line_h), ink);
    }
    draw_centered(
        rect_i(z0.x, caption_y, z0.w, caption_h),
        "STREAK",
        small_bold,
        ink,
    );

    // Zone 2: today duration, TODAY caption.
    let z1 = pulse.zones[1];
    let room1 = (z1.w - 12).max(0);
    if let StatsState::Ready(summary) = state {
        let mut val = text::Buf::<32>::new();
        val.duration_minutes(summary.minutes_today);
        pulse_value_text(val.as_str(), z1, top_y, value_line_h, ink, room1);
    } else {
        draw_dash(rect_i(z1.x, top_y, z1.w, value_line_h), ink);
    }
    draw_centered(
        rect_i(z1.x, caption_y, z1.w, caption_h),
        "TODAY",
        small_bold,
        ink,
    );

    // Zone 3: this-week total, WEEK caption, chevron reserve on the right.
    let z2 = pulse.zones[2];
    let room2 = (z2.w - 20).max(0);
    if let StatsState::Ready(summary) = state {
        let mut val = text::Buf::<32>::new();
        val.duration_minutes(summary.week_minutes);
        pulse_value_text(val.as_str(), z2, top_y, value_line_h, ink, room2);
    } else {
        draw_dash(rect_i(z2.x, top_y, z2.w, value_line_h), ink);
    }
    let cap2 = centered_room(rect_i(z2.x, caption_y, z2.w, caption_h), room2);
    draw_centered(cap2, "WEEK", small_bold, ink);
    let chevron = rect_i(area.right() - 14, area.y + (area.h - 16).max(0) / 2, 10, 16);
    chevron_right(chevron, ink);
}

fn pulse_description(state: &StatsState, out: &mut text::Buf<256>) {
    out.clear();
    match state {
        StatsState::Ready(summary) => {
            out.push_str("Streak ");
            out.push_u32(summary.streak);
            out.push_str(", today ");
            out.push_duration_minutes(summary.minutes_today);
            out.push_str(", this week ");
            out.push_duration_minutes(summary.week_minutes);
            out.push_str(". Open Reading Stats.");
        }
        StatsState::Empty => {
            out.push_str("No sessions yet. Read a book to begin. Open Reading Stats.");
        }
        StatsState::Unavailable => {
            out.push_str("Stats unavailable. Could not read stats. Open Reading Stats.");
        }
        StatsState::Loading => {
            out.push_str("Loading stats. Open Reading Stats.");
        }
    }
}

fn draw_dash(area: RectI, ink: Ink) {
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

fn progress_bar(area: RectI, percent: i32, ink: Ink) {
    if area.w <= 0 || area.h <= 0 {
        return;
    }
    outline_rounded(area, 4, 2, ink, bg_for(ink));
    let filled = text::progress_fill(percent, (area.w - 4).max(0));
    if filled > 0 {
        Renderer::fill_shape(
            Rect::new(area.x + 2, area.y + 2, filled, (area.h - 4).max(2)),
            Shape::Rounded(2),
            ink,
        );
    }
}

fn chevron_up(rect: RectI, ink: Ink, down: bool) {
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

fn chevron_right(rect: RectI, ink: Ink) {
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
/// lucide settings; same constant as `library/src/views.rs`).
/// 0 = ink, 1 = paper; 4 bytes per row.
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

/// Draws the native settings gear at `(x, y)`: `Renderer::draw_image` paints
/// its mask bit-0 ink in black only, so a focused tile's white ink is drawn as
/// the same bitmap's ink runs in white 1 px fills.
fn draw_settings_gear(x: i32, y: i32, ink: Ink) {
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

pub fn draw_glyph(glyph: Glyph, area: RectI, ink: Ink) {
    let cx = area.x + area.w / 2;
    let cy = area.y + area.h / 2;
    let s = area.w.min(area.h).clamp(12, 32);
    let h = s / 2;
    match glyph {
        Glyph::Settings => {
            // Canonical CrossPoint firmware settings gear (`icon_settings_32`,
            // lucide settings), copied from the Library plugin; 32x32 at the
            // deck's icon box, inverted by run for a solid-black focused tile.
            draw_settings_gear(cx - 16, cy - 16, ink);
        }
        Glyph::Transfer => {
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
        Glyph::Explorer => {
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
        Glyph::Plugins => {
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
        Glyph::Library => {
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
        Glyph::Stats => {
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
        Glyph::Plugin => {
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

fn sliders_glyph(area: RectI, ink: Ink) {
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

fn lock_glyph(area: RectI, ink: Ink) {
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

fn check_mark(box_rect: RectI, ink: Ink) {
    let a = Point::new(box_rect.x + box_rect.w / 4, box_rect.y + box_rect.h / 2);
    let b = Point::new(
        box_rect.x + box_rect.w / 2 - 1,
        box_rect.y + box_rect.h * 3 / 4,
    );
    let c = Point::new(box_rect.x + box_rect.w * 3 / 4, box_rect.y + box_rect.h / 4);
    Renderer::draw_thick_line(a, b, 2, ink);
    Renderer::draw_thick_line(b, c, 2, ink);
}

fn checkbox_box(box_rect: RectI, checked: bool, on_black: bool, disabled: bool) {
    if disabled {
        dashed_rounded(box_rect, 6, if on_black { Ink::White } else { Ink::Black });
        return;
    }
    if on_black {
        if checked {
            Renderer::fill_shape(rect(box_rect), Shape::Rounded(6), Ink::White);
            check_mark(box_rect, Ink::Black);
        } else {
            outline_rounded(box_rect, 6, 2, Ink::White, Ink::Black);
        }
    } else if checked {
        Renderer::fill_shape(rect(box_rect), Shape::Rounded(6), Ink::Black);
        check_mark(box_rect, Ink::White);
    } else {
        outline_rounded(box_rect, 6, 2, Ink::Black, Ink::White);
    }
}

/// Dashed rounded outline built from dashes on the straight edges and short
/// arc segments at the corners; never grey or dithered.
fn dashed_rounded(area: RectI, radius: i32, ink: Ink) {
    if area.w <= 2 || area.h <= 2 {
        return;
    }
    let r = radius.min(area.w / 2).min(area.h / 2).max(1);
    let dash = 7i32;
    let gap = 5i32;
    let mut points = [(0i32, 0i32); 24];
    let mut count = 0usize;
    let mut push = |x: i32, y: i32| {
        assert!(count < points.len(), "dashed outline point buffer overflow");
        points[count] = (x, y);
        count += 1;
    };
    let x0 = area.x;
    let y0 = area.y;
    let x1 = area.right();
    let y1 = area.bottom();
    // Clockwise from the top-left arc's top point, with quarter-circle
    // offsets: (0.38, 0.92, 0.71, 0.38, 0) approximate a smooth corner.
    push(x0 + r, y0);
    push(x1 - r, y0);
    for &(dx, dy) in &[
        (r * 38 / 100, -(r * 92 / 100)),
        (r * 71 / 100, -(r * 71 / 100)),
        (r * 92 / 100, -(r * 38 / 100)),
        (r, 0),
    ] {
        push(x1 - r + dx, y0 + r + dy);
    }
    push(x1, y1 - r);
    for &(dx, dy) in &[
        (r * 92 / 100, r * 38 / 100),
        (r * 71 / 100, r * 71 / 100),
        (r * 38 / 100, r * 92 / 100),
        (0, r),
    ] {
        push(x1 - r + dx, y1 - r + dy);
    }
    push(x0 + r, y1);
    for &(dx, dy) in &[
        (-(r * 38 / 100), r * 92 / 100),
        (-(r * 71 / 100), r * 71 / 100),
        (-(r * 92 / 100), r * 38 / 100),
        (-r, 0),
    ] {
        push(x0 + r + dx, y1 - r + dy);
    }
    push(x0, y0 + r);
    for &(dx, dy) in &[
        (-(r * 92 / 100), -(r * 38 / 100)),
        (-(r * 71 / 100), -(r * 71 / 100)),
        (-(r * 38 / 100), -(r * 92 / 100)),
        (0, -r),
    ] {
        push(x0 + r + dx, y0 + r + dy);
    }
    debug_assert!(count <= points.len());
    for i in 1..count {
        let (ax, ay) = points[i - 1];
        let (bx, by) = points[i];
        let dx = bx - ax;
        let dy = by - ay;
        let len = dx.abs().max(dy.abs()).max(1);
        let mut t = 0i32;
        while t < len {
            let end = (t + dash).min(len);
            let sx = ax + dx * t / len;
            let sy = ay + dy * t / len;
            let ex = ax + dx * end / len;
            let ey = ay + dy * end / len;
            Renderer::draw_thick_line(Point::new(sx, sy), Point::new(ex, ey), 2, ink);
            t += dash + gap;
        }
    }
}

/// Draws a cover inside the 2:3 white frame: 2 px white border around the
/// 88x132/64x96 slot, the bitmap centred and clipped to the slot (wider 3:4
/// covers crop at the sides). A static placeholder book glyph shows until the
/// cover arrives or when it is absent/failed.
fn draw_cover_slot(inner: RectI, cover: Option<&Cover>, _tried: bool, on_dark: bool) {
    let outer = RectI::new(
        inner.x - COVER_FRAME,
        inner.y - COVER_FRAME,
        inner.w + 2 * COVER_FRAME,
        inner.h + 2 * COVER_FRAME,
    );
    if on_dark {
        Renderer::fill_shape(rect(outer), Shape::Rounded(3), Ink::White);
    } else {
        outline_rounded(outer, 3, 2, Ink::Black, Ink::White);
    }
    #[cfg(feature = "inspect")]
    {
        let state = match (cover, _tried) {
            (Some(_), _) => "ready",
            (None, true) => "placeholder",
            (None, false) => "loading",
        };
        xpui::describe!("image", rect(inner), "Cover", "state" => state);
    }
    if let Some(cover) = cover {
        let target = layout::cover_draw_rect(inner, cover.width, cover.height);
        Renderer::clip(rect(inner));
        Renderer::draw_image(
            Point::new(target.x, target.y),
            &cover.data,
            Size::new(cover.width, cover.height),
        );
        Renderer::clear_clip();
    } else {
        Renderer::fill_shape(rect(inner), Shape::Rect, Ink::White);
        // Honest static placeholder: a small open-book outline, no fake art.
        let cx = inner.x + inner.w / 2;
        let cy = inner.y + inner.h / 2;
        let w = (inner.w / 2).max(24);
        let h = (inner.h / 4).max(24);
        outline_rounded(
            rect_i(cx - w / 2, cy - h / 2, w, h),
            3,
            2,
            Ink::Black,
            Ink::White,
        );
        Renderer::draw_thick_line(
            Point::new(cx, cy - h / 2),
            Point::new(cx, cy + h / 2),
            2,
            Ink::Black,
        );
        Renderer::draw_thick_line(
            Point::new(cx - w / 4, cy - h / 4),
            Point::new(cx - w / 4, cy + h / 4),
            2,
            Ink::Black,
        );
        Renderer::draw_thick_line(
            Point::new(cx + w / 4, cy - h / 4),
            Point::new(cx + w / 4, cy + h / 4),
            2,
            Ink::Black,
        );
    }
}

/// Small 1-bit closed-book glyph for shelf rows: 2 px rounded cover outline
/// with a spine line and a short page line, inverting cleanly on black.
fn draw_book_glyph(area: RectI, ink: Ink) {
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

#[derive(Clone)]
pub struct HomeView<'a> {
    pub metrics: Metrics,
    pub modules: u8,
    pub status: &'a text::Status,
    pub greeting: &'a str,
    pub date: &'a str,
    pub current: Option<&'a CurrentBook>,
    pub cover_home: Option<&'a Cover>,
    pub cover_home_tried: bool,
    pub stats: &'a StatsState,
    pub shelves: &'a Shelves,
    pub shelf_tab: u8,
    pub entries: &'a [Entry],
    pub visible: &'a [usize],
    pub focus: Option<Focus>,
    pub notice: Option<&'a str>,
    pub omitted: bool,
    pub measured: Size,
}

impl<'a> HomeView<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        metrics: Metrics,
        modules: u8,
        status: &'a text::Status,
        greeting: &'a str,
        date: &'a str,
        current: Option<&'a CurrentBook>,
        cover_home: Option<&'a Cover>,
        cover_home_tried: bool,
        stats: &'a StatsState,
        shelves: &'a Shelves,
        shelf_tab: u8,
        entries: &'a [Entry],
        visible: &'a [usize],
        focus: Option<Focus>,
        notice: Option<&'a str>,
        omitted: bool,
    ) -> HomeView<'a> {
        HomeView {
            metrics,
            modules,
            status,
            greeting,
            date,
            current,
            cover_home,
            cover_home_tried,
            stats,
            shelves,
            shelf_tab,
            entries,
            visible,
            focus,
            notice,
            omitted,
            measured: Size::ZERO,
        }
    }

    fn layout(&self, origin: Point) -> HomeLayout {
        let width = self.measured.width.max(0);
        let height = self.measured.height.max(0);
        let metrics = Metrics::new(width, height, self.metrics.body_lh, self.metrics.small_lh)
            .with_inset_top(self.metrics.inset_top);
        let spec = HomeSpec {
            metrics,
            modules: self.modules,
            has_book: self.current.is_some(),
            degraded: !self.shelves.library_ready,
            shelf_rows: layout::shelf_reserved_rows(
                self.shelves.added.len(),
                self.shelves.recent.len(),
                self.shelves.pinned.len(),
            ),
            entry_rows: layout::shortcut_row_count(self.visible.len()) as u8,
        };
        let mut l = layout_home_offset(&spec, origin);
        if l.total_h > height && l.total_h > 0 {
            // Keep the layout within the measured viewport on extreme metrics.
            l.fits = false;
        }
        l
    }

    fn active_rows(&self) -> &[ShelfRow] {
        match self.shelf_tab {
            0 => &self.shelves.added,
            1 => &self.shelves.recent,
            _ => &self.shelves.pinned,
        }
    }

    fn active_box(&self, layout: &HomeLayout) -> (layout::ShelfBoxGeometry, usize) {
        let count = self
            .active_rows()
            .len()
            .min(layout.shelf_rows as usize)
            .min(3);
        let geom = layout::shelf_box_geometry(layout.list, count, layout.shelf_row_h);
        (geom, count)
    }
}

/// `layout_home` shifted by the view's origin (root origin is 0,0; kept
/// general for embedded use).
fn layout_home_offset(spec: &HomeSpec, origin: Point) -> HomeLayout {
    let mut l = layout::layout_home(spec);
    if origin.x == 0 && origin.y == 0 {
        return l;
    }
    let shift = |r: &mut RectI| {
        r.x += origin.x;
        r.y += origin.y;
    };
    shift(&mut l.status);
    shift(&mut l.header);
    shift(&mut l.hero);
    shift(&mut l.stats);
    shift(&mut l.library);
    shift(&mut l.entries);
    shift(&mut l.hero_cover);
    shift(&mut l.tabs);
    shift(&mut l.list);
    shift(&mut l.deck);
    l
}

impl Node<Msg> for HomeView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        let body = Font::ui();
        let body_bold = body.bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        let full = rect_i(
            origin.x,
            origin.y,
            self.measured.width,
            self.measured.height,
        );
        Renderer::fill_shape(rect(full), Shape::Rect, Ink::White);

        // Status line: time top-left, battery percent + glyph top-right.
        crate::status_bar::draw_status_bar(layout.status, self.status);

        // Header: greeting, date eyebrow, sliders Customize.
        let head = layout.header;
        let customize_rect = rect_i(head.right() - 56, head.y + (head.h - 56) / 2, 56, 56);
        let customize_focused = self.focus == Some(Focus::Customize);
        if customize_focused {
            Renderer::fill_shape(rect(customize_rect), Shape::Rounded(16), Ink::Black);
        } else {
            outline_rounded(customize_rect, 16, 2, Ink::Black, Ink::White);
        }
        sliders_glyph(
            customize_rect,
            if customize_focused {
                Ink::White
            } else {
                Ink::Black
            },
        );
        xpui::describe!(
            "button",
            rect(customize_rect),
            "Customize",
            "style" => "icon",
            "focus" => if customize_focused { "yes" } else { "no" }
        );
        let text_w = (head.w - 56 - 8).max(0);
        let head_text_h = body.line_height() + 2 + small.line_height();
        let head_y = head.y + (head.h - head_text_h).max(0) / 2;
        draw_text(head.x, head_y, self.greeting, body_bold, text_w, Ink::Black);
        if !self.date.is_empty() {
            draw_text(
                head.x,
                head_y + body.line_height() + 2,
                self.date,
                small,
                text_w,
                Ink::Black,
            );
        }
        let notice = self.notice.or(if self.omitted {
            Some("Some shortcuts omitted")
        } else {
            None
        });
        if let Some(notice) = notice {
            let notice_font = if self.notice.is_some() {
                small.bold()
            } else {
                small
            };
            let date_w = if self.date.is_empty() {
                0
            } else {
                small.text_width(self.date) + 8
            };
            let room = (text_w - date_w).max(0);
            let natural = notice_font.text_width(notice);
            let nw = natural.min(room);
            if room > 0 && nw > 0 {
                let nx = head.x + text_w - nw;
                let ny = head_y + body.line_height() + 2;
                if natural <= room {
                    draw_text_raw(nx, ny, notice, notice_font, Ink::Black);
                } else {
                    draw_text(nx, ny, notice, notice_font, nw, Ink::Black);
                }
            }
        }

        // Current book hero.
        if self.modules & MODULE_BOOK != 0 && !layout.hero.empty() {
            let hero = layout.hero;
            if let Some(book) = self.current {
                Renderer::fill_shape(rect(hero), Shape::Rounded(16), Ink::Black);
                if self.focus == Some(Focus::Hero) {
                    outline_rounded(inset_rect(hero, 3, 3), 13, 2, Ink::White, Ink::Black);
                }
                draw_cover_slot(
                    layout.hero_cover,
                    self.cover_home,
                    self.cover_home_tried,
                    true,
                );
                let text_x = layout.hero_cover.x + HERO_COVER_W + COVER_FRAME + 12;
                let text_w = (hero.right() - text_x - layout.hero_pad).max(0);
                let top_y = hero.y + layout.hero_pad;
                draw_text(text_x, top_y, "Now reading", small_bold, text_w, Ink::White);
                let mut pct_buf = text::Buf::<24>::new();
                pct_buf.progress(book.percent);
                let pct = pct_buf.as_str();
                let pct_w = body_bold.text_width(pct).min(text_w);
                let pct_area = rect_i(
                    hero.right() - layout.hero_pad - pct_w,
                    top_y,
                    pct_w,
                    body_bold.line_height(),
                );
                if book.percent < 0 {
                    draw_dash(pct_area, Ink::White);
                } else {
                    draw_text(pct_area.x, top_y, pct, body_bold, pct_w, Ink::White);
                }
                let title_y = top_y + small.line_height() + 2;
                let hero_title_w = (text_w - pct_w - 8).max(0);
                draw_text(
                    text_x,
                    title_y,
                    &book.title,
                    body_bold,
                    hero_title_w,
                    Ink::White,
                );
                let meta_y = title_y + body.line_height() + 2;
                let has_meta = !book.author.is_empty() || !book.series.is_empty();
                if has_meta {
                    draw_meta_line(
                        text_x,
                        meta_y,
                        text_w,
                        &book.author,
                        &book.series,
                        small,
                        Ink::White,
                    );
                }
                let bar = rect_i(text_x, hero.bottom() - layout.hero_pad - 8, text_w, 8);
                progress_bar(bar, book.percent, Ink::White);
                xpui::describe!(
                    "progress",
                    rect(bar),
                    "Reading progress",
                    "value" => pct
                );
                xpui::describe!(
                    "row",
                    rect(hero),
                    "Current book",
                    "title" => book.title.as_str(),
                    "series" => book.series.as_str(),
                    "selected" => if self.focus == Some(Focus::Hero) { "yes" } else { "no" }
                );
            } else {
                outline_rounded(hero, 16, 2, Ink::Black, Ink::White);
                let block_h = body.line_height() + 2 + small.line_height();
                let y = hero.y + (hero.h - block_h).max(0) / 2;
                draw_centered(
                    rect_i(hero.x, y, hero.w, body.line_height()),
                    "No current book yet",
                    body_bold,
                    Ink::Black,
                );
                draw_centered(
                    rect_i(
                        hero.x,
                        y + body.line_height() + 2,
                        hero.w,
                        small.line_height(),
                    ),
                    "Open a book to see it here",
                    small,
                    Ink::Black,
                );
            }
        }

        // Unified reading-pulse strip: one interactive card with three zones.
        if self.modules & MODULE_STATS != 0 && !layout.stats.empty() {
            let strip = layout.stats;
            let focused = self.focus == Some(Focus::StatsStrip);
            draw_reading_pulse_strip(strip, self.stats, focused);
            let mut desc = text::Buf::<256>::new();
            pulse_description(self.stats, &mut desc);
            xpui::describe!(
                "button",
                rect(strip),
                "Reading pulse",
                "style" => "strip",
                "description" => desc.as_str(),
                "opens" => "Reading Stats",
                "focus" => if focused { "yes" } else { "no" }
            );
        }

        // Segmented built-in library tabs: one outlined outer pill containing
        // three equal segments; only the active tab is a solid-black pill.
        if self.modules & MODULE_LIBRARY != 0 && !layout.library.empty() {
            let tabs = layout::shelf_tabs_geometry_with_inset(layout.tabs, layout.tabs_top_inset);
            // Radius 18/14 keeps the pill look while staying just below the
            // capsule heuristic (the real 56 px hit rects are declared below).
            outline_rounded(tabs.outer, 18, 2, Ink::Black, Ink::White);
            let tab_font = small.bold();
            for (i, seg) in tabs.segments.iter().enumerate() {
                let active = self.shelf_tab == i as u8;
                let focused = self.focus == Some(Focus::ShelfTab(i as u8));
                let (label, label_font) = fitted_label(TABS[i], tab_font, (seg.w - 8).max(0));
                if active {
                    Renderer::fill_shape(rect(*seg), Shape::Rounded(14), Ink::Black);
                    if focused {
                        outline_rounded(inset_rect(*seg, 3, 3), 11, 2, Ink::White, Ink::Black);
                    }
                    draw_centered(*seg, label, label_font, Ink::White);
                } else {
                    if focused {
                        outline_rounded(inset_rect(*seg, 2, 2), 12, 2, Ink::Black, Ink::White);
                    }
                    draw_centered(*seg, label, label_font, Ink::Black);
                }
            }
            xpui::describe!(
                "tabs",
                rect(layout.tabs),
                TABS[self.shelf_tab as usize % 3],
                "focus" => match self.focus {
                    Some(Focus::ShelfTab(i)) => match i {
                        0 => "added",
                        1 => "recent",
                        _ => "pinned",
                    },
                    _ => "none",
                }
            );

            let note_y = layout.tabs.bottom() + layout::SHELF_TAB_LIST_GAP;
            if !self.shelves.library_ready {
                draw_text(
                    layout.library.x + 4,
                    note_y,
                    "Library data unavailable",
                    small,
                    layout.library.w - 8,
                    Ink::Black,
                );
            }
            let rows = self.active_rows();
            let count = rows.len().min(layout.shelf_rows as usize).min(3);
            if count == 0 {
                let message = match self.shelf_tab {
                    0 => {
                        if !self.shelves.library_ready {
                            "Recently Added unavailable"
                        } else {
                            "No recently added books"
                        }
                    }
                    1 => "No recent books",
                    _ => {
                        if !self.shelves.library_ready {
                            "Pinned unavailable"
                        } else {
                            "No pinned books"
                        }
                    }
                };
                let msg_rect = rect_i(
                    layout.list.x,
                    layout.list.y,
                    layout.list.w,
                    layout::shelf_empty_height(self.metrics.small_lh),
                );
                draw_centered(msg_rect, message, small_bold, Ink::Black);
            } else {
                let geom = layout::shelf_box_geometry(layout.list, count, layout.shelf_row_h);
                let box_rect = geom.box_rect;
                let inner_box =
                    inset_rect(box_rect, layout::SHELF_BOX_BORDER, layout::SHELF_BOX_BORDER);
                let inner_radius = (layout::SHELF_BOX_RADIUS - layout::SHELF_BOX_BORDER).max(0);
                for (idx, row) in rows.iter().enumerate().take(count) {
                    let row_rect = geom.rows[idx];
                    let selected = self.focus == Some(Focus::ShelfRow(idx));
                    let ink = if selected { Ink::White } else { Ink::Black };
                    if selected {
                        // Selected row fills the inner box clipped to its row
                        // band: outer corners follow the box radius, divider
                        // edges stay square. No grey/dither.
                        Renderer::clip(rect(row_rect));
                        Renderer::fill_shape(
                            rect(inner_box),
                            Shape::Rounded(inner_radius),
                            Ink::Black,
                        );
                        Renderer::clear_clip();
                        xpui::describe!("selected", rect(row_rect), "");
                    }
                    let glyph_area = rect_i(
                        row_rect.x + layout::SHELF_ROW_PAD,
                        row_rect.y + (row_rect.h - layout::SHELF_GLYPH_H).max(0) / 2,
                        layout::SHELF_GLYPH_W,
                        layout::SHELF_GLYPH_H,
                    );
                    draw_book_glyph(glyph_area, ink);
                    xpui::describe!("image", rect(glyph_area), "Book", "state" => "glyph");
                    let progress_font = body_bold;
                    let has_progress = !row.badge.is_empty();
                    let progress_natural = if has_progress {
                        progress_font.text_width(&row.badge)
                    } else {
                        0
                    };
                    let progress_w = progress_natural.min((row_rect.w / 3).max(0));
                    let (text_x, title_w, subtitle_w, progress_x) =
                        layout::shelf_text_metrics(row_rect, progress_w);
                    let has_subtitle = !row.author.is_empty() || !row.series.is_empty();
                    let block_h =
                        body.line_height() + if has_subtitle { small.line_height() } else { 0 };
                    let y_title = row_rect.y + (row_rect.h - block_h).max(0) / 2;
                    draw_text(text_x, y_title, &row.title, body_bold, title_w, ink);
                    if has_subtitle {
                        let subtitle_y = y_title + body.line_height();
                        if row.series.is_empty() {
                            draw_text(text_x, subtitle_y, &row.author, small, subtitle_w, ink);
                        } else if row.author.is_empty() {
                            draw_text(text_x, subtitle_y, &row.series, small, subtitle_w, ink);
                        } else {
                            draw_meta_line(
                                text_x,
                                subtitle_y,
                                subtitle_w,
                                &row.author,
                                &row.series,
                                small,
                                ink,
                            );
                        }
                    }
                    if has_progress && progress_w > 0 {
                        // Plain right-floating progress on the title line, no
                        // border/pill/padding/background.
                        if progress_natural <= progress_w {
                            draw_text_raw(progress_x, y_title, &row.badge, progress_font, ink);
                        } else {
                            draw_text(
                                progress_x,
                                y_title,
                                &row.badge,
                                progress_font,
                                progress_w,
                                ink,
                            );
                        }
                    }
                    #[cfg(feature = "inspect")]
                    {
                        let mut subtitle = String::new();
                        subtitle.push_str(&row.author);
                        if !row.series.is_empty() {
                            if !subtitle.is_empty() {
                                subtitle.push_str(" · ");
                            }
                            subtitle.push_str(&row.series);
                        }
                        xpui::describe!(
                            "row",
                            rect(row_rect),
                            row.title.as_str(),
                            "subtitle" => subtitle.as_str(),
                            "badge" => row.badge.as_str(),
                            "selected" => if selected { "yes" } else { "no" },
                            "group" => "no"
                        );
                    }
                }
                for divider in geom.dividers.iter().take(count.saturating_sub(1)) {
                    Renderer::fill_shape(rect(*divider), Shape::Rect, Ink::Black);
                }
                Renderer::stroke_shape(
                    rect(box_rect),
                    Shape::Rounded(layout::SHELF_BOX_RADIUS),
                    layout::SHELF_BOX_BORDER,
                    Ink::Black,
                );
            }
        }

        // Shortcuts: a balanced one/two-row tiled grid (max 8 visible, no paging);
        // no visible heading — the grid is self-explanatory, accessible list role only.
        if !layout.entries.empty() {
            xpui::describe!("list", rect(layout.entries), "Shortcuts");
            let (rects, count) =
                layout::shortcut_tiles(layout.deck, layout.deck_tile_h, self.visible.len());
            for (visible_index, tile) in rects.iter().enumerate().take(count) {
                let Some(&entry_index) = self.visible.get(visible_index) else {
                    continue;
                };
                let Some(entry) = self.entries.get(entry_index) else {
                    continue;
                };
                let tile = *tile;
                let focused = self.focus == Some(Focus::DeckEntry(visible_index));
                let ink = if focused { Ink::White } else { Ink::Black };
                if focused {
                    Renderer::fill_shape(rect(tile), Shape::Rounded(16), Ink::Black);
                } else {
                    outline_rounded(tile, 16, 2, Ink::Black, Ink::White);
                }
                let icon_box = rect_i(tile.x + (tile.w - 32) / 2, tile.y + 5, 32, 32);

                if let Some(image) = entry.icon.image.as_ref() {
                    if focused {
                        Renderer::fill_shape(
                            rect(inset_rect(icon_box, -2, -2)),
                            Shape::Rounded(6),
                            Ink::White,
                        );
                    }
                    let x = icon_box.x + (icon_box.w - image.width) / 2;
                    let y = icon_box.y + (icon_box.h - image.height) / 2;
                    Renderer::clip(rect(icon_box));
                    Renderer::draw_image(
                        Point::new(x, y),
                        &image.data,
                        Size::new(image.width, image.height),
                    );
                    Renderer::clear_clip();
                } else {
                    draw_glyph(entry.glyph, icon_box, ink);
                }
                #[cfg(feature = "inspect")]
                xpui::describe!(
                    "icon",
                    rect(icon_box),
                    entry.label.as_str(),
                    "state" => if entry.icon.image.is_some() { "image" } else { "glyph" }
                );
                let label_y = tile.y + 5 + 32 + 2;
                let label_room = (tile.w - 6).max(0);
                let (label, label_font) = fitted_label(&entry.label, small_bold, label_room);
                draw_centered_x(tile.x, tile.w, label_y, label, label_font, label_room, ink);
                let catalog = matches!(
                    entry.target,
                    crate::entries::Target::NativePluginsCatalog(_)
                );
                if catalog {
                    xpui::describe!(
                        "button",
                        rect(tile),
                        entry.label.as_str(),
                        "style" => "tile",
                        "focus" => if focused { "yes" } else { "no" },
                        "opens" => "Plugins picker"
                    );
                } else {
                    xpui::describe!(
                        "button",
                        rect(tile),
                        entry.label.as_str(),
                        "style" => "tile",
                        "focus" => if focused { "yes" } else { "no" }
                    );
                }
            }
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let layout = self.layout(origin);
        let head = layout.header;
        if !head.empty() {
            let customize_rect = rect_i(head.right() - 56, head.y + (head.h - 56) / 2, 56, 56);
            out.declare(
                rect(customize_rect),
                InputMask::TAP,
                Trigger::Message(Msg::CustomizeTap),
            );
        }
        if self.modules & MODULE_BOOK != 0 && self.current.is_some() && !layout.hero.empty() {
            out.declare(
                rect(layout.hero),
                InputMask::TAP,
                Trigger::Message(Msg::HeroTap),
            );
        }
        if self.modules & MODULE_STATS != 0 && !layout.stats.empty() {
            out.declare(
                rect(layout.stats),
                InputMask::TAP,
                Trigger::Message(Msg::StatsStripTap),
            );
        }
        if self.modules & MODULE_LIBRARY != 0 && !layout.library.empty() {
            let tabs = layout::shelf_tabs_geometry_with_inset(layout.tabs, layout.tabs_top_inset);
            for (i, hit) in tabs.hits.iter().enumerate() {
                out.declare(
                    rect(*hit),
                    InputMask::TAP,
                    Trigger::Message(Msg::ShelfTabTap(i as u8)),
                );
            }
            let (geom, count) = self.active_box(&layout);
            for (i, hit) in geom.hits.iter().enumerate().take(count) {
                out.declare(rect(*hit), InputMask::TAP, Trigger::Message(Msg::RowTap(i)));
            }
        }
        if !layout.entries.empty() {
            let (rects, count) =
                layout::shortcut_tiles(layout.deck, layout.deck_tile_h, self.visible.len());
            for (visible_index, tile) in rects.iter().enumerate().take(count) {
                out.declare(
                    rect(*tile),
                    InputMask::TAP,
                    Trigger::Message(Msg::DeckTap(visible_index)),
                );
            }
        }
    }
}

impl<'a> View<Msg> for HomeView<'a> {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

// -------------------------------------------------------------------------
// Customize sheet
// -------------------------------------------------------------------------

pub struct CustomizeView<'a> {
    pub metrics: Metrics,
    pub status: &'a text::Status,
    pub save_notice: bool,
    pub tab: u8,
    pub modules: u8,
    pub entries: &'a [Entry],
    pub visible_count: usize,
    pub focus: Option<Focus>,
    pub scroll: i32,
    pub measured: Size,
}

struct CustomizeLayout {
    full: RectI,
    status: RectI,
    back: RectI,
    title: RectI,
    done: RectI,
    tabs: RectI,
    tab_rects: [RectI; 2],
    tab_pill: RectI,
    tab_segments: [RectI; 2],
    head: RectI,
    rows: [RectI; 4],
    preview_button: RectI,
    list: RectI,
    row_h: i32,
    row_gap: i32,
    max_scroll: i32,
}

impl<'a> CustomizeView<'a> {
    fn layout(&self, origin: Point) -> CustomizeLayout {
        let width = self.measured.width.max(0);
        let height = self.measured.height.max(0);
        let m = Metrics::new(width, height, self.metrics.body_lh, self.metrics.small_lh)
            .with_inset_top(self.metrics.inset_top);
        let ox = origin.x;
        let oy = origin.y;
        let full = rect_i(ox, oy, width, height);
        let top = 8;
        let bottom = 12;
        let mut status = layout::status_rect(width, m.inset_top);
        status.x += ox;
        status.y += oy;
        let header_y = oy + top + m.small_lh + 4;
        let header_h = 56.max(m.body_lh + 2 + m.small_lh);
        let header = rect_i(m.content_x + ox, header_y, m.content_w, header_h);
        let back = rect_i(header.x, header.y + (header.h - 56) / 2, 56, 56);
        let done_w = 96.min(header.w / 3).max(72);
        let done = rect_i(
            header.right() - done_w,
            header.y + (header.h - 56) / 2,
            done_w,
            56,
        );
        let title_x = back.right() + 8;
        let title = rect_i(title_x, header.y, (done.x - 8 - title_x).max(0), header.h);
        let tabs_y = header.bottom() + 8;
        let tabs = rect_i(m.content_x + ox, tabs_y, m.content_w, layout::SHELF_TABS_H);
        let tab_geo = layout::customize_tabs_geometry(tabs);
        let body_y = tabs.bottom() + 8;
        let head = rect_i(m.content_x + ox, body_y, m.content_w, m.small_lh);
        let row_h = layout::entry_row_h(m.body_lh, m.small_lh);
        let row_gap = 6;
        let mut rows = [RectI::default(); 4];
        for (i, r) in rows.iter_mut().enumerate() {
            *r = rect_i(
                m.content_x + ox,
                head.bottom() + 6 + i as i32 * (row_h + row_gap),
                m.content_w,
                row_h,
            );
        }
        let preview_button = rect_i(m.content_x + ox, rows[3].bottom() + 8, m.content_w, 56);
        let list_y = head.bottom() + 6;
        let list = rect_i(
            m.content_x + ox,
            list_y,
            m.content_w,
            (oy + height - bottom - list_y).max(0),
        );
        let row_gap_list = 4;
        let total = layout::entries_content_height(self.entries.len(), row_h, row_gap_list);
        let max_scroll = layout::max_scroll(total, list.h);
        CustomizeLayout {
            full,
            status,
            back,
            title,
            done,
            tabs,
            tab_rects: tab_geo.hits,
            tab_pill: tab_geo.outer,
            tab_segments: tab_geo.segments,
            head,
            rows,
            preview_button,
            list,
            row_h,
            row_gap: row_gap_list,
            max_scroll,
        }
    }

    fn entry_row_rect(&self, layout: &CustomizeLayout, index: usize) -> RectI {
        let base_y = layout.list.y - self.scroll.min(layout.max_scroll.max(0));
        rect_i(
            layout.list.x,
            base_y + index as i32 * (layout.row_h + layout.row_gap),
            layout.list.w,
            layout.row_h,
        )
    }

    fn draw_count_line(
        &self,
        layout: &CustomizeLayout,
        shown: usize,
        total: usize,
        limit: Option<&str>,
    ) {
        let font = Font::ui_small();
        let mut left_buf = text::Buf::<32>::new();
        left_buf.optional_count_left(shown, total);
        let mut left = left_buf.as_str();
        let y = layout.head.y;
        let hint = limit.unwrap_or("");
        let hint_w = if hint.is_empty() {
            0
        } else {
            font.text_width(hint).min(layout.head.w / 2)
        };
        let gap = 14;
        // On the wider device font the full left count and hint can both be
        // longer than the row; keep the full wording on host fonts and fall
        // back to a compact "N of M shown" count on the device instead of
        // clipping either text.
        if !hint.is_empty() && font.text_width(left) + gap + hint_w > layout.head.w {
            left_buf.clear();
            left_buf.push_u32(shown as u32);
            left_buf.push_str(" of ");
            left_buf.push_u32(total as u32);
            left_buf.push_str(" shown");
            left = left_buf.as_str();
        }
        let left_room = (layout.head.w - hint_w - gap).max(0);
        draw_text(layout.head.x, y, left, font, left_room, Ink::Black);
        if !hint.is_empty() && hint_w > 0 {
            draw_text(
                layout.head.right() - hint_w,
                y,
                hint,
                font,
                hint_w,
                Ink::Black,
            );
        }
    }

    fn draw_module_rows(&self, layout: &CustomizeLayout) {
        let body = Font::ui();
        let body_bold = body.bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        for i in 0..4 {
            let row = layout.rows[i];
            if i < 3 {
                let bit = 1u8 << i;
                let checked = self.modules & bit != 0;
                let focused = self.focus == Some(Focus::ModuleToggle(i));
                let ink = if focused { Ink::White } else { Ink::Black };
                if focused {
                    Renderer::fill_shape(rect(row), Shape::Rounded(16), Ink::Black);
                } else {
                    outline_rounded(row, 16, 2, Ink::Black, Ink::White);
                }
                let tick_box = rect_i(row.x + 12, row.y + (row.h - 30) / 2, 30, 30);
                checkbox_box(tick_box, checked, focused, false);
                let text_x = tick_box.right() + 12;
                let text_w = (row.right() - 12 - text_x).max(0);
                let block_h = body.line_height() + small.line_height();
                let y = row.y + (row.h - block_h).max(0) / 2;
                draw_text(text_x, y, MODULE_LABELS[i], body_bold, text_w, ink);
                draw_text(
                    text_x,
                    y + body.line_height(),
                    MODULE_HINTS[i],
                    small,
                    text_w,
                    ink,
                );
                xpui::describe!(
                    "checkbox",
                    rect(tick_box),
                    MODULE_LABELS[i],
                    "state" => if checked { "checked" } else { "unchecked" },
                    "focus" => if focused { "yes" } else { "no" }
                );
            } else {
                outline_rounded(row, 16, 2, Ink::Black, Ink::White);
                let marker = rect_i(row.x + 12, row.y + (row.h - 30) / 2, 30, 30);
                Renderer::fill_shape(rect(marker), Shape::Rounded(9), Ink::Black);
                lock_glyph(marker, Ink::White);
                let policy = "Always shown";
                let policy_w = small_bold.text_width(policy).min(row.w / 2);
                let text_x = marker.right() + 12;
                let label_room = (row.right() - 12 - policy_w - 8 - text_x).max(0);
                draw_text(
                    text_x,
                    row.y + (row.h - body_bold.line_height()).max(0) / 2,
                    "Shortcuts",
                    body_bold,
                    label_room,
                    Ink::Black,
                );
                draw_text(
                    row.right() - 12 - policy_w,
                    row.y + (row.h - small_bold.line_height()).max(0) / 2,
                    policy,
                    small_bold,
                    policy_w,
                    Ink::Black,
                );
                xpui::describe!(
                    "row",
                    rect(row),
                    "Shortcuts",
                    "policy" => "always shown",
                    "fixed" => "yes"
                );
            }
        }
    }

    fn draw_preview_button(&self, layout: &CustomizeLayout) {
        let button = layout.preview_button;
        let focused = self.focus == Some(Focus::Preview);
        if focused {
            Renderer::fill_shape(rect(button), Shape::Rounded(16), Ink::Black);
        } else {
            outline_rounded(button, 16, 2, Ink::Black, Ink::White);
        }
        draw_centered(
            button,
            "Preview",
            Font::ui_small().bold(),
            if focused { Ink::White } else { Ink::Black },
        );
        xpui::describe!(
            "button",
            rect(button),
            "Preview",
            "style" => "outline",
            "focus" => if focused { "yes" } else { "no" }
        );
    }

    fn draw_entry_rows(&self, layout: &CustomizeLayout) {
        let body_bold = Font::ui().bold();
        let small_bold = Font::ui_small().bold();
        Renderer::clip(rect(layout.list));
        for (index, entry) in self.entries.iter().enumerate() {
            let row = self.entry_row_rect(layout, index);
            if row.bottom() <= layout.list.y || row.y >= layout.list.bottom() {
                continue;
            }
            let focused_toggle = self.focus == Some(Focus::EntryToggle(index));
            let ink = if focused_toggle {
                Ink::White
            } else {
                Ink::Black
            };
            if focused_toggle {
                Renderer::fill_shape(rect(row), Shape::Rounded(16), Ink::Black);
            } else {
                outline_rounded(row, 16, 2, Ink::Black, Ink::White);
            }
            let actions = layout::entry_actions(row, index, self.entries.len());
            let marker_x = row.x + 8;
            let marker_y = row.y + (row.h - 30) / 2;
            let marker = rect_i(marker_x, marker_y, 30, 30);
            let icon_box = rect_i(marker.right() + 8, row.y + (row.h - 28) / 2, 28, 28);
            let toggle_disabled = !entry.fixed
                && !entry.visible
                && self.visible_count >= crate::entries::MAX_SHORTCUTS;
            if entry.fixed {
                Renderer::fill_shape(
                    rect(marker),
                    Shape::Rounded(9),
                    if focused_toggle {
                        Ink::White
                    } else {
                        Ink::Black
                    },
                );
                lock_glyph(
                    marker,
                    if focused_toggle {
                        Ink::Black
                    } else {
                        Ink::White
                    },
                );
            } else {
                checkbox_box(marker, entry.visible, focused_toggle, toggle_disabled);
                xpui::describe!(
                    "checkbox",
                    rect(marker),
                    entry.label.as_str(),
                    "state" => if entry.visible { "checked" } else { "unchecked" },
                    "focus" => if focused_toggle { "yes" } else { "no" },
                    "disabled" => if toggle_disabled { "yes" } else { "no" }
                );
            }
            if let Some(image) = entry.icon.image.as_ref() {
                if focused_toggle {
                    Renderer::fill_shape(
                        rect(inset_rect(icon_box, -2, -2)),
                        Shape::Rounded(5),
                        Ink::White,
                    );
                }
                let x = icon_box.x + (icon_box.w - image.width.min(28)) / 2;
                let y = icon_box.y + (icon_box.h - image.height.min(28)) / 2;
                Renderer::clip(rect(inset_rect(icon_box, 0, 0)));
                Renderer::draw_image(
                    Point::new(x, y),
                    &image.data,
                    Size::new(image.width, image.height),
                );
                Renderer::clear_clip();
            } else {
                draw_glyph(entry.glyph, icon_box, ink);
            }
            xpui::describe!(
                "icon",
                rect(icon_box),
                entry.label.as_str(),
                "state" => if entry.icon.image.is_some() { "image" } else { "glyph" }
            );
            let text_x = icon_box.right() + 8;
            let text_w = (actions.rename.x - 6 - text_x).max(0);
            if entry.fixed {
                let policy = "Always shown";
                let block_h = body_bold.line_height() + small_bold.line_height();
                let y = row.y + (row.h - block_h).max(0) / 2;
                let (label, label_font) = fitted_label(&entry.label, body_bold, text_w);
                draw_text(text_x, y, label, label_font, text_w, ink);
                draw_text(
                    text_x,
                    y + body_bold.line_height(),
                    policy,
                    small_bold,
                    text_w,
                    ink,
                );
                xpui::describe!(
                    "row",
                    rect(row),
                    entry.label.as_str(),
                    "policy" => "always shown",
                    "fixed" => "yes",
                    "selected" => "no"
                );
            } else {
                let (label, label_font) = fitted_label(&entry.label, body_bold, text_w);
                draw_text(
                    text_x,
                    row.y + (row.h - body_bold.line_height()).max(0) / 2,
                    label,
                    label_font,
                    text_w,
                    ink,
                );
            }
            self.draw_rename(actions.rename, index);
            if let Some(up) = actions.up {
                self.draw_arrow(up, true, index);
            }
            if let Some(down) = actions.down {
                self.draw_arrow(down, false, index);
            }
        }
        Renderer::clear_clip();
    }

    fn draw_rename(&self, action: RectI, index: usize) {
        let focused = self.focus == Some(Focus::EntryRename(index));
        if focused {
            Renderer::fill_shape(rect(action), Shape::Rounded(14), Ink::Black);
            pencil_glyph(action, Ink::White);
        } else {
            outline_rounded(action, 14, 2, Ink::Black, Ink::White);
            pencil_glyph(action, Ink::Black);
        }
        #[cfg(feature = "inspect")]
        {
            let mut label = String::new();
            label.push_str("Rename ");
            if let Some(entry) = self.entries.get(index) {
                label.push_str(&entry.label);
            }
            xpui::describe!(
                "button",
                rect(action),
                label.as_str(),
                "style" => "icon",
                "focus" => if focused { "yes" } else { "no" }
            );
        }
    }

    fn draw_arrow(&self, arrow: RectI, up: bool, index: usize) {
        let focus = if up {
            Focus::EntryUp(index)
        } else {
            Focus::EntryDown(index)
        };
        let focused = self.focus == Some(focus);
        if focused {
            Renderer::fill_shape(rect(arrow), Shape::Rounded(14), Ink::Black);
            chevron_up(arrow, Ink::White, !up);
        } else {
            outline_rounded(arrow, 14, 2, Ink::Black, Ink::White);
            chevron_up(arrow, Ink::Black, !up);
        }
        #[cfg(feature = "inspect")]
        {
            let mut label = String::new();
            label.push_str("Move ");
            if let Some(entry) = self.entries.get(index) {
                label.push_str(&entry.label);
            }
            label.push(' ');
            label.push_str(if up { "up" } else { "down" });
            xpui::describe!(
                "button",
                rect(arrow),
                label.as_str(),
                "style" => "icon",
                "focus" => if focused { "yes" } else { "no" }
            );
        }
    }
}

impl Node<Msg> for CustomizeView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        #[cfg(not(feature = "inspect"))]
        let _ = layout.tabs;
        let small = Font::ui_small();
        let body_bold = Font::ui().bold();
        // Opaque white full-screen sheet, no scrim.
        Renderer::fill_shape(rect(layout.full), Shape::Rect, Ink::White);
        crate::status_bar::draw_status_bar(layout.status, self.status);
        let back_focused = self.focus == Some(Focus::CustomizeBack);
        let arrow_edge = 30.min(layout.back.h).max(1);
        let arrow = rect_i(
            layout.back.x + (layout.back.w - arrow_edge) / 2,
            layout.back.y + (layout.back.h - arrow_edge) / 2,
            arrow_edge,
            arrow_edge,
        );
        if back_focused {
            Renderer::fill_shape(rect(layout.back), Shape::Rounded(16), Ink::Black);
            draw_back_arrow(arrow, Ink::White);
        } else {
            draw_back_arrow(arrow, Ink::Black);
        }
        xpui::describe!(
            "button",
            rect(layout.back),
            "Back",
            "role" => "back",
            "focus" => if back_focused { "yes" } else { "no" }
        );
        let title = layout.title;
        let text_w = title.w;
        let block_h = body_bold.line_height() + small.line_height();
        let y = title.y + (title.h - block_h).max(0) / 2;
        draw_text(title.x, y, "Customize", body_bold, text_w, Ink::Black);
        let sub = if self.save_notice {
            "Couldn't save layout"
        } else {
            "Modules & shortcuts"
        };
        draw_text(
            title.x,
            y + body_bold.line_height(),
            sub,
            small,
            text_w,
            Ink::Black,
        );
        let done_focused = self.focus == Some(Focus::Done);
        Renderer::fill_shape(rect(layout.done), Shape::Rounded(16), Ink::Black);
        if done_focused {
            outline_rounded(inset_rect(layout.done, 4, 4), 12, 2, Ink::White, Ink::Black);
        }
        draw_centered(layout.done, "Done", Font::ui_small().bold(), Ink::White);
        xpui::describe!(
            "button",
            rect(layout.done),
            "Done",
            "style" => "prominent",
            "focus" => if done_focused { "yes" } else { "no" }
        );

        outline_rounded(layout.tab_pill, 18, 2, Ink::Black, Ink::White);
        let tab_font = Font::ui_small().bold();
        for (i, seg) in layout.tab_segments.iter().enumerate() {
            let label = if i == 0 { "Modules" } else { "Shortcuts" };
            let active = self.tab == i as u8;
            let focused = self.focus == Some(Focus::CustomizeTab(i as u8));
            if active {
                Renderer::fill_shape(rect(*seg), Shape::Rounded(14), Ink::Black);
                if focused {
                    outline_rounded(inset_rect(*seg, 3, 3), 11, 2, Ink::White, Ink::Black);
                }
                draw_centered(*seg, label, tab_font, Ink::White);
            } else {
                if focused {
                    outline_rounded(inset_rect(*seg, 2, 2), 12, 2, Ink::Black, Ink::White);
                }
                draw_centered(*seg, label, tab_font, Ink::Black);
            }
        }
        xpui::describe!(
            "tabs",
            rect(layout.tabs),
            if self.tab == 0 { "Modules" } else { "Shortcuts" },
            "focus" => match self.focus {
                Some(Focus::CustomizeTab(0)) => "modules",
                Some(Focus::CustomizeTab(1)) => "entries",
                _ => "none",
            }
        );

        if self.tab == 0 {
            self.draw_count_line(
                &layout,
                crate::entries::optional_modules_shown(self.modules),
                3,
                None,
            );
            self.draw_module_rows(&layout);
            self.draw_preview_button(&layout);
        } else {
            let total_optional = self.entries.iter().filter(|e| !e.fixed).count();
            let shown = self
                .entries
                .iter()
                .filter(|e| !e.fixed && e.visible)
                .count();
            let limit = if self.visible_count >= crate::entries::MAX_SHORTCUTS {
                "Maximum 8 shortcuts"
            } else {
                "Up to 8 shortcuts"
            };
            self.draw_count_line(&layout, shown, total_optional, Some(limit));
            self.draw_entry_rows(&layout);
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let layout = self.layout(origin);
        out.declare(
            rect(layout.back),
            InputMask::TAP,
            Trigger::Message(Msg::BackTap),
        );
        out.declare(
            rect(layout.done),
            InputMask::TAP,
            Trigger::Message(Msg::DoneTap),
        );
        for (i, tab_rect) in layout.tab_rects.iter().enumerate() {
            out.declare(
                rect(*tab_rect),
                InputMask::TAP,
                Trigger::Message(Msg::CustomizeTabTap(i as u8)),
            );
        }
        if self.tab == 0 {
            for (i, row) in layout.rows.iter().enumerate().take(3) {
                out.declare(
                    rect(*row),
                    InputMask::TAP,
                    Trigger::Message(Msg::ModuleToggleTap(i)),
                );
            }
            out.declare(
                rect(layout.preview_button),
                InputMask::TAP,
                Trigger::Message(Msg::PreviewTap),
            );
        } else {
            let clip = layout.list;
            let _ = origin;
            for (index, entry) in self.entries.iter().enumerate() {
                let row = self.entry_row_rect(&layout, index);
                if row.bottom() <= clip.y || row.y >= clip.bottom() {
                    continue;
                }
                let actions = layout::entry_actions(row, index, self.entries.len());
                let full = self.visible_count >= crate::entries::MAX_SHORTCUTS;
                if !entry.fixed && (entry.visible || !full) {
                    let toggle = RectI::new(
                        row.x,
                        row.y.max(clip.y),
                        (actions.rename.x - 4 - row.x).max(0),
                        (row.bottom().min(clip.bottom()) - row.y.max(clip.y)).max(0),
                    );
                    if toggle.w > 0 && toggle.h >= 20 {
                        out.declare(
                            rect(toggle),
                            InputMask::TAP,
                            Trigger::Message(Msg::EntryToggleTap(index)),
                        );
                    }
                }
                if let Some(up) = actions.up {
                    let up = RectI::new(
                        up.x,
                        up.y.max(clip.y),
                        up.w,
                        (up.bottom().min(clip.bottom()) - up.y.max(clip.y)).max(0),
                    );
                    if up.w > 0 && up.h >= 20 {
                        out.declare(
                            rect(up),
                            InputMask::TAP,
                            Trigger::Message(Msg::EntryMoveTap { index, up: true }),
                        );
                    }
                }
                if let Some(down) = actions.down {
                    let down = RectI::new(
                        down.x,
                        down.y.max(clip.y),
                        down.w,
                        (down.bottom().min(clip.bottom()) - down.y.max(clip.y)).max(0),
                    );
                    if down.w > 0 && down.h >= 20 {
                        out.declare(
                            rect(down),
                            InputMask::TAP,
                            Trigger::Message(Msg::EntryMoveTap { index, up: false }),
                        );
                    }
                }
                let rename = RectI::new(
                    actions.rename.x,
                    actions.rename.y.max(clip.y),
                    actions.rename.w,
                    (actions.rename.bottom().min(clip.bottom()) - actions.rename.y.max(clip.y))
                        .max(0),
                );
                if rename.w > 0 && rename.h >= 20 {
                    out.declare(
                        rect(rename),
                        InputMask::TAP,
                        Trigger::Message(Msg::EntryRenameTap(index)),
                    );
                }
            }
        }
    }
}

impl View<Msg> for CustomizeView<'_> {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

// -------------------------------------------------------------------------
// Full-screen Home Preview (third level from Customize -> Modules -> Preview)
// -------------------------------------------------------------------------

struct PreviewLayout {
    full: RectI,
    status: RectI,
    header: RectI,
    back_target: RectI,
    arrow: RectI,
    title: RectI,
    rule: RectI,
    book: RectI,
    stats: RectI,
    library: RectI,
    shortcuts: RectI,
}

pub struct PreviewView<'a> {
    pub metrics: Metrics,
    pub modules: u8,
    pub status: &'a text::Status,
    pub current: Option<&'a CurrentBook>,
    pub cover: Option<&'a Cover>,
    pub cover_tried: bool,
    pub stats: &'a StatsState,
    pub shelves: &'a Shelves,
    pub shelf_tab: u8,
    pub entries: &'a [Entry],
    pub visible: &'a [usize],
    pub measured: Size,
}

impl<'a> PreviewView<'a> {
    fn layout(&self, origin: Point) -> PreviewLayout {
        let screen_w = self.measured.width.max(0);
        let screen_h = self.measured.height.max(0);
        let body = self.metrics.body_lh;
        let margin = layout::MARGIN.min(screen_w / 2);
        let content_x = origin.x + margin;
        let content_w = (screen_w - 2 * margin).max(0);
        let mut status = layout::status_rect(screen_w, self.metrics.inset_top);
        status.x += origin.x;
        status.y += origin.y;
        let header_h = layout::MIN_TOUCH.max(body + 8);
        let header = rect_i(
            content_x,
            status.y + layout::STATUS_HEIGHT + 4,
            content_w,
            header_h,
        );
        let arrow_edge = 30.min(header.h).max(1);
        let arrow = rect_i(
            header.x,
            header.y + (header.h - arrow_edge).max(0) / 2,
            arrow_edge,
            arrow_edge,
        );
        let title_text = "Home preview";
        let title_x = header.x + arrow_edge + 8;
        let title_w = Font::ui()
            .bold()
            .text_width(title_text)
            .clamp(0, (header.right() - title_x).max(0));
        let back_w = (arrow_edge + 8 + title_w)
            .max(layout::MIN_TOUCH)
            .min(header.w);
        let back_target = rect_i(header.x, header.y, back_w, header.h);
        let title = rect_i(
            title_x,
            header.y,
            (header.right() - title_x).max(0),
            header.h,
        );
        let rule = rect_i(origin.x, header.bottom(), screen_w, 1);
        let content_top = header.bottom() + 12;
        let content_bottom = (origin.y + screen_h - 8).max(content_top);
        let content = rect_i(
            content_x,
            content_top,
            content_w,
            (content_bottom - content_top).max(0),
        );
        let gap = 8;
        let book_h = (content.h * 23 / 100).clamp(96, 152);
        let stats_h = layout::pulse_strip_height(self.metrics.body_lh, self.metrics.small_lh);
        let lib_h = (content.h * 17 / 100).clamp(76, 112);
        let used = book_h + stats_h + lib_h + 3 * gap;
        let shortcuts_h = (content.h - used).max(80);
        let book = rect_i(content.x, content.y, content.w, book_h);
        let stats = rect_i(content.x, book.bottom() + gap, content.w, stats_h);
        let library = rect_i(content.x, stats.bottom() + gap, content.w, lib_h);
        let shortcuts = rect_i(content.x, library.bottom() + gap, content.w, shortcuts_h);
        let full = rect_i(origin.x, origin.y, screen_w, screen_h);
        PreviewLayout {
            full,
            status,
            header,
            back_target,
            arrow,
            title,
            rule,
            book,
            stats,
            library,
            shortcuts,
        }
    }

    fn draw_header(&self, layout: &PreviewLayout) {
        #[cfg(not(feature = "inspect"))]
        let _ = layout.header;
        crate::status_bar::draw_status_bar(layout.status, self.status);
        draw_back_arrow(layout.arrow, Ink::Black);
        let body_bold = Font::ui().bold();
        let title = "Home preview";
        let title_w = layout.title.w;
        let y = layout.title.y + (layout.title.h - body_bold.line_height()).max(0) / 2;
        draw_text(layout.title.x, y, title, body_bold, title_w, Ink::Black);
        Renderer::fill_shape(rect(layout.rule), Shape::Rect, Ink::Black);
        xpui::describe!(
            "bar",
            rect(layout.header),
            title,
            "pushed" => "yes",
            "detail" => "",
            "title" => "shown"
        );
        xpui::describe!(
            "button",
            rect(layout.back_target),
            "Back",
            "role" => "back"
        );
    }

    fn draw_book(&self, layout: &PreviewLayout) {
        let slot = layout.book;
        if self.modules & MODULE_BOOK == 0 {
            Renderer::fill_shape(rect(slot), Shape::Rounded(16), Ink::White);
            dashed_rounded(slot, 16, Ink::Black);
            draw_centered(
                slot,
                "Current book hidden",
                Font::ui_small().bold(),
                Ink::Black,
            );
            return;
        }
        let Some(book) = self.current else {
            outline_rounded(slot, 16, 2, Ink::Black, Ink::White);
            let small = Font::ui_small();
            let small_bold = small.bold();
            let block_h = small_bold.line_height() + 2 + small.line_height();
            let y = slot.y + (slot.h - block_h).max(0) / 2;
            draw_centered(
                rect_i(slot.x, y, slot.w, small_bold.line_height()),
                "No current book yet",
                small_bold,
                Ink::Black,
            );
            draw_centered(
                rect_i(
                    slot.x,
                    y + small_bold.line_height() + 2,
                    slot.w,
                    small.line_height(),
                ),
                "Open a book to see it here",
                small,
                Ink::Black,
            );
            return;
        };
        Renderer::fill_shape(rect(slot), Shape::Rounded(16), Ink::Black);
        let inner_cover = rect_i(
            slot.x + 12,
            slot.y + (slot.h - 132).max(0) / 2,
            HERO_COVER_W,
            132,
        );
        draw_cover_slot(inner_cover, self.cover, self.cover_tried, true);
        let small = Font::ui_small();
        let small_bold = small.bold();
        let body_bold = Font::ui().bold();
        let text_x = inner_cover.x + HERO_COVER_W + COVER_FRAME + 12;
        let text_w = (slot.right() - 12 - text_x).max(0);
        let top_y = slot.y + 10;
        draw_text(text_x, top_y, "Now reading", small_bold, text_w, Ink::White);
        let mut pct_buf = text::Buf::<24>::new();
        pct_buf.progress(book.percent);
        let pct = pct_buf.as_str();
        let pct_w = body_bold.text_width(pct).min(text_w / 2);
        if book.percent < 0 {
            draw_dash(
                rect_i(
                    slot.right() - 12 - pct_w,
                    top_y,
                    pct_w,
                    body_bold.line_height(),
                ),
                Ink::White,
            );
        } else {
            draw_text(
                slot.right() - 12 - pct_w,
                top_y,
                pct,
                body_bold,
                pct_w,
                Ink::White,
            );
        }
        let title_y = top_y + small.line_height() + 2;
        draw_text(text_x, title_y, &book.title, body_bold, text_w, Ink::White);
        let meta_y = title_y + body_bold.line_height() + 2;
        if !book.author.is_empty() || !book.series.is_empty() {
            draw_meta_line(
                text_x,
                meta_y,
                text_w,
                &book.author,
                &book.series,
                small,
                Ink::White,
            );
        }
        let bar = rect_i(text_x, slot.bottom() - 16, text_w, 8);
        progress_bar(bar, book.percent, Ink::White);
    }

    fn draw_stats(&self, layout: &PreviewLayout) {
        let slot = layout.stats;
        let small_bold = Font::ui_small().bold();
        if self.modules & MODULE_STATS == 0 {
            Renderer::fill_shape(rect(slot), Shape::Rounded(16), Ink::White);
            dashed_rounded(slot, 16, Ink::Black);
            draw_centered(slot, "Reading stats hidden", small_bold, Ink::Black);
            return;
        }
        draw_reading_pulse_strip(slot, self.stats, false);
    }

    fn draw_library(&self, layout: &PreviewLayout) {
        let slot = layout.library;
        let small = Font::ui_small();
        let small_bold = small.bold();
        if self.modules & MODULE_LIBRARY == 0 {
            Renderer::fill_shape(rect(slot), Shape::Rounded(16), Ink::White);
            dashed_rounded(slot, 16, Ink::Black);
            draw_centered(slot, "Built-in library hidden", small_bold, Ink::Black);
            return;
        }
        outline_rounded(slot, 16, 2, Ink::Black, Ink::White);
        let title_w = (slot.w - 20).max(0);
        draw_text(
            slot.x + 10,
            slot.y + 6,
            "Built-in library",
            small_bold,
            title_w,
            Ink::Black,
        );
        if !self.shelves.library_ready {
            let note = "Library data unavailable";
            let nw = small.text_width(note).min(title_w);
            draw_text(
                slot.right() - 10 - nw,
                slot.y + 6 + small_bold.line_height(),
                note,
                small,
                nw,
                Ink::Black,
            );
        }
        let tabs_deck = rect_i(
            slot.x + 8,
            slot.y + 8 + small.line_height() + 2,
            (slot.w - 16).max(0),
            56,
        );
        let tabs = layout::shelf_tabs_geometry(tabs_deck);
        outline_rounded(tabs.outer, 18, 2, Ink::Black, Ink::White);
        for (i, seg) in tabs.segments.iter().enumerate() {
            let active = self.shelf_tab == i as u8;
            let (label, font) = fitted_label(TABS[i], small_bold, (seg.w - 8).max(0));
            if active {
                Renderer::fill_shape(rect(*seg), Shape::Rounded(14), Ink::Black);
                draw_centered(*seg, label, font, Ink::White);
            } else {
                draw_centered(*seg, label, font, Ink::Black);
            }
        }
    }

    fn draw_shortcuts(&self, layout: &PreviewLayout) {
        let slot = layout.shortcuts;
        let small = Font::ui_small();
        let small_bold = small.bold();
        let grid_y = slot.y;
        let tile_h = 64.max(32 + 2 + self.metrics.small_lh + 10);
        let visible_n = self.visible.len().min(crate::entries::MAX_SHORTCUTS);
        let deck = rect_i(slot.x, grid_y, slot.w, tile_h);
        let (tiles, count) = layout::shortcut_tiles(deck, tile_h, visible_n);
        let mut grid_bottom = grid_y;
        if count > 0 {
            let rows = layout::shortcut_row_count(count);
            grid_bottom = grid_y + (rows - 1).max(0) * (tile_h + layout::SHORTCUT_ROW_GAP) + tile_h;
        }
        for (vis_index, tile) in tiles.iter().enumerate().take(count) {
            let Some(&entry_index) = self.visible.get(vis_index) else {
                continue;
            };
            let Some(entry) = self.entries.get(entry_index) else {
                continue;
            };
            let tile = *tile;
            outline_rounded(tile, 16, 2, Ink::Black, Ink::White);
            let icon_box = rect_i(tile.x + (tile.w - 32) / 2, tile.y + 5, 32, 32);
            if let Some(image) = entry.icon.image.as_ref() {
                let x = icon_box.x + (icon_box.w - image.width) / 2;
                let y = icon_box.y + (icon_box.h - image.height) / 2;
                Renderer::clip(rect(icon_box));
                Renderer::draw_image(
                    Point::new(x, y),
                    &image.data,
                    Size::new(image.width, image.height),
                );
                Renderer::clear_clip();
            } else {
                draw_glyph(entry.glyph, icon_box, Ink::Black);
            }
            let label_y = tile.y + 5 + 32 + 2;
            let room = (tile.w - 6).max(0);
            let (label, font) = fitted_label(&entry.label, small_bold, room);
            draw_centered_x(tile.x, tile.w, label_y, label, font, room, Ink::Black);
        }
        let hidden_total = self.entries.iter().filter(|entry| !entry.visible).count();
        let y = grid_bottom + 6;
        let room_h = (slot.bottom() - y).max(0);
        if hidden_total > 0 && room_h >= 56 {
            let reserve = if hidden_total > 8 {
                small.line_height() + 2
            } else {
                0
            };
            let rows_fit = (((room_h - reserve + 4) / (56 + 4)).clamp(0, 2)) as usize;
            let show = hidden_total.min(rows_fit * 4);
            if show > 0 {
                let gap = 4;
                let chip_w = ((slot.w - 3 * gap) / 4).max(0);
                let mut shown = 0usize;
                for entry in self.entries.iter().filter(|entry| !entry.visible) {
                    if shown >= show {
                        break;
                    }
                    let col = shown % 4;
                    let row = shown / 4;
                    let chip = rect_i(
                        slot.x + col as i32 * (chip_w + gap),
                        y + row as i32 * 60,
                        chip_w,
                        56,
                    );
                    Renderer::fill_shape(rect(chip), Shape::Rounded(12), Ink::White);
                    dashed_rounded(chip, 12, Ink::Black);
                    let room = (chip.w - 6).max(0);
                    let (label, font) = fitted_label(&entry.label, small_bold, room);
                    draw_centered_padded(chip, label, font, Ink::Black, 2);
                    xpui::describe!(
                        "text",
                        rect(chip),
                        entry.label.as_str(),
                        "state" => "hidden shortcut"
                    );
                    shown += 1;
                }
                if hidden_total > shown {
                    let mut buf = text::Buf::<32>::new();
                    buf.push_char('+');
                    buf.push_u32((hidden_total - shown) as u32);
                    buf.push_str(" hidden");
                    draw_text(
                        slot.x,
                        (slot.bottom() - small.line_height()).max(0),
                        buf.as_str(),
                        small,
                        slot.w,
                        Ink::Black,
                    );
                }
            }
        }
    }
}

impl Node<Msg> for PreviewView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }
    fn size(&self) -> Size {
        self.measured
    }
    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        Renderer::fill_shape(rect(layout.full), Shape::Rect, Ink::White);
        self.draw_header(&layout);
        self.draw_book(&layout);
        self.draw_stats(&layout);
        self.draw_library(&layout);
        self.draw_shortcuts(&layout);
    }
    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let layout = self.layout(origin);
        out.declare(
            rect(layout.back_target),
            InputMask::TAP,
            Trigger::Message(Msg::PreviewBackTap),
        );
    }
}

impl View<Msg> for PreviewView<'_> {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

/// Neutral skeleton before LoadCore: real status/header plus placeholder
/// shapes and "Loading...", never empty-state copy or zero counts.
pub struct SkeletonView<'a> {
    pub metrics: Metrics,
    pub status: &'a text::Status,
    pub greeting: &'a str,
    pub date: &'a str,
    pub measured: Size,
}

impl<'a> SkeletonView<'a> {
    pub fn new(
        metrics: Metrics,
        status: &'a text::Status,
        greeting: &'a str,
        date: &'a str,
    ) -> SkeletonView<'a> {
        SkeletonView {
            metrics,
            status,
            greeting,
            date,
            measured: Size::ZERO,
        }
    }

    fn layout(&self, origin: Point) -> HomeLayout {
        let metrics = Metrics::new(
            self.measured.width.max(0),
            self.measured.height.max(0),
            self.metrics.body_lh,
            self.metrics.small_lh,
        )
        .with_inset_top(self.metrics.inset_top);
        let spec = HomeSpec {
            metrics,
            modules: MODULE_BOOK | MODULE_STATS | MODULE_LIBRARY,
            has_book: true,
            degraded: false,
            shelf_rows: 3,
            entry_rows: 2,
        };
        layout_home_offset(&spec, origin)
    }

    fn skeleton_bar(area: RectI, width: i32, height: i32, ink: Ink) {
        let w = width.min(area.w).max(0);
        if w <= 0 || area.h <= 0 {
            return;
        }
        Renderer::fill_shape(
            Rect::new(
                area.x + (area.w - w) / 2,
                area.y + (area.h - height).max(0) / 2,
                w,
                height,
            ),
            Shape::Rounded(height / 2),
            ink,
        );
    }
}

impl Node<Msg> for SkeletonView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        let body = Font::ui();
        let body_bold = body.bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        let full = rect_i(
            origin.x,
            origin.y,
            self.measured.width.max(0),
            self.measured.height.max(0),
        );
        Renderer::fill_shape(rect(full), Shape::Rect, Ink::White);

        crate::status_bar::draw_status_bar(layout.status, self.status);

        let head = layout.header;
        let customize_rect = rect_i(head.right() - 56, head.y + (head.h - 56) / 2, 56, 56);
        outline_rounded(customize_rect, 16, 2, Ink::Black, Ink::White);
        sliders_glyph(customize_rect, Ink::Black);
        let text_w = (head.w - 56 - 8).max(0);
        let head_text_h = body.line_height() + 2 + small.line_height();
        let head_y = head.y + (head.h - head_text_h).max(0) / 2;
        draw_text(head.x, head_y, self.greeting, body_bold, text_w, Ink::Black);
        if !self.date.is_empty() {
            draw_text(
                head.x,
                head_y + body.line_height() + 2,
                self.date,
                small,
                text_w,
                Ink::Black,
            );
        }

        if !layout.hero.empty() {
            let hero = layout.hero;
            outline_rounded(hero, 16, 2, Ink::Black, Ink::White);
            draw_cover_slot(layout.hero_cover, None, false, false);
            let text_x = layout.hero_cover.x + HERO_COVER_W + COVER_FRAME + 12;
            let text_w = (hero.right() - text_x - layout.hero_pad).max(0);
            let loading_y = hero.y + (hero.h - small_bold.line_height()).max(0) / 2;
            draw_text(
                text_x,
                loading_y,
                "Loading...",
                small_bold,
                text_w,
                Ink::Black,
            );
        }

        if !layout.stats.empty() {
            outline_rounded(layout.stats, 15, 2, Ink::Black, Ink::White);
            let pulse = layout::pulse_strip_geometry(layout.stats);
            for divider in pulse.dividers {
                Renderer::fill_shape(rect(divider), Shape::Rect, Ink::Black);
            }
            for zone in pulse.zones {
                Self::skeleton_bar(
                    rect_i(zone.x + 12, zone.y, zone.w - 24, zone.h),
                    40,
                    8,
                    Ink::Black,
                );
            }
        }

        if !layout.library.empty() {
            let tabs = layout::shelf_tabs_geometry_with_inset(layout.tabs, layout.tabs_top_inset);
            outline_rounded(tabs.outer, 18, 2, Ink::Black, Ink::White);
            for seg in tabs.segments {
                Self::skeleton_bar(
                    rect_i(seg.x + 8, seg.y, seg.w - 16, seg.h),
                    56,
                    6,
                    Ink::Black,
                );
            }
            let count = layout.shelf_rows.min(3) as usize;
            if count > 0 {
                let geom = layout::shelf_box_geometry(layout.list, count, layout.shelf_row_h);
                Renderer::stroke_shape(
                    rect(geom.box_rect),
                    Shape::Rounded(layout::SHELF_BOX_RADIUS),
                    layout::SHELF_BOX_BORDER,
                    Ink::Black,
                );
                for divider in geom.dividers.iter().take(count.saturating_sub(1)) {
                    Renderer::fill_shape(rect(*divider), Shape::Rect, Ink::Black);
                }
                for row in geom.rows.iter().take(count) {
                    let bar_x = row.x + 16;
                    let bar_w = (row.w - 32).max(0);
                    Self::skeleton_bar(
                        rect_i(bar_x, row.y + 10, bar_w, 10),
                        140.min(bar_w),
                        8,
                        Ink::Black,
                    );
                    Self::skeleton_bar(
                        rect_i(bar_x, row.bottom() - 20, bar_w, 10),
                        90.min(bar_w),
                        6,
                        Ink::Black,
                    );
                }
            }
        }

        if !layout.entries.empty() {
            let (cells, count) = layout::shortcut_tiles(layout.deck, layout.deck_tile_h, 8);
            for tile in cells.iter().take(count) {
                let tile = *tile;
                outline_rounded(tile, 16, 2, Ink::Black, Ink::White);
                let block_h = 24 + 8 + 6;
                let top = tile.y + (tile.h - block_h).max(0) / 2;
                let icon = rect_i(tile.x + (tile.w - 24) / 2, top, 24, 24);
                outline_rounded(icon, 5, 2, Ink::Black, Ink::White);
                Self::skeleton_bar(
                    rect_i(tile.x + 8, top + 32, tile.w - 16, 6),
                    48.min((tile.w - 16).max(0)),
                    6,
                    Ink::Black,
                );
            }
        }
    }

    fn interactions(&mut self, _origin: Point, _out: &mut Interactions<Msg>) {}
}

impl View<Msg> for SkeletonView<'_> {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

/// A blank white intermediate view used only by the inspect test build to
/// keep coalesced startup repaints out of the trace's final frame.
#[cfg(feature = "inspect")]
pub struct BlankView {
    measured: Size,
}

#[cfg(feature = "inspect")]
impl BlankView {
    pub fn new() -> BlankView {
        BlankView {
            measured: Size::ZERO,
        }
    }
}

#[cfg(feature = "inspect")]
impl Node<Msg> for BlankView {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }
    fn size(&self) -> Size {
        self.measured
    }
    fn render(&self, origin: Point) {
        Renderer::fill_shape(
            Rect::new(
                origin.x,
                origin.y,
                self.measured.width,
                self.measured.height,
            ),
            Shape::Rect,
            Ink::White,
        );
    }
}

#[cfg(feature = "inspect")]
impl View<Msg> for BlankView {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

/// The Home root view: either the dashboard or the opaque Customize sheet.
pub enum HomeRoot<'a> {
    Skeleton(SkeletonView<'a>),
    Home(HomeView<'a>),
    Customize(CustomizeView<'a>),
    Preview(PreviewView<'a>),
    #[cfg(feature = "inspect")]
    Blank(BlankView),
}

impl Node<Msg> for HomeRoot<'_> {
    fn measure(&mut self, available: Size) {
        match self {
            HomeRoot::Skeleton(view) => view.measure(available),
            HomeRoot::Home(view) => view.measure(available),
            HomeRoot::Customize(view) => view.measure(available),
            HomeRoot::Preview(view) => view.measure(available),
            #[cfg(feature = "inspect")]
            HomeRoot::Blank(view) => view.measure(available),
        }
    }
    fn size(&self) -> Size {
        match self {
            HomeRoot::Skeleton(view) => view.size(),
            HomeRoot::Home(view) => view.size(),
            HomeRoot::Customize(view) => view.size(),
            HomeRoot::Preview(view) => view.size(),
            #[cfg(feature = "inspect")]
            HomeRoot::Blank(view) => view.size(),
        }
    }
    fn render(&self, origin: Point) {
        match self {
            HomeRoot::Skeleton(view) => view.render(origin),
            HomeRoot::Home(view) => view.render(origin),
            HomeRoot::Customize(view) => view.render(origin),
            HomeRoot::Preview(view) => view.render(origin),
            #[cfg(feature = "inspect")]
            HomeRoot::Blank(view) => view.render(origin),
        }
    }
    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        match self {
            HomeRoot::Skeleton(view) => view.interactions(origin, out),
            HomeRoot::Home(view) => view.interactions(origin, out),
            HomeRoot::Customize(view) => view.interactions(origin, out),
            HomeRoot::Preview(view) => view.interactions(origin, out),
            #[cfg(feature = "inspect")]
            HomeRoot::Blank(_) => {}
        }
    }
}

impl<'a> View<Msg> for HomeRoot<'a> {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}
