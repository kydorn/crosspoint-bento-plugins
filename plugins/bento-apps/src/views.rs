//! Custom Nodes for Bento Apps: shared status/header chrome, root list,
//! skeleton, error/empty cards, plugin details and wrapped text drawing.

use alloc::string::String;
use alloc::vec::Vec;

use xpui::{
    Font, Ink, InputMask, Interactions, Node, Point, Rect, Renderer, Seal, Shape, Size, Trigger,
    View,
};

use dessen_ui::geometry::{RectI, inset_rect, rect, rect_i};
use dessen_ui::glyph::{
    chevron_right, draw_checkmark, draw_refresh_icon, draw_text, outline_rounded,
};
use dessen_ui::header::{HeaderGeometry, MIN_TOUCH, draw_header, header_layout_with_trailing};
use dessen_ui::status::Status;
use dessen_ui::tabs::{ROW_H as TAB_ROW_H, TabsGeometry, draw_tabs, tabs_geometry};

use crate::icon::IconImage;
use crate::model::{Row, RowStatus};

pub const MARGIN: i32 = 20;
pub const SUMMARY_H: i32 = 22;
pub const PRIMARY_H: i32 = 56;
pub const EMPTY_H: i32 = 92;
pub const CAPTION_H: i32 = 16;
pub const GAP_SUMMARY_BUTTON: i32 = 6;
/// Gap below the shared segmented tabs before tab content/notice.
pub const TAB_CONTENT_GAP: i32 = 12;
/// Gap between a top block/empty card and the rows/primary action below it.
pub const TOP_BLOCK_ROW_GAP: i32 = 16;
pub const ROW_H: i32 = 96;
pub const ROW_GAP: i32 = 6;
pub const NOTICE_BOTTOM_GAP: i32 = 10;
pub const BOTTOM_MARGIN: i32 = 8;
/// Gap between the scrollable list viewport and the fixed footer count.
pub const FOOTER_GAP: i32 = 4;
pub const FOOTER_PLACEHOLDER_W: i32 = 80;
pub const ROW_PITCH: i32 = ROW_H + ROW_GAP;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootTab {
    Installed,
    Updates,
    Available,
}

