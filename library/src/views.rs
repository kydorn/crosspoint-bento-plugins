//! The screen's views: the page (tab strip, grouped rows, empty/error
//! messages, position readout) and the tab-visibility picker overlay.
//!
//! Both are XPUI `Node`s drawing through `Renderer` directly. The page uses
//! the shared Bento Home status strip/header and segmented pill tabs over a
//! RoundedRaff list: 20 px margins, rounded row cards (radius 20) whose
//! selected row is an inverted black card with white text, 4 px gaps,
//! small-bold segmented tabs (the active tab is always solid black with
//! white text and its direction triangle), quiet hairline section captions
//! (no boxes or dithered fills, to reduce ghosting), and a rounded 18 px
//! picker dialog with a 2 px frame.

use alloc::string::String;
use xpui::{
    Font, Hint, Ink, InputMask, Interactions, Node, Point, Rect, Renderer, ScreenChrome, Seal,
    Shape, Size, Trigger, View,
};

use dessen_data::library::{ProgressMark, progress_mark};
use dessen_ui::geometry::{RectI, rect, rect_i};
use dessen_ui::glyph::{
    CHECKMARK_H, CHECKMARK_W, draw_checkmark, draw_settings_gear, outline_rounded,
};
use dessen_ui::header::{HeaderGeometry, MIN_TOUCH, draw_header, header_layout_with_trailing};
use dessen_ui::progress::ProgressModal;
use dessen_ui::status::Status;
use dessen_ui::tabs::{
    PILL_H, ROW_H, TabDirection, TabsGeometry, draw_tabs_with_direction, tabs_geometry_count,
};

use crate::config::{TAB_COUNT, tab_label};
use crate::screen::Msg;
use crate::sheet::{self, Cover, SheetBook};
use crate::text::{self, ELLIPSIS, TwoLines};

// RoundedRaff geometry shared by the page and the picker. The list is now
// full-screen inside the shared header's 20 px margin (no XPUI stock bar).
const LIST_INSET: i32 = 20;
const ROW_TEXT_PAD: i32 = 20;
const ROW_RADIUS: i32 = 20;
const ROW_GAP: i32 = 4;
const TAB_HEIGHT: i32 = ROW_H;
const LIST_GAP: i32 = 2;
const HEADING_VPAD: i32 = 5;
const HEADING_RULE_GAP: i32 = 10;
const HEADING_RULE_MIN: i32 = 12;
const BOTTOM_MARGIN: i32 = 8;
const ROW_MIN_TOUCH: i32 = 56;
const POPUP_SIDE_MARGIN: i32 = 20;
const POPUP_RADIUS: i32 = 18;
const POPUP_FRAME: i32 = 2;
const POPUP_PAD: i32 = 24;
const POPUP_GAP: i32 = 6;
const POPUP_SELECTION_VPAD: i32 = 10;
const POPUP_ROW_RADIUS: i32 = 20;
const DONE_RADIUS: i32 = 18;
const PICKER_BOX: i32 = 20;
const PICKER_BOX_GAP: i32 = 10;

/// Pixel sizes measured once from the host's fonts, using RoundedRaff's
/// metrics: 56 px minimum touch rows, 20 px text padding, 4 px row gaps,
/// 20 px corner radius, 56 px shared segmented tab row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics {
    pub body_lh: i32,
    pub small_lh: i32,
    pub tab_h: i32,
    pub list_gap: i32,
    pub row_gap: i32,
    pub position_h: i32,
    pub list_inset: i32,
    pub row_text_pad: i32,
}

impl Metrics {
    pub fn measure() -> Metrics {
        let body = Font::ui().line_height().max(1);
        let small = Font::ui_small().line_height().max(1);
        Metrics {
            body_lh: body,
            small_lh: small,
            tab_h: TAB_HEIGHT,
            list_gap: LIST_GAP,
            row_gap: ROW_GAP,
            position_h: small + 4,
            list_inset: LIST_INSET,
            row_text_pad: ROW_TEXT_PAD,
        }
    }

    fn badge_width(&self, badge: &str, mark: ProgressMark, inner_full_w: i32) -> i32 {
        if badge.is_empty() {
            return 0;
        }
        if mark == ProgressMark::Read {
            return CHECKMARK_W.min(inner_full_w);
        }
        let badge_font = Font::ui_small().bold();
        badge_font.text_width(badge).min(inner_full_w)
    }

    pub fn row_title_width(&self, content_w: i32, badge: &str, mark: ProgressMark) -> i32 {
        let inner_full_w = (content_w - 2 * self.row_text_pad).max(0);
        if badge.is_empty() {
            return inner_full_w;
        }
        let badge_w = self.badge_width(badge, mark, inner_full_w);
        (inner_full_w - badge_w - 10).max(0)
    }

    pub fn title_wrap(
        &self,
        title: &str,
        content_w: i32,
        badge: &str,
        mark: ProgressMark,
    ) -> TwoLines {
        let font = Font::ui().bold();
        let max_w = self.row_title_width(content_w, badge, mark);
        text::wrap_two_lines(title, max_w, |line| font.text_width(line))
    }

    pub fn heading_label_width(&self, content_w: i32) -> i32 {
        (content_w - HEADING_RULE_GAP - HEADING_RULE_MIN).max(0)
    }

    pub fn heading_wrap(&self, label: &str, content_w: i32) -> TwoLines {
        let font = Font::ui_small().bold();
        let max_w = self.heading_label_width(content_w);
        text::wrap_two_lines(label, max_w, |line| font.text_width(line))
    }

    pub fn heading_height(&self, lines: u8) -> i32 {
        self.small_lh * i32::from(lines.max(1)) + 2 * HEADING_VPAD
    }

    pub fn row_height_for(&self, title_lines: u8, has_subtitle: bool) -> i32 {
        let block_h = self.body_lh * i32::from(title_lines.max(1))
            + if has_subtitle { self.small_lh } else { 0 };
        (block_h + 12).max(ROW_MIN_TOUCH)
    }

    /// Height of the row-building window: the full screen below the shared
    /// status/header chrome and segmented tab row, minus the position readout
    /// and bottom margin (plus the host button-hint band).
    pub fn list_height(
        &self,
        screen_w: i32,
        screen_h: i32,
        inset_top: i32,
        hints_height: i32,
    ) -> i32 {
        let top = header_layout_with_trailing(screen_w, inset_top, 0, self.body_lh, 0).content_top;
        let bottom = screen_h - hints_height.max(0) - BOTTOM_MARGIN;
        let tab_inset = (ROW_H - PILL_H).max(0) / 2;
        (bottom - top - (self.tab_h - tab_inset) - self.list_gap - self.position_h).max(0)
    }
}

/// One row on screen: an expanded book row (with an optional section heading
/// above it) or a collapsed group heading row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Entry index in the current list (book row, search result, or group).
    pub entry: usize,
    /// Section heading when this row starts a group in an expanded grouped tab.
    pub heading: Option<String>,
    pub title: String,
    pub subtitle: String,
    /// Right-aligned progress badge ("42%" or "Read"; the description keeps
    /// "Read" while Read draws as a compact checkmark).
    pub badge: String,
    /// Progress kind for `badge`: Read draws the checkmark instead of text.
    pub badge_mark: ProgressMark,
    /// True for a collapsed group heading row.
    pub group: bool,
    /// Wrapped title ranges measured with the row's title font and width.
    pub title_wrap: TwoLines,
    /// Wrapped section-heading ranges when `heading` is shown.
    pub heading_wrap: Option<TwoLines>,
}

