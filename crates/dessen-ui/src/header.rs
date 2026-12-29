//! Shared pushed-screen header matching Bento Home's Preview/Stats style:
//! status strip, 30 px back arrow, bold title, a 1 px edge-to-edge rule and
//! the content top below it. Pure geometry plus a draw helper; solid ink only.

use xpui::{Font, Ink, Renderer, Shape};

use crate::geometry::{RectI, rect, rect_i};
use crate::glyph::{draw_back_arrow, draw_text};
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
}
