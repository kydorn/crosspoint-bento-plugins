//! Opinionated list patterns: shared spacing rhythm, quiet hairline section
//! captions, the standard 96 px icon row and reusable row/focus primitives.
//! Pure draw/geometry helpers; row data and interaction wiring stay in plugins.

use xpui::{Font, Ink, Point, Rect, Renderer, Shape};

use crate::geometry::{RectI, rect, rect_i};
use crate::glyph::{
    CHECKMARK_H, CHECKMARK_W, chevron_right, draw_checkmark, draw_text, outline_rounded,
};
use crate::text::{ELLIPSIS, TwoLines};

/// Standard row height for a 56 px-icon list row.
pub const ROW_H: i32 = 96;
/// Standard row corner radius.
pub const ROW_RADIUS: i32 = 20;
/// Standard row outline thickness.
pub const ROW_BORDER: i32 = 2;
/// Vertical gap between consecutive rows/sections.
pub const ROW_GAP: i32 = 6;
/// Row icon edge.
pub const ROW_ICON_PX: i32 = 56;
/// White focus-tile corner radius behind a focused row's black icon.
pub const ROW_ICON_TILE_RADIUS: i32 = 8;
/// Icon box left inset inside the row.
pub const ROW_ICON_X: i32 = 14;
/// Icon box top inset inside the row.
pub const ROW_ICON_Y: i32 = 20;
/// Text column left inset inside the row.
pub const ROW_TEXT_X: i32 = 82;
/// Title baseline offset from the row top.
pub const ROW_TITLE_Y: i32 = 12;
/// Subtitle baseline offset from the row top.
pub const ROW_SUBTITLE_Y: i32 = 50;
/// Right space reserved for the chevron/inset when a row has one.
pub const ROW_CHEVRON_RESERVE: i32 = 50;
/// Right inset when a row has no chevron.
pub const ROW_PLAIN_RESERVE: i32 = 18;
/// Chevron left offset from the row right edge.
pub const ROW_CHEVRON_OFFSET: i32 = 34;
/// Chevron top offset from the row top.
pub const ROW_CHEVRON_Y: i32 = 35;
/// Chevron glyph width.
pub const ROW_CHEVRON_W: i32 = 16;
/// Chevron glyph height.
pub const ROW_CHEVRON_H: i32 = 26;
/// Checkmark-to-subtitle text gap.
pub const CHECK_TEXT_GAP: i32 = 17;

/// Spacing vocabulary for a list with hairline section captions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListRhythm {
    /// Gap from the list top/previous block to the first caption.
    pub block_caption_gap: i32,
    /// Caption band height used by page/section geometry.
    pub caption_h: i32,
    /// Gap between a caption band and its first row.
    pub caption_row_gap: i32,
    /// Gap between consecutive rows in the same section.
    pub row_gap: i32,
    /// Extra gap added after the trailing row gap before a new section caption.
    pub row_section_gap: i32,
}

/// Reader-approved Bento Apps rhythm: 22/16/14/6/22 (28 effective
/// card-bottom to next caption).
pub const BENTO_RHYTHM: ListRhythm = ListRhythm {
    block_caption_gap: 22,
    caption_h: 16,
    caption_row_gap: 14,
    row_gap: 6,
    row_section_gap: 22,
};

impl Default for ListRhythm {
    fn default() -> Self {
        BENTO_RHYTHM
    }
}

impl ListRhythm {
    /// Y coordinate of the first caption for a list starting at `list_top`.
    pub const fn first_caption_y(&self, list_top: i32) -> i32 {
        list_top + self.block_caption_gap
    }

    /// Y coordinate of the first row below a caption starting at `caption_y`.
    pub const fn first_row_y(&self, caption_y: i32) -> i32 {
        caption_y + self.caption_h + self.caption_row_gap
    }

    /// Effective distance from a row's bottom edge to the next section's
    /// caption (trailing row gap + section gap).
    pub const fn section_gap_after_row(&self) -> i32 {
        self.row_gap + self.row_section_gap
    }

    /// Y coordinate of the next section caption after a row ending at
    /// `row_bottom`.
    pub const fn next_section_caption_y(&self, row_bottom: i32) -> i32 {
        row_bottom + self.section_gap_after_row()
    }
}

/// Space reserved for the hairline rule to the right of a caption label.
pub const SECTION_RULE_GAP: i32 = 10;
/// Minimum rule width before the label is treated as filling the line.
pub const SECTION_RULE_MIN: i32 = 12;
/// Vertical padding used by wrapped Library-style headings.
pub const SECTION_VPAD: i32 = 5;