/// Neutral library skeleton for the first opening frame: real status/header
/// plus tab-strip and row-card placeholder shapes (no full-screen modal).
pub struct SkeletonView<'a> {
    pub status: &'a Status,
    pub inset_top: i32,
    pub measured: Size,
}

impl SkeletonView<'_> {
    fn bar_centered(area: RectI, width: i32, height: i32, ink: Ink) {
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

    fn bar_left(area: RectI, width: i32, height: i32, ink: Ink) {
        let w = width.min(area.w).max(0);
        if w <= 0 || area.h <= 0 {
            return;
        }
        Renderer::fill_shape(
            Rect::new(area.x, area.y + (area.h - height).max(0) / 2, w, height),
            Shape::Rounded(height / 2),
            ink,
        );
    }

    fn heading(content_x: i32, content_w: i32, y: i32, label_w: i32, ink: Ink) -> i32 {
        let font_h = Font::ui_small().line_height().max(1);
        let row_h = font_h + 2 * HEADING_VPAD;
        Self::bar_left(
            RectI::new(content_x, y + HEADING_VPAD, label_w, font_h),
            label_w,
            8,
            ink,
        );
        let rule_x = content_x + label_w + HEADING_RULE_GAP;
        let right = content_x + content_w;
        if rule_x < right {
            Renderer::fill_shape(
                Rect::new(rule_x, y + HEADING_VPAD + font_h / 2 - 1, right - rule_x, 1),
                Shape::Rect,
                ink,
            );
        }
        row_h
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
        let w = self.measured.width.max(0);
        let h = self.measured.height.max(0);
        Renderer::fill_shape(Rect::new(origin.x, origin.y, w, h), Shape::Rect, Ink::White);
        let title_w = Font::ui().bold().text_width("Library");
        let base = header_layout_with_trailing(
            w,
            self.inset_top,
            title_w,
            Font::ui().line_height().max(1),
            0,
        );
        let geo = HeaderGeometry {
            status: shift_rect_i(base.status, origin),
            header: shift_rect_i(base.header, origin),
            arrow: shift_rect_i(base.arrow, origin),
            back_target: shift_rect_i(base.back_target, origin),
            title: shift_rect_i(base.title, origin),
            trailing: shift_rect_i(base.trailing, origin),
            rule: shift_rect_i(base.rule, origin),
            content_top: base.content_top + origin.y,
        };
        draw_header(&geo, self.status, "Library");
        let content_x = origin.x + LIST_INSET;
        let content_w = (w - 2 * LIST_INSET).max(0);
        if content_w <= 0 {
            return;
        }
        let tabs_row = rect_i(content_x, geo.content_top, content_w, ROW_H);
        let tabs = tabs_geometry_count::<4>(tabs_row, 3, 0);
        outline_rounded(tabs.outer, 18, 2, Ink::Black, Ink::White);
        for seg in tabs.segments.iter().take(3) {
            if seg.w <= 0 {
                continue;
            }
            Self::bar_centered(
                RectI::new(seg.x + 12, seg.y, (seg.w - 24).max(0), seg.h),
                52,
                6,
                Ink::Black,
            );
        }
        let mut y = tabs_row.y + ROW_H + LIST_GAP;
        let bottom = origin.y + h - BOTTOM_MARGIN;
        let row_h = 64;
        let headings = [76, 132, 104];
        let mut index = 0usize;
        while y + 8 + 10 + ROW_GAP + row_h <= bottom {
            y += Self::heading(
                content_x,
                content_w,
                y,
                headings[(index / 3) % headings.len()],
                Ink::Black,
            ) + ROW_GAP;
            for _ in 0..3 {
                if y + row_h > bottom {
                    break;
                }
                let text_x = content_x + ROW_TEXT_PAD;
                let text_w = (content_w - 2 * ROW_TEXT_PAD).max(0);
                let title_w = match index % 3 {
                    0 => 152,
                    1 => 116,
                    _ => 176,
                };
                Self::bar_left(
                    RectI::new(text_x, y + 16, text_w, 10),
                    title_w.min(text_w),
                    8,
                    Ink::Black,
                );
                Self::bar_left(
                    RectI::new(text_x, y + 40, text_w, 8),
                    92.min(text_w),
                    6,
                    Ink::Black,
                );
                y += row_h + ROW_GAP;
                index += 1;
            }
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let w = self.measured.width.max(0);
        let title_w = Font::ui().bold().text_width("Library");
        let base = header_layout_with_trailing(
            w,
            self.inset_top,
            title_w,
            Font::ui().line_height().max(1),
            0,
        );
        out.declare(
            rect(shift_rect_i(base.back_target, origin)),
            InputMask::TAP,
            Trigger::Back,
        );
    }
}

impl View<Msg> for SkeletonView<'_> {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

/// Library loading root: skeleton for the first opening frame or the shared
/// progress modal while the SD card is being scanned/refreshed.
pub enum LoadingRoot<'a> {
    Skeleton(SkeletonView<'a>),
    Progress(ProgressModal<'a>),
}

impl Node<Msg> for LoadingRoot<'_> {
    fn measure(&mut self, available: Size) {
        match self {
            LoadingRoot::Skeleton(view) => Node::<Msg>::measure(view, available),
            LoadingRoot::Progress(view) => Node::<Msg>::measure(view, available),
        }
    }
    fn size(&self) -> Size {
        match self {
            LoadingRoot::Skeleton(view) => Node::<Msg>::size(view),
            LoadingRoot::Progress(view) => Node::<Msg>::size(view),
        }
    }
    fn render(&self, origin: Point) {
        match self {
            LoadingRoot::Skeleton(view) => Node::<Msg>::render(view, origin),
            LoadingRoot::Progress(view) => Node::<Msg>::render(view, origin),
        }
    }
    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        match self {
            LoadingRoot::Skeleton(view) => Node::<Msg>::interactions(view, origin, out),
            LoadingRoot::Progress(view) => Node::<Msg>::interactions(view, origin, out),
        }
    }
}

impl View<Msg> for LoadingRoot<'_> {
    fn body(self) -> impl View<Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

pub struct PageView<'a> {
    pub metrics: Metrics,
    pub status: &'a Status,
    pub inset_top: i32,
    pub hints_height: i32,
    pub title: &'a str,
    pub show_refresh: bool,
    pub show_search: bool,
    pub show_clear: bool,
    pub show_gear: bool,
    pub hint: &'a str,
    pub tabs: [u8; TAB_COUNT],
    /// 0 while the index is missing/unreadable (error state draws no strip).
    pub tab_count: usize,
    pub active_tab: u8,
    pub descending: bool,
    pub tab_focus: bool,
    pub tab_cursor: usize,
    pub rows: &'a [Row],
    pub selection: usize,
    pub list_focus: bool,
    pub heading_tappable: bool,
    pub position: &'a str,
    pub message: Option<&'a [String]>,
    pub(crate) measured: Size,
}

struct PageLayout {
    full: Rect,
    content: Rect,
    geo: HeaderGeometry,
    #[allow(dead_code)]
    tab_row: Rect,
    tabs: TabsGeometry<4>,
    gear: Rect,
    refresh: Rect,
    search: Rect,
    clear: Rect,
    active_slot: usize,
    list_top: i32,
    list_bottom: i32,
    list_rect: Rect,
}

fn shift_rect_i(r: RectI, origin: Point) -> RectI {
    RectI::new(r.x + origin.x, r.y + origin.y, r.w, r.h)
}

