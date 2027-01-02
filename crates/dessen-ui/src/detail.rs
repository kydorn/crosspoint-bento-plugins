//! Plugin-details helpers: status-line geometry/drawing (12 px tick centered
//! on the status line and an explicit gap below the version line), bottom
//! action layout matrix (Open/Update/hint) and the static not-installed hint
//! card. Pure geometry/draw helpers; app launch stays in plugin device code.

use xpui::{Font, Ink, Point};

use crate::button::{ACTION_H, ACTION_RADIUS};
use crate::geometry::RectI;
use crate::glyph::{CHECKMARK_H, CHECKMARK_W, draw_checkmark, draw_text, outline_rounded};
use crate::header::MARGIN;

/// Gap between the version line and the status line.
pub const DETAIL_STATUS_GAP: i32 = 8;
/// Gap between the ascending 12 px tick and the status text.
pub const DETAIL_TICK_TEXT_GAP: i32 = 17;
/// Bottom action height.
pub const DETAIL_ACTION_H: i32 = ACTION_H;
/// Bottom action corner radius.
pub const DETAIL_ACTION_RADIUS: i32 = ACTION_RADIUS;
/// Gap between stacked Open and Update buttons.
pub const DETAIL_ACTION_GAP: i32 = 12;
/// Margin from the bottom edge to the action/hint block.
pub const DETAIL_BOTTOM_MARGIN: i32 = 20;
/// Not-installed static hint card height.
pub const DETAIL_HINT_H: i32 = 72;
/// Not-installed hint card radius.
pub const DETAIL_HINT_RADIUS: i32 = 20;
/// Horizontal padding inside the hint card.
pub const DETAIL_HINT_PAD_X: i32 = 18;
/// Hint title top offset inside the card.
pub const DETAIL_HINT_TITLE_Y: i32 = 8;
/// Hint body top offset inside the card.
pub const DETAIL_HINT_BODY_Y: i32 = 44;

/// Y coordinate of the status line below `versions_y` with an explicit 8 px
/// gap after the version line.
pub fn detail_status_y(versions_y: i32, small_line_height: i32) -> i32 {
    versions_y + small_line_height.max(1) + DETAIL_STATUS_GAP
}

/// 12×12 tick rect vertically centered in the status line box.
pub fn detail_status_tick_rect(text_x: i32, status_y: i32, status_line_height: i32) -> RectI {
    RectI::new(
        text_x,
        status_y + (status_line_height - CHECKMARK_H).max(0) / 2,
        CHECKMARK_W,
        CHECKMARK_H,
    )
}

/// Draws the details status line. `up_to_date` draws the centered 12 px tick
/// and shifts the text by 17 px; other statuses draw plain small-bold text.
pub fn draw_detail_status(text_x: i32, status_y: i32, text: &str, up_to_date: bool, max_w: i32) {
    let font = Font::ui_small().bold();
    let line_h = font.line_height().max(1);
    if up_to_date {
        draw_checkmark(
            detail_status_tick_rect(text_x, status_y, line_h),
            Ink::Black,
        );
        draw_text(
            text_x + DETAIL_TICK_TEXT_GAP,
            status_y,
            text,
            font,
            (max_w - DETAIL_TICK_TEXT_GAP).max(0),
            Ink::Black,
        );
    } else {
        draw_text(text_x, status_y, text, font, max_w, Ink::Black);
    }
}

/// Bottom actions/hint layout for Plugin details.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DetailActionLayout {
    /// Stacked outlined Open (or the single full-width primary Open).
    pub open: Option<RectI>,
    /// Solid primary Update.
    pub update: Option<RectI>,
    /// Static not-installed hint card.
    pub hint: Option<RectI>,
    /// True when `open` is the single full-width primary action.
    pub open_primary: bool,
}

/// Computes the action matrix at the bottom of Plugin details:
/// - update available non-self (`can_open && can_update`): Open outlined above
///   Update primary (12 px gap);
/// - up-to-date non-self (`can_open && !can_update`): one primary Open;
/// - self update (`!can_open && can_update`): one primary Update;
/// - self up-to-date: no action;
/// - not installed (`is_available`): static 72 px hint card, never actions.
pub fn detail_action_layout(
    screen_w: i32,
    screen_h: i32,
    origin: Point,
    can_open: bool,
    can_update: bool,
    is_available: bool,
) -> DetailActionLayout {
    let x = origin.x + MARGIN;
    let w = (screen_w - 2 * MARGIN).max(0);
    let screen_h = screen_h.max(0);
    let bottom_y = origin.y + screen_h - DETAIL_BOTTOM_MARGIN - DETAIL_ACTION_H;
    let mut open = None;
    let mut update = None;
    let mut open_primary = false;
    let hint = if is_available {
        Some(RectI::new(
            x,
            origin.y + screen_h - DETAIL_BOTTOM_MARGIN - DETAIL_HINT_H,
            w,
            DETAIL_HINT_H,
        ))
    } else {
        if can_open && can_update {
            update = Some(RectI::new(x, bottom_y, w, DETAIL_ACTION_H));
            open = Some(RectI::new(
                x,
                bottom_y - DETAIL_ACTION_GAP - DETAIL_ACTION_H,
                w,
                DETAIL_ACTION_H,
            ));
        } else if can_open {
            open = Some(RectI::new(x, bottom_y, w, DETAIL_ACTION_H));
            open_primary = true;
        } else if can_update {
            update = Some(RectI::new(x, bottom_y, w, DETAIL_ACTION_H));
        }
        None
    };
    DetailActionLayout {
        open,
        update,
        hint,
        open_primary,
    }
}