/// Maximum label width for a caption inside `area_w` (leaves rule gap + min
/// rule to the right).
pub fn section_caption_label_width(area_w: i32) -> i32 {
    (area_w - SECTION_RULE_GAP - SECTION_RULE_MIN).max(0)
}

/// Full heading band height for `lines` wrapped label lines.
pub fn section_caption_height(lines: u8, small_line_height: i32) -> i32 {
    small_line_height.max(1) * i32::from(lines.max(1)) + 2 * SECTION_VPAD
}

/// Quiet hairline caption: callers supply an uppercase label (e.g. `UPDATES`,
/// `ABOUT`, `RECENTLY ADDED`) and wrap it with `section_caption_label_width`.
/// Draws a small-bold label (up to two lines, ellipsis beyond) plus a 1 px
/// solid rule aligned to the last line's center; emits a `heading` report.
pub struct SectionCaption<'a> {
    pub label: &'a str,
}

impl SectionCaption<'_> {
    pub fn draw(&self, area: RectI, wrap: TwoLines) {
        if area.empty() || self.label.is_empty() {
            return;
        }
        let font = Font::ui_small().bold();
        let line_h = font.line_height().max(1);
        let lines = i32::from(wrap.lines.max(1));
        let text_y = area.y + (area.h - line_h * lines).max(0) / 2;
        let max_w = section_caption_label_width(area.w);
        let last_w = draw_caption_lines(
            Point::new(area.x, text_y),
            max_w,
            font,
            line_h,
            self.label,
            wrap,
            Ink::Black,
        );
        let last_y = text_y + (lines - 1) * line_h;
        let rule_x = (area.x + last_w + SECTION_RULE_GAP).min(area.right());
        if rule_x < area.right() {
            Renderer::fill_shape(
                Rect::new(rule_x, last_y + line_h / 2, area.right() - rule_x, 1),
                Shape::Rect,
                Ink::Black,
            );
        }
        xpui::describe!("heading", rect(area), self.label);
    }
}

fn draw_caption_lines(
    origin: Point,
    max_w: i32,
    font: Font,
    line_h: i32,
    text: &str,
    wrap: TwoLines,
    ink: Ink,
) -> i32 {
    if max_w <= 0 || text.is_empty() {
        return 0;
    }
    if wrap.lines == 0 {
        draw_text(origin.x, origin.y, text, font, max_w, ink);
        return font.text_width(text).min(max_w);
    }
    let first = wrap.first(text);
    let mut last_w = 0;
    if !first.is_empty() {
        draw_text(origin.x, origin.y, first, font, max_w, ink);
        last_w = font.text_width(first).min(max_w);
    }
    if wrap.lines >= 2 {
        let y2 = origin.y + line_h;
        let second = wrap.second(text);
        let second_w = font.text_width(second);
        if wrap.truncated {
            let ell_w = font.text_width(ELLIPSIS);
            if !second.is_empty() && second_w <= max_w {
                draw_text(origin.x, y2, second, font, max_w, ink);
            }
            let ell_x = origin.x + second_w.min(max_w);
            let room = (origin.x + max_w - ell_x).max(0);
            if room > 0 && ell_w <= room {
                draw_text(ell_x, y2, ELLIPSIS, font, room, ink);
                last_w = (ell_x - origin.x + ell_w).min(max_w);
            } else {
                last_w = (ell_x - origin.x).min(max_w);
            }
        } else if !second.is_empty() {
            draw_text(origin.x, y2, second, font, max_w, ink);
            last_w = second_w.min(max_w);
        }
    }
    last_w
}

/// Optional state check/description for a plugin-details-style row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowDescribe<'a> {
    /// State key, e.g. `update`, `up_to_date`, `available`.
    pub state: &'a str,
    /// Installed version, or empty when not installed.
    pub installed: &'a str,
    /// Latest version, or empty when unknown.
    pub latest: &'a str,
    /// Navigation hint, e.g. `Some("Plugin details")`.
    pub opens: Option<&'a str>,
}

/// Standard 96 px icon-row content. The component owns the row card, focus
/// tile, checkmark/chevron and inspect fields; plugins own the icon pixels
/// (passed via `draw_icon`) and state/data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListRow<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    /// Up-to-date checkmark before the subtitle.
    pub check: bool,
    /// Draw the right chevron and reserve its space.
    pub chevron: bool,
    /// Inspect icon state: `image` or `glyph`.
    pub icon_state: &'a str,
    pub describe: RowDescribe<'a>,
}

impl<'a> ListRow<'a> {
    pub fn new(title: &'a str, subtitle: &'a str) -> Self {
        ListRow {
            title,
            subtitle,
            check: false,
            chevron: true,
            icon_state: "glyph",
            describe: RowDescribe::default(),
        }
    }
}