impl PageView<'_> {
    fn layout(&self, origin: Point) -> PageLayout {
        let full = Rect::new(
            origin.x,
            origin.y,
            self.measured.width,
            self.measured.height,
        );
        let content = Rect::new(
            full.x() + self.metrics.list_inset,
            full.y(),
            (full.width() - 2 * self.metrics.list_inset).max(0),
            full.height(),
        );
        let trailing_count = i32::from(self.show_refresh)
            + i32::from(self.show_search)
            + i32::from(self.show_clear)
            + i32::from(self.show_gear);
        let title_w = Font::ui().bold().text_width(self.title);
        let base = header_layout_with_trailing(
            full.width(),
            self.inset_top,
            title_w,
            self.metrics.body_lh,
            trailing_count * MIN_TOUCH,
        );
        let geo = HeaderGeometry {
            status: shift_rect_i(base.status, origin),
            header: shift_rect_i(base.header, origin),
            arrow: shift_rect_i(base.arrow, origin),
            back_target: shift_rect_i(base.back_target, origin),
            title: shift_rect_i(base.title, origin),
            trailing: shift_rect_i(base.trailing, origin),
            rule: shift_rect_i(base.rule, origin),
            content_top: base.content_top + origin.y,
        };
        let mut bx = geo.trailing.x;
        let by = geo.header.y;
        let bh = geo.header.h;
        let empty = Rect::new(0, 0, 0, 0);
        let mut refresh = empty;
        let mut search = empty;
        let mut clear = empty;
        let mut gear = empty;
        if self.show_refresh {
            refresh = Rect::new(bx, by, MIN_TOUCH, bh);
            bx += MIN_TOUCH;
        }
        if self.show_search {
            search = Rect::new(bx, by, MIN_TOUCH, bh);
            bx += MIN_TOUCH;
        }
        if self.show_clear {
            clear = Rect::new(bx, by, MIN_TOUCH, bh);
            bx += MIN_TOUCH;
        }
        if self.show_gear {
            gear = Rect::new(bx, by, MIN_TOUCH, bh);
        }

        let count = self.tab_count.min(TAB_COUNT);
        // The 56 px hit row starts just below the rule while the 40 px visual
        // pill sits at the shared content top (matching Bento Home).
        let tabs_y = geo.content_top - (ROW_H - PILL_H).max(0) / 2;
        let mut tab_row = empty;
        let tabs = if count > 0 {
            tab_row = Rect::new(content.x(), tabs_y, content.width(), ROW_H);
            tabs_geometry_count::<4>(
                rect_i(tab_row.x(), tab_row.y(), tab_row.width(), tab_row.height()),
                count,
                (ROW_H - PILL_H).max(0) / 2,
            )
        } else {
            tabs_geometry_count::<4>(RectI::default(), 0, 0)
        };
        let list_top = if count > 0 {
            tabs_y + ROW_H + self.metrics.list_gap
        } else {
            geo.content_top
        };
        let list_bottom = (full.y() + full.height()
            - self.hints_height.max(0)
            - BOTTOM_MARGIN
            - self.metrics.position_h)
            .max(list_top);
        let active_slot = if count > 0 {
            self.tabs[..count]
                .iter()
                .position(|&id| id == self.active_tab)
                .unwrap_or(0)
        } else {
            0
        };
        PageLayout {
            full,
            content,
            geo,
            tab_row,
            tabs,
            gear,
            refresh,
            search,
            clear,
            active_slot,
            list_top,
            list_bottom,
            list_rect: Rect::new(full.x(), list_top, full.width(), list_bottom - list_top),
        }
    }

    fn draw_toolbar_button(&self, button: Rect, glyph: fn(Rect), label: &str) {
        if button.width() <= 0 || button.height() <= 0 {
            return;
        }
        let edge = 32.min(button.width()).min(button.height()).max(1);
        let glyph_rect = Rect::new(
            button.x() + (button.width() - edge) / 2,
            button.y() + (button.height() - edge) / 2,
            edge,
            edge,
        );
        glyph(glyph_rect);
        let _ = label;
        xpui::describe!(
            "button",
            button,
            label,
            "style" => "icon",
            "focused" => "no"
        );
    }

    fn draw_search_icon(bounds: Rect) {
        let edge = bounds.width().min(bounds.height()).max(1);
        let scale = |value: i32| value * edge / 32;
        let ring = scale(18).max(6);
        let ring_x = bounds.x() + (bounds.width() - ring) / 2 - scale(2);
        let ring_y = bounds.y() + (bounds.height() - ring) / 2 - scale(2);
        Renderer::stroke_shape(
            Rect::new(ring_x, ring_y, ring, ring),
            Shape::Circle,
            2,
            Ink::Black,
        );
        let from = Point::new(bounds.x() + scale(20), bounds.y() + scale(20));
        let to = Point::new(bounds.x() + scale(28), bounds.y() + scale(28));
        Renderer::draw_thick_line(from, to, 2, Ink::Black);
    }

    fn draw_clear_icon(bounds: Rect) {
        let inset = bounds.width().min(bounds.height()) / 5;
        if bounds.width() <= 2 * inset || bounds.height() <= 2 * inset {
            return;
        }
        let x0 = bounds.x() + inset;
        let x1 = bounds.right() - inset - 1;
        let y0 = bounds.y() + inset;
        let y1 = bounds.bottom() - inset - 1;
        Renderer::draw_thick_line(Point::new(x0, y0), Point::new(x1, y1), 2, Ink::Black);
        Renderer::draw_thick_line(Point::new(x1, y0), Point::new(x0, y1), 2, Ink::Black);
    }

    /// Open circular-arrow refresh glyph: a 2 px arc around most of the ring
    /// with a gap at the right and a clear arrowhead pointing clockwise at the
    /// upper-right end.
    fn draw_refresh_icon(bounds: Rect) {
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
        let edge = bounds.width().min(bounds.height()).max(8);
        let cx = bounds.x() + bounds.width() / 2;
        let cy = bounds.y() + bounds.height() / 2;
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

    fn draw_tabs(&self, layout: &PageLayout) {
        if self.tab_count == 0 {
            return;
        }
        let count = self.tab_count.min(TAB_COUNT);
        // Bento-style segmented pill tabs with a small bold face.
        let tab_font = Font::ui_small().bold();
        let mut labels = [""; 4];
        for (i, label) in labels.iter_mut().enumerate().take(count) {
            *label = tab_label(self.tabs[i]);
        }
        let focused = if self.tab_focus && self.tab_cursor < count {
            Some(self.tab_cursor)
        } else {
            None
        };
        let direction = if self.descending {
            Some(TabDirection::Descending)
        } else {
            Some(TabDirection::Ascending)
        };
        draw_tabs_with_direction(
            &layout.tabs,
            &labels,
            tab_font,
            layout.active_slot.min(count.saturating_sub(1)),
            focused,
            direction,
        );

        xpui::describe!(
            "tabs",
            layout.tab_row,
            tab_label(self.active_tab),
            "direction" => if self.descending { "desc" } else { "asc" },
            "focus" => if self.tab_focus {
                if self.tab_cursor == count { "gear" } else { "tabs" }
            } else {
                "list"
            }
        );
    }

    fn draw_gear(&self, button: Rect) {
        if button.width() <= 0 || button.height() <= 0 {
            return;
        }
        let count = self.tab_count.min(TAB_COUNT);
        let focused = self.tab_focus && self.tab_cursor == count;
        let gear_size = 32.min(button.width()).min(button.height()).max(1);
        if focused {
            let card = 40.min(button.width()).min(button.height()).max(1);
            let card_rect = Rect::new(
                button.x() + (button.width() - card) / 2,
                button.y() + (button.height() - card) / 2,
                card,
                card,
            );
            Renderer::fill_shape(card_rect, Shape::Rounded(10), Ink::Black);
            draw_settings_gear(
                card_rect.x() + (card_rect.width() - gear_size) / 2,
                card_rect.y() + (card_rect.height() - gear_size) / 2,
                Ink::White,
            );
        } else {
            draw_settings_gear(
                button.x() + (button.width() - gear_size) / 2,
                button.y() + (button.height() - gear_size) / 2,
                Ink::Black,
            );
        }
        xpui::describe!("button", button, "Visible tabs", "style" => "icon");
    }

    fn draw_hints(&self) {
        ScreenChrome::draw_button_hints(
            &Hint::Standard,
            &Hint::text(self.hint),
            &Hint::Standard,
            &Hint::Standard,
        );
    }

    /// Draws up to two prewrapped lines and returns the displayed width of
    /// the last line (used to place the heading's hairline rule).
    fn draw_wrapped_lines(
        origin: Point,
        max_w: i32,
        font: Font,
        line_h: i32,
        text: &str,
        wrap: TwoLines,
        ink: Ink,
    ) -> i32 {
        let (x, y) = (origin.x, origin.y);
        if max_w <= 0 || text.is_empty() {
            return 0;
        }
        if wrap.lines == 0 {
            Renderer::draw_truncated(Point::new(x, y), text, font, max_w, ink);
            return font.text_width(text).min(max_w);
        }
        let first = wrap.first(text);
        let mut last_w = 0;
        if wrap.lines >= 1 && !first.is_empty() {
            Renderer::draw_truncated(Point::new(x, y), first, font, max_w, ink);
            last_w = font.text_width(first).min(max_w);
        }
        if wrap.lines >= 2 {
            let y2 = y + line_h;
            let second = wrap.second(text);
            let second_w = font.text_width(second);
            if wrap.truncated {
                let ell_w = font.text_width(ELLIPSIS);
                if !second.is_empty() && second_w <= max_w {
                    Renderer::draw_truncated(Point::new(x, y2), second, font, max_w, ink);
                }
                let ell_x = x + if second.is_empty() { 0 } else { second_w };
                let ell_room = (x + max_w - ell_x).max(0);
                if ell_room > 0 && ell_w <= ell_room {
                    Renderer::draw_truncated(Point::new(ell_x, y2), ELLIPSIS, font, ell_room, ink);
                    last_w = (ell_x - x + ell_w).min(max_w);
                } else {
                    last_w = (ell_x - x).min(max_w);
                }
            } else if !second.is_empty() {
                Renderer::draw_truncated(Point::new(x, y2), second, font, max_w, ink);
                last_w = second_w.min(max_w);
            }
        }
        last_w
    }

    /// A section heading: a quiet hairline caption. Small bold uppercase
    /// label at the left content margin, wrapped to at most two lines, with
    /// a 1 px solid rule from just past the last line to the right content
    /// margin. No box, outline or dithered fill.
    fn draw_heading(&self, rect: Rect, label: &str, wrap: TwoLines) {
        let font = Font::ui_small().bold();
        let x = rect.x();
        let y = rect.y() + HEADING_VPAD;
        let max_w = self.metrics.heading_label_width(rect.width());
        let line_h = self.metrics.small_lh;
        let last_w = Self::draw_wrapped_lines(
            Point::new(x, y),
            max_w,
            font,
            line_h,
            label,
            wrap,
            Ink::Black,
        );
        let lines = i32::from(wrap.lines.max(1));
        let last_y = y + (lines - 1) * line_h;
        let rule_x = (x + last_w + HEADING_RULE_GAP).min(rect.right());
        if rule_x < rect.right() {
            Renderer::fill_shape(
                Rect::new(rule_x, last_y + line_h / 2, rect.right() - rule_x, 1),
                Shape::Rect,
                Ink::Black,
            );
        }
        xpui::describe!("heading", rect, label);
    }

    fn draw_series_subtitle(&self, x: i32, y: i32, width: i32, text: &str, ink: Ink) {
        let sub_font = Font::ui_small();
        if let Some(sep) = text.find(" \u{00B7} ") {
            let left = &text[..sep];
            let right = &text[sep + " \u{00B7} ".len()..];
            let left_w = sub_font.text_width(left).min(width);
            Renderer::draw_truncated(Point::new(x, y), left, sub_font, width, ink);
            let dot_side = 5;
            let dot_x = x + left_w + 4;
            let right_x = dot_x + dot_side + 4;
            if right_x + 8 <= x + width {
                let cy = y + sub_font.line_height() / 2 - dot_side / 2;
                Renderer::fill_shape(Rect::new(dot_x, cy, dot_side, dot_side), Shape::Circle, ink);
                Renderer::draw_truncated(
                    Point::new(right_x, y),
                    right,
                    sub_font,
                    (x + width - right_x).max(0),
                    ink,
                );
            }
        } else {
            Renderer::draw_truncated(Point::new(x, y), text, sub_font, width, ink);
        }
    }

    fn draw_row(&self, rect: Rect, row: &Row) {
        let selected = self.list_focus && row.entry == self.selection;
        let inner_x = rect.x() + self.metrics.row_text_pad;
        let inner_full_w = (rect.width() - 2 * self.metrics.row_text_pad).max(0);
        let title_font = Font::ui().bold();
        if row.group {
            // Collapsed group rows are plain bold selectable rows at rest,
            // and a solid black RoundedRaff card with white text when
            // selected (never grey/dithered).
            let ink = if selected {
                Renderer::fill_shape(rect, Shape::Rounded(ROW_RADIUS), Ink::Black);
                xpui::describe!("selected", rect, "");
                Ink::White
            } else {
                Ink::Black
            };
            let wrap = if row.title_wrap.lines == 0 {
                text::wrap_two_lines(&row.title, inner_full_w, |line| title_font.text_width(line))
            } else {
                row.title_wrap
            };
            let lines = i32::from(wrap.lines.max(1));
            let block_h = self.metrics.body_lh * lines;
            let y = rect.y() + (rect.height() - block_h) / 2;
            Self::draw_wrapped_lines(
                Point::new(inner_x, y),
                inner_full_w,
                title_font,
                self.metrics.body_lh,
                &row.title,
                wrap,
                ink,
            );
            xpui::describe!("row", rect, row.title.as_str(), "group" => "yes");
            return;
        }

        // Invariant: RoundedRaff selection is always a solid black card with
        // white text, never a grey/dithered fill (which ghosts on e-ink).
        let ink = if selected { Ink::White } else { Ink::Black };
        if selected {
            Renderer::fill_shape(rect, Shape::Rounded(ROW_RADIUS), Ink::Black);
            xpui::describe!("selected", rect, "");
        }
        let badge_font = Font::ui_small().bold();
        let has_badge = !row.badge.is_empty();
        let badge_w = self
            .metrics
            .badge_width(&row.badge, row.badge_mark, inner_full_w);
        let inner_w = (inner_full_w - if has_badge { badge_w + 10 } else { 0 }).max(0);
        let wrap = if row.title_wrap.lines == 0 {
            text::wrap_two_lines(&row.title, inner_w, |line| title_font.text_width(line))
        } else {
            row.title_wrap
        };
        let title_lines = i32::from(wrap.lines.max(1));
        let has_subtitle = !row.subtitle.is_empty();
        let block_h = self.metrics.body_lh * title_lines
            + if has_subtitle {
                self.metrics.small_lh
            } else {
                0
            };
        let y_title = rect.y() + (rect.height() - block_h) / 2;
        Self::draw_wrapped_lines(
            Point::new(inner_x, y_title),
            inner_w,
            title_font,
            self.metrics.body_lh,
            &row.title,
            wrap,
            ink,
        );
        if has_subtitle {
            let y_sub = y_title + self.metrics.body_lh * title_lines;
            self.draw_series_subtitle(inner_x, y_sub, inner_w, &row.subtitle, ink);
        }
        if has_badge {
            let badge_x = rect.x() + rect.width() - self.metrics.row_text_pad - badge_w;
            let badge_y = y_title + (self.metrics.body_lh - badge_font.line_height()).max(0) / 2;
            if row.badge_mark == ProgressMark::Read {
                draw_checkmark(
                    rect_i(
                        badge_x,
                        badge_y + (badge_font.line_height() - CHECKMARK_H).max(0) / 2,
                        badge_w,
                        CHECKMARK_H,
                    ),
                    ink,
                );
            } else {
                Renderer::draw_truncated(
                    Point::new(badge_x, badge_y),
                    &row.badge,
                    badge_font,
                    badge_w,
                    ink,
                );
            }
        }
        xpui::describe!(
            "row",
            rect,
            row.title.as_str(),
            "subtitle" => row.subtitle.as_str(),
            "badge" => row.badge.as_str(),
            "group" => "no"
        );
    }

    fn draw_message(&self, rect: Rect, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        let heading_font = Font::ui().bold();
        let small_font = Font::ui_small();
        let gap = 6;
        let mut total = heading_font.line_height();
        for _ in 1..lines.len() {
            total += gap + small_font.line_height();
        }
        let mut y = rect.y() + (rect.height() - total) / 2;
        for (index, line) in lines.iter().enumerate() {
            let (font, line_h) = if index == 0 {
                (heading_font, heading_font.line_height())
            } else {
                (small_font, small_font.line_height())
            };
            let avail = (rect.width() - 16).max(0);
            let width = font.text_width(line).min(avail);
            let x = rect.x() + (rect.width() - width) / 2;
            Renderer::draw_truncated(Point::new(x, y), line, font, avail, Ink::Black);
            y += line_h + gap;
        }
    }
}