impl RootTab {
    pub const LABELS: [&'static str; 3] = ["Installed", "Updates", "Available"];

    pub fn index(self) -> usize {
        match self {
            RootTab::Installed => 0,
            RootTab::Updates => 1,
            RootTab::Available => 2,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(RootTab::Installed),
            1 => Some(RootTab::Updates),
            2 => Some(RootTab::Available),
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        Self::LABELS[self.index()]
    }

    pub fn step(self, delta: isize) -> Self {
        let next = (self.index() as isize + delta).clamp(0, 2) as usize;
        Self::from_index(next).unwrap_or(RootTab::Installed)
    }

    pub fn matches(self, row: &Row) -> bool {
        match self {
            RootTab::Installed => row.is_installed(),
            RootTab::Updates => row.is_installed() && row.status == RowStatus::Update,
            RootTab::Available => !row.is_installed(),
        }
    }
}

/// Global row indices visible on a tab, in the canonical row order.
pub fn tab_row_indices(rows: &[Row], tab: RootTab) -> Vec<usize> {
    let mut out = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if tab.matches(row) && out.try_reserve(1).is_ok() {
            out.push(index);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    None,
    UpdateAll,
    Refresh,
    Row(usize),
    Retry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailFocus {
    None,
    Open,
    Update,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    NoWifi,
    Connection,
    RateLimit,
    Unexpected,
    Cancelled,
    Location,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineSpan {
    pub start: u32,
    pub end: u32,
    pub width: i32,
}

/// Byte spans and widths of wrapped lines, matching XPUI's Text wrapping.
pub fn wrapped_line_spans<F: Fn(&str) -> i32>(text: &str, width: i32, measure: F) -> Vec<LineSpan> {
    let mut spans = Vec::new();
    if width <= 0 || text.is_empty() {
        return spans;
    }
    let mut pos = 0usize;
    while pos < text.len() {
        let hard = text.as_bytes()[pos..]
            .iter()
            .position(|&b| b == b'\n')
            .unwrap_or(text.len() - pos);
        let hard_end = pos + hard;
        if hard > 0 {
            let line = &text[pos..hard_end];
            let mut at = 0usize;
            while at < line.len() {
                let (end, next, used_w) = next_wrapped_line(&line[at..], width, &measure);
                if end > 0 && spans.try_reserve(1).is_ok() {
                    spans.push(LineSpan {
                        start: (pos + at) as u32,
                        end: (pos + at + end) as u32,
                        width: used_w,
                    });
                }
                if next == 0 || next > line.len() - at {
                    break;
                }
                at += next;
            }
        }
        pos = if hard_end < text.len() {
            hard_end + 1
        } else {
            text.len()
        };
    }
    spans
}

fn next_wrapped_line<F: Fn(&str) -> i32>(
    line: &str,
    width: i32,
    measure: &F,
) -> (usize, usize, i32) {
    let hard = line.len();
    let whole = measure(line);
    if whole <= width {
        return (hard, hard, whole);
    }
    let (end, _) = fit_prefix(line, width, measure);
    if end == hard {
        return (hard, hard, whole);
    }
    let window_end = (end + next_char(line, end)).min(hard);
    if let Some(space) = line.as_bytes()[..window_end]
        .iter()
        .rposition(|&b| b == b' ')
    {
        let mut used = space;
        while used > 0 && line.as_bytes()[used - 1] == b' ' {
            used -= 1;
        }
        if used > 0 {
            return (used, space + 1, measure(&line[..used]));
        }
    }
    let end = if end == 0 { next_char(line, 0) } else { end };
    (end, end, measure(&line[..end]))
}

fn fit_prefix<F: Fn(&str) -> i32>(text: &str, width: i32, measure: &F) -> (usize, i32) {
    let (mut low, mut high) = (0usize, text.len());
    let mut low_w = 0i32;
    while low < high {
        let mut mid = low + (high - low).div_ceil(2);
        while mid < text.len() && !text.is_char_boundary(mid) {
            mid += 1;
        }
        let measured = measure(&text[..mid]);
        if measured <= width {
            low = mid;
            low_w = measured;
        } else {
            high = mid.saturating_sub(1);
            while high > low && !text.is_char_boundary(high) {
                high -= 1;
            }
        }
    }
    (low, low_w)
}

fn next_char(text: &str, at: usize) -> usize {
    match text.as_bytes().get(at) {
        None => 0,
        Some(&lead) if lead < 0x80 => 1,
        Some(&lead) if lead < 0xE0 => 2,
        Some(&lead) if lead < 0xF0 => 3,
        Some(_) => 4,
    }
}

fn footer_line_height() -> i32 {
    Font::ui_small().line_height().max(1)
}

/// Fixed bottom-right count rect (right-aligned 4 px inside the content
/// right margin, at the bottom margin) in screen coordinates.
pub fn root_footer_rect(screen_w: i32, screen_h: i32, origin: Point, text_width: i32) -> RectI {
    let line_h = footer_line_height();
    let content_right = origin.x + screen_w.max(0) - MARGIN;
    let avail = (screen_w.max(0) - 2 * MARGIN - 4).max(0);
    let w = text_width.clamp(0, avail);
    RectI::new(
        content_right - 4 - w,
        origin.y + screen_h.max(0) - BOTTOM_MARGIN - line_h,
        w,
        line_h,
    )
}

#[derive(Clone, Debug, Default)]
pub struct RootGeometry {
    /// Notice text bounds (screen-relative) when non-empty.
    pub notice: Option<(i32, i32)>,
    pub summary_y: Option<i32>,
    pub update_all_y: Option<i32>,
    pub empty_y: Option<i32>,
    /// Primary content Refresh button (Updates empty state).
    pub refresh_y: Option<i32>,
    pub list_top: i32,
    /// First logical row (within the tab) shown on this page.
    pub page_start: usize,
    pub total_rows: usize,
    /// Row top y positions (screen-relative) and logical tab row indices.
    pub rows: Vec<(i32, usize)>,
}

pub fn root_tabs_rect(screen_w: i32, inset_top: i32, origin: Point) -> (RectI, TabsGeometry<3>) {
    let w = screen_w.max(0);
    let content_w = (w - 2 * MARGIN).max(0);
    let header = header_layout_with_trailing(
        w,
        inset_top,
        Font::ui().bold().text_width("Bento Apps"),
        Font::ui().line_height().max(1),
        MIN_TOUCH,
    );
    let row = RectI::new(
        origin.x + MARGIN,
        origin.y + header.content_top,
        content_w,
        TAB_ROW_H,
    );
    let tabs = tabs_geometry::<3>(row);
    (row, tabs)
}

/// Builds the current root page for one tab: only complete rows that fit
/// above the fixed footer band are laid out. Shared by rendering, focus and
/// pagination so taps/pages never disagree with pixels.
#[allow(clippy::too_many_arguments)]
pub fn root_page_geometry(
    screen_w: i32,
    screen_h: i32,
    inset_top: i32,
    tab: RootTab,
    tab_total: usize,
    updates: usize,
    notice_text: &str,
    page_start: usize,
) -> RootGeometry {
    let w = screen_w.max(0);
    let h = screen_h.max(0);
    let content_w = (w - 2 * MARGIN).max(0);
    let header = header_layout_with_trailing(
        w,
        inset_top,
        Font::ui().bold().text_width("Bento Apps"),
        Font::ui().line_height().max(1),
        MIN_TOUCH,
    );
    let mut y = header.content_top + TAB_ROW_H + TAB_CONTENT_GAP;
    let notice = if notice_text.is_empty() {
        None
    } else {
        let small = Font::ui_small();
        let wrap =
            dessen_ui::text::wrap_two_lines(notice_text, content_w, |line| small.text_width(line));
        let lines = if wrap.lines >= 2 { 2 } else { 1 };
        let hgt = small.line_height().max(1) * lines;
        let top = y;
        y += hgt + NOTICE_BOTTOM_GAP;
        Some((top, hgt))
    };
    let content_top = y;
    let mut summary_y = None;
    let mut update_all_y = None;
    let mut empty_y = None;
    let mut refresh_y = None;
    let list_top = match tab {
        RootTab::Updates => {
            if updates > 0 && tab_total > 0 {
                summary_y = Some(content_top);
                update_all_y = Some(content_top + SUMMARY_H + GAP_SUMMARY_BUTTON);
                content_top + SUMMARY_H + GAP_SUMMARY_BUTTON + PRIMARY_H + TOP_BLOCK_ROW_GAP
            } else {
                empty_y = Some(content_top);
                refresh_y = Some(content_top + EMPTY_H + TOP_BLOCK_ROW_GAP);
                content_top
            }
        }
        RootTab::Installed | RootTab::Available => {
            if tab_total == 0 {
                empty_y = Some(content_top);
            }
            content_top
        }
    };
    let footer_band = if tab_total == 0 {
        0
    } else {
        footer_line_height() + FOOTER_GAP
    };
    let viewport_bottom = h - BOTTOM_MARGIN - footer_band;
    let page_start = if tab_total == 0 {
        0
    } else {
        page_start.min(tab_total.saturating_sub(1))
    };
    let mut row_pos: Vec<(i32, usize)> = Vec::new();
    if tab_total > 0 {
        let mut y = list_top;
        for index in page_start..tab_total {
            if y + ROW_H > viewport_bottom {
                break;
            }
            if row_pos.try_reserve(1).is_err() {
                break;
            }
            row_pos.push((y, index));
            y += ROW_PITCH;
        }
        if row_pos.is_empty() && row_pos.try_reserve(1).is_ok() {
            row_pos.push((list_top, page_start));
        }
    }
    RootGeometry {
        notice,
        summary_y,
        update_all_y,
        empty_y,
        refresh_y,
        list_top,
        page_start,
        total_rows: tab_total,
        rows: row_pos,
    }
}

/// Canonical page start containing `target` logical row within a tab.
#[allow(clippy::too_many_arguments)]
pub fn root_page_for_row(
    screen_w: i32,
    screen_h: i32,
    inset_top: i32,
    tab: RootTab,
    tab_total: usize,
    updates: usize,
    notice_text: &str,
    target: usize,
) -> usize {
    if tab_total == 0 {
        return 0;
    }
    let target = target.min(tab_total - 1);
    let mut start = 0usize;
    loop {
        let geom = root_page_geometry(
            screen_w,
            screen_h,
            inset_top,
            tab,
            tab_total,
            updates,
            notice_text,
            start,
        );
        let count = geom.rows.len().max(1);
        let end = (start + count).min(tab_total);
        if target < end || end >= tab_total {
            return start;
        }
        let next = end;
        if next <= start {
            return start;
        }
        start = next;
    }
}

/// Previous canonical page start (0 when already on the first page).
#[allow(clippy::too_many_arguments)]
pub fn root_page_prev(
    screen_w: i32,
    screen_h: i32,
    inset_top: i32,
    tab: RootTab,
    tab_total: usize,
    updates: usize,
    notice_text: &str,
    current_start: usize,
) -> usize {
    if tab_total == 0 || current_start == 0 {
        return 0;
    }
    let mut start = 0usize;
    let mut previous = 0usize;
    loop {
        if start >= current_start {
            return previous;
        }
        previous = start;
        let geom = root_page_geometry(
            screen_w,
            screen_h,
            inset_top,
            tab,
            tab_total,
            updates,
            notice_text,
            start,
        );
        let count = geom.rows.len().max(1);
        let next = (start + count).min(tab_total);
        if next <= start {
            return previous;
        }
        start = next;
    }
}

pub struct DetailView<'a> {
    pub row: &'a Row,
    pub icon: Option<&'a IconImage>,
    pub description: &'a str,
    pub lines: &'a [LineSpan],
    pub focus: DetailFocus,
    pub scroll: usize,
}

pub struct AppsView<'a> {
    pub status: &'a Status,
    pub inset_top: i32,
    pub screen_w: i32,
    pub screen_h: i32,
    pub rows: &'a [Row],
    pub icons: &'a [Option<IconImage>],
    pub tab: RootTab,
    pub focus: Focus,
    pub page_start: usize,
    pub notice: &'a str,
    pub banner: &'a str,
    pub summary: Option<String>,
    pub checked: String,
    pub updates: usize,
    pub installed: usize,
    pub error: Option<ErrorKind>,
    pub detail: Option<DetailView<'a>>,
    pub measured: Size,
}

struct RootLayout {
    tab_row: Option<RectI>,
    tabs: Option<TabsGeometry<3>>,
    summary: Option<RectI>,
    update_all: Option<RectI>,
    empty: Option<RectI>,
    primary_refresh: Option<RectI>,
    notice: Option<RectI>,
    error_card: Option<RectI>,
    retry: Option<RectI>,
    rows: Vec<(RectI, usize)>,
    viewport: RectI,
    footer: Option<RectI>,
}

fn shift_i(r: RectI, origin: Point) -> RectI {
    RectI::new(r.x + origin.x, r.y + origin.y, r.w, r.h)
}

fn shift_header(mut g: HeaderGeometry, origin: Point) -> HeaderGeometry {
    g.status = shift_i(g.status, origin);
    g.header = shift_i(g.header, origin);
    g.arrow = shift_i(g.arrow, origin);
    g.back_target = shift_i(g.back_target, origin);
    g.title = shift_i(g.title, origin);
    g.trailing = shift_i(g.trailing, origin);
    g.rule = shift_i(g.rule, origin);
    g.content_top += origin.y;
    g
}

fn draw_fallback_glyph(area: RectI, ink: Ink) {
    let cx = area.x + area.w / 2;
    let cy = area.y + area.h / 2;
    let size = area.w.min(area.h).clamp(24, 56);
    let box_r = RectI::new(cx - size / 2, cy - size / 2, size, size);
    outline_rounded(box_r, 8, 2, ink, Ink::White);
    let pad = (size / 4).max(4);
    let inner = inset_rect(box_r, pad, pad);
    let half = (inner.w - 4).max(2) / 2;
    for (dx, dy) in [(0, 0), (half + 4, 0), (0, half + 4), (half + 4, half + 4)] {
        let tile = RectI::new(inner.x + dx, inner.y + dy, half, half);
        Renderer::fill_shape(rect(tile), Shape::Rounded(2), ink);
    }
}

fn draw_icon_in_box(area: RectI, image: Option<&IconImage>, ink: Ink) {
    if let Some(img) = image {
        let x = area.x + (area.w - img.width) / 2;
        let y = area.y + (area.h - img.height) / 2;
        Renderer::clip(rect(area));
        Renderer::draw_image(
            Point::new(x, y),
            &img.data,
            Size::new(img.width, img.height),
        );
        Renderer::clear_clip();
    } else {
        draw_fallback_glyph(area, ink);
    }
}

fn draw_trailing_refresh(g: &HeaderGeometry) {
    if g.trailing.w > 0 && g.trailing.h > 0 {
        let edge = 32.min(g.trailing.w).min(g.trailing.h).max(1);
        let glyph = rect_i(
            g.trailing.x + (g.trailing.w - edge) / 2,
            g.trailing.y + (g.trailing.h - edge) / 2,
            edge,
            edge,
        );
        draw_refresh_icon(glyph);
        xpui::describe!(
            "button",
            rect(g.trailing),
            "Refresh",
            "style" => "icon",
            "focused" => "no"
        );
    }
}

fn draw_root_header(g: &HeaderGeometry, status: &Status) {
    draw_header(g, status, "Bento Apps");
    draw_trailing_refresh(g);
}

fn draw_detail_header(g: &HeaderGeometry, status: &Status) {
    draw_header(g, status, "Plugin details");
    draw_trailing_refresh(g);
}

fn error_copy(kind: ErrorKind) -> (&'static str, &'static str) {
    match kind {
        ErrorKind::NoWifi => (
            "Couldn't check for updates",
            "No Wi-Fi connection. Join a network in Settings, then try again.",
        ),
        ErrorKind::Connection => (
            "Couldn't check for updates",
            "Check your connection and try again.",
        ),
        ErrorKind::RateLimit => ("GitHub rate limit reached", "Try again later."),
        ErrorKind::Unexpected => (
            "Couldn't check for updates",
            "GitHub returned an unexpected answer. Try again.",
        ),
        ErrorKind::Cancelled => ("Couldn't check for updates", "Check cancelled. Try again."),
        ErrorKind::Location => (
            "Plugins folder not found",
            "None of the usual plugin folders is available:",
        ),
    }
}

fn draw_button_text(area: RectI, text: &str, font: Font, ink: Ink, focused: bool) {
    Renderer::fill_shape(rect(area), Shape::Rounded(20), Ink::Black);
    if focused {
        Renderer::stroke_shape(
            rect(inset_rect(area, 4, 4)),
            Shape::Rounded(16),
            2,
            Ink::White,
        );
    }
    let y = area.y + (area.h - font.line_height()).max(0) / 2;
    let w = font.text_width(text);
    let x = area.x + (area.w - w).max(0) / 2;
    draw_text(x, y, text, font, area.w - 8, ink);
}

fn draw_secondary_button(area: RectI, text: &str, font: Font, focused: bool) {
    let ink = if focused { Ink::White } else { Ink::Black };
    if focused {
        Renderer::fill_shape(rect(area), Shape::Rounded(20), Ink::Black);
        Renderer::stroke_shape(
            rect(inset_rect(area, 4, 4)),
            Shape::Rounded(16),
            2,
            Ink::White,
        );
    } else {
        Renderer::fill_shape(rect(area), Shape::Rounded(20), Ink::White);
        Renderer::stroke_shape(rect(area), Shape::Rounded(20), 2, Ink::Black);
    }
    let y = area.y + (area.h - font.line_height()).max(0) / 2;
    let w = font.text_width(text);
    let x = area.x + (area.w - w).max(0) / 2;
    draw_text(x, y, text, font, area.w - 8, ink);
}

#[allow(dead_code)]
fn detail_button_label(prefix: &str, title: &str) -> String {
    let mut out = String::from(prefix);
    out.push(' ');
    out.push_str(title);
    out
}

fn draw_wrapped_lines(
    x: i32,
    y: i32,
    width: i32,
    text: &str,
    font: Font,
    line_h: i32,
    ink: Ink,
) -> i32 {
    if text.is_empty() || width <= 0 {
        return 0;
    }
    let spans = wrapped_line_spans(text, width, |line| font.text_width(line));
    if spans.is_empty() {
        return 0;
    }
    for (i, span) in spans.iter().enumerate() {
        let line = text
            .get(span.start as usize..span.end as usize)
            .unwrap_or("");
        draw_text(x, y + i as i32 * line_h, line, font, width, ink);
    }
    spans.len() as i32
}

fn draw_wrapped_two(
    x: i32,
    y: i32,
    width: i32,
    text: &str,
    font: Font,
    line_h: i32,
    ink: Ink,
) -> i32 {
    if text.is_empty() || width <= 0 {
        return 0;
    }
    let wrap = dessen_ui::text::wrap_two_lines(text, width, |line| font.text_width(line));
    let first = wrap.first(text);
    let mut lines = 1;
    if !first.is_empty() {
        Renderer::draw_truncated(Point::new(x, y), first, font, width, ink);
    }
    if wrap.lines >= 2 {
        let second = wrap.second(text);
        if !second.is_empty() {
            Renderer::draw_truncated(Point::new(x, y + line_h), second, font, width, ink);
            lines = 2;
        }
    }
    lines
}

/// Vector version-transition arrow: short horizontal shaft + open arrowhead,
/// same ink as the adjacent text and vertically centered on the line. The
/// logical copy keeps ASCII `->` for inspect/accessibility; the screen never
/// draws `->` or an unsupported Unicode arrow glyph.
const VERSION_ARROW_W: i32 = 16;
const VERSION_ARROW_GAP: i32 = 5;
const VERSION_ARROW_HEAD: i32 = 6;
const VERSION_ARROW_SPREAD: i32 = 5;
const VERSION_ARROW_STROKE: i32 = 2;

fn draw_version_arrow(x: i32, center_y: i32, ink: Ink) {
    let tip_x = x + VERSION_ARROW_W - 1;
    Renderer::draw_thick_line(
        Point::new(x, center_y),
        Point::new(tip_x, center_y),
        VERSION_ARROW_STROKE,
        ink,
    );
    Renderer::draw_thick_line(
        Point::new(tip_x - VERSION_ARROW_HEAD, center_y - VERSION_ARROW_SPREAD),
        Point::new(tip_x, center_y),
        VERSION_ARROW_STROKE,
        ink,
    );
    Renderer::draw_thick_line(
        Point::new(tip_x - VERSION_ARROW_HEAD, center_y + VERSION_ARROW_SPREAD),
        Point::new(tip_x, center_y),
        VERSION_ARROW_STROKE,
        ink,
    );
}

/// Draws text, rendering `A -> B` transitions as text segments separated by
/// the vector arrow glyph. Narrow extreme strings keep the vector arrow and
/// shorten only the dynamic version segments rather than ever painting ASCII
/// `->`.
fn draw_version_line(x: i32, y: i32, max_w: i32, text: &str, font: Font, ink: Ink) {
    let Some((left, right)) = crate::model::version_transition_parts(text) else {
        draw_text(x, y, text, font, max_w, ink);
        return;
    };
    let center_y = y + (font.line_height().max(1) + 1) / 2;
    let lw = font.text_width(left);
    let rw = font.text_width(right);
    let span = VERSION_ARROW_GAP + VERSION_ARROW_W + VERSION_ARROW_GAP;
    let total = lw + span + rw;
    if total <= max_w {
        if lw > 0 {
            draw_text(x, y, left, font, lw, ink);
        }
        draw_version_arrow(x + lw + VERSION_ARROW_GAP, center_y, ink);
        if rw > 0 {
            draw_text(x + lw + span, y, right, font, rw, ink);
        }
        return;
    }
    let avail = (max_w - span).max(0);
    let sum = (lw + rw).max(1);
    let left_room = avail * lw / sum;
    let right_room = avail - left_room;
    if left_room > 0 {
        draw_text(x, y, left, font, left_room, ink);
    }
    draw_version_arrow(x + left_room + VERSION_ARROW_GAP, center_y, ink);
    if right_room > 0 {
        draw_text(x + left_room + span, y, right, font, right_room, ink);
    }
}

impl AppsView<'_> {
    fn notice_text(&self) -> &str {
        if !self.notice.is_empty() {
            self.notice
        } else {
            self.banner
        }
    }

    fn layout(&self, origin: Point, g: HeaderGeometry) -> RootLayout {
        let w = self.screen_w.max(0);
        let h = self.screen_h.max(0);
        let content_x = origin.x + MARGIN;
        let content_w = (w - 2 * MARGIN).max(0);
        let content_top = g.content_top;
        let viewport = RectI::new(
            origin.x,
            content_top,
            w,
            (origin.y + h - BOTTOM_MARGIN - content_top).max(0),
        );
        if self.detail.is_some() {
            return RootLayout {
                tab_row: None,
                tabs: None,
                summary: None,
                update_all: None,
                empty: None,
                primary_refresh: None,
                notice: None,
                error_card: None,
                retry: None,
                rows: Vec::new(),
                viewport,
                footer: None,
            };
        }
        if let Some(kind) = self.error {
            let card_h = if kind == ErrorKind::Location {
                258
            } else {
                170
            };
            let card = RectI::new(content_x, content_top, content_w, card_h);
            let retry = RectI::new(content_x, card.bottom() + 12, content_w, PRIMARY_H);
            return RootLayout {
                tab_row: None,
                tabs: None,
                summary: None,
                update_all: None,
                empty: None,
                primary_refresh: None,
                notice: None,
                error_card: Some(card),
                retry: Some(retry),
                rows: Vec::new(),
                viewport,
                footer: None,
            };
        }
        let notice_text = self.notice_text();
        let tab_rows = tab_row_indices(self.rows, self.tab);
        let geom = root_page_geometry(
            self.screen_w.max(0),
            self.screen_h.max(0),
            self.inset_top,
            self.tab,
            tab_rows.len(),
            self.updates,
            notice_text,
            self.page_start,
        );
        let (tab_row, tabs) = root_tabs_rect(self.screen_w.max(0), self.inset_top, origin);
        let summary = geom
            .summary_y
            .map(|y| RectI::new(content_x, origin.y + y, content_w, SUMMARY_H));
        let update_all = geom
            .update_all_y
            .map(|y| RectI::new(content_x, origin.y + y, content_w, PRIMARY_H));
        let empty = geom
            .empty_y
            .map(|y| RectI::new(content_x, origin.y + y, content_w, EMPTY_H));
        let primary_refresh = geom
            .refresh_y
            .map(|y| RectI::new(content_x, origin.y + y, content_w, PRIMARY_H));
        let notice = geom
            .notice
            .map(|(y, hgt)| RectI::new(content_x, origin.y + y, content_w, hgt));
        let list_top = geom.list_top + origin.y;
        let footer = if tab_rows.is_empty() {
            None
        } else {
            let label = crate::model::plugin_position_text(
                geom.page_start,
                geom.rows.len(),
                geom.total_rows,
            );
            let width = Font::ui_small().text_width(&label);
            Some(root_footer_rect(
                self.screen_w,
                self.screen_h,
                origin,
                width,
            ))
        };
        let list_viewport = RectI::new(
            origin.x,
            list_top,
            w,
            (origin.y + h
                - BOTTOM_MARGIN
                - list_top
                - footer.map_or(0, |_| footer_line_height() + FOOTER_GAP))
            .max(0),
        );
        let rows = geom
            .rows
            .iter()
            .filter_map(|(y, logical)| {
                let global = *tab_rows.get(*logical)?;
                Some((
                    RectI::new(content_x, origin.y + y, content_w, ROW_H),
                    global,
                ))
            })
            .collect();
        RootLayout {
            tab_row: Some(tab_row),
            tabs: Some(tabs),
            summary,
            update_all,
            empty,
            primary_refresh,
            notice,
            error_card: None,
            retry: None,
            rows,
            viewport: list_viewport,
            footer,
        }
    }

    fn header_geometry(&self, origin: Point, title: &str, trailing: i32) -> HeaderGeometry {
        let g = header_layout_with_trailing(
            self.screen_w.max(0),
            self.inset_top,
            Font::ui().bold().text_width(title),
            Font::ui().line_height().max(1),
            trailing,
        );
        shift_header(g, origin)
    }
}

impl Node<crate::screens::Msg> for AppsView<'_> {
    fn measure(&mut self, available: Size) {
        self.screen_w = available.width.max(self.screen_w).max(available.width);
        self.screen_h = available.height.max(self.screen_h).max(available.height);
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }
    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let full = RectI::new(origin.x, origin.y, self.screen_w, self.screen_h);
        Renderer::fill_shape(rect(full), Shape::Rect, Ink::White);
        if let Some(detail) = &self.detail {
            self.render_detail(origin, detail);
            return;
        }
        let g = self.header_geometry(origin, "Bento Apps", MIN_TOUCH);
        draw_root_header(&g, self.status);
        let layout = self.layout(origin, g);
        if let Some(kind) = self.error {
            self.render_error(&layout, kind);
            return;
        }
        let body_bold = Font::ui().bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        if let (Some(tab_row), Some(tabs)) = (layout.tab_row, layout.tabs.as_ref()) {
            draw_tabs(tabs, &RootTab::LABELS, small_bold, self.tab.index(), None);
            let _ = tab_row;
            xpui::describe!(
                "tabs",
                rect(tab_row),
                self.tab.label(),
                "style" => "page",
                "focus" => "none"
            );
        }
        if let Some(summary) = layout.summary {
            let checked = self.checked.as_str();
            let cw = small.text_width(checked).min(summary.w).max(0);
            let gap = if cw > 0 { 12 } else { 0 };
            if let Some(text) = self.summary.as_deref() {
                draw_text(
                    summary.x,
                    summary.y,
                    text,
                    small_bold,
                    (summary.w - cw - gap).max(0),
                    Ink::Black,
                );
            }
            if cw > 0 {
                draw_text(
                    summary.right() - cw,
                    summary.y,
                    checked,
                    small,
                    cw,
                    Ink::Black,
                );
            }
        }
        if let Some(btn) = layout.update_all {
            let label = {
                let mut s = String::from("Update all (");
                dessen_data::fmt::push_u32(&mut s, self.updates as u32);
                s.push(')');
                s
            };
            draw_button_text(
                btn,
                &label,
                body_bold,
                Ink::White,
                self.focus == Focus::UpdateAll,
            );
            xpui::describe!(
                "button",
                rect(btn),
                label.as_str(),
                "style" => "prominent",
                "focused" => if self.focus == Focus::UpdateAll { "yes" } else { "no" }
            );
        }
        if let Some(card) = layout.empty {
            outline_rounded(card, 20, 2, Ink::Black, Ink::White);
            match self.tab {
                RootTab::Updates => {
                    let box_check = RectI::new(card.x + 18, card.y + (EMPTY_H - 24) / 2, 24, 24);
                    let p0 = Point::new(box_check.x + 4, box_check.y + 11);
                    let p1 = Point::new(box_check.x + 10, box_check.y + 17);
                    let p2 = Point::new(box_check.x + 20, box_check.y + 5);
                    Renderer::draw_thick_line(p0, p1, 3, Ink::Black);
                    Renderer::draw_thick_line(p1, p2, 3, Ink::Black);
                    let (title, sub) = if self.installed == 0 {
                        (
                            "Nothing to update",
                            String::from("No installed Bento plugins"),
                        )
                    } else {
                        let mut sub = String::new();
                        dessen_data::fmt::push_u32(&mut sub, self.installed as u32);
                        if self.installed == 1 {
                            sub.push_str(" Bento plugin");
                        } else {
                            sub.push_str(" Bento plugins");
                        }
                        sub.push_str(" \u{00B7} checked just now");
                        ("You are up to date", sub)
                    };
                    let text_x = card.x + 56;
                    let text_w = (card.w - 56 - 12).max(0);
                    let sub_lh = small.line_height().max(1);
                    let sub_spans = wrapped_line_spans(&sub, text_w, |line| small.text_width(line));
                    let sub_lines = if sub_spans.is_empty() {
                        1
                    } else {
                        sub_spans.len() as i32
                    };
                    let (title_y, sub_y) = if sub_lines > 1 {
                        (card.y + 4, card.y + 36)
                    } else {
                        (card.y + 13, card.y + 50)
                    };
                    draw_text(text_x, title_y, title, body_bold, text_w, Ink::Black);
                    if sub_spans.is_empty() {
                        draw_text(text_x, sub_y, &sub, small, text_w, Ink::Black);
                    } else {
                        for (i, span) in sub_spans.iter().enumerate() {
                            let line = sub
                                .get(span.start as usize..span.end as usize)
                                .unwrap_or("");
                            draw_text(
                                text_x,
                                sub_y + i as i32 * sub_lh,
                                line,
                                small,
                                text_w,
                                Ink::Black,
                            );
                        }
                    }
                }
                RootTab::Installed | RootTab::Available => {
                    let (title, body) = if self.tab == RootTab::Installed {
                        ("No Bento plugins installed", crate::model::PLUGIN_HUB_HINT)
                    } else {
                        (
                            "No new Bento plugins",
                            "All published Bento plugins are installed",
                        )
                    };
                    let text_x = card.x + 16;
                    let text_w = (card.w - 32).max(0);
                    let title_lh = body_bold.line_height().max(1);
                    let body_lh = small.line_height().max(1);
                    let spans = wrapped_line_spans(body, text_w, |line| small.text_width(line));
                    let lines = if spans.is_empty() {
                        1
                    } else {
                        spans.len() as i32
                    };
                    let gap = if lines > 1 { 3 } else { 5 };
                    let block_h = title_lh + gap + lines * body_lh;
                    let y = card.y + (card.h - block_h).max(0) / 2;
                    draw_text(text_x, y, title, body_bold, text_w, Ink::Black);
                    if spans.is_empty() {
                        draw_text(text_x, y + title_lh + gap, body, small, text_w, Ink::Black);
                    } else {
                        for (i, span) in spans.iter().enumerate() {
                            let line = body
                                .get(span.start as usize..span.end as usize)
                                .unwrap_or("");
                            draw_text(
                                text_x,
                                y + title_lh + gap + i as i32 * body_lh,
                                line,
                                small,
                                text_w,
                                Ink::Black,
                            );
                        }
                    }
                }
            }
        }
        if let Some(btn) = layout.primary_refresh {
            draw_button_text(
                btn,
                "Refresh",
                body_bold,
                Ink::White,
                self.focus == Focus::Refresh,
            );
            xpui::describe!(
                "button",
                rect(btn),
                "Refresh",
                "style" => "prominent",
                "focused" => if self.focus == Focus::Refresh { "yes" } else { "no" }
            );
        }
        if let Some(notice) = layout.notice {
            draw_wrapped_two(
                notice.x,
                notice.y,
                notice.w,
                self.notice_text(),
                small_bold,
                small.line_height().max(1),
                Ink::Black,
            );
        }
        Renderer::clip(rect(layout.viewport));
        for (rect_row, index) in &layout.rows {
            if rect_row.bottom() <= layout.viewport.y || rect_row.y >= layout.viewport.bottom() {
                continue;
            }
            if let Some(row) = self.rows.get(*index) {
                self.render_row(
                    *rect_row,
                    *index,
                    row,
                    self.icons.get(*index).and_then(|i| i.as_ref()),
                );
            }
        }
        Renderer::clear_clip();
        if let Some(footer) = layout.footer {
            let tab_rows = tab_row_indices(self.rows, self.tab);
            let label = crate::model::plugin_position_text(
                self.page_start,
                layout.rows.len(),
                tab_rows.len(),
            );
            draw_text(footer.x, footer.y, &label, small, footer.w, Ink::Black);
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<crate::screens::Msg>) {
        use crate::screens::Msg;
        if let Some(detail) = &self.detail {
            let g = self.header_geometry(origin, "Plugin details", MIN_TOUCH);
            out.declare(rect(g.back_target), InputMask::TAP, Trigger::Back);
            if g.trailing.w > 0 {
                out.declare(
                    rect(g.trailing),
                    InputMask::TAP,
                    Trigger::Message(Msg::Refresh),
                );
            }
            let actions = detail_action_rects(self.screen_h, origin, self.screen_w, detail.row);
            if let Some(open) = actions.open {
                out.declare(
                    rect(open),
                    InputMask::TAP,
                    Trigger::Message(Msg::DetailOpen),
                );
            }
            if let Some(update) = actions.update {
                out.declare(
                    rect(update),
                    InputMask::TAP,
                    Trigger::Message(Msg::DetailUpdate),
                );
            }
            return;
        }
        let g = self.header_geometry(origin, "Bento Apps", MIN_TOUCH);
        out.declare(rect(g.back_target), InputMask::TAP, Trigger::Back);
        if g.trailing.w > 0 {
            out.declare(
                rect(g.trailing),
                InputMask::TAP,
                Trigger::Message(Msg::Refresh),
            );
        }
        let layout = self.layout(origin, g);
        if let Some(tabs) = layout.tabs.as_ref() {
            for (index, hit) in tabs.hits.iter().enumerate() {
                if hit.w > 0 && hit.h > 0 {
                    out.declare(
                        rect(*hit),
                        InputMask::TAP,
                        Trigger::Message(Msg::TabTap(index)),
                    );
                }
            }
        }
        if let Some(retry) = layout.retry {
            out.declare(rect(retry), InputMask::TAP, Trigger::Message(Msg::Retry));
            return;
        }
        if let Some(btn) = layout.update_all {
            out.declare(rect(btn), InputMask::TAP, Trigger::Message(Msg::UpdateAll));
        }
        if let Some(btn) = layout.primary_refresh {
            out.declare(rect(btn), InputMask::TAP, Trigger::Message(Msg::Refresh));
        }
        for (r, index) in &layout.rows {
            if r.y < layout.viewport.bottom() && r.bottom() > layout.viewport.y {
                out.declare(
                    rect(*r),
                    InputMask::TAP,
                    Trigger::Message(Msg::OpenRow(*index)),
                );
            }
        }
    }
}

impl View<crate::screens::Msg> for AppsView<'_> {
    fn body(self) -> impl View<crate::screens::Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<crate::screens::Msg> {
        self
    }
}

