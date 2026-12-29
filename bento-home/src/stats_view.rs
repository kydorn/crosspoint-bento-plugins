//! The pushed Reading Stats screen's content view: streak and books tiles,
//! today/week/daily-average boxes, the seven Mon–Sun bars (value + track +
//! weekday) and the current-book strip with its 64x96 cover. Values come only
//! from `dessen-data::reading`; unavailable mock fields (chapter/time-left,
//! pages, goals, On track, exact finish counts) never appear.

use dessen_data::reading::BooksMetric;
use xpui::{
    Font, Ink, InputMask, Interactions, Node, Point, Rect, Renderer, Seal, Shape, Size, Trigger,
    View,
};

use crate::adapter::CurrentBook;
use crate::device::Cover;
use crate::layout::{self, COVER_FRAME, Metrics, RectI, STRIP_COVER_H, STRIP_COVER_W};
use crate::status_bar::draw_status_bar;
use crate::text;

#[derive(Clone, Debug, Default)]
pub enum StatsState {
    #[default]
    Loading,
    Empty,
    Unavailable,
    Ready(dessen_data::reading::ReadingSummary),
}

impl StatsState {
    pub fn is_ready(&self) -> bool {
        matches!(self, StatsState::Ready(_))
    }
}

pub struct StatsView<'a> {
    pub metrics: Metrics,
    pub state: &'a StatsState,
    pub current: Option<&'a CurrentBook>,
    pub cover: Option<&'a Cover>,
    pub cover_tried: bool,
    pub date_label: &'a str,
    pub clock_valid: bool,
    pub status: &'a crate::text::Status,
    pub measured: Size,
}

fn rect(r: RectI) -> Rect {
    Rect::new(r.x, r.y, r.w.max(0), r.h.max(0))
}