/// Standard icon box for a 96 px row.
pub fn row_icon_box(area: RectI) -> RectI {
    rect_i(
        area.x + ROW_ICON_X,
        area.y + ROW_ICON_Y,
        ROW_ICON_PX,
        ROW_ICON_PX,
    )
}

/// Standard chevron glyph rect for a 96 px row.
pub fn row_chevron_rect(area: RectI) -> RectI {
    rect_i(
        area.right() - ROW_CHEVRON_OFFSET,
        area.y + ROW_CHEVRON_Y,
        ROW_CHEVRON_W,
        ROW_CHEVRON_H,
    )
}

/// Text column for a 96 px row, optionally reserving chevron space.
pub fn row_text_box(area: RectI, chevron: bool) -> RectI {
    let reserve = if chevron {
        ROW_CHEVRON_RESERVE
    } else {
        ROW_PLAIN_RESERVE
    };
    let x = area.x + ROW_TEXT_X;
    let w = (area.right() - reserve - x).max(0);
    RectI::new(x, area.y, w, area.h)
}

/// Draws the row card: solid black rounded card when focused, 2 px outlined
/// paper card at rest. Returns the ink to use for row content. Only focusable
/// rows use the solid-black state; non-interactive status/info cards are paper
/// cards with a 2 px rounded outline and black icon/text.
pub fn fill_row_card(area: RectI, focused: bool, radius: i32) -> Ink {
    if !area.empty() {
        if focused {
            Renderer::fill_shape(rect(area), Shape::Rounded(radius), Ink::Black);
        } else {
            outline_rounded(area, radius, ROW_BORDER, Ink::Black, Ink::White);
        }
    }
    if focused { Ink::White } else { Ink::Black }
}

/// Fills the white rounded focus tile behind a focused row's black icon.
/// Resting rows leave the icon on paper. Never draw an inverted/white bitmap.
pub fn fill_icon_focus_tile(icon_box: RectI, focused: bool, radius: i32) {
    if focused && !icon_box.empty() {
        Renderer::fill_shape(rect(icon_box), Shape::Rounded(radius), Ink::White);
    }
}

