//! Bento Stats views: shared status strip + back/title/rule header, top-level
//! Overview / Reading days segmented tabs, Overview tiles/boxes/totals/flexible
//! bars, and the Reading days card (Month / 3 months daily calendar grids and a
//! Year view of 12 larger monthly buckets, title + prev/next chevrons, "N
//! Reading Days" count, Less … More legend). Cells/legend use solid black/white
//! 1-bit block dithering densities (never `Ink::Grey`); all other UI stays
//! solid/outlined. No current-book strip or cover.

use xpui::{
    Font, Ink, InputMask, Interactions, Key, Node, Point, Rect, Renderer, Seal, Shape, Size,
    Trigger, View,
};

use crate::dither;
use crate::format;
use crate::heat::{
    CalendarGrid, DaysView, RANGE_MONTH, RANGE_YEAR, RANGES, WEEKDAY_LABELS, YearGrid,
};
#[cfg(feature = "inspect")]
use crate::heat::{LEGEND_DESCRIPTION, LEGEND_DESCRIPTION_YEAR};
use crate::layout::{self, CARD_BORDER, CARD_RADIUS, DaysLayout, Metrics, StatsLayout, YearLayout};
use crate::text;
use dessen_data::reading::{BooksMetric, ReadingSummary};
use dessen_ui::geometry::{RectI, rect, rect_i};
use dessen_ui::glyph::{
    chevron_right, draw_centered, draw_centered_x, draw_text, draw_text_raw, outline_rounded,
};
use dessen_ui::header::draw_header;
use dessen_ui::tabs::{TabsGeometry, draw_tabs};

#[derive(Clone, Debug, Default)]
pub enum StatsState {
    #[default]
    Loading,
    Empty,
    Unavailable,
    Ready(ReadingSummary),
}

impl StatsState {
    pub fn is_ready(&self) -> bool {
        matches!(self, StatsState::Ready(_))
    }
}

/// Input messages: Back exits the root app; tabs/range arrows/chevrons drive
/// the paginated pages and reading-days ranges.
#[derive(Clone, Copy, Debug)]
pub enum Msg {
    Key(Key),
    Tab(u8),
    Range(u8),
    Prev,
    Next,
}

pub struct StatsView<'a> {
    pub metrics: Metrics,
    pub state: &'a StatsState,
    pub date_label: &'a str,
    pub clock_valid: bool,
    pub page: u8,
    pub days: DaysView,
    pub status: &'a text::Status,
    pub measured: Size,
}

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

/// Ink-only heat cell: paper outline for 0, outlined paper with solid black
/// 2x2-block ordered dithering for 1 (~25%), 2 (~50% checker) and 3 (~75%
/// dense, not solid). Same encodings scale to the large Month cells, 13-week
/// cells and 14 px legend swatches, aligned to each cell's inner origin; only
/// solid `Ink::Black`/`Ink::White` block fills are drawn (never grey).
fn draw_heat_cell(x: i32, y: i32, size: i32, level: u8) {
    if size <= 0 {
        return;
    }
    let border = if size >= 24 { 2 } else { 1 };
    let fill = |rx: i32, ry: i32, rw: i32, rh: i32, ink: Ink| {
        if rw > 0 && rh > 0 {
            Renderer::fill_shape(Rect::new(rx, ry, rw, rh), Shape::Rect, ink);
        }
    };
    Renderer::fill_shape(Rect::new(x, y, size, size), Shape::Rect, Ink::White);
    fill(x, y, size, border, Ink::Black);
    fill(x, y + size - border, size, border, Ink::Black);
    fill(x, y + border, border, size - 2 * border, Ink::Black);
    fill(
        x + size - border,
        y + border,
        border,
        size - 2 * border,
        Ink::Black,
    );
    let inner_w = (size - 2 * border).max(0);
    let inner_h = inner_w;
    if level == 0 || inner_w == 0 {
        return;
    }
    let inner_x = x + border;
    let inner_y = y + border;
    let blocks_x = dither::block_count(inner_w);
    let blocks_y = dither::block_count(inner_h);
    if level == 3 {
        // Dense 75%: ink the interior once, then leave 2x2 white holes on the
        // odd block columns/rows (same tile as `dither::block_black`).
        fill(inner_x, inner_y, inner_w, inner_h, Ink::Black);
    }
    for by in 0..blocks_y {
        let py = inner_y + by * dither::BLOCK;
        let bh = dither::BLOCK.min(inner_y + inner_h - py);
        for bx in 0..blocks_x {
            let px = inner_x + bx * dither::BLOCK;
            let bw = dither::BLOCK.min(inner_x + inner_w - px);
            let black = dither::block_black(level, bx, by);
            if level == 3 {
                if !black {
                    fill(px, py, bw, bh, Ink::White);
                }
            } else if black {
                fill(px, py, bw, bh, Ink::Black);
            }
        }
    }
}

