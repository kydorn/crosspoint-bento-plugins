//! The screen's views: the page (tab strip, grouped rows, empty/error
//! messages, position readout) and the tab-visibility picker overlay.
//!
//! Both are XPUI `Node`s drawing through `Renderer` directly. Their look
//! follows CrossPoint's RoundedRaff theme: 20 px side inset/list padding,
//! rounded row cards (radius 20) whose selected row is an inverted black card
//! with white text, 6 px gaps, full-slot rounded tab pills (the active tab is
//! always solid black with white text), paper/white outlined heading chips
//! (no dithered fills, to reduce ghosting), and a rounded 18 px picker dialog
//! with a 2 px frame.

use alloc::string::String;
use xpui::{
    Font, Ink, InputMask, Interactions, Node, Point, Rect, Renderer, Seal, Shape, Size, Trigger,
    View,
};

use crate::config::{TAB_COUNT, tab_label};
use crate::screen::Msg;

// RoundedRaff geometry shared by the page and the picker.
const LIST_INSET: i32 = 4; // XPUI content area is inset 16; +4 = 20 from the panel
const ROW_TEXT_PAD: i32 = 20;
const ROW_RADIUS: i32 = 20;
const HEADING_RADIUS: i32 = 18;
const ROW_GAP: i32 = 6;
const TAB_HEIGHT: i32 = 50;
const TAB_GEAR_WIDTH: i32 = 44;
const TAB_PILL_RADIUS: i32 = 20;
const LIST_GAP: i32 = 10;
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
/// metrics: 56 px minimum touch rows, 20 px text padding, 6 px row gaps,
/// 20 px corner radius, 50 px tab bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics {
    pub body_lh: i32,
    pub small_lh: i32,
    pub tab_h: i32,
    pub gear_w: i32,
    pub list_gap: i32,
    pub row_gap: i32,
    pub heading_h: i32,
    pub position_h: i32,
    pub list_inset: i32,
    pub row_text_pad: i32,
    pub row_h_single: i32,
    pub row_h_double: i32,
}

impl Metrics {
    pub fn measure() -> Metrics {
        let body = Font::ui().line_height().max(1);
        let small = Font::ui_small().line_height().max(1);
        let row_h_single = (body + 16).max(ROW_MIN_TOUCH);
        let row_h_double = (body + small + 16).max(ROW_MIN_TOUCH);
        Metrics {
            body_lh: body,
            small_lh: small,
            tab_h: TAB_HEIGHT,
            gear_w: TAB_GEAR_WIDTH,
            list_gap: LIST_GAP,
            row_gap: ROW_GAP,
            heading_h: small + 14,
            position_h: small + 4,
            list_inset: LIST_INSET,
            row_text_pad: ROW_TEXT_PAD,
            row_h_single,
            row_h_double,
        }
    }

    pub fn row_height(&self, subtitle: &str) -> i32 {
        if subtitle.is_empty() {
            self.row_h_single
        } else {
            self.row_h_double
        }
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
    /// True for a collapsed group heading row.
    pub group: bool,
}

pub struct PageView<'a> {
    pub metrics: Metrics,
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
    #[allow(dead_code)]
    strip: Rect,
    tab_rects: [Rect; TAB_COUNT],
    gear: Rect,
    list_top: i32,
    list_bottom: i32,
    list_rect: Rect,
}