impl Node<Msg> for PageView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        Renderer::fill_shape(layout.full, Shape::Rect, Ink::White);
        draw_header(&layout.geo, self.status, self.title);
        self.draw_toolbar_button(layout.refresh, Self::draw_refresh_icon, "Refresh");
        self.draw_toolbar_button(layout.search, Self::draw_search_icon, "Search");
        self.draw_toolbar_button(layout.clear, Self::draw_clear_icon, "Clear");
        if self.show_gear {
            self.draw_gear(layout.gear);
        }
        if self.tab_count == 0 {
            if let Some(lines) = self.message {
                self.draw_message(layout.list_rect, lines);
            }
            self.draw_hints();
            return;
        }
        self.draw_tabs(&layout);
        if let Some(lines) = self.message {
            self.draw_message(layout.list_rect, lines);
            self.draw_hints();
            return;
        }
        Renderer::clip(layout.list_rect);
        let metrics = self.metrics;
        let mut y = layout.list_top;
        for (index, row) in self.rows.iter().enumerate() {
            if index > 0 {
                y += metrics.row_gap;
            }
            if y >= layout.list_bottom {
                break;
            }
            if let Some(heading) = &row.heading {
                let wrap = row
                    .heading_wrap
                    .unwrap_or_else(|| metrics.heading_wrap(heading, layout.content.width()));
                let heading_h = metrics.heading_height(wrap.lines);
                let heading_rect =
                    Rect::new(layout.content.x(), y, layout.content.width(), heading_h);
                self.draw_heading(heading_rect, heading, wrap);
                y += heading_h + metrics.row_gap;
            }
            if y >= layout.list_bottom {
                break;
            }
            let row_h = metrics.row_height_for(row.title_wrap.lines, !row.subtitle.is_empty());
            let row_rect = Rect::new(layout.content.x(), y, layout.content.width(), row_h);
            self.draw_row(row_rect, row);
            y += row_h;
        }
        Renderer::clear_clip();

        if !self.position.is_empty() {
            let font = Font::ui_small();
            let avail = (layout.content.width() - 8).max(0);
            let width = font.text_width(self.position).min(avail);
            let x = layout.content.x() + layout.content.width() - width - 4;
            let y = layout.full.y() + layout.full.height()
                - self.hints_height.max(0)
                - BOTTOM_MARGIN
                - font.line_height();
            Renderer::draw_truncated(Point::new(x, y), self.position, font, avail, Ink::Black);
        }
        self.draw_hints();
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let layout = self.layout(origin);
        out.declare(rect(layout.geo.back_target), InputMask::TAP, Trigger::Back);
        if layout.refresh.width() > 0 && layout.refresh.height() > 0 {
            out.declare(
                layout.refresh,
                InputMask::TAP,
                Trigger::Message(Msg::Refresh),
            );
        }
        if layout.search.width() > 0 && layout.search.height() > 0 {
            out.declare(layout.search, InputMask::TAP, Trigger::Message(Msg::Search));
        }
        if layout.clear.width() > 0 && layout.clear.height() > 0 {
            out.declare(layout.clear, InputMask::TAP, Trigger::Message(Msg::Clear));
        }
        if self.tab_count == 0 {
            return;
        }
        let count = self.tab_count.min(TAB_COUNT);
        for i in 0..count {
            let id = self.tabs[i];
            let hit = rect(layout.tabs.hits[i]);
            out.declare(hit, InputMask::TAP, Trigger::Message(Msg::TabTap(id)));
            // Every tab slot also answers LONG_PRESS on the same rect:
            // grouped tabs toggle Groups <-> Books, and Recent is an explicit
            // no-op (so a hold there never falls through as a tap).
            out.declare(
                hit,
                InputMask::LONG_PRESS,
                Trigger::Message(Msg::TabHold(id)),
            );
        }
        if layout.gear.width() > 0 && layout.gear.height() > 0 {
            out.declare(layout.gear, InputMask::TAP, Trigger::Message(Msg::Gear));
        }
        if self.message.is_some() {
            return;
        }
        let metrics = self.metrics;
        let mut y = layout.list_top;
        for (index, row) in self.rows.iter().enumerate() {
            if index > 0 {
                y += metrics.row_gap;
            }
            if let Some(heading) = &row.heading {
                let wrap = row
                    .heading_wrap
                    .unwrap_or_else(|| metrics.heading_wrap(heading, layout.content.width()));
                let heading_h = metrics.heading_height(wrap.lines);
                let tap_rect = Rect::new(
                    layout.content.x(),
                    y,
                    layout.content.width(),
                    heading_h + metrics.row_gap,
                );
                if self.heading_tappable && tap_rect.bottom() <= layout.list_bottom {
                    out.declare(
                        tap_rect,
                        InputMask::TAP,
                        Trigger::Message(Msg::HeadingTap(row.entry)),
                    );
                }
                y += heading_h + metrics.row_gap;
            }
            let row_h = metrics.row_height_for(row.title_wrap.lines, !row.subtitle.is_empty());
            let row_rect = Rect::new(layout.content.x(), y, layout.content.width(), row_h);
            if row_rect.bottom() > layout.list_bottom {
                break;
            }
            out.declare(
                row_rect,
                InputMask::TAP,
                Trigger::Message(Msg::RowTap(row.entry)),
            );
            y += row_h;
        }
    }
}

