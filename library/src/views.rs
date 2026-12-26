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
use crate::sheet::{self, Cover, SheetBook};

/// 32x32 firmware settings gear bitmap (CrossPoint icon_settings_32, lucide settings).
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

// RoundedRaff geometry shared by the page and the picker.
const LIST_INSET: i32 = 4; // XPUI content area is inset 16; +4 = 20 from the panel
const ROW_TEXT_PAD: i32 = 20;
const ROW_RADIUS: i32 = 20;
const HEADING_RADIUS: i32 = 18;
const ROW_GAP: i32 = 6;
const TAB_HEIGHT: i32 = 50;
const TAB_GEAR_WIDTH: i32 = 44;
const TAB_PILL_RADIUS: i32 = 20;
const TAB_PILL_INSET: i32 = 2;
const TAB_PILL_VINSET: i32 = 3;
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
    /// Right-aligned text badge (pinned Recent progress: "42%", "Read").
    pub badge: String,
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

        // Draw the 1 px rule before the pills so the active pill covers it
        // and never has the divider cutting or touching its edge.
        let screen_w = Renderer::screen_size().width;
        Renderer::fill_shape(
            Rect::new(0, layout.full.y() + self.metrics.tab_h - 1, screen_w, 1),
            Shape::Rect,
            Ink::Black,
        );

        // Gear: RoundedRaff outlines the trailing slot with a rounded 2 px
        // pill frame when it holds the key focus, and leaves the icon ink.
        let gear = layout.gear;
        let gear_pill = inset_ltrb(
            gear,
            TAB_PILL_INSET,
            TAB_PILL_VINSET,
            TAB_PILL_INSET,
            TAB_PILL_VINSET,
        );
        if self.tab_focus && self.tab_cursor == count {
            Renderer::stroke_shape(gear_pill, Shape::Rounded(TAB_PILL_RADIUS), 2, Ink::Black);
        }
        // The firmware's own 32x32 settings gear bitmap (icon_settings_32);
        // no custom star/spoke drawing.
        let gear_size = 32;
        let gear_x = gear.x() + (gear.width() - gear_size) / 2;
        let gear_y = gear.y() + (gear.height() - gear_size) / 2;
        Renderer::draw_image(
            Point::new(gear_x, gear_y),
            &SETTINGS_ICON,
            Size::new(gear_size, gear_size),
        );
        for (i, slot) in layout.tab_rects.iter().enumerate().take(count) {
            let id = self.tabs[i];
            let active = id == self.active_tab;
            let cursor_here = self.tab_focus && self.tab_cursor == i;
            // RoundedRaff pill: 2 px side inset leaves room for four tabs at
            // 480 px; the slot keeps the full 50 px tap target while the
            // visual pill is vertically inset 3 px so it sits clear of the
            // 1 px divider below.
            let pill = inset_ltrb(
                *slot,
                TAB_PILL_INSET,
                TAB_PILL_VINSET,
                TAB_PILL_INSET,
                TAB_PILL_VINSET,
            );
            if pill.width() <= 0 || pill.height() <= 0 {
                continue;
            }
            let label = tab_label(id);
            let label_w = font.text_width(label);
            let indicator = if active { 10 } else { 0 };
            let avail = (pill.width() - indicator).max(4);
            let shown_w = label_w.min(avail);
            let total = shown_w + indicator;
            let start_x = pill.x() + (pill.width() - total) / 2;
            let text_y = pill.y() + (pill.height() - font.line_height()) / 2;
            if active {
                // Invariant: the active tab is always the solid black
                // RoundedRaff pill with white label and direction triangle,
                // whether the tab strip or the list holds focus; never grey or
                // dithered (ghosting on e-ink).
                Renderer::fill_shape(pill, Shape::Rounded(TAB_PILL_RADIUS), Ink::Black);
                Renderer::draw_truncated(
                    Point::new(start_x, text_y),
                    label,
                    font,
                    avail,
                    Ink::White,
                );
                let tri_x = start_x + shown_w + 2;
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
        let pad = self.metrics.row_text_pad;
        let x = rect.x() + pad;
        let max_w = (rect.width() - 2 * pad).max(0);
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

        // Invariant: RoundedRaff selection is always a solid black card with
        // white text, never a grey/dithered fill (which ghosts on e-ink).
        let ink = if selected { Ink::White } else { Ink::Black };
        if selected {
            Renderer::fill_shape(rect, Shape::Rounded(ROW_RADIUS), Ink::Black);
            xpui::describe!("selected", rect, "");
        }
        let inner_x = rect.x() + self.metrics.row_text_pad;
        let inner_full_w = (rect.width() - 2 * self.metrics.row_text_pad).max(0);
        let badge_font = Font::ui_small().bold();
        let has_badge = !row.badge.is_empty();
        let badge_w = if has_badge {
            badge_font.text_width(&row.badge).min(inner_full_w)
        } else {
            0
        };
        let inner_w = (inner_full_w - if has_badge { badge_w + 10 } else { 0 }).max(0);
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
        if has_badge {
            let badge_x = rect.x() + rect.width() - self.metrics.row_text_pad - badge_w;
            let badge_y = rect.y() + (rect.height() - badge_font.line_height()) / 2;
            Renderer::draw_truncated(
                Point::new(badge_x, badge_y),
                &row.badge,
                badge_font,
                badge_w,
                ink,
            );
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
            let id = self.tabs[i];
            out.declare(*rect, InputMask::TAP, Trigger::Message(Msg::TabTap(id)));
            // Every tab slot also answers LONG_PRESS on the same rect:
            // grouped tabs toggle Groups <-> Books, and Recent is an explicit
            // no-op (so a hold there never falls through as a tap).
            out.declare(
                *rect,
                InputMask::LONG_PRESS,
                Trigger::Message(Msg::TabHold(id)),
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
                let tap_rect = Rect::new(
                    heading_rect.x(),
                    heading_rect.y(),
                    heading_rect.width(),
                    heading_rect.height() + self.metrics.row_gap,
                );
                if self.heading_tappable && tap_rect.bottom() <= layout.list_bottom {
                    out.declare(
                        tap_rect,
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
            Renderer::draw_truncated(
                Point::new(info.x(), layout.progress_y),
                &progress,
                small_bold,
                info.width(),
                Ink::Black,
            );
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

/// Refresh icon for the bar: a ring with a solid corner arrowhead.
pub fn refresh_glyph(pen: &xpui::Pen, bounds: Rect) {
    let edge = (bounds.width().min(bounds.height()) * 2 / 3).max(8);
    let x = bounds.x() + (bounds.width() - edge) / 2;
    let y = bounds.y() + (bounds.height() - edge) / 2;
    pen.stroke(Rect::new(x, y, edge, edge), Shape::Circle, 1, Ink::Black);
    let arm = (edge / 3).max(4);
    let right = x + edge - 1;
    pen.fill_triangle(
        Point::new(right - arm, y),
        Point::new(right, y),
        Point::new(right, y + arm),
        Ink::Black,
    );
}