fn inset_ltrb(rect: Rect, left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect::new(
        rect.x() + left,
        rect.y() + top,
        (rect.width() - left - right).max(0),
        (rect.height() - top - bottom).max(0),
    )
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
        let tab_h = if self.tab_count > 0 {
            self.metrics.tab_h
        } else {
            0
        };
        let mut tab_rects = [Rect::new(0, 0, 0, 0); TAB_COUNT];
        let mut gear = Rect::new(0, 0, 0, 0);
        let strip = Rect::new(full.x(), full.y(), full.width(), tab_h);
        if self.tab_count > 0 {
            let count = self.tab_count.min(TAB_COUNT) as i32;
            let slot_h = tab_h;
            let gear_w = self.metrics.gear_w.min(content.width());
            let tabs_w = (content.width() - gear_w).max(0);
            let share = tabs_w / count;
            for (i, rect) in tab_rects.iter_mut().enumerate().take(count as usize) {
                let x = content.x() + share * i as i32;
                let w = if i == count as usize - 1 {
                    (tabs_w - share * i as i32).max(0)
                } else {
                    share
                };
                *rect = Rect::new(x, full.y(), w, slot_h);
            }
            gear = Rect::new(
                content.x() + tabs_w,
                full.y(),
                content.width() - tabs_w,
                slot_h,
            );
        }
        let list_top = full.y()
            + tab_h
            + if self.tab_count > 0 {
                self.metrics.list_gap
            } else {
                0
            };
        let list_bottom = (full.y() + full.height() - self.metrics.position_h).max(list_top);
        PageLayout {
            full,
            content,
            strip,
            tab_rects,
            gear,
            list_top,
            list_bottom,
            list_rect: Rect::new(full.x(), list_top, full.width(), list_bottom - list_top),
        }
    }

    fn draw_tabs(&self, layout: &PageLayout) {
        if self.tab_count == 0 {
            return;
        }
        let count = self.tab_count.min(TAB_COUNT);
        // RoundedRaff: full-slot pills with body-size bold labels.
        let font = Font::ui().bold();

        // Gear: RoundedRaff outlines the trailing slot with a 2 px frame when
        // it holds the key focus, and leaves the icon itself ink.
        let gear = layout.gear;
        if self.tab_focus && self.tab_cursor == count {
            Renderer::stroke_shape(gear, Shape::Rect, 2, Ink::Black);
        }
        let cx = gear.x() + gear.width() / 2;
        let cy = gear.y() + gear.height() / 2;
        let unit = (gear.width().min(gear.height()) * 22 / 100).clamp(6, 12);
        let r = unit;
        Renderer::stroke_shape(
            Rect::new(cx - r, cy - r, r * 2, r * 2),
            Shape::Circle,
            2,
            Ink::Black,
        );
        const DIRS: [(i32, i32); 8] = [
            (10, 0),
            (7, 7),
            (0, 10),
            (-7, 7),
            (-10, 0),
            (-7, -7),
            (0, -10),
            (7, -7),
        ];
        let inner_r = r * 8 / 10;
        let outer_r = r * 12 / 10;
        for (dx, dy) in DIRS {
            let from = Point::new(cx + dx * inner_r / 10, cy + dy * inner_r / 10);
            let to = Point::new(cx + dx * outer_r / 10, cy + dy * outer_r / 10);
            Renderer::draw_thick_line(from, to, 2, Ink::Black);
        }

        for (i, slot) in layout.tab_rects.iter().enumerate().take(count) {
            let id = self.tabs[i];
            let active = id == self.active_tab;
            let cursor_here = self.tab_focus && self.tab_cursor == i;
            // Full-slot RoundedRaff pill: 4 px side inset, full tab height so
            // the tap target meets the bar-height floor, radius 20.
            let pill = inset_ltrb(*slot, 4, 0, 4, 0);
            if pill.width() <= 0 || pill.height() <= 0 {
                continue;
            }
            let label = tab_label(id);
            let label_w = font.text_width(label);
            let indicator = if active { 12 } else { 0 };
            let avail = (pill.width() - indicator).max(4);
            let shown_w = label_w.min(avail);
            let total = shown_w + indicator;
            let start_x = pill.x() + (pill.width() - total) / 2;
            let text_y = pill.y() + (pill.height() - font.line_height()) / 2;
            if active {
                // The active tab is always the solid black RoundedRaff pill
                // with white label and direction triangle, whether the tab
                // strip or the list holds focus. No dithered fill.
                Renderer::fill_shape(pill, Shape::Rounded(TAB_PILL_RADIUS), Ink::Black);
                Renderer::draw_truncated(
                    Point::new(start_x, text_y),
                    label,
                    font,
                    avail,
                    Ink::White,
                );
                let tri_x = start_x + shown_w + 4;
                let tri_y = pill.y() + pill.height() / 2;
                if self.descending {
                    Renderer::fill_triangle(
                        Point::new(tri_x, tri_y - 3),
                        Point::new(tri_x + 8, tri_y - 3),
                        Point::new(tri_x + 4, tri_y + 3),
                        Ink::White,
                    );
                } else {
                    Renderer::fill_triangle(
                        Point::new(tri_x + 4, tri_y - 3),
                        Point::new(tri_x, tri_y + 3),
                        Point::new(tri_x + 8, tri_y + 3),
                        Ink::White,
                    );
                }
            } else {
                if cursor_here {
                    Renderer::stroke_shape(pill, Shape::Rounded(TAB_PILL_RADIUS), 2, Ink::Black);
                }
                Renderer::draw_truncated(
                    Point::new(start_x, text_y),
                    label,
                    font,
                    avail,
                    Ink::Black,
                );
            }
        }
        // 1 px black divider across the panel under the tab band.
        let screen_w = Renderer::screen_size().width;
        Renderer::fill_shape(
            Rect::new(0, layout.full.y() + self.metrics.tab_h - 1, screen_w, 1),
            Shape::Rect,
            Ink::Black,
        );
        xpui::describe!(
            "tabs",
            layout.strip,
            tab_label(self.active_tab),
            "direction" => if self.descending { "desc" } else { "asc" },
            "focus" => if self.tab_focus {
                if self.tab_cursor == count { "gear" } else { "tabs" }
            } else {
                "list"
            }
        );
        xpui::describe!("button", layout.gear, "Visible tabs", "style" => "icon");
    }

    /// A section heading: a paper/white outlined rounded chip with a 2 px
    /// black frame and bold small uppercase text, so it reads as a
    /// label/divider and never as a book title (or as the inverted selected
    /// row). No dithered fill, so headings do not contribute to ghosting.
    fn draw_heading(&self, rect: Rect, label: &str) {
        let shape = Shape::Rounded(HEADING_RADIUS);
        Renderer::stroke_shape(rect, shape, POPUP_FRAME, Ink::Black);
        let font = Font::ui_small().bold();
        let x = rect.x() + 12;
        let max_w = (rect.width() - 24).max(0);
        let text_y = rect.y() + (rect.height() - font.line_height()) / 2;
        Renderer::draw_truncated(Point::new(x, text_y), label, font, max_w, Ink::Black);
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
        if row.group {
            // A collapsed group row is still selectable: a paper/white
            // outlined heading chip at rest (2 px black frame, no dither
            // fill), a solid black RoundedRaff card with white text when
            // selected. The chip is inset vertically so the touch row keeps
            // its full height.
            let chip = inset_ltrb(rect, 0, 4, 0, 4);
            let ink = if selected {
                Renderer::fill_shape(chip, Shape::Rounded(ROW_RADIUS), Ink::Black);
                xpui::describe!("selected", rect, "");
                Ink::White
            } else {
                Renderer::stroke_shape(chip, Shape::Rounded(ROW_RADIUS), POPUP_FRAME, Ink::Black);
                Ink::Black
            };
            let font = Font::ui_small().bold();
            let x = chip.x() + self.metrics.row_text_pad;
            let width = (chip.width() - 2 * self.metrics.row_text_pad).max(0);
            let y = chip.y() + (chip.height() - font.line_height()) / 2;
            Renderer::draw_truncated(Point::new(x, y), &row.title, font, width, ink);
            xpui::describe!("row", rect, row.title.as_str(), "group" => "yes");
            return;
        }

        let ink = if selected { Ink::White } else { Ink::Black };
        if selected {
            Renderer::fill_shape(rect, Shape::Rounded(ROW_RADIUS), Ink::Black);
            xpui::describe!("selected", rect, "");
        }
        let inner_x = rect.x() + self.metrics.row_text_pad;
        let inner_w = (rect.width() - 2 * self.metrics.row_text_pad).max(0);
        let title_font = Font::ui().bold();
        let has_subtitle = !row.subtitle.is_empty();
        let block_h = self.metrics.body_lh
            + if has_subtitle {
                self.metrics.small_lh
            } else {
                0
            };
        let y_title = rect.y() + (rect.height() - block_h) / 2;
        Renderer::draw_truncated(
            Point::new(inner_x, y_title),
            &row.title,
            title_font,
            inner_w,
            ink,
        );
        if has_subtitle {
            let y_sub = y_title + self.metrics.body_lh;
            self.draw_series_subtitle(inner_x, y_sub, inner_w, &row.subtitle, ink);
        }
        xpui::describe!(
            "row",
            rect,
            row.title.as_str(),
            "subtitle" => row.subtitle.as_str(),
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
        if self.tab_count == 0 {
            if let Some(lines) = self.message {
                self.draw_message(layout.full, lines);
            }
            return;
        }
        self.draw_tabs(&layout);
        if let Some(lines) = self.message {
            self.draw_message(layout.list_rect, lines);
            return;
        }
        Renderer::clip(layout.list_rect);
        let mut y = layout.list_top;
        for (index, row) in self.rows.iter().enumerate() {
            if index > 0 {
                y += self.metrics.row_gap;
            }
            if y >= layout.list_bottom {
                break;
            }
            if let Some(heading) = &row.heading {
                let heading_rect = Rect::new(
                    layout.content.x(),
                    y,
                    layout.content.width(),
                    self.metrics.heading_h,
                );
                self.draw_heading(heading_rect, heading);
                y += self.metrics.heading_h + self.metrics.row_gap;
            }
            let row_h = self.metrics.row_height(&row.subtitle);
            if y >= layout.list_bottom {
                break;
            }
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
            let y = layout.full.y() + layout.full.height() - font.line_height();
            Renderer::draw_truncated(Point::new(x, y), self.position, font, avail, Ink::Black);
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<Msg>) {
        if self.tab_count == 0 {
            return;
        }
        let layout = self.layout(origin);
        let count = self.tab_count.min(TAB_COUNT);
        for (i, rect) in layout.tab_rects.iter().enumerate().take(count) {
            out.declare(
                *rect,
                InputMask::TAP,
                Trigger::Message(Msg::TabTap(self.tabs[i])),
            );
        }
        out.declare(layout.gear, InputMask::TAP, Trigger::Message(Msg::Gear));
        if self.message.is_some() {
            return;
        }
        let mut y = layout.list_top;
        for (index, row) in self.rows.iter().enumerate() {
            if index > 0 {
                y += self.metrics.row_gap;
            }
            if row.heading.is_some() {
                let heading_rect = Rect::new(
                    layout.content.x(),
                    y,
                    layout.content.width(),
                    self.metrics.heading_h,
                );
                if self.heading_tappable && heading_rect.bottom() <= layout.list_bottom {
                    out.declare(
                        heading_rect,
                        InputMask::TAP,
                        Trigger::Message(Msg::HeadingTap(row.entry)),
                    );
                }
                y += self.metrics.heading_h + self.metrics.row_gap;
            }
            let row_h = self.metrics.row_height(&row.subtitle);
            let row_rect = Rect::new(layout.content.x(), y, layout.content.width(), row_h);
            if row_rect.bottom() > layout.list_bottom {
                break;
            }
            out.declare(
                row_rect,
                InputMask::TAP,
                Trigger::Message(Msg::RowTap(row.entry)),
            );
            out.declare(
                row_rect,
                InputMask::LONG_PRESS,
                Trigger::Message(Msg::RowHold(row.entry)),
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

/// Search icon for the bar: a ring with a handle.
pub fn search_glyph(pen: &xpui::Pen, bounds: Rect) {
    let edge = (bounds.width() * 2 / 3).max(8);
    pen.stroke(
        Rect::new(bounds.x(), bounds.y(), edge, edge),
        Shape::Circle,
        1,
        Ink::Black,
    );
    let from = Point::new(bounds.x() + edge - 3, bounds.y() + edge - 3);
    let to = Point::new(bounds.right() - 1, bounds.bottom() - 1);
    pen.line(from, to, 1, Ink::Black);
}

/// Clear icon for the bar: a cross.
pub fn clear_glyph(pen: &xpui::Pen, bounds: Rect) {
    let inset = bounds.width() / 5;
    if bounds.width() <= 2 * inset || bounds.height() <= 2 * inset {
        return;
    }
    let x0 = bounds.x() + inset;
    let x1 = bounds.right() - inset - 1;
    let y0 = bounds.y() + inset;
    let y1 = bounds.bottom() - inset - 1;
    pen.line(Point::new(x0, y0), Point::new(x1, y1), 1, Ink::Black);
    pen.line(Point::new(x1, y0), Point::new(x0, y1), 1, Ink::Black);
}

/// Refresh icon for the bar: a ring with a corner arrowhead.
pub fn refresh_glyph(pen: &xpui::Pen, bounds: Rect) {
    let edge = (bounds.width().min(bounds.height()) * 2 / 3).max(8);
    let x = bounds.x() + (bounds.width() - edge) / 2;
    let y = bounds.y() + (bounds.height() - edge) / 2;
    pen.stroke(Rect::new(x, y, edge, edge), Shape::Circle, 1, Ink::Black);
    let arm = (edge / 3).max(3);
    let right = x + edge;
    pen.line(
        Point::new(right - arm, y),
        Point::new(right, y),
        1,
        Ink::Black,
    );
    pen.line(
        Point::new(right, y),
        Point::new(right, y + arm),
        1,
        Ink::Black,
    );
}