fn draw_chevron_left(area: RectI, ink: Ink) {
    let cx = area.x + area.w / 2;
    let cy = area.y + area.h / 2;
    let half = (area.w.min(area.h) / 5).max(4);
    Renderer::draw_thick_line(
        Point::new(cx + half / 2, cy - half),
        Point::new(cx - half / 2, cy),
        3,
        ink,
    );
    Renderer::draw_thick_line(
        Point::new(cx - half / 2, cy),
        Point::new(cx + half / 2, cy + half),
        3,
        ink,
    );
}

impl<'a> StatsView<'a> {
    fn layout(&self, origin: Point) -> StatsLayout {
        let title_w = Font::ui().bold().text_width("Bento Stats");
        let mut metrics = self.metrics;
        if self.measured.width > 0 {
            metrics.screen_w = self.measured.width;
        }
        if self.measured.height > 0 {
            metrics.screen_h = self.measured.height;
        }
        layout::stats_layout(
            origin.x,
            origin.y,
            metrics,
            title_w,
            self.page,
            self.state.is_ready(),
            self.clock_valid,
        )
    }

    fn draw_header_lines(&self, layout: &StatsLayout) {
        let small = Font::ui_small();
        if self.clock_valid && !self.date_label.is_empty() {
            draw_meta_line(
                layout.eyebrow.x,
                layout.eyebrow.y,
                layout.eyebrow.w,
                "This week",
                self.date_label,
                small,
                Ink::Black,
            );
        } else {
            draw_text(
                layout.eyebrow.x,
                layout.eyebrow.y,
                "This week",
                small,
                layout.eyebrow.w,
                Ink::Black,
            );
        }
        if let Some(note) = layout.note {
            draw_text(
                note.x,
                note.y,
                "Device date unavailable",
                small,
                note.w,
                Ink::Black,
            );
        }
    }

    fn draw_empty(&self, layout: &StatsLayout) {
        let card = layout.empty_card;
        outline_rounded(card, CARD_RADIUS, CARD_BORDER, Ink::Black, Ink::White);
        let body_bold = Font::ui().bold();
        let small = Font::ui_small();
        let (heading, explanation) = match self.state {
            StatsState::Empty => (
                "No reading sessions yet",
                "Sessions appear after you read a book.",
            ),
            StatsState::Unavailable => (
                "Reading history unavailable",
                "Could not read the reading history.",
            ),
            _ => ("Loading stats", "One moment"),
        };
        let block_h = body_bold.line_height() + 6 + small.line_height();
        let y = card.y + (card.h - block_h).max(0) / 2;
        draw_centered(
            rect_i(card.x, y, card.w, body_bold.line_height()),
            heading,
            body_bold,
            Ink::Black,
        );
        draw_centered(
            rect_i(
                card.x,
                y + body_bold.line_height() + 6,
                card.w,
                small.line_height(),
            ),
            explanation,
            small,
            Ink::Black,
        );
    }

    fn draw_page_tabs(&self, layout: &StatsLayout) {
        if layout.tabs_row.empty() {
            return;
        }
        let font = Font::ui_small().bold();
        let active = usize::from(self.page.min(1));
        draw_tabs(&layout.tabs, &layout::TAB_LABELS, font, active, None);
        xpui::describe!(
            "tabs",
            rect(layout.tabs_row),
            layout::TAB_LABELS[active],
            "style" => "page",
            "focus" => "none"
        );
    }

