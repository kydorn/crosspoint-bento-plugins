//! Shared pushed-screen header matching Bento Home's Preview/Stats style:
//! status strip, 30 px back arrow, bold title, a 1 px edge-to-edge rule and
//! the content top below it. Pure geometry plus a draw helper; solid ink only.

use xpui::{
    Font, Ink, InputMask, Interactions, Node, Point, Renderer, Seal, Shape, Size, Trigger, View,
};

use crate::geometry::{RectI, rect, rect_i};
use crate::glyph::{draw_back_arrow, draw_refresh_icon, draw_text};
use crate::status::{STATUS_HEIGHT, Status, draw_status_bar, status_rect};

/// 20 px horizontal screen content margin (matching Bento Home's `MARGIN`).
pub const MARGIN: i32 = 20;
/// Minimum touch target width/height for the back button and header row.
pub const MIN_TOUCH: i32 = 56;
/// Leading back arrow square edge.
pub const ARROW_EDGE: i32 = 30;
/// Gap between a header and its content.
pub const CONTENT_GAP: i32 = 12;

/// Layout of the shared pushed-header row, in screen coordinates relative to
/// the screen top-left (`screen_w` wide, `inset_top` panel inset).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderGeometry {
    pub status: RectI,
    pub header: RectI,
    pub arrow: RectI,
    pub back_target: RectI,
    /// Available title box: the header row's room between the back arrow
    /// and trailing controls (not the measured text width).
    pub title: RectI,
    /// Right-hand header space reserved for trailing controls.
    pub trailing: RectI,
    pub rule: RectI,
    pub content_top: i32,
}

/// Computes the shared header geometry for a screen of `screen_w` with
/// `inset_top`, the bold title's measured width and the body line height.
/// Geometry matches Bento Home's Preview and Stats headers: status strip via
/// [`status_rect`], header 4 px below it, `max(56, body_lh + 8)` tall,
/// 1 px rule edge-to-edge, content starting 12 px below the header.
pub fn header_layout(screen_w: i32, inset_top: i32, title_w: i32, body_lh: i32) -> HeaderGeometry {
    header_layout_with_trailing(screen_w, inset_top, title_w, body_lh, 0)
}

/// [`header_layout`] with `trailing_w` pixels of the header's right side kept
/// for trailing controls (toolbar icon buttons). The title and its back tap
/// target stop before that space so they never overlap the controls; with
/// `trailing_w == 0` the geometry is identical to [`header_layout`].
pub fn header_layout_with_trailing(
    screen_w: i32,
    inset_top: i32,
    title_w: i32,
    body_lh: i32,
    trailing_w: i32,
) -> HeaderGeometry {
    let screen_w = screen_w.max(0);
    let margin = MARGIN.min(screen_w / 2);
    let content_x = margin;
    let content_w = (screen_w - 2 * margin).max(0);
    let status = status_rect(screen_w, inset_top);
    let header_h = MIN_TOUCH.max(body_lh.max(0) + 8);
    let header = rect_i(content_x, status.y + STATUS_HEIGHT + 4, content_w, header_h);
    let trailing_w = trailing_w.clamp(0, header.w);
    let trailing = rect_i(header.right() - trailing_w, header.y, trailing_w, header.h);
    let arrow_edge = ARROW_EDGE.min(header.h).max(1);
    let arrow = rect_i(
        header.x,
        header.y + (header.h - arrow_edge).max(0) / 2,
        arrow_edge,
        arrow_edge,
    );
    let title_x = header.x + arrow_edge + 8;
    let title_right = header.right() - trailing_w;
    let title_room = (title_right - title_x).max(0);
    let title = rect_i(title_x, header.y, title_room, header.h);
    let back_limit = (title_right - header.x).max(0).min(header.w);
    let back_w = (arrow_edge + 8 + title_w.clamp(0, title_room))
        .max(MIN_TOUCH)
        .min(back_limit);
    let back_target = rect_i(header.x, header.y, back_w, header.h);
    let rule = rect_i(0, header.bottom(), screen_w, 1);
    HeaderGeometry {
        status,
        header,
        arrow,
        back_target,
        title,
        trailing,
        rule,
        content_top: header.bottom() + CONTENT_GAP,
    }
}