impl AppsView<'_> {
    fn render_row(&self, area: RectI, index: usize, row: &Row, image: Option<&IconImage>) {
        let focused = self.focus == Focus::Row(index);
        let ink = if focused { Ink::White } else { Ink::Black };
        if focused {
            Renderer::fill_shape(rect(area), Shape::Rounded(20), Ink::Black);
            xpui::describe!("selected", rect(area), "");
        } else {
            outline_rounded(area, 20, 2, Ink::Black, Ink::White);
        }
        let inner_x = area.x + 2;
        let inner_y = area.y + 2;
        let icon_box = RectI::new(inner_x + 12, inner_y + 18, 56, 56);
        if focused {
            Renderer::fill_shape(rect(icon_box), Shape::Rounded(8), Ink::White);
        }
        draw_icon_in_box(icon_box, image, Ink::Black);
        xpui::describe!(
            "icon",
            rect(icon_box),
            row.title.as_str(),
            "state" => if image.is_some() { "image" } else { "glyph" }
        );
        let text_x = inner_x + 80;
        let small = Font::ui_small();
        let small_bold = small.bold();
        let sub_y = area.y + 50;
        let chev = RectI::new(area.right() - 2 - 16 - 16, area.y + 35, 16, 26);
        let subtitle = row.subtitle.as_str();
        let show_badge = self.tab == RootTab::Installed && row.status == RowStatus::Update;
        let badge_label = "New";
        let badge = if show_badge {
            let bw = (small_bold.text_width(badge_label) + 20).max(40);
            let bh = 24;
            let bx = chev.x - 8 - bw;
            let by = sub_y + (small.line_height() - bh) / 2;
            Some((RectI::new(bx, by, bw, bh), badge_label))
        } else {
            None
        };
        let title_w = (area.right() - 2 - 48 - text_x).max(0);
        let sub_w = if let Some((badge_rect, _)) = badge {
            (badge_rect.x - 10 - text_x).max(0)
        } else {
            title_w
        };
        draw_text(
            text_x,
            area.y + 12,
            &row.title,
            Font::ui().bold(),
            title_w,
            ink,
        );
        draw_version_line(text_x, sub_y, sub_w, subtitle, small, ink);
        if let Some((badge_rect, label)) = badge {
            Renderer::stroke_shape(rect(badge_rect), Shape::Rounded(8), 2, ink);
            let y = badge_rect.y + (badge_rect.h - small_bold.line_height().max(1)) / 2;
            draw_text(
                badge_rect.x + 10,
                y,
                label,
                small_bold,
                badge_rect.w - 20,
                ink,
            );
        }
        chevron_right(chev, ink);
        xpui::describe!(
            "row",
            rect(area),
            row.title.as_str(),
            "subtitle" => subtitle,
            "installed" => if row.is_installed() { row.installed_version.as_str() } else { "" },
            "latest" => row.latest_version.as_str(),
            "state" => row.status.key(),
            "arrow" => if crate::model::version_transition_parts(subtitle).is_some() {
                "vector"
            } else {
                "none"
            },
            "opens" => "Plugin details",
            "selected" => if focused { "yes" } else { "no" }
        );
    }

    fn render_error(&self, layout: &RootLayout, kind: ErrorKind) {
        let Some(card) = layout.error_card else {
            return;
        };
        let (title, body) = error_copy(kind);
        outline_rounded(card, 20, 2, Ink::Black, Ink::White);
        let title_font = Font::ui().bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        let inner_x = card.x + 22;
        let inner_w = card.w - 44;
        draw_text(inner_x, card.y + 22, title, title_font, inner_w, Ink::Black);
        let mut y = card.y + 22 + title_font.line_height() + 10;
        let lh = small.line_height().max(1);
        y += draw_wrapped_lines(inner_x, y, inner_w, body, small, lh, Ink::Black) * lh;
        if kind == ErrorKind::Location {
            y += 8;
            for line in ["/.crosspoint/plugins", "/plugins", "/.plugins"] {
                draw_text(inner_x, y, line, small_bold, inner_w, Ink::Black);
                y += 21;
            }
            y += 8;
            draw_wrapped_lines(
                inner_x,
                y,
                inner_w,
                "Check the SD card and that Plugins is enabled in Settings, then try again.",
                small,
                lh,
                Ink::Black,
            );
        }
        if let Some(retry) = layout.retry {
            draw_button_text(
                retry,
                "Retry",
                Font::ui().bold(),
                Ink::White,
                self.focus == Focus::Retry,
            );
            xpui::describe!(
                "button",
                rect(retry),
                "Retry",
                "style" => "prominent",
                "focused" => if self.focus == Focus::Retry { "yes" } else { "no" }
            );
        }
    }

    fn render_detail(&self, origin: Point, detail: &DetailView<'_>) {
        let g = self.header_geometry(origin, "Plugin details", MIN_TOUCH);
        draw_detail_header(&g, self.status);
        let content_x = origin.x + MARGIN;
        let content_w = (self.screen_w - 2 * MARGIN).max(0);
        let top = g.content_top;
        let body_bold = Font::ui().bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        let frame = RectI::new(content_x, top, 72, 72);
        Renderer::fill_shape(rect(frame), Shape::Rounded(16), Ink::White);
        Renderer::stroke_shape(rect(frame), Shape::Rounded(16), 2, Ink::Black);
        let icon_box = RectI::new(frame.x + 8, frame.y + 8, 56, 56);
        draw_icon_in_box(icon_box, detail.icon, Ink::Black);
        xpui::describe!(
            "icon",
            rect(icon_box),
            detail.row.title.as_str(),
            "state" => if detail.icon.is_some() { "image" } else { "glyph" }
        );
        let text_x = frame.right() + 16;
        let text_w = (content_x + content_w - text_x).max(0);
        draw_text(
            text_x,
            top,
            &detail.row.title,
            body_bold,
            text_w,
            Ink::Black,
        );
        let versions_y = top + 36;
        let versions = detail.row.detail_versions();
        draw_version_line(text_x, versions_y, text_w, &versions, small, Ink::Black);
        xpui::describe!(
            "text",
            Rect::new(text_x, versions_y, text_w, small.line_height().max(1)),
            versions.as_str(),
            "font" => "small",
            "bold" => "no",
            "arrow" => if crate::model::version_transition_parts(versions.as_str()).is_some() {
                "vector"
            } else {
                "none"
            }
        );
        let status_y = versions_y + small.line_height().max(1) + DETAIL_STATUS_GAP;
        let status_lh = small_bold.line_height().max(1);
        match detail.row.status {
            RowStatus::UpToDate => {
                let check_side = 12;
                let check = RectI::new(
                    text_x,
                    status_y + (status_lh - check_side).max(0) / 2,
                    check_side,
                    check_side,
                );
                draw_checkmark(check, Ink::Black);
                draw_text(
                    text_x + 17,
                    status_y,
                    "Up to date",
                    small_bold,
                    (text_w - 17).max(0),
                    Ink::Black,
                );
            }
            _ => {
                draw_text(
                    text_x,
                    status_y,
                    detail.row.detail_status(),
                    small_bold,
                    text_w,
                    Ink::Black,
                );
            }
        }
        let notice_text = if !self.notice.is_empty() {
            self.notice
        } else {
            self.banner
        };
        let mut cap_y = top + DETAIL_IDENTITY_H + 16;
        if !notice_text.is_empty() {
            let notice_y = top + DETAIL_IDENTITY_H + 8;
            let lh = small.line_height().max(1);
            let lines = draw_wrapped_two(
                content_x,
                notice_y,
                content_w,
                notice_text,
                small_bold,
                lh,
                Ink::Black,
            );
            cap_y = notice_y + lh * lines.max(1) + 10;
        }
        let cap = RectI::new(content_x, cap_y, content_w, CAPTION_H);
        draw_text(cap.x, cap.y, "ABOUT", small_bold, cap.w / 2, Ink::Black);
        let tw = small_bold.text_width("ABOUT").min(cap.w / 2);
        let rule_x = cap.x + tw + 10;
        let rule_w = (cap.right() - rule_x).max(0);
        if rule_w > 0 {
            Renderer::fill_shape(
                Rect::new(rule_x, cap.y + cap.h / 2, rule_w, 1),
                Shape::Rect,
                Ink::Black,
            );
        }
        let actions = detail_action_rects(self.screen_h, origin, self.screen_w, detail.row);
        let bottom_top = actions
            .open
            .map(|r| r.y)
            .or_else(|| actions.update.map(|r| r.y))
            .or_else(|| actions.hint.map(|r| r.y));
        let desc_top = cap_y + CAPTION_H + 10;
        let desc_bottom = match bottom_top {
            Some(top_limit) => (top_limit - 12).max(desc_top),
            None => (origin.y + self.screen_h - 20).max(desc_top),
        };
        let desc_area = RectI::new(
            content_x,
            desc_top,
            content_w,
            (desc_bottom - desc_top).max(0),
        );
        Renderer::clip(rect(desc_area));
        let font = Font::ui();
        let line_h = font.line_height().max(1);
        let visible = (desc_area.h / line_h).max(1) as usize;
        if detail.lines.is_empty() {
            draw_text(
                desc_area.x,
                desc_area.y,
                detail.description,
                font,
                desc_area.w,
                Ink::Black,
            );
        } else {
            let start = detail.scroll.min(detail.lines.len().saturating_sub(1));
            for (i, span) in detail.lines.iter().skip(start).take(visible).enumerate() {
                let text = detail
                    .description
                    .get(span.start as usize..span.end as usize)
                    .unwrap_or("");
                let y = desc_area.y + i as i32 * line_h;
                draw_text(desc_area.x, y, text, font, desc_area.w, Ink::Black);
            }
        }
        Renderer::clear_clip();
        if desc_area.h > 0 {
            let used = detail.lines.len() as i32 * line_h;
            if used > desc_area.h && detail.scroll + visible < detail.lines.len() {
                let track = RectI::new(desc_area.right() - 3, desc_area.y, 3, desc_area.h);
                Renderer::fill_shape(rect(track), Shape::Rect, Ink::White);
                let thumb_h =
                    (desc_area.h * visible as i32 / detail.lines.len().max(1) as i32).max(12);
                let max_scroll = detail.lines.len().saturating_sub(visible).max(1) as i32;
                let thumb_y =
                    desc_area.y + (desc_area.h - thumb_h) * detail.scroll as i32 / max_scroll;
                Renderer::fill_shape(
                    Rect::new(track.x, thumb_y, 3, thumb_h),
                    Shape::Rounded(1),
                    Ink::Black,
                );
            }
        }
        if let Some(open) = actions.open {
            let focused = detail.focus == DetailFocus::Open;
            if actions.open_primary {
                draw_button_text(open, "Open", body_bold, Ink::White, focused);
            } else {
                draw_secondary_button(open, "Open", body_bold, focused);
            }
            xpui::describe!(
                "button",
                rect(open),
                detail_button_label("Open", &detail.row.title).as_str(),
                "label" => "Open",
                "style" => if actions.open_primary || focused { "prominent" } else { "bordered" },
                "focused" => if focused { "yes" } else { "no" }
            );
        }
        if let Some(update) = actions.update {
            let focused = detail.focus == DetailFocus::Update;
            draw_button_text(update, "Update", body_bold, Ink::White, focused);
            xpui::describe!(
                "button",
                rect(update),
                detail_button_label("Update", &detail.row.title).as_str(),
                "label" => "Update",
                "style" => "prominent",
                "focused" => if focused { "yes" } else { "no" }
            );
        }
        if let Some(card) = actions.hint {
            outline_rounded(card, 20, 2, Ink::Black, Ink::White);
            let (title, body) = crate::model::detail_available_hint();
            draw_text(
                card.x + 18,
                card.y + 8,
                title,
                body_bold,
                card.w - 36,
                Ink::Black,
            );
            draw_text(
                card.x + 18,
                card.y + 44,
                body,
                small,
                card.w - 36,
                Ink::Black,
            );
        }
    }
}