    fn draw_ready(&self, layout: &StatsLayout) {
        let StatsState::Ready(summary) = self.state else {
            return;
        };
        let body_bold = Font::ui().bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        let gap = layout.gap;

        // Top row: current streak (black) + Books / Books' worth.
        let top = layout.top;
        let left_w = ((top.w - gap) * 47 / 100).max(0);
        let streak = rect_i(top.x, top.y, left_w, layout.top_h);
        let books_rect = rect_i(
            top.x + left_w + gap,
            top.y,
            (top.w - left_w - gap).max(0),
            layout.top_h,
        );
        Renderer::fill_shape(rect(streak), Shape::Rounded(CARD_RADIUS), Ink::Black);
        let pad = 8;
        draw_text(
            streak.x + pad,
            streak.y + pad,
            "Current streak",
            small_bold,
            streak.w - 2 * pad,
            Ink::White,
        );
        let mut big = text::Buf::<32>::new();
        big.push_u32(summary.streak);
        big.push_char(' ');
        big.push_str(text::day_word(summary.streak));
        draw_text(
            streak.x + pad,
            streak.y + pad + small.line_height() + 2,
            big.as_str(),
            body_bold,
            streak.w - 2 * pad,
            Ink::White,
        );
        let mut best = text::Buf::<40>::new();
        best.push_str("Best: ");
        best.push_u32(summary.best_streak);
        best.push_char(' ');
        best.push_str(text::day_word(summary.best_streak));
        let foot_y = streak.bottom() - pad - small.line_height();
        draw_text(
            streak.x + pad,
            foot_y,
            best.as_str(),
            small,
            streak.w - 2 * pad,
            Ink::White,
        );

        outline_rounded(books_rect, CARD_RADIUS, CARD_BORDER, Ink::Black, Ink::White);
        let inner_w = books_rect.w - 2 * pad;
        let value_y = books_rect.y + pad + small.line_height() + 2;
        match &summary.books {
            BooksMetric::Books { .. } => {
                draw_text(
                    books_rect.x + pad,
                    books_rect.y + pad,
                    "Books",
                    small_bold,
                    inner_w,
                    Ink::Black,
                );
                let mut value = text::Buf::<32>::new();
                value.approx_books(&summary.books);
                draw_text(
                    books_rect.x + pad,
                    value_y,
                    value.as_str(),
                    body_bold,
                    inner_w,
                    Ink::Black,
                );
            }
            BooksMetric::WorthTenths(_) => {
                draw_text(
                    books_rect.x + pad,
                    books_rect.y + pad,
                    "Books' worth",
                    small_bold,
                    inner_w,
                    Ink::Black,
                );
                let mut value_buf = text::Buf::<24>::new();
                value_buf.approx_books(&summary.books);
                let value = value_buf.as_str();
                let unit = "books";
                let unit_w = small_bold.text_width(unit).min(inner_w / 3);
                draw_text(
                    books_rect.x + pad,
                    value_y,
                    value,
                    body_bold,
                    (inner_w - unit_w - 6).max(0),
                    Ink::Black,
                );
                let value_w = body_bold
                    .text_width(value)
                    .min((inner_w - unit_w - 6).max(0));
                draw_text(
                    books_rect.x + pad + value_w + 6,
                    value_y + body_bold.line_height() - small_bold.line_height() - 2,
                    unit,
                    small_bold,
                    unit_w,
                    Ink::Black,
                );
            }
        }
        let foot = "estimated from reading progress";
        let foot_room = books_rect.w - 2 * pad;
        let foot_y = books_rect.bottom() - pad - small.line_height();
        if small.text_width(foot) <= foot_room {
            draw_text(
                books_rect.x + pad,
                foot_y,
                foot,
                small,
                foot_room,
                Ink::Black,
            );
        } else {
            draw_text(
                books_rect.x + pad,
                foot_y - small.line_height(),
                "estimated from",
                small,
                foot_room,
                Ink::Black,
            );
            draw_text(
                books_rect.x + pad,
                foot_y,
                "reading progress",
                small,
                foot_room,
                Ink::Black,
            );
        }

        // Middle row: Min today / Weekly min / Daily avg.
        let boxes = layout.boxes;
        let box_w = ((boxes.w - 2 * gap) / 3).max(0);
        let labels = ["Min today", "Weekly min", "Daily avg"];
        let values = [
            (summary.minutes_today, "minutes"),
            (summary.week_minutes, "minutes"),
            (summary.daily_avg, "min per day"),
        ];
        for i in 0..3 {
            let box_rect = rect_i(
                boxes.x + i as i32 * (box_w + gap),
                boxes.y,
                if i == 2 {
                    (boxes.w - 2 * (box_w + gap)).max(0)
                } else {
                    box_w
                },
                layout.boxes_h,
            );
            outline_rounded(box_rect, CARD_RADIUS, CARD_BORDER, Ink::Black, Ink::White);
            let inner = box_rect.w - 16;
            draw_text(
                box_rect.x + 8,
                box_rect.y + 8,
                labels[i],
                small_bold,
                inner,
                Ink::Black,
            );
            let mut number = text::Buf::<16>::new();
            number.push_u32(values[i].0);
            draw_text(
                box_rect.x + 8,
                box_rect.y + 8 + small.line_height(),
                number.as_str(),
                body_bold,
                inner,
                Ink::Black,
            );
            draw_text(
                box_rect.x + 8,
                box_rect.bottom() - 8 - small.line_height(),
                values[i].1,
                small,
                inner,
                Ink::Black,
            );
        }

        self.draw_totals(layout, summary);
        self.draw_bars(layout, summary);
    }

