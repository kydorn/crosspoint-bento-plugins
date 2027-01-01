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
    self, COVER_FRAME, HeroGeometry, HeroSpec, HomeLayout, HomeSpec, MODULE_LIBRARY,
    MODULE_ORDER_DEFAULT, MODULE_STATS, MODULES_ALL, Metrics, ORDER_LIBRARY, ORDER_READING_PULSE,
    ORDER_SHORTCUTS,
};
use crate::settings::HeroSettings;
use crate::text;
use crate::text::OptionalCountLeft as _;
use dessen_data::library::{ProgressMark, progress_mark};
use dessen_ui::geometry::{RectI, inset_rect, rect, rect_i};
use dessen_ui::glyph::{
    BuiltinGlyph, CHECKMARK_H, CHECKMARK_W, FLAME_H, FLAME_W, bg_for, chevron_right, chevron_up,
    draw_back_arrow, draw_book_glyph, draw_builtin, draw_centered, draw_centered_padded,
    draw_centered_x, draw_checkmark, draw_dash, draw_flame, draw_text, draw_text_raw, lock_glyph,
    outline_rounded, pencil_glyph, sliders_glyph,
};
use dessen_ui::tabs::{draw_tabs, tabs_geometry};

/// Bento Home's reading-pulse data state (loaded from `dessen-data::reading`).
#[derive(Clone, Debug, Default)]
pub enum StatsState {
    #[default]
    Loading,
    Empty,
    Unavailable,
    Ready(dessen_data::reading::ReadingSummary),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Customize,
    Hero,
    StatsStrip,
    ShelfTab(u8),
    ShelfRow(usize),
    DeckEntry(usize), // visible index
    Done,
    HeroSettings,
    HeroSetting(usize),
    HeroSettingsBack,
    HeroSettingsDone,
    ShortcutsSettings,
    ShortcutsSettingsBack,
    ShortcutsSettingsDone,
    ShortcutsTab(u8),
    ShortcutsSetting(usize),
    ModuleToggle(u8),
    ModuleUp(u8),
    ModuleDown(u8),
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
    HeroSettingsTap,
    HeroSettingTap(usize),
    HeroSettingsBackTap,
    HeroSettingsDoneTap,
    ShortcutsSettingsTap,
    ShortcutsSettingsBackTap,
    ShortcutsSettingsDoneTap,
    ShortcutsTabTap(u8),
    ShortcutsSettingTap(usize),
    ModuleToggleTap(u8),
    ModuleMoveTap { index: usize, up: bool },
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
    RefreshCore(alloc::boxed::Box<crate::screen::FreshCore>),
    Swipe(i32),
}

pub const TABS: [&str; 3] = ["New", "Recent", "Pinned"];
pub const SHORTCUTS_SETTINGS_TABS: [&str; 2] = ["Shortcuts", "Settings"];
pub const HERO_SETTING_LABELS: [&str; 6] =
    ["Greeting", "Date", "Series", "Author", "Progress", "Boxed"];
pub const HERO_SETTING_HINTS: [&str; 6] = [
    "Good afternoon above the date",
    "Date + rule above Now reading",
    "",
    "",
    "Centered percent + bar",
    "Solid black card around the Hero",
];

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

/// Draws one right-hand meta segment (`Series` or `Series · #N`) with a
/// drawn vector dot for any internal separator so golden fonts never render
/// a missing-glyph box; keeps the compact `#N` suffix when it fits.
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