/// Draws the shared header: status strip, back arrow, bold title and rule,
/// and emits the inspect descriptions existing Library/Firmware screen checks
/// expect (`bar` title with `pushed=yes`, `detail=""`, `title=shown`; `button`
/// with the title as label and `role=back`).
pub fn draw_header(geometry: &HeaderGeometry, status: &Status, title: &str) {
    draw_status_bar(geometry.status, status);
    draw_back_arrow(geometry.arrow, Ink::Black);
    let body_bold = Font::ui().bold();
    let y = geometry.title.y + (geometry.title.h - body_bold.line_height()).max(0) / 2;
    draw_text(
        geometry.title.x,
        y,
        title,
        body_bold,
        geometry.title.w,
        Ink::Black,
    );
    if !geometry.rule.empty() {
        Renderer::fill_shape(rect(geometry.rule), Shape::Rect, Ink::Black);
    }
    xpui::describe!(
        "bar",
        rect(geometry.header),
        title,
        "pushed" => "yes",
        "detail" => "",
        "title" => "shown"
    );
    xpui::describe!(
        "button",
        rect(geometry.back_target),
        title,
        "role" => "back"
    );
}

/// Maximum number of plain trailing header actions supported inline.
pub const MAX_HEADER_ACTIONS: usize = 4;
/// Edge of a plain trailing header glyph centered in its 56 px hit target.
pub const HEADER_ACTION_GLYPH: i32 = 32;

/// One plain trailing header icon button: black glyph on paper, 56×56 hit
/// target, touch-only (`style=icon focused=no`). No header focus tile.
#[derive(Clone, Copy)]
pub struct HeaderAction<'a, M> {
    pub label: &'a str,
    pub message: M,
    pub draw: fn(RectI),
}

impl<'a, M> HeaderAction<'a, M> {
    /// Standard plain Refresh action using the shared black refresh glyph.
    pub fn refresh(message: M) -> Self {
        HeaderAction {
            label: "Refresh",
            message,
            draw: draw_refresh_icon,
        }
    }