    fn draw_totals(&self, layout: &StatsLayout, summary: &ReadingSummary) {
        let totals = layout.totals;
        let gap = layout.gap;
        let body_bold = Font::ui().bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        let box_w = ((totals.w - 2 * gap) / 3).max(0);
        let labels = ["Total time", "Sessions", "Avg session"];
        let foots = ["all sessions", "", "per session"];
        let mut total = text::Buf::<32>::new();
        format::format_total_time(summary.total_seconds, &mut total);
        let mut sessions = text::Buf::<16>::new();
        sessions.push_u32(summary.valid_sessions);
        let mut avg = text::Buf::<32>::new();
        format::format_avg_session(summary.total_seconds, summary.valid_sessions, &mut avg);
        let values = [total.as_str(), sessions.as_str(), avg.as_str()];
        for i in 0..3 {
            let box_rect = rect_i(
                totals.x + i as i32 * (box_w + gap),
                totals.y,
                if i == 2 {
                    (totals.w - 2 * (box_w + gap)).max(0)
                } else {
                    box_w
                },
                layout.totals_h,
            );
            outline_rounded(box_rect, CARD_RADIUS, CARD_BORDER, Ink::Black, Ink::White);
            let inner = (box_rect.w - 16).max(0);
            draw_text(
                box_rect.x + 8,
                box_rect.y + 8,
                labels[i],
                small_bold,
                inner,
                Ink::Black,
            );
            draw_text(
                box_rect.x + 8,
                box_rect.y + 8 + small.line_height(),
                values[i],
                body_bold,
                inner,
                Ink::Black,
            );
            if !foots[i].is_empty() {
                draw_text(
                    box_rect.x + 8,
                    box_rect.bottom() - 8 - small.line_height(),
                    foots[i],
                    small,
                    inner,
                    Ink::Black,
                );
            }
        }
    }