fn rect_i(x: i32, y: i32, w: i32, h: i32) -> RectI {
    RectI::new(x, y, w, h)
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

fn draw_text(x: i32, y: i32, text: &str, font: Font, max_w: i32, ink: Ink) {
    if text.is_empty() || max_w <= 0 || y < 0 {
        return;
    }
    Renderer::draw_truncated(Point::new(x, y), text, font, max_w, ink);
}

fn draw_text_raw(x: i32, y: i32, text: &str, font: Font, ink: Ink) {
    if text.is_empty() || y < 0 {
        return;
    }
    Renderer::draw_text_ink(Point::new(x, y), text, font.id(), font.style(), ink);
}

fn outline_rounded(area: RectI, radius: i32, width: i32, outline: Ink, inside: Ink) {
    if area.w <= 0 || area.h <= 0 || width <= 0 {
        return;
    }
    Renderer::fill_shape(rect(area), Shape::Rounded(radius.max(0)), outline);
    if area.w > 2 * width && area.h > 2 * width {
        Renderer::fill_shape(
            rect(rect_i(
                area.x + width,
                area.y + width,
                area.w - 2 * width,
                area.h - 2 * width,
            )),
            Shape::Rounded((radius - width).max(0)),
            inside,
        );
    }
}

fn draw_centered(area: RectI, text: &str, font: Font, ink: Ink) {
    let room = (area.w - 8).max(0);
    if text.is_empty() || room <= 0 || area.h <= 0 {
        return;
    }
    let natural = font.text_width(text);
    let w = natural.min(room);
    let x = area.x + (area.w - w) / 2;
    let y = area.y + (area.h - font.line_height()).max(0) / 2;
    if natural <= room {
        draw_text_raw(x, y, text, font, ink);
    } else {
        draw_text(x, y, text, font, room, ink);
    }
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

fn draw_cover_slot(inner: RectI, cover: Option<&Cover>, _tried: bool) {
    let outer = RectI::new(
        inner.x - COVER_FRAME,
        inner.y - COVER_FRAME,
        inner.w + 2 * COVER_FRAME,
        inner.h + 2 * COVER_FRAME,
    );
    outline_rounded(outer, 3, 2, Ink::Black, Ink::White);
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
        let cx = inner.x + inner.w / 2;
        let cy = inner.y + inner.h / 2;
        let w = (inner.w / 2).max(22);
        let h = (inner.h / 4).max(22);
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
    }
}

struct StatsLayout {
    content: RectI,
    status: RectI,
    header: RectI,
    back_target: RectI,
    title: RectI,
    arrow: RectI,
    rule: RectI,
    eyebrow: RectI,
    note: Option<RectI>,
    body_top: i32,
    top: RectI,
    boxes: RectI,
    chart: RectI,
    strip: Option<RectI>,
    top_h: i32,
    boxes_h: i32,
    gap: i32,
}

/// Left-pointing 3-stroke back arrow in `square`, matching XPUI/dessen's
/// native bar arrow geometry.
fn draw_back_arrow(square: RectI) {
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
    Renderer::draw_thick_line(tip, tail, width, Ink::Black);
    Renderer::draw_thick_line(
        tip,
        Point::new(tip.x + head, tip.y - head),
        width,
        Ink::Black,
    );
    Renderer::draw_thick_line(
        tip,
        Point::new(tip.x + head, tip.y + head),
        width,
        Ink::Black,
    );
}

impl<'a> StatsView<'a> {
    fn layout(&self, origin: Point) -> StatsLayout {
        let screen_w = self.measured.width.max(0);
        let screen_h = self.measured.height.max(0);
        let body = self.metrics.body_lh;
        let small = self.metrics.small_lh;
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
        let title = "Reading stats";
        let arrow_edge = 30.min(header.h).max(1);
        let arrow = rect_i(
            header.x,
            header.y + (header.h - arrow_edge).max(0) / 2,
            arrow_edge,
            arrow_edge,
        );
        let title_x = header.x + arrow_edge + 8;
        let title_w = Font::ui()
            .bold()
            .text_width(title)
            .clamp(0, (header.right() - title_x).max(0));
        let back_w = (arrow_edge + 8 + title_w)
            .max(layout::MIN_TOUCH)
            .min(header.w);
        let back_target = rect_i(header.x, header.y, back_w, header.h);
        let rule = rect_i(origin.x, header.bottom(), screen_w, 1);
        let content_top = header.bottom() + 12;
        let content_bottom = (origin.y + screen_h - 8).max(content_top);
        let content = rect_i(
            content_x,
            content_top,
            content_w,
            (content_bottom - content_top).max(0),
        );
        let mut y = content.y;
        let eyebrow = rect_i(content.x, y, content.w, small);
        y += small + 4;
        let note = if self.clock_valid {
            None
        } else {
            let r = rect_i(content.x, y, content.w, small);
            y += small + 4;
            Some(r)
        };
        let mut gap = 8;
        let mut top_h = (20 + small + 4 + body + 4 + 2 * small).max(112);
        let mut boxes_h = (8 + small + body + small + 6).max(88);
        let mut strip_h = 112;
        let has_strip = self.current.is_some();
        let fixed = |top_h: i32, boxes_h: i32, strip_h: i32, gap: i32| -> i32 {
            top_h + boxes_h + gap + (if has_strip { strip_h + gap } else { 0 }) + gap + 110 // minimum chart
        };
        let avail = content.bottom() - y;
        if fixed(top_h, boxes_h, strip_h, gap) > avail {
            gap = 6;
            top_h = (20 + small + 2 + body + 2 + 2 * small).max(96);
            boxes_h = (6 + small + body + small + 4).max(72);
            strip_h = 104;
        }
        if fixed(top_h, boxes_h, strip_h, gap) > avail {
            gap = 4;
            top_h = top_h.min(92);
            boxes_h = boxes_h.min(68);
            strip_h = 100;
        }
        let top = if self.state.is_ready() {
            // Reserve only the height actually needed for the fixed rows;
            // the chart takes whatever remains.
            let total_fixed =
                top_h + boxes_h + gap + (if has_strip { strip_h + gap } else { 0 }) + gap;
            let _ = total_fixed;
            rect_i(content.x, y, content.w, top_h)
        } else {
            RectI::default()
        };
        let boxes = if self.state.is_ready() {
            rect_i(content.x, y + top_h + gap, content.w, boxes_h)
        } else {
            RectI::default()
        };
        let mut chart_y = y + top_h + gap + boxes_h + gap;
        let strip = if has_strip {
            let r = rect_i(content.x, content.bottom() - strip_h, content.w, strip_h);
            Some(r)
        } else {
            None
        };
        let chart_bottom = if let Some(s) = strip {
            s.y - gap
        } else {
            content.bottom()
        };
        if !self.state.is_ready() {
            chart_y = y;
        }
        let chart = if self.state.is_ready() {
            rect_i(
                content.x,
                chart_y,
                content.w,
                (chart_bottom - chart_y).max(0),
            )
        } else {
            RectI::default()
        };
        StatsLayout {
            content,
            status,
            header,
            back_target,
            title: rect_i(title_x, header.y, title_w, header.h),
            arrow,
            rule,
            eyebrow,
            note,
            body_top: y,
            top,
            boxes,
            chart,
            strip,
            top_h,
            boxes_h,
            gap,
        }
    }

    fn draw_status_and_header(&self, layout: &StatsLayout) {
        draw_status_bar(layout.status, self.status);
        draw_back_arrow(layout.arrow);
        let body_bold = Font::ui().bold();
        let header = layout.header;
        let title = "Reading stats";
        let y = header.y + (header.h - body_bold.line_height()).max(0) / 2;
        draw_text(
            layout.title.x,
            y,
            title,
            body_bold,
            layout.title.w,
            Ink::Black,
        );
        Renderer::fill_shape(rect(layout.rule), Shape::Rect, Ink::Black);
        xpui::describe!(
            "bar",
            rect(header),
            title,
            "pushed" => "yes",
            "detail" => "",
            "title" => "shown"
        );
        xpui::describe!(
            "button",
            rect(layout.back_target),
            title,
            "role" => "back"
        );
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
        let top = layout.body_top;
        let bottom = layout
            .strip
            .map(|s| s.y - layout.gap)
            .unwrap_or(layout.content.bottom());
        let card = rect_i(
            layout.content.x,
            top,
            layout.content.w,
            (bottom - top).max(60),
        );
        outline_rounded(card, 16, 2, Ink::Black, Ink::White);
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
            _ => ("Loading reading stats", "One moment"),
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
        Renderer::fill_shape(rect(streak), Shape::Rounded(16), Ink::Black);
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

        outline_rounded(books_rect, 16, 2, Ink::Black, Ink::White);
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

        // Middle row: Min today / Min this week / Daily avg.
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
            outline_rounded(box_rect, 16, 2, Ink::Black, Ink::White);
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

        // Weekly bars Mon-Sun (future days empty/0), week total.
        let chart = layout.chart;
        if chart.h > 20 {
            outline_rounded(chart, 16, 2, Ink::Black, Ink::White);
            let pad = 10;
            let inner_x = chart.x + pad;
            let inner_w = (chart.w - 2 * pad).max(0);
            let head_y = chart.y + pad;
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
            let bars_top = head_y + small.line_height() + 4;
            let bars_bottom = chart.bottom() - pad;
            let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
            let col_gap = 6;
            let col_w = ((inner_w - 6 * col_gap) / 7).max(0);
            let label_h = small.line_height();
            let value_y = bars_top;
            let track_top = value_y + label_h + 2;
            let track_bottom = bars_bottom - label_h - 2;
            let track_h = (track_bottom - track_top).max(8);
            let max_minutes = summary.week_days.iter().copied().max().unwrap_or(0);
            for i in 0..7 {
                let x = inner_x + i as i32 * (col_w + col_gap);
                let minutes = summary.week_days[i];
                let mut value = text::Buf::<16>::new();
                value.push_u32(minutes);
                draw_centered(
                    rect_i(x, value_y, col_w, label_h),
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
                outline_rounded(track, 4, 2, Ink::Black, Ink::White);
                if max_minutes > 0 && minutes > 0 {
                    let fill_h =
                        ((track_h - 4).max(1) * minutes as i32 / max_minutes as i32).max(2);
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
                    rect_i(x, bars_bottom - label_h, col_w, label_h),
                    days[i],
                    small_bold,
                    Ink::Black,
                );
            }
        }
    }

    fn draw_strip(&self, layout: &StatsLayout) {
        let Some(strip) = layout.strip else {
            return;
        };
        let Some(book) = self.current else {
            return;
        };
        let body_bold = Font::ui().bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        outline_rounded(strip, 16, 2, Ink::Black, Ink::White);
        let outer_h = STRIP_COVER_H + 2 * COVER_FRAME;
        let inner = rect_i(
            strip.x + 8 + COVER_FRAME,
            strip.y + (strip.h - outer_h) / 2 + COVER_FRAME,
            STRIP_COVER_W,
            STRIP_COVER_H,
        );
        draw_cover_slot(inner, self.cover, self.cover_tried);
        let tx = inner.x + STRIP_COVER_W + COVER_FRAME + 12;
        let tw = (strip.right() - 10 - tx).max(0);
        let mut pct_buf = text::Buf::<24>::new();
        pct_buf.progress(book.percent);
        let pct = pct_buf.as_str();
        let pct_w = small_bold.text_width(pct).min(tw / 2);
        draw_text(
            tx,
            strip.y + 8,
            "Now reading",
            small_bold,
            (tw - pct_w - 6).max(0),
            Ink::Black,
        );
        let pct_area = rect_i(
            strip.right() - 10 - pct_w,
            strip.y + 8,
            pct_w,
            small_bold.line_height(),
        );
        if book.percent < 0 {
            draw_dash(pct_area, Ink::Black);
        } else {
            draw_text(pct_area.x, pct_area.y, pct, small_bold, pct_w, Ink::Black);
        }
        let title_y = strip.y + 8 + small.line_height() + 2;
        draw_text(tx, title_y, &book.title, body_bold, tw, Ink::Black);
        let meta_y = title_y + body_bold.line_height() + 1;
        if !book.author.is_empty() || !book.series.is_empty() {
            draw_meta_line(
                tx,
                meta_y,
                tw,
                &book.author,
                &book.series,
                small,
                Ink::Black,
            );
        }
        let bar = rect_i(tx, strip.bottom() - 8 - 8, tw, 8);
        if bar.y >= meta_y + small.line_height() {
            outline_rounded(bar, 4, 2, Ink::Black, Ink::White);
            let filled = text::progress_fill(book.percent, (bar.w - 4).max(0));
            if filled > 0 {
                Renderer::fill_shape(
                    Rect::new(bar.x + 2, bar.y + 2, filled, (bar.h - 4).max(2)),
                    Shape::Rounded(2),
                    Ink::Black,
                );
            }
        }
        xpui::describe!(
            "progress",
            rect(bar),
            "Reading progress",
            "value" => pct
        );
    }
}

impl Node<MsgStats> for StatsView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        let full = rect_i(
            origin.x,
            origin.y,
            self.measured.width,
            self.measured.height,
        );
        Renderer::fill_shape(rect(full), Shape::Rect, Ink::White);
        self.draw_status_and_header(&layout);
        self.draw_header_lines(&layout);
        if self.state.is_ready() {
            self.draw_ready(&layout);
        } else {
            self.draw_empty(&layout);
        }
        self.draw_strip(&layout);
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<MsgStats>) {
        let layout = self.layout(origin);
        out.declare(rect(layout.back_target), InputMask::TAP, Trigger::Back);
    }
}

/// Stats view's message type (the pushed screen itself only uses Back).
#[derive(Clone, Copy, Debug)]
pub enum MsgStats {
    LoadCover,
}

impl View<MsgStats> for StatsView<'_> {
    fn body(self) -> impl View<MsgStats> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<MsgStats> {
        self
    }
}