    /// Another plain black trailing glyph action, sited before a trailing
    /// action added later.
    pub fn plain(label: &'a str, message: M, draw: fn(RectI)) -> Self {
        HeaderAction {
            label,
            message,
            draw,
        }
    }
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

/// Rect for trailing action `index` of `count` actions inside the header's
/// reserved trailing space (left-to-right; 56 px slots on normal screens).
pub fn header_action_rect(geometry: &HeaderGeometry, index: usize, count: usize) -> RectI {
    if count == 0 || index >= count || geometry.trailing.empty() {
        return RectI::default();
    }
    let slots = count as i32;
    let slot_w = geometry.trailing.w / slots;
    RectI::new(
        geometry.trailing.x + index as i32 * slot_w,
        geometry.trailing.y,
        slot_w,
        geometry.trailing.h,
    )
}

fn header_action_glyph_rect(slot: RectI) -> RectI {
    if slot.empty() {
        return RectI::default();
    }
    let edge = HEADER_ACTION_GLYPH.min(slot.w).min(slot.h).max(1);
    rect_i(
        slot.x + (slot.w - edge) / 2,
        slot.y + (slot.h - edge) / 2,
        edge,
        edge,
    )
}

/// Shared status strip + plain title header + Back target + up to four plain
/// trailing action icons (at least [`HeaderAction::refresh`]). Implements
/// XPUI's `Node`/`View` like Bento Firmware's local chrome: Back declares
/// `Trigger::Back`; each trailing action declares `Trigger::Message` on its
/// 56 px hit target and inspects as `button "<label>" style=icon focused=no`.
/// Back/Refresh never take focus and never draw a header focus background.
pub struct HeaderChrome<'a, M> {
    pub status: Status,
    pub inset_top: i32,
    pub title: &'a str,
    actions: [Option<HeaderAction<'a, M>>; MAX_HEADER_ACTIONS],
    action_count: usize,
    geometry: Option<HeaderGeometry>,
    measured: Size,
}

impl<'a, M> HeaderChrome<'a, M> {
    pub fn new(status: Status, inset_top: i32, title: &'a str) -> HeaderChrome<'a, M> {
        HeaderChrome {
            status,
            inset_top,
            title,
            actions: [const { None }; MAX_HEADER_ACTIONS],
            action_count: 0,
            geometry: None,
            measured: Size::ZERO,
        }
    }

    /// Adds the standard plain trailing Refresh action.
    pub fn refresh(self, message: M) -> Self {
        self.action(HeaderAction::refresh(message))
    }

    /// Adds a plain trailing icon action (up to [`MAX_HEADER_ACTIONS`]; extra
    /// actions are ignored to stay allocation-free).
    pub fn action(mut self, action: HeaderAction<'a, M>) -> Self {
        if self.action_count < MAX_HEADER_ACTIONS {
            self.actions[self.action_count] = Some(action);
            self.action_count += 1;
        }
        self
    }

    pub fn action_count(&self) -> usize {
        self.action_count
    }

    fn layout(&self, screen_w: i32, title_w: i32, body_lh: i32) -> HeaderGeometry {
        let trailing_w = self.action_count as i32 * MIN_TOUCH;
        header_layout_with_trailing(screen_w, self.inset_top, title_w, body_lh, trailing_w)
    }
}

impl<M: Clone> Node<M> for HeaderChrome<'_, M> {
    fn measure(&mut self, available: Size) {
        let screen_w = available.width.max(0);
        let title_w = Font::ui().bold().text_width(self.title);
        let body_lh = Font::ui().line_height().max(1);
        let g = self.layout(screen_w, title_w, body_lh);
        self.measured = Size::new(screen_w, g.content_top.max(0));
        self.geometry = Some(g);
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let Some(g) = self.geometry else {
            return;
        };
        let g = shift_header(g, origin);
        draw_header(&g, &self.status, self.title);
        for index in 0..self.action_count {
            let Some(action) = self.actions[index].as_ref() else {
                continue;
            };
            let slot = header_action_rect(&g, index, self.action_count);
            if slot.empty() {
                continue;
            }
            let glyph = header_action_glyph_rect(slot);
            (action.draw)(glyph);
            xpui::describe!(
                "button",
                rect(slot),
                action.label,
                "style" => "icon",
                "focused" => "no"
            );
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<M>) {
        let Some(g) = self.geometry else {
            return;
        };
        let g = shift_header(g, origin);
        out.declare(rect(g.back_target), InputMask::TAP, Trigger::Back);
        for index in 0..self.action_count {
            let Some(action) = self.actions[index].as_ref() else {
                continue;
            };
            let slot = header_action_rect(&g, index, self.action_count);
            if slot.empty() {
                continue;
            }
            out.declare(
                rect(slot),
                InputMask::TAP,
                Trigger::Message(action.message.clone()),
            );
        }
    }
}

impl<M: Clone> View<M> for HeaderChrome<'_, M> {
    fn body(self) -> impl View<M> {
        self
    }