    fn draw_bars(&self, layout: &StatsLayout, summary: &ReadingSummary) {
        let bars = layout.bars;
        if bars.h <= 20 {
            return;
        }
        let small = Font::ui_small();
        let small_bold = small.bold();
        outline_rounded(bars, CARD_RADIUS, CARD_BORDER, Ink::Black, Ink::White);
        let pad = layout::BARS_PAD;
        let inner_x = bars.x + pad;
        let inner_w = (bars.w - 2 * pad).max(0);
        let head_y = bars.y + pad;
        draw_text(
            inner_x,
            head_y,
            "Minutes per day",
            small_bold,
            inner_w / 2,
            Ink::Black,
        );
        let mut total_buf = text::Buf::<40>::new();
        total_buf.push_str("Week total: ");
        total_buf.push_u32(summary.week_minutes);
        total_buf.push_str(" min");
        let total_text = total_buf.as_str();
        let total_w = small_bold.text_width(total_text).min(inner_w / 2);
        draw_text(
            inner_x + inner_w - total_w,
            head_y,
            total_text,
            small_bold,
            total_w,
            Ink::Black,
        );
        let value_y = head_y + small.line_height() + 4;
        let track_top = value_y + small.line_height() + 2;
        let track_h = layout.bars_track_h.max(layout::BAR_TRACK_MIN_H);
        let day_y = bars.bottom() - pad - small.line_height();
        let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let col_gap = 6;
        let col_w = ((inner_w - 6 * col_gap) / 7).max(0);
        let max_minutes = summary.week_days.iter().copied().max().unwrap_or(0);
        for i in 0..7 {
            let x = inner_x + i as i32 * (col_w + col_gap);
            let minutes = summary.week_days[i];
            let mut value = text::Buf::<16>::new();
            value.push_u32(minutes);
            draw_centered(
                rect_i(x, value_y, col_w, small.line_height()),
                value.as_str(),
                small_bold,
                Ink::Black,
            );
            let track = rect_i(
                x + (col_w - 20).max(0) / 2,
                track_top,
                20.min(col_w),
                track_h,
            );
            outline_rounded(track, 4, CARD_BORDER, Ink::Black, Ink::White);
            if max_minutes > 0 && minutes > 0 {
                let fill_h = ((track_h - 4).max(1) * minutes as i32 / max_minutes as i32).max(2);
                Renderer::fill_shape(
                    Rect::new(
                        track.x + 2,
                        track.bottom() - 2 - fill_h,
                        (track.w - 4).max(1),
                        fill_h,
                    ),
                    Shape::Rounded(2),
                    Ink::Black,
                );
            }
            draw_centered(
                rect_i(x, day_y, col_w, small.line_height()),
                days[i],
                small_bold,
                Ink::Black,
            );
        }
    }