impl<'a> View<Msg> for PageView<'a> {
    fn body(self) -> impl View<Msg> {
        self
    }

    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

/// The "Visible tabs" picker: a RoundedRaff dialog (radius 18, 2 px frame,
/// 24 px inner padding, 6 px item gap, bold title) over a dimmed page, with
/// four real checkbox rows and a rounded Done button. It captures input while
/// it is up.
pub struct PickerView {
    pub mask: u8,
    pub disabled: u8,
    pub selected: usize,
    measured: Size,
    panel_w: i32,
    panel_h: i32,
    row_h: i32,
    title_h: i32,
    done_h: i32,
    done_w: i32,
}

const PICKER_TITLE: &str = "Visible tabs";

impl PickerView {
    pub fn new(mask: u8, disabled: u8, selected: usize) -> PickerView {
        PickerView {
            mask,
            disabled,
            selected,
            measured: Size::ZERO,
            panel_w: 0,
            panel_h: 0,
            row_h: 0,
            title_h: 0,
            done_h: 0,
            done_w: 0,
        }
    }

    fn panel(&self, origin: Point) -> Rect {
        Rect::new(
            origin.x + (self.measured.width - self.panel_w) / 2,
            origin.y + (self.measured.height - self.panel_h) / 2,
            self.panel_w,
            self.panel_h,
        )
    }