    fn lower(self, _: Seal) -> impl Node<M> {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::status_rect;

    #[test]
    fn header_matches_bento_preview_geometry() {
        let g = header_layout(466, 9, 100, 30);
        assert_eq!(g.status, status_rect(466, 9));
        assert_eq!(g.status, RectI::new(22, 1, 422, 20));
        assert_eq!(g.header, RectI::new(20, 25, 426, 56));
        assert_eq!(g.arrow, RectI::new(20, 38, 30, 30));
        assert_eq!(g.title, RectI::new(58, 25, 388, 56));
        assert_eq!(g.back_target, RectI::new(20, 25, 138, 56));
        assert!(g.back_target.w >= MIN_TOUCH);
        assert!(g.back_target.h >= MIN_TOUCH);
        assert_eq!(g.rule, RectI::new(0, 81, 466, 1));
        assert_eq!(g.content_top, 93);

        let golden = header_layout(480, 0, 100, 34);
        assert_eq!(golden.status, RectI::new(22, 10, 436, 20));
        assert_eq!(golden.header, RectI::new(20, 34, 440, 56));
        assert_eq!(golden.arrow, RectI::new(20, 47, 30, 30));
        assert_eq!(golden.title, RectI::new(58, 34, 402, 56));
        assert_eq!(golden.back_target, RectI::new(20, 34, 138, 56));
        assert_eq!(golden.rule, RectI::new(0, 90, 480, 1));
        assert_eq!(golden.content_top, 102);
    }

    #[test]
    fn header_back_target_floor_and_tall_titles_clamp() {
        let narrow = header_layout(480, 0, 4, 34);
        assert_eq!(narrow.back_target.w, 56);
        assert_eq!(narrow.back_target.h, 56);
        assert_eq!(narrow.title.x, narrow.arrow.x + ARROW_EDGE + 8);
        let tall = header_layout(480, 0, 100, 60);
        assert_eq!(tall.header.h, 68);
        assert_eq!(tall.arrow.w, ARROW_EDGE);
        assert_eq!(tall.back_target.h, 68);
        let huge = header_layout(480, 0, 10_000, 34);
        assert_eq!(huge.back_target.w, huge.header.w);
        assert_eq!(huge.back_target.x, huge.header.x);
        let edge = header_layout(30, 0, 10, 34);
        assert_eq!(edge.header.w, 0);
        assert!(edge.back_target.w <= edge.header.w);
        assert_eq!(edge.title.w, 0);
    }

    #[test]
    fn trailing_controls_reserve_header_space() {
        let plain = header_layout(480, 0, 100, 34);
        assert_eq!(plain.trailing, RectI::new(460, 34, 0, 56));
        let g = header_layout_with_trailing(480, 0, 100, 34, 168);
        assert_eq!(g.trailing, RectI::new(292, 34, 168, 56));
        assert_eq!(g.header, plain.header);
        assert_eq!(g.arrow, plain.arrow);
        assert_eq!(g.title.x, plain.title.x);
        assert_eq!(g.title.right(), 292);
        assert_eq!(g.title.w, 234);
        assert_eq!(g.back_target.right(), 58 + 100);
        let huge = header_layout_with_trailing(480, 0, 10_000, 34, 168);
        assert_eq!(huge.title.w, 234);
        assert_eq!(huge.back_target.right(), 292);
        let over = header_layout_with_trailing(480, 0, 100, 34, 10_000);
        assert_eq!(over.trailing.x, over.header.x);
        assert_eq!(over.trailing.w, over.header.w);
        assert_eq!(over.title.w, 0);
        assert_eq!(over.back_target.w, 0);
    }

    #[test]
    fn header_action_rects_reserve_plain_slots() {
        let g = header_layout_with_trailing(480, 0, 100, 34, 168);
        assert_eq!(g.trailing, RectI::new(292, 34, 168, 56));
        assert_eq!(header_action_rect(&g, 0, 3), RectI::new(292, 34, 56, 56));
        assert_eq!(header_action_rect(&g, 1, 3), RectI::new(348, 34, 56, 56));
        assert_eq!(header_action_rect(&g, 2, 3), RectI::new(404, 34, 56, 56));
        assert_eq!(header_action_rect(&g, 3, 3), RectI::default());
        assert_eq!(header_action_rect(&g, 0, 0), RectI::default());

        let plain = header_layout_with_trailing(480, 0, 100, 34, 56);
        assert_eq!(
            header_action_rect(&plain, 0, 1),
            RectI::new(404, 34, 56, 56)
        );
        let narrow = header_layout_with_trailing(120, 0, 100, 34, 112);
        let slot = header_action_rect(&narrow, 0, 2);
        assert!(slot.w <= 56);
        let glyph = header_action_glyph_rect(RectI::new(404, 34, 56, 56));
        assert_eq!(glyph, RectI::new(416, 46, 32, 32));
    }

    #[test]
    fn header_chrome_builders_cap_actions() {
        let mut chrome = HeaderChrome::<u8>::new(Status::default(), 0, "Bento Apps");
        assert_eq!(chrome.action_count(), 0);
        chrome = chrome.refresh(1);
        assert_eq!(chrome.action_count(), 1);
        fn noop(_: RectI) {}
        chrome = chrome
            .action(HeaderAction::plain("Search", 2, noop))
            .action(HeaderAction::plain("Clear", 3, noop))
            .action(HeaderAction::plain("Extra 1", 4, noop))
            .action(HeaderAction::plain("Extra 2", 5, noop));
        assert_eq!(chrome.action_count(), MAX_HEADER_ACTIONS);
    }

    #[cfg(feature = "inspect")]
    #[test]
    fn header_chrome_renders_plain_refresh_inspect() {
        use xpui::{Rect, testing};

        testing::install();
        testing::reset();
        let status = Status {
            time: Some((16, 0)),
            battery: Some(72),
            charging: false,
        };
        let mut chrome = HeaderChrome::<u8>::new(status, 0, "Bento Apps").refresh(7);
        Node::measure(&mut chrome, Size::new(480, 800));
        assert_eq!(chrome.size(), Size::new(480, 102));
        Node::render(&chrome, Point::ORIGIN);
        let reports = testing::descriptions();
        let bar = reports.iter().find(|r| r.kind == "bar").unwrap();
        assert_eq!(bar.label, "Bento Apps");
        assert_eq!(bar.prop("pushed"), Some("yes"));
        let back = reports
            .iter()
            .find(|r| r.kind == "button" && r.label == "Bento Apps")
            .unwrap();
        assert_eq!(back.prop("role"), Some("back"));
        assert_eq!(back.rect.origin, Point::new(20, 34));
        assert_eq!(back.rect.size.height, 56);
        assert!(back.rect.size.width >= 56);
        let refresh = reports
            .iter()
            .find(|r| r.kind == "button" && r.label == "Refresh")
            .unwrap();
        assert_eq!(refresh.rect, Rect::new(404, 34, 56, 56));
        assert_eq!(refresh.prop("style"), Some("icon"));
        assert_eq!(refresh.prop("focused"), Some("no"));

        let mut interactions = testing::Interactions::<u8>::new(0);
        chrome.interactions(Point::ORIGIN, &mut interactions);
        let items = interactions.items();
        assert_eq!(items.len(), 2);
        assert!(matches!(items[0].trigger, xpui::Trigger::Back));
        assert!(matches!(items[1].trigger, xpui::Trigger::Message(7)));
        assert_eq!(items[1].rect, Rect::new(404, 34, 56, 56));

        testing::reset();
        let mut plain = HeaderChrome::<u8>::new(status, 0, "Bento Stats");
        Node::measure(&mut plain, Size::new(480, 800));
        assert_eq!(plain.size(), Size::new(480, 102));
        Node::render(&plain, Point::ORIGIN);
        assert!(
            !testing::descriptions()
                .iter()
                .any(|r| r.kind == "button" && r.label == "Refresh")
        );

        fn noop(_: RectI) {}
        testing::reset();
        let mut multi = HeaderChrome::<u8>::new(status, 0, "Bento Library")
            .refresh(1)
            .action(HeaderAction::plain("Search", 2, noop));
        Node::measure(&mut multi, Size::new(480, 800));
        Node::render(&multi, Point::ORIGIN);
        let reports = testing::descriptions();
        let refresh = reports
            .iter()
            .find(|r| r.kind == "button" && r.label == "Refresh")
            .unwrap();
        let search = reports
            .iter()
            .find(|r| r.kind == "button" && r.label == "Search")
            .unwrap();
        assert_eq!(refresh.rect, Rect::new(348, 34, 56, 56));
        assert_eq!(search.rect, Rect::new(404, 34, 56, 56));
        assert_eq!(refresh.prop("style"), Some("icon"));
        assert_eq!(refresh.prop("focused"), Some("no"));
        assert_eq!(search.prop("style"), Some("icon"));
        assert_eq!(search.prop("focused"), Some("no"));
    }
}