/// Builds the pure Hero layout spec from current data/settings and measured
/// title/series wrapping at the base text column width.
pub fn hero_layout_spec(
    metrics: Metrics,
    current: Option<&CurrentBook>,
    settings: HeroSettings,
    greeting: &str,
    date: &str,
    corner_button: bool,
) -> HeroSpec {
    let text_w = layout::hero_text_width(metrics.content_w);
    let body_bold = Font::ui().bold();
    let greeting_visible = settings.greeting && !greeting.is_empty();
    let date_visible = settings.date && !date.is_empty();
    match current {
        Some(book) => {
            let title_lines = if book.title.is_empty() {
                1
            } else {
                text::wrap_two_lines(&book.title, text_w, |line| body_bold.text_width(line))
                    .lines
                    .clamp(1, 2)
            };
            let series_lines = if settings.series && !book.series.is_empty() {
                1
            } else {
                0
            };
            HeroSpec {
                has_book: true,
                greeting: greeting_visible,
                date: date_visible,
                title_lines,
                series_lines,
                author: settings.author && !book.author.is_empty(),
                progress: settings.progress,
                boxed: settings.boxed,
                corner_button,
            }
        }
        None => HeroSpec {
            has_book: false,
            greeting: greeting_visible,
            date: date_visible,
            title_lines: 0,
            series_lines: 0,
            author: false,
            progress: false,
            boxed: settings.boxed,
            corner_button,
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_wrapped_lines(
    x: i32,
    y: i32,
    max_w: i32,
    font: Font,
    line_h: i32,
    text: &str,
    wrap: text::TwoLines,
    ink: Ink,
) -> i32 {
    if max_w <= 0 || text.is_empty() {
        return 0;
    }
    let first = wrap.first(text);
    let mut last_w = 0;
    if wrap.lines >= 1 && !first.is_empty() {
        draw_text(x, y, first, font, max_w, ink);
        last_w = font.text_width(first).min(max_w);
    }
    if wrap.lines >= 2 {
        let y2 = y + line_h;
        let second = wrap.second(text);
        let second_w = font.text_width(second);
        if wrap.truncated {
            let ell_w = font.text_width(text::ELLIPSIS);
            if !second.is_empty() && second_w <= max_w {
                draw_text(x, y2, second, font, max_w, ink);
            }
            let ell_x = x + if second.is_empty() { 0 } else { second_w };
            let ell_room = (x + max_w - ell_x).max(0);
            if ell_room > 0 && ell_w <= ell_room {
                draw_text(ell_x, y2, text::ELLIPSIS, font, ell_room, ink);
                last_w = (ell_x - x + ell_w).min(max_w);
            } else {
                last_w = (ell_x - x).min(max_w);
            }
        } else if !second.is_empty() {
            draw_text(x, y2, second, font, max_w, ink);
            last_w = second_w.min(max_w);
        }
    }
    last_w
}

/// Hero series line: flipped `#N · Series` (the series name after the
/// number/suffix), drawn as one line with ellipsis beyond its width; the
/// middle dot is a vector dot so golden fonts never render a missing glyph.
fn draw_hero_series(area: RectI, series: &str, font: Font, _line_h: i32, ink: Ink) {
    let width = area.w;
    if width <= 0 || series.is_empty() {
        return;
    }
    let (name, suffix) = split_meta_right(series);
    if suffix.is_empty() {
        draw_text(area.x, area.y, name, font, width, ink);
        return;
    }
    let suffix_w = font.text_width(suffix).max(0).min(width);
    if suffix_w >= width {
        draw_text(area.x, area.y, suffix, font, width, ink);
        return;
    }
    if font.text_width(suffix) <= width {
        draw_text_raw(area.x, area.y, suffix, font, ink);
    } else {
        draw_text(area.x, area.y, suffix, font, width, ink);
    }
    let dot_x = area.x + suffix_w + 4;
    let dot_side = 5;
    if dot_x + dot_side + 4 >= area.x + width {
        return;
    }
    draw_meta_dot(dot_x, area.y, font, ink);
    let name_x = dot_x + dot_side + 4;
    let name_room = (area.x + width - name_x).max(0);
    draw_text(name_x, area.y, name, font, name_room, ink);
}

struct HeroDraw<'a> {
    book: Option<&'a CurrentBook>,
    cover: Option<&'a Cover>,
    cover_tried: bool,
    greeting: &'a str,
    date: &'a str,
    settings: HeroSettings,
    hero_focused: bool,
    corner_focused: bool,
    notice: Option<&'a str>,
    notice_bold: bool,
}

fn draw_hero(geo: &HeroGeometry, draw: &HeroDraw<'_>) {
    let body_bold = Font::ui().bold();
    let small = Font::ui_small();
    let small_bold = small.bold();
    let boxed = draw.settings.boxed;
    let ink = if boxed { Ink::White } else { Ink::Black };
    let card_bg = if boxed { Ink::Black } else { Ink::White };
    if boxed {
        Renderer::fill_shape(rect(geo.card), Shape::Rounded(16), Ink::Black);
    }
    if draw.hero_focused {
        outline_rounded(inset_rect(geo.card, 3, 3), 13, 2, ink, card_bg);
    }
    if let Some(g) = geo.greeting {
        draw_text(g.x, g.y, draw.greeting, small_bold, g.w, ink);
    }
    if let Some(d) = geo.date {
        draw_text(d.x, d.y, draw.date, small_bold, d.w, ink);
    }
    if let Some(sep) = geo.separator {
        // Solid rule in the active ink; never grey or dithered.
        Renderer::fill_shape(rect(sep), Shape::Rect, ink);
    }
    if let Some(book) = draw.book {
        draw_cover_slot(geo.cover, draw.cover, draw.cover_tried, boxed);
        if let Some(nr) = geo.now_reading {
            draw_text(nr.x, nr.y, "Now reading", small_bold, nr.w, ink);
        }
        if let Some(title_area) = geo.title {
            let wrap =
                text::wrap_two_lines(&book.title, title_area.w, |line| body_bold.text_width(line));
            draw_wrapped_lines(
                title_area.x,
                title_area.y,
                title_area.w,
                body_bold,
                body_bold.line_height(),
                &book.title,
                wrap,
                ink,
            );
        }
        if draw.settings.series
            && let Some(series_area) = geo.series
        {
            draw_hero_series(series_area, &book.series, small, small.line_height(), ink);
        }
        if draw.settings.author
            && let Some(author_area) = geo.author
        {
            draw_text(
                author_area.x,
                author_area.y,
                &book.author,
                small,
                author_area.w,
                ink,
            );
        }
        if draw.settings.progress
            && let (Some(pct_area), Some(bar)) = (geo.percent, geo.bar)
        {
            let mut pct_buf = text::Buf::<24>::new();
            pct_buf.progress(book.percent);
            let pct = pct_buf.as_str();
            let mark = progress_mark(book.percent);
            if book.percent < 0 {
                draw_dash(pct_area, ink);
            } else if mark != ProgressMark::Read {
                // At 100% (read check) the legend above the bar is hidden;
                // the full progress bar carries the finished state.
                draw_centered_x(
                    pct_area.x, pct_area.w, pct_area.y, pct, small_bold, pct_area.w, ink,
                );
            }
            progress_bar(bar, book.percent, ink);
            xpui::describe!(
                "progress",
                rect(bar),
                "Reading progress",
                "value" => pct
            );
        }
        xpui::describe!(
            "row",
            rect(geo.card),
            "Current book",
            "title" => book.title.as_str(),
            "series" => book.series.as_str(),
            "selected" => if draw.hero_focused { "yes" } else { "no" }
        );
    } else {
        if let Some(t) = geo.empty_title {
            draw_centered(t, "No current book yet", body_bold, ink);
        }
        if let Some(s) = geo.empty_subtitle {
            draw_centered(s, "Open a book to see it here", small, ink);
        }
        xpui::describe!(
            "row",
            rect(geo.card),
            "Current book",
            "state" => "empty",
            "title" => "",
            "series" => "",
            "selected" => "no"
        );
    }
    if let Some(notice) = draw.notice {
        let font = if draw.notice_bold { small_bold } else { small };
        let full_right = geo.card.right() - 8;
        let last_content = geo
            .author
            .or(geo.series)
            .or(geo.title)
            .or(geo.now_reading)
            .or(geo.empty_subtitle);
        let next_blocker = geo.percent.map(|p| p.y).unwrap_or(geo.card.bottom() - 8);
        let mut placed = false;
        if let Some(last) = last_content {
            let y = last.bottom() + 4;
            if y + small.line_height() <= next_blocker {
                let left = geo.text_x;
                let room = (full_right - left).max(0);
                let natural = font.text_width(notice);
                if room > 0 && natural <= room {
                    draw_text_raw(full_right - natural, y, notice, font, ink);
                    placed = true;
                } else if room > 0 {
                    draw_text(left, y, notice, font, room, ink);
                    placed = true;
                }
            }
        }
        if !placed {
            let line = geo
                .date
                .or(geo.greeting)
                .or(geo.now_reading)
                .unwrap_or(rect_i(
                    geo.card.x,
                    geo.card.y + 8,
                    geo.card.w,
                    small.line_height(),
                ));
            let right = geo.corner.map(|c| c.x - 8).unwrap_or(full_right);
            let base_text = if geo.date.is_some() {
                Some(draw.date)
            } else if geo.greeting.is_some() {
                Some(draw.greeting)
            } else if geo.now_reading.is_some() && draw.book.is_some() {
                Some("Now reading")
            } else {
                None
            };
            let used = base_text
                .map(|text| font.text_width(text).max(0) + 8)
                .unwrap_or(0);
            let left = geo.text_x + used;
            let room = (right - left).max(0);
            if room > 0 {
                let natural = font.text_width(notice);
                if natural <= room {
                    draw_text_raw(right - natural, line.y, notice, font, ink);
                } else {
                    draw_text(left, line.y, notice, font, room, ink);
                }
            }
        }
    }
    if let Some(corner) = geo.corner {
        if boxed {
            if draw.corner_focused {
                Renderer::fill_shape(rect(corner), Shape::Rounded(16), Ink::White);
                sliders_glyph(corner, Ink::Black);
            } else {
                outline_rounded(corner, 16, 2, Ink::White, Ink::Black);
                sliders_glyph(corner, Ink::White);
            }
        } else if draw.corner_focused {
            Renderer::fill_shape(rect(corner), Shape::Rounded(16), Ink::Black);
            sliders_glyph(corner, Ink::White);
        } else {
            outline_rounded(corner, 16, 2, Ink::Black, Ink::White);
            sliders_glyph(corner, Ink::Black);
        }
        xpui::describe!(
            "button",
            rect(corner),
            "Customize",
            "style" => "icon",
            "focus" => if draw.corner_focused { "yes" } else { "no" }
        );
    }
}

fn draw_flipped_series(x: i32, y: i32, width: i32, series: &str, font: Font, ink: Ink) {
    if width <= 0 || series.is_empty() {
        return;
    }
    let (name, suffix) = split_meta_right(series);
    if suffix.is_empty() {
        draw_text(x, y, name, font, width, ink);
        return;
    }
    let suffix_natural = font.text_width(suffix).max(0);
    let suffix_w = suffix_natural.min(width);
    if suffix_natural <= width {
        draw_text_raw(x, y, suffix, font, ink);
    } else {
        draw_text(x, y, suffix, font, width, ink);
        return;
    }
    let dot_x = x + suffix_w + 4;
    let dot_side = 5;
    if dot_x + dot_side + 4 >= x + width {
        return;
    }
    draw_meta_dot(dot_x, y, font, ink);
    let name_x = dot_x + dot_side + 4;
    let room = (x + width - name_x).max(0);
    draw_text(name_x, y, name, font, room, ink);
}

/// Shelf row subtitle `Author · #N · Series` (author first, then the flipped
/// series), truncating cleanly inside `width` without missing-dot glyphs.
fn draw_author_flipped_series_line(
    x: i32,
    y: i32,
    width: i32,
    author: &str,
    series: &str,
    font: Font,
    ink: Ink,
) {
    if width <= 0 {
        return;
    }
    let (name, suffix) = split_meta_right(series);
    if suffix.is_empty() {
        if author.is_empty() {
            draw_flipped_series(x, y, width, series, font, ink);
        } else {
            draw_meta_line(x, y, width, author, series, font, ink);
        }
        return;
    }
    if author.is_empty() {
        draw_flipped_series(x, y, width, series, font, ink);
        return;
    }
    let author_w = font.text_width(author).max(0);
    let suffix_w = font.text_width(suffix).max(0);
    let name_w = font.text_width(name).max(0);
    let right_natural = suffix_w + 13 + name_w;
    let right_w = right_natural.min(width / 2).max(0);
    let left_room = (width - right_w - 13).max(0);
    let left_w = author_w.min(left_room);
    if author_w <= left_room {
        draw_text_raw(x, y, author, font, ink);
    } else {
        draw_text(x, y, author, font, left_room, ink);
    }
    let dot_x = x + left_w + 4;
    let dot_side = 5;
    if dot_x + dot_side + 4 + 8 > x + width {
        return;
    }
    draw_meta_dot(dot_x, y, font, ink);
    let right_x = dot_x + dot_side + 4;
    let remaining = (x + width - right_x).max(0);
    draw_flipped_series(right_x, y, remaining, series, font, ink);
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

pub fn draw_glyph(glyph: Glyph, area: RectI, ink: Ink) {
    let shared = match glyph {
        Glyph::Customize => {
            // Same 28x26 sliders drawing as the Hero's 56x56 corner button,
            // centered inside the smaller 32x32/28x28 shortcut icon box.
            let button = rect_i(
                area.x + (area.w - 56) / 2,
                area.y + (area.h - 56) / 2,
                56,
                56,
            );
            sliders_glyph(button, ink);
            return;
        }
        Glyph::Settings => BuiltinGlyph::Settings,
        Glyph::Transfer => BuiltinGlyph::Transfer,
        Glyph::Explorer => BuiltinGlyph::Explorer,
        Glyph::Plugins => BuiltinGlyph::Plugins,
        Glyph::Library => BuiltinGlyph::Library,
        Glyph::Stats => BuiltinGlyph::Stats,
        Glyph::Plugin => BuiltinGlyph::Plugin,
    };
    draw_builtin(shared, area, ink);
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

#[derive(Clone)]
pub struct HomeView<'a> {
    pub metrics: Metrics,
    pub modules: u8,
    pub module_order: [u8; 3],
    pub hero_settings: HeroSettings,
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
    pub shortcuts_boxed: bool,
    #[cfg(feature = "inspect")]
    pub snapshot_probe: &'a str,
    pub measured: Size,
}

impl<'a> HomeView<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        metrics: Metrics,
        modules: u8,
        module_order: [u8; 3],
        hero_settings: HeroSettings,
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
        shortcuts_boxed: bool,
    ) -> HomeView<'a> {
        HomeView {
            metrics,
            modules,
            module_order,
            hero_settings,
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
            shortcuts_boxed,
            #[cfg(feature = "inspect")]
            snapshot_probe: "",
            measured: Size::ZERO,
        }
    }

    fn layout(&self, origin: Point) -> HomeLayout {
        let width = self.measured.width.max(0);
        let height = self.measured.height.max(0);
        let metrics = Metrics::new(width, height, self.metrics.body_lh, self.metrics.small_lh)
            .with_inset_top(self.metrics.inset_top);
        let corner = !crate::entries::customize_shortcut_visible(self.entries);
        let hero = hero_layout_spec(
            metrics,
            self.current,
            self.hero_settings,
            self.greeting,
            self.date,
            corner,
        );
        let spec = HomeSpec {
            metrics,
            modules: self.modules,
            module_order: self.module_order,
            hero,
            shortcuts_boxed: self.shortcuts_boxed,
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
    shift(&mut l.hero);
    l.hero_geo.shift(origin.x, origin.y);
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

        let notice = self.notice.or(if self.omitted {
            Some("Some shortcuts omitted")
        } else {
            None
        });

        // Single mandatory Hero module: optional greeting/date/separator,
        // corner Customize button, 157x236 cover, book details, centered
        // percent and progress bar (or compact empty state).
        if !layout.hero_geo.card.empty() {
            let draw = HeroDraw {
                book: self.current,
                cover: self.cover_home,
                cover_tried: self.cover_home_tried,
                greeting: self.greeting,
                date: self.date,
                settings: self.hero_settings,
                hero_focused: self.focus == Some(Focus::Hero),
                corner_focused: self.focus == Some(Focus::Customize),
                notice,
                notice_bold: self.notice.is_some(),
            };
            draw_hero(&layout.hero_geo, &draw);
        }
        #[cfg(feature = "inspect")]
        if !self.snapshot_probe.is_empty() {
            xpui::describe!(
                "image",
                rect(rect_i(0, 0, 1, 1)),
                "Snapshot probe",
                "state" => self.snapshot_probe
            );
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
            let tab_font = small.bold();
            let labels: [&str; 3] = core::array::from_fn(|i| {
                let seg = tabs.segments[i];
                fitted_label(TABS[i], tab_font, (seg.w - 8).max(0)).0
            });
            let focused = match self.focus {
                Some(Focus::ShelfTab(i)) => Some(usize::from(i)),
                _ => None,
            };
            draw_tabs(
                &tabs,
                &labels,
                tab_font,
                usize::from(self.shelf_tab),
                focused,
            );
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
                    let has_progress = row.mark != ProgressMark::None;
                    let progress_natural = if !has_progress {
                        0
                    } else if row.mark == ProgressMark::Read {
                        CHECKMARK_W
                    } else {
                        progress_font.text_width(&row.badge)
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
                            draw_flipped_series(
                                text_x,
                                subtitle_y,
                                subtitle_w,
                                &row.series,
                                small,
                                ink,
                            );
                        } else {
                            draw_author_flipped_series_line(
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
                        // border/pill/padding/background; finished books use
                        // the compact vector checkmark instead of "Read".
                        if row.mark == ProgressMark::Read {
                            draw_checkmark(
                                rect_i(
                                    progress_x,
                                    y_title + (body_bold.line_height() - CHECKMARK_H).max(0) / 2,
                                    progress_w,
                                    CHECKMARK_H,
                                ),
                                ink,
                            );
                        } else if progress_natural <= progress_w {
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
                            let (name, suffix) = split_meta_right(&row.series);
                            if suffix.is_empty() {
                                subtitle.push_str(name);
                            } else {
                                subtitle.push_str(suffix);
                                subtitle.push_str(" · ");
                                subtitle.push_str(name);
                            }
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
        // boxed mode wraps the same rows in one outer outline with internal rules.
        if !layout.entries.empty() {
            xpui::describe!(
                "list",
                rect(layout.entries),
                "Shortcuts",
                "boxed" => if self.shortcuts_boxed { "yes" } else { "no" }
            );
            let boxed = self.shortcuts_boxed;
            let (rects, count, box_geom) = if boxed {
                let geom = layout::shortcut_box_geometry(
                    layout.deck,
                    layout.deck_box_row_h,
                    self.visible.len(),
                );
                (geom.tiles, geom.tile_count, Some(geom))
            } else {
                let (rects, count) =
                    layout::shortcut_tiles(layout.deck, layout.deck_tile_h, self.visible.len());
                (rects, count, None)
            };
            let pad_y = if boxed { layout::SHORTCUT_BOX_PAD_Y } else { 5 };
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
                    if let Some(geom) = box_geom {
                        let inner = inset_rect(
                            geom.box_rect,
                            layout::SHORTCUT_BOX_BORDER,
                            layout::SHORTCUT_BOX_BORDER,
                        );
                        let inner_radius =
                            (layout::SHORTCUT_BOX_RADIUS - layout::SHORTCUT_BOX_BORDER).max(0);
                        Renderer::clip(rect(tile));
                        Renderer::fill_shape(rect(inner), Shape::Rounded(inner_radius), Ink::Black);
                        Renderer::clear_clip();
                    } else {
                        Renderer::fill_shape(rect(tile), Shape::Rounded(16), Ink::Black);
                    }
                } else if box_geom.is_none() {
                    outline_rounded(tile, 16, 2, Ink::Black, Ink::White);
                }
                let icon_box = rect_i(tile.x + (tile.w - 32) / 2, tile.y + pad_y, 32, 32);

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
                let label_y = tile.y + pad_y + 32 + 2;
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
            if let Some(geom) = box_geom {
                for divider in geom.col_dividers.iter().take(geom.col_divider_count) {
                    Renderer::fill_shape(rect(*divider), Shape::Rect, Ink::Black);
                }
                if let Some(rule) = geom.row_divider {
                    Renderer::fill_shape(rect(rule), Shape::Rect, Ink::Black);
                }
                Renderer::stroke_shape(
                    rect(geom.box_rect),
                    Shape::Rounded(layout::SHORTCUT_BOX_RADIUS),
                    layout::SHORTCUT_BOX_BORDER,
                    Ink::Black,
                );
            }
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let layout = self.layout(origin);
        if !layout.hero_geo.card.empty() {
            if self.current.is_some() {
                out.declare(
                    rect(layout.hero_geo.card),
                    InputMask::TAP,
                    Trigger::Message(Msg::HeroTap),
                );
            }
            if let Some(corner) = layout.hero_geo.corner {
                out.declare(
                    rect(corner),
                    InputMask::TAP,
                    Trigger::Message(Msg::CustomizeTap),
                );
            }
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
            if self.shortcuts_boxed {
                let geom = layout::shortcut_box_geometry(
                    layout.deck,
                    layout.deck_box_row_h,
                    self.visible.len(),
                );
                for (visible_index, tile) in geom.tiles.iter().enumerate().take(geom.tile_count) {
                    out.declare(
                        rect(*tile),
                        InputMask::TAP,
                        Trigger::Message(Msg::DeckTap(visible_index)),
                    );
                }
            } else {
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
    pub modules: u8,
    pub module_order: [u8; 3],
    pub focus: Option<Focus>,
    pub measured: Size,
}

struct CustomizeLayout {
    full: RectI,
    status: RectI,
    back: RectI,
    title: RectI,
    done: RectI,
    head: RectI,
    rows: [RectI; 4],
    preview_button: RectI,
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
        let head = rect_i(
            m.content_x + ox,
            header.bottom() + 12,
            m.content_w,
            m.small_lh,
        );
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
        let _ = bottom;
        CustomizeLayout {
            full,
            status,
            back,
            title,
            done,
            head,
            rows,
            preview_button,
        }
    }

    fn draw_module_rows(&self, layout: &CustomizeLayout) {
        let body = Font::ui();
        let body_bold = body.bold();
        let small = Font::ui_small();

        // Fixed-first Hero row: lock + Always shown, only the settings gear.
        let row = layout.rows[0];
        outline_rounded(row, 16, 2, Ink::Black, Ink::White);
        let marker = rect_i(row.x + 12, row.y + (row.h - 30) / 2, 30, 30);
        Renderer::fill_shape(rect(marker), Shape::Rounded(9), Ink::Black);
        lock_glyph(marker, Ink::White);
        let text_x = marker.right() + 12;
        let gear = layout::row_action(row);
        let text_w = (gear.x - 8 - text_x).max(0);
        let block_h = body.line_height() + small.line_height();
        let y = row.y + (row.h - block_h).max(0) / 2;
        draw_text(text_x, y, "Hero", body_bold, text_w, Ink::Black);
        draw_text(
            text_x,
            y + body.line_height(),
            "Always shown",
            small,
            text_w,
            Ink::Black,
        );
        let gear_focused = self.focus == Some(Focus::HeroSettings);
        if gear_focused {
            Renderer::fill_shape(rect(gear), Shape::Rounded(14), Ink::Black);
            draw_glyph(Glyph::Settings, gear, Ink::White);
        } else {
            outline_rounded(gear, 14, 2, Ink::Black, Ink::White);
            draw_glyph(Glyph::Settings, gear, Ink::Black);
        }
        xpui::describe!(
            "button",
            rect(gear),
            "Hero settings",
            "style" => "icon",
            "focus" => if gear_focused { "yes" } else { "no" }
        );
        xpui::describe!(
            "row",
            rect(row),
            "Hero",
            "policy" => "always shown",
            "fixed" => "yes"
        );

        let order = self.module_order;
        for (pos, &id) in order.iter().enumerate() {
            let row = layout.rows[pos + 1];
            let label = match id {
                ORDER_READING_PULSE => "Reading pulse",
                ORDER_LIBRARY => "Library",
                _ => "Shortcuts",
            };
            let optional = id != ORDER_SHORTCUTS;
            let checked = if id == ORDER_READING_PULSE {
                self.modules & MODULE_STATS != 0
            } else if id == ORDER_LIBRARY {
                self.modules & MODULE_LIBRARY != 0
            } else {
                false
            };
            let focused = optional && self.focus == Some(Focus::ModuleToggle(id));
            let ink = if focused { Ink::White } else { Ink::Black };
            if focused {
                Renderer::fill_shape(rect(row), Shape::Rounded(16), Ink::Black);
            } else {
                outline_rounded(row, 16, 2, Ink::Black, Ink::White);
            }
            let (up, down, gear) = layout::module_actions_with_settings(row, pos, 3, !optional);
            let action_left = [up, down, gear]
                .into_iter()
                .flatten()
                .map(|r| r.x)
                .min()
                .unwrap_or(row.right());
            let marker = rect_i(row.x + 12, row.y + (row.h - 30) / 2, 30, 30);
            let text_x = marker.right() + 12;
            let text_w = (action_left - 8 - text_x).max(0);
            if optional {
                checkbox_box(marker, checked, focused, false);
                xpui::describe!(
                    "checkbox",
                    rect(marker),
                    label,
                    "state" => if checked { "checked" } else { "unchecked" },
                    "focus" => if focused { "yes" } else { "no" }
                );
            } else {
                Renderer::fill_shape(rect(marker), Shape::Rounded(9), Ink::Black);
                lock_glyph(marker, Ink::White);
            }
            let block_h = body.line_height() + small.line_height();
            let y = row.y + (row.h - block_h).max(0) / 2;
            if optional {
                let hint = match id {
                    ORDER_READING_PULSE => "Streak, today and week strip",
                    _ => "Added, Recent and Pinned shelves",
                };
                draw_text(text_x, y, label, body_bold, text_w, ink);
                draw_text(text_x, y + body.line_height(), hint, small, text_w, ink);
            } else {
                draw_text(text_x, y, label, body_bold, text_w, Ink::Black);
                draw_text(
                    text_x,
                    y + body.line_height(),
                    "Always shown",
                    small,
                    text_w,
                    Ink::Black,
                );
                xpui::describe!(
                    "row",
                    rect(row),
                    label,
                    "policy" => "always shown",
                    "fixed" => "yes"
                );
            }
            if let Some(up) = up {
                self.draw_module_arrow(up, true, id, label);
            }
            if let Some(down) = down {
                self.draw_module_arrow(down, false, id, label);
            }
            if let Some(gear) = gear {
                let gear_focused = self.focus == Some(Focus::ShortcutsSettings);
                if gear_focused {
                    Renderer::fill_shape(rect(gear), Shape::Rounded(14), Ink::Black);
                    draw_glyph(Glyph::Settings, gear, Ink::White);
                } else {
                    outline_rounded(gear, 14, 2, Ink::Black, Ink::White);
                    draw_glyph(Glyph::Settings, gear, Ink::Black);
                }
                xpui::describe!(
                    "button",
                    rect(gear),
                    "Shortcuts settings",
                    "style" => "icon",
                    "focus" => if gear_focused { "yes" } else { "no" }
                );
            }
        }
    }

    fn draw_module_arrow(&self, arrow: RectI, up: bool, id: u8, label: &str) {
        let _ = label;
        let focus = if up {
            Focus::ModuleUp(id)
        } else {
            Focus::ModuleDown(id)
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
            let mut desc = String::new();
            desc.push_str("Move ");
            desc.push_str(label);
            desc.push(' ');
            desc.push_str(if up { "up" } else { "down" });
            xpui::describe!(
                "button",
                rect(arrow),
                desc.as_str(),
                "style" => "icon",
                "focus" => if focused { "yes" } else { "no" }
            );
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
        let small = Font::ui_small();
        let body_bold = Font::ui().bold();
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
        let block_h = body_bold.line_height() + small.line_height();
        let y = title.y + (title.h - block_h).max(0) / 2;
        draw_text(title.x, y, "Customize", body_bold, title.w, Ink::Black);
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
            title.w,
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

        let shown = crate::entries::optional_modules_shown(self.modules);
        let mut left_buf = text::Buf::<32>::new();
        left_buf.optional_count_left(shown, 2);
        draw_text(
            layout.head.x,
            layout.head.y,
            left_buf.as_str(),
            small,
            layout.head.w,
            Ink::Black,
        );
        self.draw_module_rows(&layout);
        self.draw_preview_button(&layout);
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
        out.declare(
            rect(layout::row_action(layout.rows[0])),
            InputMask::TAP,
            Trigger::Message(Msg::HeroSettingsTap),
        );
        let order = self.module_order;
        for (pos, &id) in order.iter().enumerate() {
            let row = layout.rows[pos + 1];
            let has_settings = id == ORDER_SHORTCUTS;
            let (up, down, gear) = layout::module_actions_with_settings(row, pos, 3, has_settings);
            if id != ORDER_SHORTCUTS {
                let action_left = [up, down, gear]
                    .into_iter()
                    .flatten()
                    .map(|r| r.x)
                    .min()
                    .unwrap_or(row.right());
                let toggle_w = (action_left - 4 - row.x).max(0);
                if toggle_w > 0 {
                    out.declare(
                        rect(rect_i(row.x, row.y, toggle_w, row.h)),
                        InputMask::TAP,
                        Trigger::Message(Msg::ModuleToggleTap(id)),
                    );
                }
            }
            if let Some(up) = up {
                out.declare(
                    rect(up),
                    InputMask::TAP,
                    Trigger::Message(Msg::ModuleMoveTap {
                        index: pos,
                        up: true,
                    }),
                );
            }
            if let Some(down) = down {
                out.declare(
                    rect(down),
                    InputMask::TAP,
                    Trigger::Message(Msg::ModuleMoveTap {
                        index: pos,
                        up: false,
                    }),
                );
            }
            if let Some(gear) = gear {
                out.declare(
                    rect(gear),
                    InputMask::TAP,
                    Trigger::Message(Msg::ShortcutsSettingsTap),
                );
            }
        }
        out.declare(
            rect(layout.preview_button),
            InputMask::TAP,
            Trigger::Message(Msg::PreviewTap),
        );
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
// Shortcuts settings screen (opened from the Shortcuts row gear)
// -------------------------------------------------------------------------

pub struct ShortcutsSettingsView<'a> {
    pub metrics: Metrics,
    pub status: &'a text::Status,
    pub save_notice: bool,
    pub entries: &'a [Entry],
    pub visible_count: usize,
    pub shortcuts_boxed: bool,
    pub tab: u8,
    pub focus: Option<Focus>,
    pub scroll: i32,
    pub measured: Size,
}

struct ShortcutsSettingsLayout {
    full: RectI,
    status: RectI,
    back: RectI,
    title: RectI,
    done: RectI,
    tabs: RectI,
    head: RectI,
    list: RectI,
    row_h: i32,
    row_gap: i32,
    max_scroll: i32,
}

impl<'a> ShortcutsSettingsView<'a> {
    fn layout(&self, origin: Point) -> ShortcutsSettingsLayout {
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
        let tabs = rect_i(m.content_x + ox, header.bottom() + 8, m.content_w, 56);
        let head = rect_i(m.content_x + ox, tabs.bottom() + 8, m.content_w, m.small_lh);
        let list_y = head.bottom() + 6;
        let list = rect_i(
            m.content_x + ox,
            list_y,
            m.content_w,
            (oy + height - bottom - list_y).max(0),
        );
        let row_h = layout::entry_row_h(m.body_lh, m.small_lh);
        let row_gap = 4;
        let total = layout::entries_content_height(self.entries.len(), row_h, row_gap);
        let max_scroll = layout::max_scroll(total, list.h);
        ShortcutsSettingsLayout {
            full,
            status,
            back,
            title,
            done,
            tabs,
            head,
            list,
            row_h,
            row_gap,
            max_scroll,
        }
    }

    fn entry_row_rect(&self, layout: &ShortcutsSettingsLayout, index: usize) -> RectI {
        let base_y = layout.list.y - self.scroll.min(layout.max_scroll.max(0));
        rect_i(
            layout.list.x,
            base_y + index as i32 * (layout.row_h + layout.row_gap),
            layout.list.w,
            layout.row_h,
        )
    }

    fn setting_row_rect(&self, layout: &ShortcutsSettingsLayout, index: usize) -> RectI {
        rect_i(
            layout.list.x,
            layout.list.y + index as i32 * (layout.row_h + 8),
            layout.list.w,
            layout.row_h.max(layout::MIN_TOUCH),
        )
    }

    fn draw_count_line(
        &self,
        layout: &ShortcutsSettingsLayout,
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

    fn draw_entry_rows(&self, layout: &ShortcutsSettingsLayout) {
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

    fn draw_settings_rows(&self, layout: &ShortcutsSettingsLayout) {
        let body_bold = Font::ui().bold();
        let small = Font::ui_small();
        Renderer::clip(rect(layout.list));
        let row = self.setting_row_rect(layout, 0);
        if row.bottom() <= layout.list.y || row.y >= layout.list.bottom() {
            Renderer::clear_clip();
            return;
        }
        let focused = self.focus == Some(Focus::ShortcutsSetting(0));
        let ink = if focused { Ink::White } else { Ink::Black };
        if focused {
            Renderer::fill_shape(rect(row), Shape::Rounded(16), Ink::Black);
        } else {
            outline_rounded(row, 16, 2, Ink::Black, Ink::White);
        }
        let marker = rect_i(row.x + 12, row.y + (row.h - 30) / 2, 30, 30);
        checkbox_box(marker, self.shortcuts_boxed, focused, false);
        xpui::describe!(
            "checkbox",
            rect(marker),
            "Boxed",
            "state" => if self.shortcuts_boxed { "checked" } else { "unchecked" },
            "focus" => if focused { "yes" } else { "no" }
        );
        let text_x = marker.right() + 12;
        let text_w = (row.right() - 16 - text_x).max(0);
        let hint = "One outline, internal dividers";
        let block_h = body_bold.line_height() + small.line_height();
        let ty = row.y + (row.h - block_h).max(0) / 2;
        draw_text(text_x, ty, "Boxed", body_bold, text_w, ink);
        draw_text(
            text_x,
            ty + body_bold.line_height(),
            hint,
            small,
            text_w,
            ink,
        );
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

impl Node<Msg> for ShortcutsSettingsView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        let small = Font::ui_small();
        let body_bold = Font::ui().bold();
        Renderer::fill_shape(rect(layout.full), Shape::Rect, Ink::White);
        crate::status_bar::draw_status_bar(layout.status, self.status);
        let back_focused = self.focus == Some(Focus::ShortcutsSettingsBack);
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
        let block_h = body_bold.line_height() + small.line_height();
        let y = title.y + (title.h - block_h).max(0) / 2;
        draw_text(title.x, y, "Shortcuts", body_bold, title.w, Ink::Black);
        let sub = if self.save_notice {
            "Couldn't save layout"
        } else {
            "Module settings"
        };
        draw_text(
            title.x,
            y + body_bold.line_height(),
            sub,
            small,
            title.w,
            Ink::Black,
        );
        let done_focused = self.focus == Some(Focus::ShortcutsSettingsDone);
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
        let tabs = tabs_geometry::<2>(layout.tabs);
        let tab_font = Font::ui_small().bold();
        let tab_labels: [&str; 2] = core::array::from_fn(|i| {
            let seg = tabs.segments[i];
            fitted_label(SHORTCUTS_SETTINGS_TABS[i], tab_font, (seg.w - 8).max(0)).0
        });
        let focused_tab = match self.focus {
            Some(Focus::ShortcutsTab(i)) => Some(usize::from(i)),
            _ => None,
        };
        let active_tab = usize::from(self.tab % 2);
        draw_tabs(&tabs, &tab_labels, tab_font, active_tab, focused_tab);
        xpui::describe!(
            "tabs",
            rect(layout.tabs),
            SHORTCUTS_SETTINGS_TABS[active_tab],
            "focus" => match self.focus {
                Some(Focus::ShortcutsTab(0)) => "shortcuts",
                Some(Focus::ShortcutsTab(_)) => "settings",
                _ => "none",
            }
        );
        if self.tab == 0 {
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
        } else {
            self.draw_settings_rows(&layout);
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let layout = self.layout(origin);
        out.declare(
            rect(layout.back),
            InputMask::TAP,
            Trigger::Message(Msg::ShortcutsSettingsBackTap),
        );
        out.declare(
            rect(layout.done),
            InputMask::TAP,
            Trigger::Message(Msg::ShortcutsSettingsDoneTap),
        );
        let tabs = tabs_geometry::<2>(layout.tabs);
        for (i, hit) in tabs.hits.iter().enumerate() {
            out.declare(
                rect(*hit),
                InputMask::TAP,
                Trigger::Message(Msg::ShortcutsTabTap(i as u8)),
            );
        }
        let clip = layout.list;
        if self.tab != 0 {
            if self.tab == 1 {
                let row = self.setting_row_rect(&layout, 0);
                out.declare(
                    rect(row),
                    InputMask::TAP,
                    Trigger::Message(Msg::ShortcutsSettingTap(0)),
                );
            }
            return;
        }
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
                (actions.rename.bottom().min(clip.bottom()) - actions.rename.y.max(clip.y)).max(0),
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

impl View<Msg> for ShortcutsSettingsView<'_> {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

// -------------------------------------------------------------------------
// Hero settings screen (opened from the Hero row gear in Customize Modules)
// -------------------------------------------------------------------------

struct HeroSettingsLayout {
    full: RectI,
    status: RectI,
    back: RectI,
    title: RectI,
    done: RectI,
    rows: [RectI; 6],
}

pub struct HeroSettingsView<'a> {
    pub metrics: Metrics,
    pub status: &'a text::Status,
    pub save_notice: bool,
    pub hero: HeroSettings,
    pub focus: Option<Focus>,
    pub measured: Size,
}

impl<'a> HeroSettingsView<'a> {
    fn layout(&self, origin: Point) -> HeroSettingsLayout {
        let width = self.measured.width.max(0);
        let height = self.measured.height.max(0);
        let m = Metrics::new(width, height, self.metrics.body_lh, self.metrics.small_lh)
            .with_inset_top(self.metrics.inset_top);
        let ox = origin.x;
        let oy = origin.y;
        let full = rect_i(ox, oy, width, height);
        let top = 8;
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
        let row_h = layout::entry_row_h(m.body_lh, m.small_lh).max(60);
        let gap = 8;
        let mut rows = [RectI::default(); 6];
        for (i, row) in rows.iter_mut().enumerate() {
            *row = rect_i(
                m.content_x + ox,
                header.bottom() + 16 + i as i32 * (row_h + gap),
                m.content_w,
                row_h,
            );
        }
        HeroSettingsLayout {
            full,
            status,
            back,
            title,
            done,
            rows,
        }
    }
}

impl Node<Msg> for HeroSettingsView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        let small = Font::ui_small();
        let body_bold = Font::ui().bold();
        Renderer::fill_shape(rect(layout.full), Shape::Rect, Ink::White);
        crate::status_bar::draw_status_bar(layout.status, self.status);
        let back_focused = self.focus == Some(Focus::HeroSettingsBack);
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
        let block_h = body_bold.line_height() + small.line_height();
        let y = title.y + (title.h - block_h).max(0) / 2;
        draw_text(title.x, y, "Hero", body_bold, title.w, Ink::Black);
        let sub = if self.save_notice {
            "Couldn't save layout"
        } else {
            "Module settings"
        };
        draw_text(
            title.x,
            y + body_bold.line_height(),
            sub,
            small,
            title.w,
            Ink::Black,
        );
        let done_focused = self.focus == Some(Focus::HeroSettingsDone);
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

        let values = [
            self.hero.greeting,
            self.hero.date,
            self.hero.series,
            self.hero.author,
            self.hero.progress,
            self.hero.boxed,
        ];
        for i in 0..6 {
            let row = layout.rows[i];
            let focused = self.focus == Some(Focus::HeroSetting(i));
            let ink = if focused { Ink::White } else { Ink::Black };
            if focused {
                Renderer::fill_shape(rect(row), Shape::Rounded(16), Ink::Black);
            } else {
                outline_rounded(row, 16, 2, Ink::Black, Ink::White);
            }
            let text_x = row.x + 16;
            let pill = rect_i(row.right() - 16 - 52, row.y + (row.h - 26) / 2, 52, 26);
            let text_w = (pill.x - 12 - text_x).max(0);
            let hint = HERO_SETTING_HINTS[i];
            let block_h = body_bold.line_height()
                + if hint.is_empty() {
                    0
                } else {
                    small.line_height()
                };
            let ty = row.y + (row.h - block_h).max(0) / 2;
            draw_text(text_x, ty, HERO_SETTING_LABELS[i], body_bold, text_w, ink);
            if !hint.is_empty() {
                draw_text(
                    text_x,
                    ty + body_bold.line_height(),
                    hint,
                    small,
                    text_w,
                    ink,
                );
            }
            // Ink-only toggle pill: outlined white/black off, solid on.
            let on = values[i];
            let knob_r = 9;
            let cy = pill.y + pill.h / 2;
            if focused {
                // Black focused row: invert the pill colors for contrast.
                if on {
                    Renderer::fill_shape(rect(pill), Shape::Rounded(13), Ink::White);
                    Renderer::fill_shape(
                        Rect::new(
                            pill.right() - 13 - knob_r,
                            cy - knob_r,
                            knob_r * 2,
                            knob_r * 2,
                        ),
                        Shape::Circle,
                        Ink::Black,
                    );
                } else {
                    outline_rounded(pill, 13, 2, Ink::White, Ink::Black);
                    Renderer::fill_shape(
                        Rect::new(pill.x + 13 - knob_r, cy - knob_r, knob_r * 2, knob_r * 2),
                        Shape::Circle,
                        Ink::White,
                    );
                }
            } else if on {
                Renderer::fill_shape(rect(pill), Shape::Rounded(13), Ink::Black);
                Renderer::fill_shape(
                    Rect::new(
                        pill.right() - 13 - knob_r,
                        cy - knob_r,
                        knob_r * 2,
                        knob_r * 2,
                    ),
                    Shape::Circle,
                    Ink::White,
                );
            } else {
                outline_rounded(pill, 13, 2, Ink::Black, Ink::White);
                Renderer::fill_shape(
                    Rect::new(pill.x + 13 - knob_r, cy - knob_r, knob_r * 2, knob_r * 2),
                    Shape::Circle,
                    Ink::Black,
                );
            }
            xpui::describe!(
                "checkbox",
                rect(pill),
                HERO_SETTING_LABELS[i],
                "state" => if on { "checked" } else { "unchecked" },
                "focus" => if focused { "yes" } else { "no" }
            );
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let layout = self.layout(origin);
        out.declare(
            rect(layout.back),
            InputMask::TAP,
            Trigger::Message(Msg::HeroSettingsBackTap),
        );
        out.declare(
            rect(layout.done),
            InputMask::TAP,
            Trigger::Message(Msg::HeroSettingsDoneTap),
        );
        for (i, row) in layout.rows.iter().enumerate() {
            out.declare(
                rect(*row),
                InputMask::TAP,
                Trigger::Message(Msg::HeroSettingTap(i)),
            );
        }
    }
}

impl View<Msg> for HeroSettingsView<'_> {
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
    pub module_order: [u8; 3],
    pub hero_settings: HeroSettings,
    pub status: &'a text::Status,
    pub greeting: &'a str,
    pub date: &'a str,
    pub current: Option<&'a CurrentBook>,
    pub cover: Option<&'a Cover>,
    pub cover_tried: bool,
    pub stats: &'a StatsState,
    pub shelves: &'a Shelves,
    pub shelf_tab: u8,
    pub entries: &'a [Entry],
    pub visible: &'a [usize],
    pub shortcuts_boxed: bool,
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
        let m = Metrics::new(
            screen_w,
            screen_h,
            self.metrics.body_lh,
            self.metrics.small_lh,
        )
        .with_inset_top(self.metrics.inset_top);
        let corner = !crate::entries::customize_shortcut_visible(self.entries);
        let spec = hero_layout_spec(
            m,
            self.current,
            self.hero_settings,
            self.greeting,
            self.date,
            corner,
        );
        let hero_pad = layout::hero_effective_pad(layout::HERO_PAD_BASE, spec.boxed);
        let book_h = layout::hero_height(&spec, &m, hero_pad);
        let stats_h = layout::pulse_strip_height(self.metrics.body_lh, self.metrics.small_lh);
        let lib_h = 100;
        let show_stats = self.modules & MODULE_STATS != 0;
        let show_library = self.modules & MODULE_LIBRARY != 0;
        let shown_modules = 1 + usize::from(show_stats) + usize::from(show_library);
        let shortcuts_h = (content.h
            - book_h
            - if show_stats { stats_h } else { 0 }
            - if show_library { lib_h } else { 0 }
            - shown_modules as i32 * gap)
            .max(80);
        let book = rect_i(content.x, content.y, content.w, book_h);
        let mut stats = RectI::default();
        let mut library = RectI::default();
        let mut shortcuts = RectI::default();
        let mut y = book.bottom();
        let order = {
            let candidate = self.module_order;
            let valid = candidate[0] < 3
                && candidate[1] < 3
                && candidate[2] < 3
                && candidate[0] != candidate[1]
                && candidate[0] != candidate[2]
                && candidate[1] != candidate[2];
            if valid {
                candidate
            } else {
                layout::MODULE_ORDER_DEFAULT
            }
        };
        for module in order {
            match module {
                ORDER_READING_PULSE if show_stats => {
                    y += gap;
                    stats = rect_i(content.x, y, content.w, stats_h);
                    y += stats_h;
                }
                ORDER_LIBRARY if show_library => {
                    y += gap;
                    library = rect_i(content.x, y, content.w, lib_h);
                    y += lib_h;
                }
                ORDER_SHORTCUTS => {
                    y += gap;
                    shortcuts = rect_i(content.x, y, content.w, shortcuts_h);
                    y += shortcuts_h;
                }
                _ => {}
            }
        }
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
        let m = Metrics::new(
            self.measured.width.max(0),
            self.measured.height.max(0),
            self.metrics.body_lh,
            self.metrics.small_lh,
        )
        .with_inset_top(self.metrics.inset_top);
        let corner = !crate::entries::customize_shortcut_visible(self.entries);
        let spec = hero_layout_spec(
            m,
            self.current,
            self.hero_settings,
            self.greeting,
            self.date,
            corner,
        );
        let hero_pad = layout::hero_effective_pad(layout::HERO_PAD_BASE, spec.boxed);
        let geo = layout::hero_geometry(&m, layout.book, hero_pad, &spec);
        let draw = HeroDraw {
            book: self.current,
            cover: self.cover,
            cover_tried: self.cover_tried,
            greeting: self.greeting,
            date: self.date,
            settings: self.hero_settings,
            hero_focused: false,
            corner_focused: false,
            notice: None,
            notice_bold: false,
        };
        draw_hero(&geo, &draw);
    }

    fn draw_stats(&self, layout: &PreviewLayout) {
        let slot = layout.stats;
        if slot.empty() {
            return;
        }
        draw_reading_pulse_strip(slot, self.stats, false);
    }

    fn draw_library(&self, layout: &PreviewLayout) {
        let slot = layout.library;
        if slot.empty() {
            return;
        }
        let small = Font::ui_small();
        let small_bold = small.bold();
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
        let labels: [&str; 3] = core::array::from_fn(|i| {
            let seg = tabs.segments[i];
            fitted_label(TABS[i], small_bold, (seg.w - 8).max(0)).0
        });
        draw_tabs(
            &tabs,
            &labels,
            small_bold,
            usize::from(self.shelf_tab),
            None,
        );
    }

    fn draw_shortcuts(&self, layout: &PreviewLayout) {
        let slot = layout.shortcuts;
        if slot.empty() {
            return;
        }
        xpui::describe!(
            "list",
            rect(slot),
            "Shortcuts",
            "boxed" => if self.shortcuts_boxed { "yes" } else { "no" }
        );
        let small = Font::ui_small();
        let small_bold = small.bold();
        let grid_y = slot.y;
        let tile_h = 64.max(32 + 2 + self.metrics.small_lh + 10);
        let box_row_h = layout::shortcut_box_row_h(self.metrics.small_lh);
        let visible_n = self.visible.len().min(crate::entries::MAX_SHORTCUTS);
        let boxed = self.shortcuts_boxed;
        let (tiles, count, box_geom, grid_bottom, pad_y) = if boxed {
            let geom = layout::shortcut_box_geometry(
                rect_i(slot.x, grid_y, slot.w, box_row_h),
                box_row_h,
                visible_n,
            );
            let bottom = if geom.tile_count > 0 {
                geom.box_rect.bottom()
            } else {
                grid_y
            };
            (
                geom.tiles,
                geom.tile_count,
                Some(geom),
                bottom,
                layout::SHORTCUT_BOX_PAD_Y,
            )
        } else {
            let deck = rect_i(slot.x, grid_y, slot.w, tile_h);
            let (tiles, count) = layout::shortcut_tiles(deck, tile_h, visible_n);
            let bottom = if count > 0 {
                let rows = layout::shortcut_row_count(count);
                grid_y + (rows - 1).max(0) * (tile_h + layout::SHORTCUT_ROW_GAP) + tile_h
            } else {
                grid_y
            };
            (tiles, count, None, bottom, 5)
        };
        for (vis_index, tile) in tiles.iter().enumerate().take(count) {
            let Some(&entry_index) = self.visible.get(vis_index) else {
                continue;
            };
            let Some(entry) = self.entries.get(entry_index) else {
                continue;
            };
            let tile = *tile;
            if !boxed {
                outline_rounded(tile, 16, 2, Ink::Black, Ink::White);
            }
            let icon_box = rect_i(tile.x + (tile.w - 32) / 2, tile.y + pad_y, 32, 32);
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
            let label_y = tile.y + pad_y + 32 + 2;
            let room = (tile.w - 6).max(0);
            let (label, font) = fitted_label(&entry.label, small_bold, room);
            draw_centered_x(tile.x, tile.w, label_y, label, font, room, Ink::Black);
        }
        if let Some(geom) = box_geom {
            for divider in geom.col_dividers.iter().take(geom.col_divider_count) {
                Renderer::fill_shape(rect(*divider), Shape::Rect, Ink::Black);
            }
            if let Some(rule) = geom.row_divider {
                Renderer::fill_shape(rect(rule), Shape::Rect, Ink::Black);
            }
            Renderer::stroke_shape(
                rect(geom.box_rect),
                Shape::Rounded(layout::SHORTCUT_BOX_RADIUS),
                layout::SHORTCUT_BOX_BORDER,
                Ink::Black,
            );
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
    pub shortcuts_boxed: bool,
    pub measured: Size,
}

impl<'a> SkeletonView<'a> {
    pub fn new(
        metrics: Metrics,
        status: &'a text::Status,
        greeting: &'a str,
        date: &'a str,
        shortcuts_boxed: bool,
    ) -> SkeletonView<'a> {
        SkeletonView {
            metrics,
            status,
            greeting,
            date,
            shortcuts_boxed,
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
        let hero = HeroSpec {
            has_book: true,
            greeting: false,
            date: true,
            title_lines: 1,
            series_lines: 1,
            author: true,
            progress: true,
            boxed: true,
            corner_button: true,
        };
        let spec = HomeSpec {
            metrics,
            modules: MODULES_ALL,
            module_order: MODULE_ORDER_DEFAULT,
            hero,
            shortcuts_boxed: self.shortcuts_boxed,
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

        let _ = self.greeting;
        if !layout.hero_geo.card.empty() {
            let geo = layout.hero_geo;
            outline_rounded(geo.card, 16, 2, Ink::Black, Ink::White);
            draw_cover_slot(geo.cover, None, false, false);
            if let Some(d) = geo.date {
                draw_text(d.x, d.y, self.date, small_bold, d.w, Ink::Black);
            }
            if let Some(t) = geo.title {
                let loading_y = t.y + (t.h - small_bold.line_height()).max(0) / 2;
                draw_text(
                    geo.text_x,
                    loading_y,
                    "Loading...",
                    small_bold,
                    geo.text_w,
                    Ink::Black,
                );
            }
            if let Some(corner) = geo.corner {
                outline_rounded(corner, 16, 2, Ink::Black, Ink::White);
                sliders_glyph(corner, Ink::Black);
            }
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
            let (cells, count, box_geom) = if layout.shortcuts_boxed {
                let geom = layout::shortcut_box_geometry(
                    layout.deck,
                    layout.deck_box_row_h,
                    crate::entries::MAX_SHORTCUTS,
                );
                (geom.tiles, geom.tile_count, Some(geom))
            } else {
                let (cells, count) = layout::shortcut_tiles(layout.deck, layout.deck_tile_h, 8);
                (cells, count, None)
            };
            for tile in cells.iter().take(count) {
                let tile = *tile;
                if box_geom.is_none() {
                    outline_rounded(tile, 16, 2, Ink::Black, Ink::White);
                }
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
            if let Some(geom) = box_geom {
                for divider in geom.col_dividers.iter().take(geom.col_divider_count) {
                    Renderer::fill_shape(rect(*divider), Shape::Rect, Ink::Black);
                }
                if let Some(rule) = geom.row_divider {
                    Renderer::fill_shape(rect(rule), Shape::Rect, Ink::Black);
                }
                Renderer::stroke_shape(
                    rect(geom.box_rect),
                    Shape::Rounded(layout::SHORTCUT_BOX_RADIUS),
                    layout::SHORTCUT_BOX_BORDER,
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
    HeroSettings(HeroSettingsView<'a>),
    ShortcutsSettings(ShortcutsSettingsView<'a>),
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
            HomeRoot::HeroSettings(view) => view.measure(available),
            HomeRoot::ShortcutsSettings(view) => view.measure(available),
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
            HomeRoot::HeroSettings(view) => view.size(),
            HomeRoot::ShortcutsSettings(view) => view.size(),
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
            HomeRoot::HeroSettings(view) => view.render(origin),
            HomeRoot::ShortcutsSettings(view) => view.render(origin),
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
            HomeRoot::HeroSettings(view) => view.interactions(origin, out),
            HomeRoot::ShortcutsSettings(view) => view.interactions(origin, out),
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