    fn row_rect(&self, origin: Point, index: usize) -> Rect {
        let panel = self.panel(origin);
        let x = panel.x() + POPUP_PAD;
        let y = panel.y() + POPUP_PAD + self.title_h + index as i32 * (self.row_h + POPUP_GAP);
        Rect::new(x, y, (panel.width() - 2 * POPUP_PAD).max(0), self.row_h)
    }

    fn done_rect(&self, origin: Point) -> Rect {
        let panel = self.panel(origin);
        let x = panel.x() + (panel.width() - self.done_w) / 2;
        let y = panel.y() + panel.height() - POPUP_PAD - self.done_h;
        Rect::new(x, y, self.done_w, self.done_h)
    }

    fn row_enabled(&self, index: usize) -> bool {
        let bit = 1u8 << index;
        let checked = (self.mask & bit) != 0;
        (self.disabled & bit) == 0 && (!checked || (self.mask & !self.disabled & !bit & 0x0F) != 0)
    }
}

impl Node<Msg> for PickerView {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
        let body = Font::ui().line_height().max(1);
        self.row_h = (body + 2 * POPUP_SELECTION_VPAD).max(44);
        self.title_h = Font::ui().bold().line_height() + 8;
        self.done_h = self.row_h;
        self.panel_w = (self.measured.width * 3 / 4)
            .min(self.measured.width - 2 * POPUP_SIDE_MARGIN)
            .max(PICKER_BOX * 4)
            .min((self.measured.width - 8).max(0));
        let content = POPUP_PAD
            + self.title_h
            + 4 * self.row_h
            + 3 * POPUP_GAP
            + 12
            + self.done_h
            + POPUP_PAD;
        self.panel_h = content.min((self.measured.height - 16).max(0));
        self.done_w = 160.min((self.panel_w - 2 * POPUP_PAD).max(60));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let full = Rect::new(
            origin.x,
            origin.y,
            self.measured.width,
            self.measured.height,
        );
        Renderer::scrim(full);
        let panel = self.panel(origin);
        Renderer::fill_shape(panel, Shape::Rounded(POPUP_RADIUS), Ink::White);
        Renderer::stroke_shape(panel, Shape::Rounded(POPUP_RADIUS), POPUP_FRAME, Ink::Black);
        xpui::describe!("dialog", panel, PICKER_TITLE);

        // Bold title, centred.
        let title_font = Font::ui().bold();
        let title_room = (panel.width() - 2 * POPUP_PAD).max(0);
        let title_w = title_font.text_width(PICKER_TITLE).min(title_room);
        let title_x = panel.x() + (panel.width() - title_w) / 2;
        let title_y = panel.y() + POPUP_PAD;
        Renderer::draw_truncated(
            Point::new(title_x, title_y),
            PICKER_TITLE,
            title_font,
            title_room,
            Ink::Black,
        );

        let body_font = Font::ui();
        for index in 0..TAB_COUNT {
            let rect = self.row_rect(origin, index);
            let bit = 1u8 << index;
            let checked = (self.mask & bit) != 0;
            let enabled = self.row_enabled(index);
            let focused = self.selected == index;
            let inverted = focused && enabled;
            let ink = if inverted { Ink::White } else { Ink::Black };
            if inverted {
                Renderer::fill_shape(rect, Shape::Rounded(POPUP_ROW_RADIUS), Ink::Black);
            } else if focused {
                Renderer::stroke_shape(
                    rect,
                    Shape::Rounded(POPUP_ROW_RADIUS),
                    POPUP_FRAME,
                    Ink::Black,
                );
            }
            let tick_box = Rect::new(
                rect.x() + 12,
                rect.y() + (rect.height() - PICKER_BOX) / 2,
                PICKER_BOX,
                PICKER_BOX,
            );
            if !enabled {
                // The grey box marks a row that cannot be toggled (the
                // unavailable Series tab, or the last checked tab).
                Renderer::fill_shape(tick_box, Shape::Rounded(4), Ink::LightGrey);
            }
            Renderer::stroke_shape(tick_box, Shape::Rounded(4), POPUP_FRAME, ink);
            if checked {
                let tick_a = Point::new(tick_box.x() + 4, tick_box.y() + PICKER_BOX / 2);
                let tick_b = Point::new(tick_box.x() + 8, tick_box.y() + PICKER_BOX - 4);
                let tick_c = Point::new(tick_box.x() + PICKER_BOX - 4, tick_box.y() + 4);
                Renderer::draw_thick_line(tick_a, tick_b, 2, ink);
                Renderer::draw_thick_line(tick_b, tick_c, 2, ink);
            }
            let label = tab_label(index as u8);
            let label_x = tick_box.x() + PICKER_BOX + PICKER_BOX_GAP;
            let label_w = (rect.x() + rect.width() - 12 - label_x).max(0);
            let label_y = rect.y() + (rect.height() - body_font.line_height()) / 2;
            Renderer::draw_truncated(Point::new(label_x, label_y), label, body_font, label_w, ink);
            xpui::describe!(
                "checkbox",
                rect,
                label,
                "state" => if !enabled { "disabled" } else if checked { "checked" } else { "unchecked" }
            );
        }

        let done = self.done_rect(origin);
        Renderer::fill_shape(done, Shape::Rounded(DONE_RADIUS), Ink::White);
        Renderer::stroke_shape(done, Shape::Rounded(DONE_RADIUS), POPUP_FRAME, Ink::Black);
        let done_font = Font::ui().bold();
        let done_room = (done.width() - 16).max(0);
        let done_w = done_font.text_width("Done").min(done_room);
        let done_x = done.x() + (done.width() - done_w) / 2;
        let done_y = done.y() + (done.height() - done_font.line_height()) / 2;
        Renderer::draw_truncated(
            Point::new(done_x, done_y),
            "Done",
            done_font,
            done_room,
            Ink::Black,
        );
        xpui::describe!("button", done, "Done", "style" => "bordered");
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        out.capture(0);
        let full = Rect::new(
            origin.x,
            origin.y,
            self.measured.width,
            self.measured.height,
        );
        // First the outside: a tap there closes and applies, as in the firmware.
        out.declare(full, InputMask::TAP, Trigger::Message(Msg::PickerDone));
        let panel = self.panel(origin);
        // Taps on the panel's title or empty space are swallowed.
        out.declare(panel, InputMask::TAP, Trigger::Message(Msg::PickerNone));
        for index in 0..TAB_COUNT {
            out.declare(
                self.row_rect(origin, index),
                InputMask::TAP,
                Trigger::Message(Msg::PickerToggle(index)),
            );
        }
        out.declare(
            self.done_rect(origin),
            InputMask::TAP,
            Trigger::Message(Msg::PickerDone),
        );
    }
}

