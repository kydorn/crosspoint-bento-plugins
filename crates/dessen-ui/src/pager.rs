//! Pure pagination and footer-readout helpers: canonical page movement by
//! complete-row windows, focus-crossing page lookup, `shown/total` readout
//! wording (always plural), reserved footer-band geometry and the aligned
//! skeleton placeholder. Screens own data/focus and key/swipe routing.

use alloc::string::String;

use xpui::{Font, Ink, Point, Renderer, Shape};

use crate::geometry::{RectI, rect};
use crate::glyph::draw_text;
use crate::header::MARGIN;
use crate::text::push_u32;

/// Gap between the list bottom and the reserved footer readout band.
pub const FOOTER_GAP: i32 = 4;
/// Bottom screen margin shared by lists/readouts.
pub const BOTTOM_MARGIN: i32 = 8;
/// Right inset of the footer text inside the content margin.
pub const FOOTER_RIGHT_INSET: i32 = 4;
/// Skeleton footer placeholder width.
pub const FOOTER_PLACEHOLDER_W: i32 = 80;
/// Skeleton footer placeholder height.
pub const FOOTER_PLACEHOLDER_H: i32 = 8;

/// One page's complete-row window returned by a caller geometry callback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageWindow {
    pub start: usize,
    pub len: usize,
}

/// Current page state for readout/state helpers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pager {
    pub total: usize,
    pub page_start: usize,
    pub page_len: usize,
}

impl Pager {
    /// Normalized page state: start/length clamped to `total` (empty list => 0).
    pub fn new(total: usize, page_start: usize, page_len: usize) -> Self {
        let page_start = if total == 0 {
            0
        } else {
            page_start.min(total - 1)
        };
        let page_len = page_len.min(total.saturating_sub(page_start));
        Pager {
            total,
            page_start,
            page_len,
        }
    }

    /// Last shown row ordinal (`min(page_start + page_len, total)`).
    pub fn shown(&self) -> usize {
        self.page_start
            .saturating_add(self.page_len)
            .min(self.total)
    }

    /// `shown/total noun` readout, always using the caller's plural noun;
    /// empty for an empty list.
    pub fn position_text(&self, plural_noun: &str) -> String {
        position_text(self.page_start, self.page_len, self.total, plural_noun)
    }

    pub fn is_first(&self) -> bool {
        self.total == 0 || self.page_start == 0
    }

    pub fn is_last(&self) -> bool {
        self.total == 0 || self.shown() >= self.total
    }
}

/// Builder for `shown/total <plural_noun>` readouts (`4/5 plugins`,
/// `5/8 plugins`, `1/1 plugins`, `5/5 books`). Always uses the supplied plural
/// noun; returns an empty string when `total == 0`.
pub fn position_text(
    page_start: usize,
    rows_on_page: usize,
    total: usize,
    plural_noun: &str,
) -> String {
    if total == 0 {
        return String::new();
    }
    let shown = page_start.saturating_add(rows_on_page).min(total);
    let mut out = String::new();
    let reserve = 24usize.saturating_add(plural_noun.len());
    if out.try_reserve_exact(reserve).is_err() {
        return out;
    }
    push_u32(&mut out, u32::try_from(shown).unwrap_or(u32::MAX));
    out.push('/');
    push_u32(&mut out, u32::try_from(total).unwrap_or(u32::MAX));
    out.push(' ');
    out.push_str(plural_noun);
    out
}

/// Complete fixed-height rows fitted in `viewport_height` with `gap` between
/// rows (at least one, matching list/page builders on short viewports).
pub fn fixed_page_capacity(viewport_height: i32, row_height: i32, gap: i32) -> usize {
    if row_height <= 0 {
        return 1;
    }
    let gap = gap.max(0);
    let viewport = viewport_height.max(0);
    let count = (viewport.saturating_add(gap)) / (row_height.saturating_add(gap));
    (count.max(1)) as usize
}

/// Canonical page start containing `target` logical row. `window(start)`
/// returns the complete-row window for that canonical start.
pub fn page_for_row<F>(window: F, target: usize, total: usize) -> usize
where
    F: Fn(usize) -> PageWindow,
{
    if total == 0 {
        return 0;
    }
    let target = target.min(total - 1);
    let mut cursor = 0usize;
    for _ in 0..total {
        let page = window(cursor);
        let start = page.start.min(total - 1);
        let len = page.len.max(1);
        let end = start.saturating_add(len).min(total);
        if target < end || end >= total {
            return start;
        }
        if end <= start {
            return start;
        }
        cursor = end;
    }
    total - 1
}

/// Next canonical page start (clamped to the last page).
pub fn page_forward<F>(window: F, current: usize, total: usize) -> usize
where
    F: Fn(usize) -> PageWindow,
{
    if total == 0 {
        return 0;
    }
    let start = page_for_row(&window, current.min(total - 1), total);
    let page = window(start);
    let len = page.len.max(1);
    let end = start.saturating_add(len).min(total);
    if end < total && end > start {
        end
    } else {
        start
    }
}