const DETAIL_IDENTITY_H: i32 = 84;
const DETAIL_STATUS_GAP: i32 = 8;
const DETAIL_ACTION_GAP: i32 = 12;
const DETAIL_HINT_H: i32 = 72;

struct DetailActions {
    open: Option<RectI>,
    update: Option<RectI>,
    open_primary: bool,
    hint: Option<RectI>,
}

fn detail_action_rects(screen_h: i32, origin: Point, screen_w: i32, row: &Row) -> DetailActions {
    let x = origin.x + MARGIN;
    let w = (screen_w - 2 * MARGIN).max(0);
    let bottom_y = origin.y + screen_h - 20 - PRIMARY_H;
    let can_open = row.detail_can_open();
    let can_update = row.detail_can_update();
    let mut open = None;
    let mut update = None;
    if can_open && can_update {
        update = Some(RectI::new(x, bottom_y, w, PRIMARY_H));
        open = Some(RectI::new(
            x,
            bottom_y - DETAIL_ACTION_GAP - PRIMARY_H,
            w,
            PRIMARY_H,
        ));
    } else if can_open {
        open = Some(RectI::new(x, bottom_y, w, PRIMARY_H));
    } else if can_update {
        update = Some(RectI::new(x, bottom_y, w, PRIMARY_H));
    }
    let hint = if row.status == RowStatus::Available {
        Some(RectI::new(
            x,
            origin.y + screen_h - 20 - DETAIL_HINT_H,
            w,
            DETAIL_HINT_H,
        ))
    } else {
        None
    };
    DetailActions {
        open,
        update,
        open_primary: can_open && !can_update,
        hint,
    }
}