impl View<Msg> for PickerView {
    fn body(self) -> impl View<Msg> {
        self
    }

    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}

/// The book action sheet: a compact RoundedRaff white panel (2 px black
/// frame, rounded 18) over the page with no scrim, showing the cover,
/// metadata, progress and action rows. The delete confirmation uses the same
/// panel with Cancel focused by default and a clear irreversible warning.
pub struct SheetData<'a> {
    pub book: &'a SheetBook,
    pub percent: i32,
    pub pinned: bool,
    pub confirm: bool,
    pub cursor: usize,
    pub cover: Option<&'a Cover>,
    pub cover_tried: bool,
    pub cover_height: i32,
    pub error: Option<&'a str>,
}

pub struct SheetView<'a> {
    data: Option<SheetData<'a>>,
    measured: Size,
}

const SHEET_MAX_WIDTH: i32 = 460;
const SHEET_PAD: i32 = 20;
const SHEET_GAP: i32 = 8;
const SHEET_HEADER_GAP: i32 = 14;
const SHEET_COVER_RADIUS: i32 = 8;
const DELETE_TITLE: &str = "Delete book?";
const DELETE_WARNING_1: &str = "Removes the file from the card.";
const DELETE_WARNING_2: &str = "Irreversible: no trash.";

struct SheetLayout {
    panel: Rect,
    cover: Rect,
    info: Rect,
    progress_y: i32,
    error: Rect,
    actions: [Rect; sheet::MAX_ACTIONS],
    action_count: usize,
    confirm_title: Rect,
    confirm_book: Rect,
    confirm_warning: Rect,
}