/// Previous canonical page start (clamped to the first page).
pub fn page_back<F>(window: F, current: usize, total: usize) -> usize
where
    F: Fn(usize) -> PageWindow,
{
    if total == 0 {
        return 0;
    }
    let current_start = page_for_row(&window, current.min(total - 1), total);
    if current_start == 0 {
        return 0;
    }
    let mut previous = 0usize;
    let mut cursor = 0usize;
    for _ in 0..total {
        let page = window(cursor);
        let start = page.start.min(total - 1);
        if start >= current_start {
            return previous;
        }
        previous = start;
        let len = page.len.max(1);
        let end = start.saturating_add(len).min(total);
        if end <= start || end >= total {
            return previous;
        }
        cursor = end;
    }
    previous
}

/// Height reserved for the footer readout when rows exist (`small_lh + 4`).
pub fn footer_band_height(small_line_height: i32) -> i32 {
    small_line_height.max(1) + FOOTER_GAP
}

/// Bottom edge available to list content: screen height minus bottom margin
/// and (when shown) the reserved footer band.
pub fn viewport_bottom(screen_h: i32, small_line_height: i32, footer_shown: bool) -> i32 {
    let bottom = screen_h.max(0) - BOTTOM_MARGIN;
    if footer_shown {
        (bottom - footer_band_height(small_line_height)).max(0)
    } else {
        bottom.max(0)
    }
}

/// Right-aligned footer text rect: small line at the bottom margin, 4 px
/// inside the content right margin.
pub fn footer_rect(
    screen_w: i32,
    screen_h: i32,
    origin: Point,
    text_width: i32,
    small_line_height: i32,
) -> RectI {
    let line_h = small_line_height.max(1);
    let screen_w = screen_w.max(0);
    let content_right = origin.x + screen_w - MARGIN;
    let avail = (screen_w - 2 * MARGIN - FOOTER_RIGHT_INSET).max(0);
    let w = text_width.clamp(0, avail);
    RectI::new(
        content_right - FOOTER_RIGHT_INSET - w,
        origin.y + screen_h.max(0) - BOTTOM_MARGIN - line_h,
        w,
        line_h,
    )
}

/// Right-aligned skeleton placeholder bar (80×8) aligned to the footer rect.
pub fn footer_placeholder_rect(
    screen_w: i32,
    screen_h: i32,
    origin: Point,
    small_line_height: i32,
) -> RectI {
    let footer = footer_rect(
        screen_w,
        screen_h,
        origin,
        FOOTER_PLACEHOLDER_W,
        small_line_height,
    );
    let h = FOOTER_PLACEHOLDER_H.min(footer.h).max(0);
    RectI::new(footer.x, footer.y + (footer.h - h).max(0) / 2, footer.w, h)
}

/// Draws a prebuilt footer readout (`footer_rect` area) in small regular ink.
pub fn draw_footer_position(footer: RectI, text: &str) {
    if footer.empty() || text.is_empty() {
        return;
    }
    draw_text(
        footer.x,
        footer.y,
        text,
        Font::ui_small(),
        footer.w,
        Ink::Black,
    );
}