pub struct SkeletonView<'a> {
    pub status: &'a Status,
    pub inset_top: i32,
    pub screen_w: i32,
    pub screen_h: i32,
    /// Whether the header Back arrow is tappable. False during Boot so input
    /// cannot leave the first skeleton frame before setup runs.
    pub back_enabled: bool,
    pub measured: Size,
}

impl Node<crate::screens::Msg> for SkeletonView<'_> {
    fn measure(&mut self, available: Size) {
        self.screen_w = available.width.max(0);
        self.screen_h = available.height.max(0);
        self.measured = Size::new(self.screen_w, self.screen_h);
    }
    fn size(&self) -> Size {
        self.measured
    }
    fn render(&self, origin: Point) {
        let full = RectI::new(origin.x, origin.y, self.screen_w, self.screen_h);
        Renderer::fill_shape(rect(full), Shape::Rect, Ink::White);
        let g = shift_header(
            header_layout_with_trailing(
                self.screen_w.max(0),
                self.inset_top,
                Font::ui().bold().text_width("Bento Apps"),
                Font::ui().line_height().max(1),
                MIN_TOUCH,
            ),
            origin,
        );
        draw_root_header(&g, self.status);
        let x = origin.x + MARGIN;
        let w = (self.screen_w - 2 * MARGIN).max(0);
        let bar = |x: i32, y: i32, ww: i32, hh: i32| {
            if ww > 0 && hh > 0 {
                Renderer::fill_shape(Rect::new(x, y, ww, hh), Shape::Rounded(hh / 2), Ink::Black);
            }
        };
        let (tab_row, tabs) = root_tabs_rect(self.screen_w.max(0), self.inset_top, origin);
        let small_bold = Font::ui_small().bold();
        draw_tabs(&tabs, &RootTab::LABELS, small_bold, 0, None);
        let _ = tab_row;
        xpui::describe!(
            "tabs",
            rect(tab_row),
            RootTab::Installed.label(),
            "style" => "page",
            "focus" => "none"
        );
        let mut y = g.content_top + TAB_ROW_H + TAB_CONTENT_GAP;
        let viewport_bottom =
            origin.y + self.screen_h - BOTTOM_MARGIN - (footer_line_height() + FOOTER_GAP);
        while y + ROW_H <= viewport_bottom {
            let row = RectI::new(x, y, w, ROW_H);
            outline_rounded(row, 20, 2, Ink::Black, Ink::White);
            let inner_x = row.x + 2;
            let inner_y = row.y + 2;
            let icon = RectI::new(inner_x + 12, inner_y + 18, 56, 56);
            Renderer::stroke_shape(rect(icon), Shape::Rounded(10), 2, Ink::Black);
            bar(inner_x + 80, inner_y + 29, 148.min(w - 80), 10);
            bar(inner_x + 80, inner_y + 53, 112.min(w - 80), 8);
            chevron_right(RectI::new(row.right() - 34, row.y + 35, 16, 26), Ink::Black);
            y += ROW_PITCH;
        }
        let footer = root_footer_rect(self.screen_w, self.screen_h, origin, FOOTER_PLACEHOLDER_W);
        let bar_h = 8.min(footer.h).max(0);
        bar(
            footer.x,
            footer.y + (footer.h - bar_h).max(0) / 2,
            footer.w,
            bar_h,
        );
    }
    fn interactions(&mut self, origin: Point, out: &mut Interactions<crate::screens::Msg>) {
        let g = shift_header(
            header_layout_with_trailing(
                self.screen_w.max(0),
                self.inset_top,
                Font::ui().bold().text_width("Bento Apps"),
                Font::ui().line_height().max(1),
                MIN_TOUCH,
            ),
            origin,
        );
        if self.back_enabled {
            out.declare(rect(g.back_target), InputMask::TAP, Trigger::Back);
        }
    }
}

impl View<crate::screens::Msg> for SkeletonView<'_> {
    fn body(self) -> impl View<crate::screens::Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<crate::screens::Msg> {
        self
    }
}