impl<'a> SheetView<'a> {
    pub fn new(data: Option<SheetData<'a>>) -> SheetView<'a> {
        SheetView {
            data,
            measured: Size::ZERO,
        }
    }

    fn layout(&self, origin: Point, data: &SheetData<'_>) -> SheetLayout {
        let body = Font::ui();
        let body_bold = Font::ui().bold();
        let small = Font::ui_small();
        let small_bold = Font::ui_small().bold();
        let panel_w = (self.measured.width - 2 * POPUP_SIDE_MARGIN).clamp(0, SHEET_MAX_WIDTH);
        let inner_w = (panel_w - 2 * SHEET_PAD).max(0);
        let row_h = (body.line_height().max(1) + 2 * POPUP_SELECTION_VPAD).max(44);

        if data.confirm {
            let title_h = body_bold.line_height();
            let warn_h = small.line_height() * 2 + 3;
            let actions_h = row_h * 2 + SHEET_GAP;
            let content_h = SHEET_PAD
                + title_h
                + 8
                + title_h
                + 6
                + warn_h
                + SHEET_HEADER_GAP
                + actions_h
                + SHEET_PAD;
            let panel_h = content_h.min((self.measured.height - 16).max(0));
            let panel = Rect::new(
                origin.x + (self.measured.width - panel_w) / 2,
                origin.y + (self.measured.height - panel_h) / 2,
                panel_w,
                panel_h,
            );
            let inner_x = panel.x() + SHEET_PAD;
            let mut y = panel.y() + SHEET_PAD;
            let confirm_title = Rect::new(inner_x, y, inner_w, title_h);
            y += title_h + 8;
            let confirm_book = Rect::new(inner_x, y, inner_w, title_h);
            y += title_h + 6;
            let confirm_warning = Rect::new(inner_x, y, inner_w, warn_h);
            let action_y = (panel.y() + panel_h - SHEET_PAD - actions_h).max(y + warn_h + 8);
            let mut actions = [Rect::new(0, 0, 0, 0); sheet::MAX_ACTIONS];
            for (i, rect) in actions.iter_mut().enumerate().take(2) {
                *rect = Rect::new(
                    inner_x,
                    action_y + i as i32 * (row_h + SHEET_GAP),
                    inner_w,
                    row_h,
                );
            }
            return SheetLayout {
                panel,
                cover: Rect::new(0, 0, 0, 0),
                info: Rect::new(0, 0, 0, 0),
                progress_y: 0,
                error: Rect::new(0, 0, 0, 0),
                actions,
                action_count: 2,
                confirm_title,
                confirm_book,
                confirm_warning,
            };
        }

        let (_, action_count) = sheet::actions(data.book.in_catalogue, data.pinned);
        let cover_h = data.cover_height.max(0);
        let cover_w = (cover_h * 3 / 4).min(inner_w);
        let header_gap = if cover_w > 0 { SHEET_HEADER_GAP } else { 0 };
        let info_w = (inner_w - cover_w - header_gap).max(0);
        let mut info_h = body_bold.line_height();
        if !data.book.author.is_empty() {
            info_h += 2 + small.line_height();
        }
        let series = sheet::series_line(&data.book.series, &data.book.series_index);
        if !series.is_empty() {
            info_h += 2 + small.line_height();
        }
        info_h += 2 + small_bold.line_height();
        let header_h = cover_h.max(info_h);
        let error_h = if data.error.is_some() {
            small_bold.line_height() + 4
        } else {
            0
        };
        let actions_h =
            action_count as i32 * row_h + (action_count.saturating_sub(1)) as i32 * SHEET_GAP;
        let content_h = SHEET_PAD + header_h + SHEET_HEADER_GAP + error_h + actions_h + SHEET_PAD;
        let panel_h = content_h.min((self.measured.height - 16).max(0));
        let panel = Rect::new(
            origin.x + (self.measured.width - panel_w) / 2,
            origin.y + (self.measured.height - panel_h) / 2,
            panel_w,
            panel_h,
        );
        let inner_x = panel.x() + SHEET_PAD;
        let header_y = panel.y() + SHEET_PAD;
        let cover = Rect::new(inner_x, header_y, cover_w, cover_h);
        let info = Rect::new(inner_x + cover_w + header_gap, header_y, info_w, header_h);
        let progress_y = info.y() + info_h - small_bold.line_height();
        let error_y = (header_y + header_h + SHEET_HEADER_GAP)
            .min(panel.y() + panel_h - SHEET_PAD - actions_h - error_h)
            .max(header_y + header_h);
        let error = Rect::new(
            inner_x,
            error_y,
            inner_w,
            if data.error.is_some() {
                small_bold.line_height()
            } else {
                0
            },
        );
        let action_y = panel.y() + panel_h - SHEET_PAD - actions_h;
        let mut actions = [Rect::new(0, 0, 0, 0); sheet::MAX_ACTIONS];
        for (i, rect) in actions.iter_mut().enumerate().take(action_count) {
            *rect = Rect::new(
                inner_x,
                action_y + i as i32 * (row_h + SHEET_GAP),
                inner_w,
                row_h,
            );
        }
        SheetLayout {
            panel,
            cover,
            info,
            progress_y,
            error,
            actions,
            action_count,
            confirm_title: Rect::new(0, 0, 0, 0),
            confirm_book: Rect::new(0, 0, 0, 0),
            confirm_warning: Rect::new(0, 0, 0, 0),
        }
    }

    fn draw_centered(&self, rect: Rect, label: &str, font: Font, ink: Ink) {
        let room = rect.width().max(0);
        if room <= 0 || label.is_empty() {
            return;
        }
        let width = font.text_width(label).min(room);
        let x = rect.x() + (room - width) / 2;
        let y = rect.y() + (rect.height() - font.line_height()) / 2;
        Renderer::draw_truncated(Point::new(x, y), label, font, room, ink);
    }

    fn draw_button(&self, rect: Rect, label: &str, focused: bool, font: Font) {
        let ink = if focused { Ink::White } else { Ink::Black };
        if focused {
            Renderer::fill_shape(rect, Shape::Rounded(ROW_RADIUS), Ink::Black);
        } else {
            Renderer::stroke_shape(rect, Shape::Rounded(ROW_RADIUS), POPUP_FRAME, Ink::Black);
        }
        let room = (rect.width() - 16).max(0);
        let width = font.text_width(label).min(room);
        let x = rect.x() + (rect.width() - width) / 2;
        let y = rect.y() + (rect.height() - font.line_height()) / 2;
        Renderer::draw_truncated(Point::new(x, y), label, font, room, ink);
        xpui::describe!(
            "button",
            rect,
            label,
            "style" => if focused { "prominent" } else { "bordered" }
        );
    }

    fn draw_cover(&self, rect: Rect, data: &SheetData<'_>) {
        if rect.width() <= 0 || rect.height() <= 0 {
            return;
        }
        xpui::describe!(
            "image",
            rect,
            "Cover",
            "state" => match (data.cover, data.cover_tried) {
                (Some(_), _) => "ready",
                (None, true) => "placeholder",
                (None, false) => "loading",
            }
        );
        if let Some(cover) = data.cover {
            let x = rect.x() + (rect.width() - cover.width).max(0) / 2;
            let y = rect.y() + (rect.height() - cover.height).max(0) / 2;
            Renderer::draw_image(
                Point::new(x, y),
                &cover.data,
                Size::new(cover.width, cover.height),
            );
        } else {
            let label = if data.cover_tried {
                "No cover"
            } else {
                "Loading cover"
            };
            let small = Font::ui_small();
            let room = (rect.width() - 8).max(0);
            let width = small.text_width(label).min(room);
            let x = rect.x() + (rect.width() - width) / 2;
            let y = rect.y() + (rect.height() - small.line_height()) / 2;
            Renderer::draw_truncated(Point::new(x, y), label, small, room, Ink::Black);
        }
        Renderer::stroke_shape(
            rect,
            Shape::Rounded(SHEET_COVER_RADIUS),
            POPUP_FRAME,
            Ink::Black,
        );
    }

    fn render_actions(&self, layout: &SheetLayout, data: &SheetData<'_>) {
        xpui::describe!("dialog", layout.panel, data.book.title.as_str());
        self.draw_cover(layout.cover, data);

        let title_font = Font::ui().bold();
        let small = Font::ui_small();
        let small_bold = Font::ui_small().bold();
        let info = layout.info;
        let mut y = info.y();
        if info.width() > 0 {
            Renderer::draw_truncated(
                Point::new(info.x(), y),
                &data.book.title,
                title_font,
                info.width(),
                Ink::Black,
            );
        }
        y += title_font.line_height();
        if !data.book.author.is_empty() {
            y += 2;
            if info.width() > 0 {
                Renderer::draw_truncated(
                    Point::new(info.x(), y),
                    &data.book.author,
                    small,
                    info.width(),
                    Ink::Black,
                );
            }
            y += small.line_height();
        }
        let series = sheet::series_line(&data.book.series, &data.book.series_index);
        if !series.is_empty() {
            y += 2;
            if info.width() > 0 {
                Renderer::draw_truncated(
                    Point::new(info.x(), y),
                    &series,
                    small,
                    info.width(),
                    Ink::Black,
                );
            }
        }
        let progress = sheet::progress_text(data.percent);
        if info.width() > 0 {
            if progress_mark(data.percent) == ProgressMark::Read {
                draw_checkmark(
                    rect_i(
                        info.x(),
                        layout.progress_y + (small_bold.line_height() - CHECKMARK_H).max(0) / 2,
                        CHECKMARK_W.min(info.width()),
                        CHECKMARK_H,
                    ),
                    Ink::Black,
                );
            } else {
                Renderer::draw_truncated(
                    Point::new(info.x(), layout.progress_y),
                    &progress,
                    small_bold,
                    info.width(),
                    Ink::Black,
                );
            }
        }
        xpui::describe!(
            "progress",
            Rect::new(
                info.x(),
                layout.progress_y,
                info.width(),
                small_bold.line_height()
            ),
            progress.as_str()
        );

        if let Some(error) = data.error {
            Renderer::draw_truncated(
                Point::new(layout.error.x(), layout.error.y()),
                error,
                small_bold,
                layout.error.width(),
                Ink::Black,
            );
        }

        let (actions, count) = sheet::actions(data.book.in_catalogue, data.pinned);
        let body_bold = Font::ui().bold();
        for (i, action) in actions
            .iter()
            .enumerate()
            .take(count.min(layout.action_count))
        {
            let label = sheet::action_label(*action, sheet::read_label(data.percent));
            self.draw_button(layout.actions[i], label, data.cursor == i, body_bold);
        }
    }

    fn render_confirm(&self, layout: &SheetLayout, data: &SheetData<'_>) {
        xpui::describe!("dialog", layout.panel, DELETE_TITLE);
        let title_font = Font::ui().bold();
        let small = Font::ui_small();
        self.draw_centered(layout.confirm_title, DELETE_TITLE, title_font, Ink::Black);
        self.draw_centered(
            layout.confirm_book,
            &data.book.title,
            title_font,
            Ink::Black,
        );
        let line_h = small.line_height();
        let warn = layout.confirm_warning;
        self.draw_centered(
            Rect::new(warn.x(), warn.y(), warn.width(), line_h),
            DELETE_WARNING_1,
            small,
            Ink::Black,
        );
        self.draw_centered(
            Rect::new(warn.x(), warn.y() + line_h + 3, warn.width(), line_h),
            DELETE_WARNING_2,
            small,
            Ink::Black,
        );
        let labels = ["Cancel", "Delete"];
        let body_bold = Font::ui().bold();
        for (i, label) in labels.iter().enumerate().take(layout.action_count) {
            self.draw_button(layout.actions[i], label, data.cursor == i, body_bold);
        }
    }
}

impl Node<Msg> for SheetView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let Some(data) = self.data.as_ref() else {
            return;
        };
        let layout = self.layout(origin, data);
        // Invariant: no grey/dither scrim for this modal; an opaque white
        // rounded panel with a 2 px black frame over the page.
        Renderer::fill_shape(layout.panel, Shape::Rounded(POPUP_RADIUS), Ink::White);
        Renderer::stroke_shape(
            layout.panel,
            Shape::Rounded(POPUP_RADIUS),
            POPUP_FRAME,
            Ink::Black,
        );
        if data.confirm {
            self.render_confirm(&layout, data);
        } else {
            self.render_actions(&layout, data);
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        let Some(data) = self.data.as_ref() else {
            return;
        };
        let layout = self.layout(origin, data);
        out.capture(0);
        let full = Rect::new(
            origin.x,
            origin.y,
            self.measured.width,
            self.measured.height,
        );
        // Tapping outside cancels without acting; taps on the panel are
        // swallowed unless they hit an action row.
        out.declare(full, InputMask::TAP, Trigger::Message(Msg::SheetOutside));
        out.declare(layout.panel, InputMask::TAP, Trigger::Message(Msg::Ignore));
        for (i, rect) in layout
            .actions
            .iter()
            .enumerate()
            .take(layout.action_count.min(sheet::MAX_ACTIONS))
        {
            out.declare(*rect, InputMask::TAP, Trigger::Message(Msg::SheetTap(i)));
        }
    }
}

impl View<Msg> for SheetView<'_> {
    fn body(self) -> impl View<Msg> {
        self
    }

    fn lower(self, _: Seal) -> impl Node<Msg> {
        self
    }
}