/// Draws the aligned skeleton footer placeholder bar.
pub fn draw_footer_placeholder(area: RectI) {
    if area.empty() {
        return;
    }
    Renderer::fill_shape(rect(area), Shape::Rounded(area.h / 2), Ink::Black);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readout_is_shown_total_and_always_plural() {
        assert_eq!(position_text(0, 4, 5, "plugins"), "4/5 plugins");
        assert_eq!(position_text(4, 1, 5, "plugins"), "5/5 plugins");
        assert_eq!(position_text(0, 5, 8, "plugins"), "5/8 plugins");
        assert_eq!(position_text(5, 3, 8, "plugins"), "8/8 plugins");
        assert_eq!(position_text(0, 4, 6, "plugins"), "4/6 plugins");
        assert_eq!(position_text(0, 4, 8, "plugins"), "4/8 plugins");
        assert_eq!(position_text(0, 1, 1, "plugins"), "1/1 plugins");
        assert_eq!(position_text(0, 4, 4, "books"), "4/4 books");
        assert_eq!(position_text(4, 2, 6, "books"), "6/6 books");
        assert_eq!(position_text(0, 0, 0, "plugins"), "");
        assert_eq!(position_text(0, 99, 5, "plugins"), "5/5 plugins");

        let pager = Pager::new(5, 0, 4);
        assert_eq!(pager.shown(), 4);
        assert!(pager.is_first());
        assert!(!pager.is_last());
        assert_eq!(pager.position_text("plugins"), "4/5 plugins");
        let last = Pager::new(5, 4, 1);
        assert!(!last.is_first());
        assert!(last.is_last());
        assert_eq!(last.position_text("plugins"), "5/5 plugins");
        let empty = Pager::new(0, 9, 9);
        assert_eq!(empty.shown(), 0);
        assert_eq!(empty.position_text("plugins"), "");
        assert!(empty.is_first() && empty.is_last());
        assert_eq!(Pager::new(5, 99, 3).page_start, 4);
        assert_eq!(Pager::new(5, 4, 99).page_len, 1);
    }

    #[test]
    fn fixed_capacity_fits_only_complete_rows() {
        assert_eq!(fixed_page_capacity(770, 96, 6), 7);
        // 3 rows need 3*30+2*6 = 102 > 100.
        assert_eq!(fixed_page_capacity(100, 30, 6), 2);
        assert_eq!(fixed_page_capacity(30, 30, 6), 1);
        assert_eq!(fixed_page_capacity(0, 30, 6), 1);
        assert_eq!(fixed_page_capacity(100, 0, 6), 1);
        assert_eq!(fixed_page_capacity(100, 30, -4), 3);
    }

    #[test]
    fn canonical_page_movement_clamps_and_crosses() {
        // Variable pages: rows 0-3, 4-7, 8-10.
        let window = |start: usize| match start {
            0 => PageWindow { start: 0, len: 4 },
            4 => PageWindow { start: 4, len: 4 },
            8 => PageWindow { start: 8, len: 3 },
            _ => PageWindow {
                start: start.min(10),
                len: 1,
            },
        };
        assert_eq!(page_forward(window, 0, 11), 4);
        assert_eq!(page_forward(window, 4, 11), 8);
        assert_eq!(page_forward(window, 8, 11), 8);
        assert_eq!(page_forward(window, 99, 11), 8);
        assert_eq!(page_back(window, 8, 11), 4);
        assert_eq!(page_back(window, 4, 11), 0);
        assert_eq!(page_back(window, 0, 11), 0);
        assert_eq!(page_back(window, 99, 11), 4);
        assert_eq!(page_for_row(window, 0, 11), 0);
        assert_eq!(page_for_row(window, 3, 11), 0);
        assert_eq!(page_for_row(window, 4, 11), 4);
        assert_eq!(page_for_row(window, 7, 11), 4);
        assert_eq!(page_for_row(window, 8, 11), 8);
        assert_eq!(page_for_row(window, 10, 11), 8);
        assert_eq!(page_for_row(window, 99, 11), 8);
        assert_eq!(page_for_row(window, 0, 0), 0);
        assert_eq!(page_forward(window, 0, 0), 0);
        assert_eq!(page_back(window, 0, 0), 0);
    }

    #[test]
    fn degenerate_windows_do_not_loop_forever() {
        let empty_window = |start: usize| PageWindow { start, len: 0 };
        assert_eq!(page_for_row(empty_window, 2, 5), 2);
        assert_eq!(page_forward(empty_window, 0, 5), 1);
        assert_eq!(page_forward(empty_window, 4, 5), 4);
        assert_eq!(page_back(empty_window, 4, 5), 3);
        let fixed = |start: usize| PageWindow {
            start,
            len: 4.min(5usize.saturating_sub(start)),
        };
        assert_eq!(page_for_row(fixed, 4, 5), 4);
        assert_eq!(page_back(fixed, 4, 5), 0);
    }

    #[test]
    fn footer_band_rect_and_placeholder_match_apps_geometry() {
        assert_eq!(FOOTER_GAP, 4);
        assert_eq!(BOTTOM_MARGIN, 8);
        assert_eq!(footer_band_height(18), 22);
        assert_eq!(viewport_bottom(800, 18, true), 770);
        assert_eq!(viewport_bottom(800, 18, false), 792);
        assert_eq!(viewport_bottom(10, 18, true), 0);
        let origin = Point::ORIGIN;
        let rect = footer_rect(480, 800, origin, 54, 18);
        assert_eq!(rect, RectI::new(402, 774, 54, 18));
        assert_eq!(rect.right(), 456);
        assert_eq!(
            footer_rect(480, 800, origin, 999, 18),
            RectI::new(20, 774, 436, 18)
        );
        let placeholder = footer_placeholder_rect(480, 800, origin, 18);
        assert_eq!(placeholder, RectI::new(376, 779, 80, 8));
        let shifted = footer_rect(480, 800, Point::new(100, 5), 54, 18);
        assert_eq!(shifted, RectI::new(502, 779, 54, 18));
        let shifted_placeholder = footer_placeholder_rect(480, 800, Point::new(100, 5), 18);
        assert_eq!(shifted_placeholder, RectI::new(476, 784, 80, 8));
    }

    #[cfg(feature = "inspect")]
    #[test]
    fn draws_footer_readout_and_placeholder() {
        use xpui::testing;

        testing::install();
        testing::reset();
        let footer = RectI::new(402, 774, 120, 18);
        draw_footer_position(footer, "4/5 plugins");
        let drawn = testing::drawn_text();
        assert!(
            drawn
                .iter()
                .any(|(x, y, text, _, _)| { *x == 402 && *y == 774 && text == "4/5 plugins" })
        );
        testing::reset();
        let placeholder = footer_placeholder_rect(480, 800, Point::ORIGIN, 18);
        draw_footer_placeholder(placeholder);
        let ops = testing::ops_log();
        assert!(ops.iter().any(|op| matches!(
            op,
            testing::DrawOp::Shape { rect, .. }
                if rect.origin.x == 376
                    && rect.origin.y == 779
                    && rect.size.width == 80
                    && rect.size.height == 8
        )));
    }
}