/// Draws a standard 96 px row and emits its `selected` (when focused), `icon`
/// and `row` inspect reports. `draw_icon` draws the already-tiled black bitmap
/// or fallback glyph inside the icon box; it should not report `icon` itself.
pub fn draw_list_row(area: RectI, row: &ListRow<'_>, focused: bool, draw_icon: impl FnOnce(RectI)) {
    if area.empty() {
        return;
    }
    let ink = fill_row_card(area, focused, ROW_RADIUS);
    if focused {
        xpui::describe!("selected", rect(area), "");
    }
    let icon_box = row_icon_box(area);
    fill_icon_focus_tile(icon_box, focused, ROW_ICON_TILE_RADIUS);
    xpui::describe!(
        "icon",
        rect(icon_box),
        row.title,
        "state" => row.icon_state
    );
    draw_icon(icon_box);

    let text_box = row_text_box(area, row.chevron);
    let body_bold = Font::ui().bold();
    let small = Font::ui_small();
    draw_text(
        text_box.x,
        area.y + ROW_TITLE_Y,
        row.title,
        body_bold,
        text_box.w,
        ink,
    );
    let sub_y = area.y + ROW_SUBTITLE_Y;
    let sub_x = if row.check {
        let check = rect_i(
            text_box.x,
            sub_y + (small.line_height().max(1) - CHECKMARK_H).max(0) / 2,
            CHECKMARK_W,
            CHECKMARK_H,
        );
        draw_checkmark(check, ink);
        text_box.x + CHECK_TEXT_GAP
    } else {
        text_box.x
    };
    let sub_w = (text_box.right() - sub_x).max(0);
    draw_text(sub_x, sub_y, row.subtitle, small, sub_w, ink);
    if row.chevron {
        chevron_right(row_chevron_rect(area), ink);
    }
    xpui::describe!(
        "row",
        rect(area),
        row.title,
        "subtitle" => row.subtitle,
        "installed" => row.describe.installed,
        "latest" => row.describe.latest,
        "state" => row.describe.state,
        "opens" => row.describe.opens.unwrap_or(""),
        "selected" => if focused { "yes" } else { "no" }
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_rhythm_constants_and_geometry() {
        assert_eq!(ROW_H, 96);
        assert_eq!(ROW_RADIUS, 20);
        assert_eq!(ROW_BORDER, 2);
        assert_eq!(ROW_ICON_PX, 56);
        assert_eq!(ROW_ICON_TILE_RADIUS, 8);
        assert_eq!(BENTO_RHYTHM.block_caption_gap, 22);
        assert_eq!(BENTO_RHYTHM.caption_h, 16);
        assert_eq!(BENTO_RHYTHM.caption_row_gap, 14);
        assert_eq!(BENTO_RHYTHM.row_gap, 6);
        assert_eq!(BENTO_RHYTHM.row_section_gap, 22);
        assert_eq!(ListRhythm::default(), BENTO_RHYTHM);
        assert_eq!(BENTO_RHYTHM.section_gap_after_row(), 28);
        assert_eq!(BENTO_RHYTHM.first_caption_y(186), 208);
        assert_eq!(BENTO_RHYTHM.first_row_y(208), 238);
        assert_eq!(BENTO_RHYTHM.next_section_caption_y(538), 566);
        assert_eq!(section_caption_label_width(440), 418);
        assert_eq!(section_caption_height(1, 18), 28);
        assert_eq!(section_caption_height(2, 18), 46);
    }

    #[test]
    fn row_geometry_is_consistent() {
        let area = RectI::new(20, 238, 440, ROW_H);
        assert_eq!(row_icon_box(area), RectI::new(34, 258, 56, 56));
        assert_eq!(row_text_box(area, true), RectI::new(102, 238, 308, 96));
        assert_eq!(row_text_box(area, false), RectI::new(102, 238, 340, 96));
        assert_eq!(row_chevron_rect(area), RectI::new(426, 273, 16, 26));
        assert_eq!(fill_row_card(area, true, ROW_RADIUS), Ink::White);
        assert_eq!(fill_row_card(area, false, ROW_RADIUS), Ink::Black);
        assert_eq!(row_icon_box(area).bottom(), area.y + 76);
        assert_eq!(row_icon_box(area).right(), area.x + 70);
    }

    #[test]
    fn list_row_defaults_and_describe() {
        let row = ListRow::new("Bento Library", "Installed 0.5.10 -> 0.6.0");
        assert!(!row.check);
        assert!(row.chevron);
        assert_eq!(row.icon_state, "glyph");
        assert_eq!(row.describe, RowDescribe::default());
        let described = RowDescribe {
            state: "update",
            installed: "0.5.10",
            latest: "0.6.0",
            opens: Some("Plugin details"),
        };
        assert_eq!(described.opens, Some("Plugin details"));
    }

    #[cfg(feature = "inspect")]
    #[test]
    fn renders_caption_and_row_inspect() {
        use xpui::testing;

        testing::install();
        testing::reset();
        let area = RectI::new(20, 238, 440, ROW_H);
        let row = ListRow {
            title: "Bento Library",
            subtitle: "Installed 0.5.10 -> 0.6.0",
            check: true,
            chevron: true,
            icon_state: "image",
            describe: RowDescribe {
                state: "update",
                installed: "0.5.10",
                latest: "0.6.0",
                opens: Some("Plugin details"),
            },
        };
        draw_list_row(area, &row, true, |_| {});
        let reports = testing::descriptions();
        let selected = reports.iter().find(|r| r.kind == "selected").unwrap();
        assert_eq!(selected.rect, Rect::new(20, 238, 440, ROW_H));
        let icon = reports.iter().find(|r| r.kind == "icon").unwrap();
        assert_eq!(icon.label, "Bento Library");
        assert_eq!(icon.prop("state"), Some("image"));
        let row_report = reports.iter().find(|r| r.kind == "row").unwrap();
        assert_eq!(row_report.label, "Bento Library");
        assert_eq!(
            row_report.prop("subtitle"),
            Some("Installed 0.5.10 -> 0.6.0")
        );
        assert_eq!(row_report.prop("state"), Some("update"));
        assert_eq!(row_report.prop("installed"), Some("0.5.10"));
        assert_eq!(row_report.prop("latest"), Some("0.6.0"));
        assert_eq!(row_report.prop("opens"), Some("Plugin details"));
        assert_eq!(row_report.prop("selected"), Some("yes"));

        testing::reset();
        draw_list_row(area, &row, false, |_| {});
        let reports = testing::descriptions();
        assert!(!reports.iter().any(|r| r.kind == "selected"));
        let row_report = reports.iter().find(|r| r.kind == "row").unwrap();
        assert_eq!(row_report.prop("selected"), Some("no"));

        testing::reset();
        let label = "UPDATES";
        let max_w = section_caption_label_width(440);
        let wrap = crate::text::wrap_two_lines(label, max_w, |line| {
            Font::ui_small().bold().text_width(line)
        });
        SectionCaption { label }.draw(RectI::new(20, 208, 440, 16), wrap);
        let reports = testing::descriptions();
        let heading = reports.iter().find(|r| r.kind == "heading").unwrap();
        assert_eq!(heading.label, "UPDATES");
        assert_eq!(heading.rect, Rect::new(20, 208, 440, 16));
    }
}