    fn days_grid_and_layout(
        &self,
        layout: &StatsLayout,
        summary: &ReadingSummary,
    ) -> (CalendarGrid, DaysLayout) {
        let grid = self.days.calendar_grid(&summary.read_days, summary.today);
        let d = layout::days_layout(
            layout.days_card,
            self.metrics.small_lh,
            grid.rows,
            self.days.prev_allowed(summary.today),
            self.days.next_allowed(summary.today),
            self.days.range != RANGE_MONTH,
        );
        (grid, d)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_days_top(
        &self,
        range_row: RectI,
        range_tabs: &TabsGeometry<3>,
        title_area: RectI,
        prev: Option<RectI>,
        next: Option<RectI>,
        count_area: RectI,
        title_text: &str,
        count_text: &str,
    ) {
        let _ = range_row;
        let body_bold = Font::ui().bold();
        let small_bold = Font::ui_small().bold();
        let active_range = usize::from(self.days.range.min(2));
        draw_tabs(range_tabs, &RANGES, small_bold, active_range, None);
        xpui::describe!(
            "tabs",
            rect(range_row),
            RANGES[active_range],
            "style" => "range",
            "focus" => "none"
        );

        let title_y = title_area.y + (title_area.h - body_bold.line_height()).max(0) / 2;
        draw_centered_x(
            title_area.x,
            title_area.w,
            title_y,
            title_text,
            body_bold,
            title_area.w,
            Ink::Black,
        );
        if let Some(prev) = prev {
            outline_rounded(prev, 14, CARD_BORDER, Ink::Black, Ink::White);
            draw_chevron_left(
                rect_i(
                    prev.x + (prev.w - 12) / 2,
                    prev.y + (prev.h - 24) / 2,
                    12,
                    24,
                ),
                Ink::Black,
            );
            xpui::describe!(
                "button",
                rect(prev),
                "Previous",
                "style" => "chevron",
                "focus" => "no"
            );
        }
        if let Some(next) = next {
            outline_rounded(next, 14, CARD_BORDER, Ink::Black, Ink::White);
            chevron_right(
                rect_i(
                    next.x + (next.w - 12) / 2,
                    next.y + (next.h - 24) / 2,
                    12,
                    24,
                ),
                Ink::Black,
            );
            xpui::describe!(
                "button",
                rect(next),
                "Next",
                "style" => "chevron",
                "focus" => "no"
            );
        }

        draw_text(
            count_area.x,
            count_area.y,
            count_text,
            small_bold,
            count_area.w,
            Ink::Black,
        );
    }

    fn draw_days_legend(&self, area: RectI, year: bool) {
        let _ = year;
        let small = Font::ui_small();
        let small_bold = small.bold();
        let sw = layout::LEGEND_SWATCH;
        let less = "Less";
        let more = "More";
        let less_w = small_bold.text_width(less).max(0);
        let more_w = small_bold.text_width(more).max(0);
        let sw_gap = 6;
        let text_gap = 8;
        let total = less_w + text_gap + 4 * sw + 3 * sw_gap + text_gap + more_w;
        let mut x = area.x + (area.w - total).max(0) / 2;
        let sw_y = area.y + (small.line_height() - sw).max(0) / 2;
        draw_text_raw(x, area.y, less, small_bold, Ink::Black);
        x += less_w + text_gap;
        for level in 0..4u8 {
            draw_heat_cell(x, sw_y, sw, level);
            x += sw + sw_gap;
        }
        x -= sw_gap;
        x += text_gap;
        draw_text_raw(x, area.y, more, small_bold, Ink::Black);
        #[cfg(feature = "inspect")]
        if year {
            xpui::describe!(
                "text",
                rect(area),
                "Legend",
                "description" => LEGEND_DESCRIPTION_YEAR
            );
        } else {
            xpui::describe!(
                "text",
                rect(area),
                "Legend",
                "description" => LEGEND_DESCRIPTION
            );
        }
    }

    fn draw_year_buckets(&self, yl: &YearLayout, year: &YearGrid) {
        let small = Font::ui_small();
        let small_bold = small.bold();
        if yl.bucket <= 0 {
            return;
        }
        for (i, bucket) in year.buckets.iter().enumerate() {
            let tile = yl.tiles[i];
            let month = format::MONTH_SHORT[usize::from(bucket.month.clamp(1, 12)) - 1];
            draw_centered_x(
                tile.x,
                tile.w,
                tile.y,
                month,
                small_bold,
                tile.w,
                Ink::Black,
            );
            let Some(level) = bucket.level else {
                continue;
            };
            let between_top = tile.y + small.line_height() + 3;
            let count_y = tile.bottom() - small.line_height();
            let between_bottom = count_y - 2;
            let by = between_top + (between_bottom - between_top - yl.bucket).max(0) / 2;
            let bx = tile.x + (tile.w - yl.bucket).max(0) / 2;
            draw_heat_cell(bx, by, yl.bucket, level);
            let mut days = text::Buf::<16>::new();
            format::format_days_short(bucket.reading_days, &mut days);
            draw_centered_x(
                tile.x,
                tile.w,
                count_y,
                days.as_str(),
                small,
                tile.w,
                Ink::Black,
            );
        }
    }

    fn draw_reading_days(&self, layout: &StatsLayout, summary: &ReadingSummary) {
        if self.days.range == RANGE_YEAR {
            let year = self.days.year_grid(&summary.read_days, summary.today);
            let yl = layout::year_layout(
                layout.days_card,
                self.metrics.small_lh,
                self.days.prev_allowed(summary.today),
                self.days.next_allowed(summary.today),
            );
            outline_rounded(yl.card, CARD_RADIUS, CARD_BORDER, Ink::Black, Ink::White);
            let mut title = text::Buf::<16>::new();
            format::format_year(year.year, &mut title);
            let mut count = text::Buf::<32>::new();
            format::format_reading_days(year.count, &mut count);
            self.draw_days_top(
                yl.range_row,
                &yl.range_tabs,
                yl.title_area,
                yl.prev,
                yl.next,
                yl.count_area,
                title.as_str(),
                count.as_str(),
            );
            self.draw_year_buckets(&yl, &year);
            self.draw_days_legend(yl.legend_area, true);
            return;
        }

        let (grid, d) = self.days_grid_and_layout(layout, summary);
        outline_rounded(d.card, CARD_RADIUS, CARD_BORDER, Ink::Black, Ink::White);

        let mut title = text::Buf::<32>::new();
        if self.days.range == RANGE_MONTH {
            format::format_month_year(grid.year, grid.month, &mut title);
        } else {
            format::format_range_label(grid.start_day, grid.end_day, &mut title);
        }
        let mut count = text::Buf::<32>::new();
        format::format_reading_days(grid.count, &mut count);
        self.draw_days_top(
            d.range_row,
            &d.range_tabs,
            d.title_area,
            d.prev,
            d.next,
            d.count_area,
            title.as_str(),
            count.as_str(),
        );

        let small = Font::ui_small();
        let small_bold = small.bold();
        // Weekday header aligned over the grid columns (full pitch room so
        // Mon..Sun never truncate on the readable 13-row grids).
        let pitch = d.cell + d.gap_x;
        for (c, label) in WEEKDAY_LABELS.iter().enumerate() {
            let cx = d.grid.x + c as i32 * pitch + d.cell / 2;
            draw_centered_x(
                cx - pitch / 2,
                pitch,
                d.weekday_area.y,
                label,
                small_bold,
                pitch,
                Ink::Black,
            );
        }

        // Calendar grid: large square heat cells; optional week-start labels
        // to the left for the 13-week 3-month range.
        for r in 0..grid.rows {
            let row_y = d.grid.y + r as i32 * (d.cell + d.gap_y);
            if d.row_labels
                && let Some(row_day) = grid.row_days[r]
            {
                let mut label = text::Buf::<16>::new();
                format::format_day_label(row_day, &mut label);
                let lw = small.text_width(label.as_str()).min(d.row_label_w);
                let lx = d.row_label_x + (d.row_label_w - lw).max(0);
                let ly = row_y + (d.cell - small.line_height()).max(0) / 2;
                draw_text(lx, ly, label.as_str(), small, lw, Ink::Black);
            }
            for (c, level) in grid.levels[r].iter().enumerate() {
                if let Some(level) = level {
                    let x = d.grid.x + c as i32 * (d.cell + d.gap_x);
                    draw_heat_cell(x, row_y, d.cell, *level);
                }
            }
        }
        self.draw_days_legend(d.legend_area, false);
    }
}

impl Node<Msg> for StatsView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        Renderer::fill_shape(rect(layout.full), Shape::Rect, Ink::White);
        draw_header(&layout.header, self.status, "Bento Stats");
        self.draw_header_lines(&layout);
        if let StatsState::Ready(summary) = self.state {
            self.draw_page_tabs(&layout);
            if self.page == layout::PAGE_READING_DAYS {
                self.draw_reading_days(&layout, summary);
            } else {
                self.draw_ready(&layout);
            }
        } else {
            self.draw_empty(&layout);
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let layout = self.layout(origin);
        out.declare(
            rect(layout.header.back_target),
            InputMask::TAP,
            Trigger::Back,
        );
        if !self.state.is_ready() {
            return;
        }
        for (i, hit) in layout.tabs.hits.iter().enumerate() {
            if !hit.empty() {
                out.declare(
                    rect(*hit),
                    InputMask::TAP,
                    Trigger::Message(Msg::Tab(i as u8)),
                );
            }
        }
        if self.page == layout::PAGE_READING_DAYS
            && let StatsState::Ready(summary) = self.state
        {
            let (_range_row, range_tabs, prev, next) = if self.days.range == RANGE_YEAR {
                let yl = layout::year_layout(
                    layout.days_card,
                    self.metrics.small_lh,
                    self.days.prev_allowed(summary.today),
                    self.days.next_allowed(summary.today),
                );
                (yl.range_row, yl.range_tabs, yl.prev, yl.next)
            } else {
                let (_, d) = self.days_grid_and_layout(&layout, summary);
                (d.range_row, d.range_tabs, d.prev, d.next)
            };
            for (i, hit) in range_tabs.hits.iter().enumerate() {
                if !hit.empty() {
                    out.declare(
                        rect(*hit),
                        InputMask::TAP,
                        Trigger::Message(Msg::Range(i as u8)),
                    );
                }
            }
            if let Some(prev) = prev {
                out.declare(rect(prev), InputMask::TAP, Trigger::Message(Msg::Prev));
            }
            if let Some(next) = next {
                out.declare(rect(next), InputMask::TAP, Trigger::Message(Msg::Next));
            }
        }
    }
}

impl View<Msg> for StatsView<'_> {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}