/// Draws the static outlined not-installed hint card.
pub fn draw_detail_hint(card: RectI, title: &str, body: &str) {
    if card.empty() {
        return;
    }
    outline_rounded(card, DETAIL_HINT_RADIUS, 2, Ink::Black, Ink::White);
    let body_bold = Font::ui().bold();
    let small = Font::ui_small();
    let inner_w = (card.w - 2 * DETAIL_HINT_PAD_X).max(0);
    draw_text(
        card.x + DETAIL_HINT_PAD_X,
        card.y + DETAIL_HINT_TITLE_Y,
        title,
        body_bold,
        inner_w,
        Ink::Black,
    );
    draw_text(
        card.x + DETAIL_HINT_PAD_X,
        card.y + DETAIL_HINT_BODY_Y,
        body,
        small,
        inner_w,
        Ink::Black,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_gap_and_tick_centering() {
        assert_eq!(DETAIL_STATUS_GAP, 8);
        assert_eq!(detail_status_y(138, 18), 164);
        let tick = detail_status_tick_rect(108, 164, 18);
        assert_eq!(tick, RectI::new(108, 167, 12, 12));
        let tick = detail_status_tick_rect(108, 164, 16);
        assert_eq!(tick, RectI::new(108, 166, 12, 12));
    }

    #[test]
    fn action_layout_matrix() {
        let origin = Point::ORIGIN;
        let update = detail_action_layout(480, 800, origin, true, true, false);
        assert_eq!(update.open, Some(RectI::new(20, 656, 440, 56)));
        assert_eq!(update.update, Some(RectI::new(20, 724, 440, 56)));
        assert_eq!(update.hint, None);
        assert!(!update.open_primary);

        let current = detail_action_layout(480, 800, origin, true, false, false);
        assert_eq!(current.open, Some(RectI::new(20, 724, 440, 56)));
        assert_eq!(current.update, None);
        assert!(current.open_primary);

        let self_update = detail_action_layout(480, 800, origin, false, true, false);
        assert_eq!(self_update.open, None);
        assert_eq!(self_update.update, Some(RectI::new(20, 724, 440, 56)));
        assert!(!self_update.open_primary);

        let self_current = detail_action_layout(480, 800, origin, false, false, false);
        assert_eq!(self_current, DetailActionLayout::default());

        let available = detail_action_layout(480, 800, origin, true, true, true);
        assert_eq!(available.open, None);
        assert_eq!(available.update, None);
        assert_eq!(available.hint, Some(RectI::new(20, 708, 440, 72)));
        assert!(!available.open_primary);

        let shifted = detail_action_layout(466, 788, Point::new(9, 4), true, true, false);
        assert_eq!(shifted.open, Some(RectI::new(29, 648, 426, 56)));
        assert_eq!(shifted.update, Some(RectI::new(29, 716, 426, 56)));
    }

    #[cfg(feature = "inspect")]
    #[test]
    fn draws_status_and_hint_text() {
        use xpui::testing;

        testing::install();
        testing::reset();
        draw_detail_status(108, 164, "Up to date", true, 300);
        let drawn = testing::drawn_text();
        assert!(
            drawn
                .iter()
                .any(|(x, y, text, _, _)| { *x == 125 && *y == 164 && text == "Up to date" })
        );
        testing::reset();
        draw_detail_status(108, 164, "Update available", false, 300);
        let drawn = testing::drawn_text();
        assert!(
            drawn
                .iter()
                .any(|(x, y, text, _, _)| { *x == 108 && *y == 164 && text == "Update available" })
        );
        testing::reset();
        draw_detail_hint(
            RectI::new(20, 708, 440, 72),
            "Not installed",
            "Use Home > Plugins > Plugin Hub.",
        );
        let drawn = testing::drawn_text();
        assert!(
            drawn
                .iter()
                .any(|(x, y, text, _, _)| { *x == 38 && *y == 716 && text == "Not installed" })
        );
        assert!(drawn.iter().any(|(x, y, text, _, _)| {
            *x == 38 && *y == 752 && text == "Use Home > Plugins > Plugin Hub."
        }));
    }
}
