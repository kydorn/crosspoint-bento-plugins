//! Pure layout arithmetic for Reading Stats, kept host-testable: shared
//! status+back/title/rule header, top-level Overview / Reading days segmented
//! tabs, eyebrow/date note, Overview tiles + boxes + totals + flexible bars
//! filling to the 8 px bottom margin, and the Reading days card (range pills,
//! title/arrows, count, calendar grid or 12-month Year buckets, legend) fitted
//! for golden 480x800 and device 466x788 metrics with/without the date note.

use dessen_ui::geometry::{RectI, rect_i};
use dessen_ui::header::{HeaderGeometry, header_layout};
use dessen_ui::tabs::{TabsGeometry, tabs_geometry};

pub const MARGIN: i32 = 20;
pub const CONTENT_BOTTOM_PAD: i32 = 8;
pub const CARD_RADIUS: i32 = 16;
pub const CARD_BORDER: i32 = 2;
pub const BOXES_PAD: i32 = 8;
pub const BARS_PAD: i32 = 8;
pub const BAR_TRACK_MIN_H: i32 = 36;
pub const GAP: i32 = 8;
pub const TABS_H: i32 = 56;
pub const TABS_GAP: i32 = 4;

pub const PAGE_OVERVIEW: u8 = 0;
pub const PAGE_READING_DAYS: u8 = 1;
pub const TAB_LABELS: [&str; 2] = ["Overview", "Reading days"];

pub const DAYS_PAD_X: i32 = 8;
pub const DAYS_PAD_Y: i32 = 4;
pub const DAYS_RANGE_H: i32 = 56;
pub const DAYS_TITLE_H: i32 = 56;
pub const DAYS_ARROW_W: i32 = 56;
pub const DAYS_TITLE_SIDE: i32 = DAYS_ARROW_W + 4;
pub const DAYS_CELL_GAP_MONTH: i32 = 5;
pub const DAYS_CELL_GAP_13: i32 = 14;
pub const DAYS_ROW_GAP_13: i32 = 2;
pub const DAYS_ROW_LABEL_W: i32 = 88;
pub const DAYS_ROW_LABEL_GAP: i32 = 6;
pub const YEAR_COLS: usize = 4;
pub const YEAR_ROWS: usize = 3;
pub const YEAR_GAP_X: i32 = 10;
pub const YEAR_GAP_Y: i32 = 10;
pub const LEGEND_SWATCH: i32 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics {
    pub screen_w: i32,
    pub screen_h: i32,
    pub body_lh: i32,
    pub small_lh: i32,
    pub inset_top: i32,
}

impl Metrics {
    pub fn new(screen_w: i32, screen_h: i32, body_lh: i32, small_lh: i32) -> Metrics {
        Metrics {
            screen_w: screen_w.max(0),
            screen_h: screen_h.max(0),
            body_lh: body_lh.max(1),
            small_lh: small_lh.max(1),
            inset_top: 0,
        }
    }

    pub fn with_inset_top(mut self, inset_top: i32) -> Metrics {
        self.inset_top = inset_top.max(0);
        self
    }
}

fn empty_tabs<const N: usize>() -> TabsGeometry<N> {
    TabsGeometry {
        outer: RectI::default(),
        segments: [RectI::default(); N],
        hits: [RectI::default(); N],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatsLayout {
    pub full: RectI,
    pub header: HeaderGeometry,
    pub content: RectI,
    pub content_bottom: i32,
    pub tabs_row: RectI,
    pub tabs: TabsGeometry<2>,
    pub eyebrow: RectI,
    pub note: Option<RectI>,
    pub body_top: i32,
    pub empty_card: RectI,
    // Overview page (ready):
    pub top: RectI,
    pub boxes: RectI,
    pub totals: RectI,
    pub bars: RectI,
    pub gap: i32,
    pub top_h: i32,
    pub boxes_h: i32,
    pub totals_h: i32,
    pub bars_h: i32,
    pub bars_track_h: i32,
    // Reading days page (ready):
    pub days_card: RectI,
    pub fits: bool,
}

fn shift_rect(r: RectI, ox: i32, oy: i32) -> RectI {
    RectI::new(r.x + ox, r.y + oy, r.w, r.h)
}

fn shift_header(mut g: HeaderGeometry, ox: i32, oy: i32) -> HeaderGeometry {
    g.status = shift_rect(g.status, ox, oy);
    g.header = shift_rect(g.header, ox, oy);
    g.arrow = shift_rect(g.arrow, ox, oy);
    g.back_target = shift_rect(g.back_target, ox, oy);
    g.title = shift_rect(g.title, ox, oy);
    g.trailing = shift_rect(g.trailing, ox, oy);
    g.rule = shift_rect(g.rule, ox, oy);
    g.content_top += oy;
    g
}

#[allow(clippy::too_many_arguments)]
pub fn stats_layout(
    ox: i32,
    oy: i32,
    metrics: Metrics,
    title_w: i32,
    page: u8,
    ready: bool,
    clock_valid: bool,
) -> StatsLayout {
    let screen_w = metrics.screen_w.max(0);
    let screen_h = metrics.screen_h.max(0);
    let body = metrics.body_lh.max(1);
    let small = metrics.small_lh.max(1);
    let margin = MARGIN.min(screen_w / 2);
    let content_x = ox + margin;
    let content_w = (screen_w - 2 * margin).max(0);
    let header = shift_header(
        header_layout(screen_w, metrics.inset_top, title_w, body),
        ox,
        oy,
    );
    let content_top = header.content_top;
    let content_bottom = (oy + screen_h - CONTENT_BOTTOM_PAD).max(content_top);
    let content = rect_i(
        content_x,
        content_top,
        content_w,
        (content_bottom - content_top).max(0),
    );
    let mut y = content.y;
    let mut tabs_row = RectI::default();
    let mut tabs = empty_tabs::<2>();
    if ready {
        tabs_row = rect_i(content.x, y, content.w, TABS_H);
        tabs = tabs_geometry::<2>(tabs_row);
        y += TABS_H + TABS_GAP;
    }
    let eyebrow = rect_i(content.x, y, content.w, small);
    y += small + 4;
    let note = if clock_valid {
        None
    } else {
        let r = rect_i(content.x, y, content.w, small);
        y += small + 4;
        Some(r)
    };
    let body_top = y;
    let empty_card = rect_i(
        content.x,
        body_top,
        content.w,
        (content_bottom - body_top).max(60),
    );
    let mut top = RectI::default();
    let mut boxes = RectI::default();
    let mut totals = RectI::default();
    let mut bars = RectI::default();
    let mut days_card = RectI::default();
    let mut gap = GAP;
    let mut top_h = 0;
    let mut boxes_h = 0;
    let mut totals_h = 0;
    let mut bars_h = 0;
    let mut bars_track_h = 0;
    let mut fits = true;
    if ready {
        if page == PAGE_READING_DAYS {
            days_card = rect_i(content.x, body_top, content.w, content_bottom - body_top);
            fits = days_card.h > 0 && days_card.w > 0;
        } else {
            top_h = (20 + small + 4 + body + 4 + 2 * small).max(112);
            boxes_h = (BOXES_PAD + small + body + small + 6).max(88);
            totals_h = boxes_h;
            let bars_min_h = 2 * BARS_PAD + small + 4 + small + 2 + BAR_TRACK_MIN_H + 2 + small;
            let available = (content_bottom - y).max(0);
            if top_h + boxes_h + totals_h + bars_min_h + 3 * gap > available {
                gap = 4;
            }
            let fixed = top_h + boxes_h + totals_h + 3 * gap;
            bars_h = (available - fixed).max(bars_min_h);
            bars_track_h =
                (bars_h - (2 * BARS_PAD + small + 4 + small + 2 + 2 + small)).max(BAR_TRACK_MIN_H);
            top = rect_i(content.x, y, content.w, top_h);
            y += top_h + gap;
            boxes = rect_i(content.x, y, content.w, boxes_h);
            y += boxes_h + gap;
            totals = rect_i(content.x, y, content.w, totals_h);
            y += totals_h + gap;
            bars = rect_i(content.x, y, content.w, bars_h);
            fits = bars.bottom() <= content_bottom && bars_track_h >= BAR_TRACK_MIN_H;
        }
    }
    StatsLayout {
        full: rect_i(ox, oy, screen_w, screen_h),
        header,
        content,
        content_bottom,
        tabs_row,
        tabs,
        eyebrow,
        note,
        body_top,
        empty_card,
        top,
        boxes,
        totals,
        bars,
        gap,
        top_h,
        boxes_h,
        totals_h,
        bars_h,
        bars_track_h,
        days_card,
        fits,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DaysLayout {
    pub card: RectI,
    pub range_row: RectI,
    pub range_tabs: TabsGeometry<3>,
    pub title_row: RectI,
    pub title_area: RectI,
    pub prev: Option<RectI>,
    pub next: Option<RectI>,
    pub count_area: RectI,
    pub weekday_area: RectI,
    pub grid: RectI,
    pub cell: i32,
    pub gap_x: i32,
    pub gap_y: i32,
    pub rows: usize,
    pub row_labels: bool,
    pub row_label_x: i32,
    pub row_label_w: i32,
    pub legend_area: RectI,
    pub fits: bool,
}

/// Lays out the Reading days card: range pill row, title/prev/next row,
/// reading-day count line, weekday header, large calendar grid (with optional
/// week-start date labels for 13-week grids) and footer legend. Grid cells are
/// square: width-limited for Month (~54-56 px), height-limited for 13 rows
/// (~26-30 px with/without the date note on golden/device metrics).
pub fn days_layout(
    card: RectI,
    small_lh: i32,
    rows: usize,
    prev: bool,
    next: bool,
    row_labels: bool,
) -> DaysLayout {
    let small = small_lh.max(1);
    let rows = rows.clamp(1, 13);
    let inner_x = card.x + DAYS_PAD_X;
    let inner_w = (card.w - 2 * DAYS_PAD_X).max(0);
    let mut y = card.y + DAYS_PAD_Y;
    let range_row = rect_i(inner_x, y, inner_w, DAYS_RANGE_H);
    let range_tabs = tabs_geometry::<3>(range_row);
    y += DAYS_RANGE_H;
    let title_row = rect_i(inner_x, y, inner_w, DAYS_TITLE_H);
    let prev_rect = prev.then(|| rect_i(inner_x, y, DAYS_ARROW_W, DAYS_TITLE_H));
    let next_rect = next.then(|| {
        rect_i(
            inner_x + inner_w - DAYS_ARROW_W,
            y,
            DAYS_ARROW_W,
            DAYS_TITLE_H,
        )
    });
    let title_area = rect_i(
        inner_x + DAYS_TITLE_SIDE,
        y,
        (inner_w - 2 * DAYS_TITLE_SIDE).max(0),
        DAYS_TITLE_H,
    );
    y += DAYS_TITLE_H + 2;
    let count_area = rect_i(inner_x, y, inner_w, small);
    y += small + 2;
    let weekday_area = rect_i(inner_x, y, inner_w, small);
    y += small + 4;
    let legend_y = card.bottom() - DAYS_PAD_Y - small;
    let legend_area = rect_i(inner_x, legend_y, inner_w, small);
    let grid_bottom = legend_y - 2;
    let grid_top = y;
    let avail_h = (grid_bottom - grid_top).max(0);
    let tall = rows > 6;
    let labels = row_labels && tall;
    let label_w = if labels { DAYS_ROW_LABEL_W } else { 0 };
    let label_gap = if labels { DAYS_ROW_LABEL_GAP } else { 0 };
    let gap_y = if tall {
        DAYS_ROW_GAP_13
    } else {
        DAYS_CELL_GAP_MONTH
    };
    let grid_max_w = (inner_w - label_w - label_gap).max(0);
    let min_gap_x = if tall {
        DAYS_CELL_GAP_13
    } else {
        DAYS_CELL_GAP_MONTH
    };
    let cell_w = if grid_max_w > 6 * min_gap_x {
        (grid_max_w - 6 * min_gap_x) / 7
    } else {
        0
    };
    let cell_h = if avail_h > (rows as i32 - 1) * gap_y {
        (avail_h - (rows as i32 - 1) * gap_y) / rows as i32
    } else {
        0
    };
    let cell = cell_w.min(cell_h).max(0);
    // Spread the spare row width into the column gaps so 3-letter weekday
    // headers and the taller device font keep readable pitch (>= 48 px).
    let gap_x = if tall {
        let spare = grid_max_w - 7 * cell;
        if spare > 0 {
            (spare / 6).clamp(DAYS_CELL_GAP_13, 24)
        } else {
            DAYS_CELL_GAP_13
        }
    } else {
        DAYS_CELL_GAP_MONTH
    };
    let grid_w = 7 * cell + 6 * gap_x;
    let grid_h = rows as i32 * cell + (rows as i32 - 1) * gap_y;
    let total_w = grid_w + label_w + label_gap;
    let start_x = inner_x + (inner_w - total_w).max(0) / 2;
    let row_label_x = if labels { start_x } else { 0 };
    let grid_x = start_x + label_w + label_gap;
    let grid_y = grid_top + (avail_h - grid_h).max(0) / 2;
    let grid = rect_i(grid_x, grid_y, grid_w, grid_h);
    let min_cell = if tall { 26 } else { 40 };
    let fits = card.w > 0
        && card.h > 0
        && cell >= min_cell
        && grid.x >= inner_x
        && grid.right() <= inner_x + inner_w
        && grid.y >= grid_top
        && grid.bottom() <= grid_bottom;
    DaysLayout {
        card,
        range_row,
        range_tabs,
        title_row,
        title_area,
        prev: prev_rect,
        next: next_rect,
        count_area,
        weekday_area,
        grid,
        cell,
        gap_x,
        gap_y,
        rows,
        row_labels: labels,
        row_label_x,
        row_label_w: label_w,
        legend_area,
        fits,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YearLayout {
    pub card: RectI,
    pub range_row: RectI,
    pub range_tabs: TabsGeometry<3>,
    pub title_row: RectI,
    pub title_area: RectI,
    pub prev: Option<RectI>,
    pub next: Option<RectI>,
    pub count_area: RectI,
    pub grid: RectI,
    pub tiles: [RectI; 12],
    pub tile_w: i32,
    pub tile_h: i32,
    pub bucket: i32,
    pub gap_x: i32,
    pub gap_y: i32,
    pub legend_area: RectI,
    pub fits: bool,
}

/// Lays out the Year bucket view: range pills, title/arrows, count, a 4x3
/// grid of 12 month tiles each with a large square heat bucket and month/day
/// label, and the footer legend.
pub fn year_layout(card: RectI, small_lh: i32, prev: bool, next: bool) -> YearLayout {
    let small = small_lh.max(1);
    let inner_x = card.x + DAYS_PAD_X;
    let inner_w = (card.w - 2 * DAYS_PAD_X).max(0);
    let mut y = card.y + DAYS_PAD_Y;
    let range_row = rect_i(inner_x, y, inner_w, DAYS_RANGE_H);
    let range_tabs = tabs_geometry::<3>(range_row);
    y += DAYS_RANGE_H;
    let title_row = rect_i(inner_x, y, inner_w, DAYS_TITLE_H);
    let prev_rect = prev.then(|| rect_i(inner_x, y, DAYS_ARROW_W, DAYS_TITLE_H));
    let next_rect = next.then(|| {
        rect_i(
            inner_x + inner_w - DAYS_ARROW_W,
            y,
            DAYS_ARROW_W,
            DAYS_TITLE_H,
        )
    });
    let title_area = rect_i(
        inner_x + DAYS_TITLE_SIDE,
        y,
        (inner_w - 2 * DAYS_TITLE_SIDE).max(0),
        DAYS_TITLE_H,
    );
    y += DAYS_TITLE_H + 2;
    let count_area = rect_i(inner_x, y, inner_w, small);
    y += small + 2;
    let legend_y = card.bottom() - DAYS_PAD_Y - small;
    let legend_area = rect_i(inner_x, legend_y, inner_w, small);
    let grid_bottom = legend_y - 2;
    let grid_top = y + 4;
    let avail_h = (grid_bottom - grid_top).max(0);
    let gap_x = YEAR_GAP_X;
    let gap_y = YEAR_GAP_Y;
    let tile_w = ((inner_w - (YEAR_COLS as i32 - 1) * gap_x) / YEAR_COLS as i32).max(0);
    let tile_h = ((avail_h - (YEAR_ROWS as i32 - 1) * gap_y) / YEAR_ROWS as i32).max(0);
    let grid_w = YEAR_COLS as i32 * tile_w + (YEAR_COLS as i32 - 1) * gap_x;
    let grid_h = YEAR_ROWS as i32 * tile_h + (YEAR_ROWS as i32 - 1) * gap_y;
    let grid_x = inner_x + (inner_w - grid_w).max(0) / 2;
    let grid_y = grid_top + (avail_h - grid_h).max(0) / 2;
    let grid = rect_i(grid_x, grid_y, grid_w, grid_h);
    let mut tiles = [RectI::default(); 12];
    for r in 0..YEAR_ROWS {
        for c in 0..YEAR_COLS {
            tiles[r * YEAR_COLS + c] = rect_i(
                grid_x + c as i32 * (tile_w + gap_x),
                grid_y + r as i32 * (tile_h + gap_y),
                tile_w,
                tile_h,
            );
        }
    }
    let bucket = (tile_w - 4).min(tile_h - 2 * small - 6).max(0);
    let fits = card.w > 0
        && card.h > 0
        && tile_w >= 64
        && tile_h > 2 * small + 6
        && bucket >= 36
        && grid.x >= inner_x
        && grid.right() <= inner_x + inner_w
        && grid.y >= grid_top
        && grid.bottom() <= grid_bottom;
    YearLayout {
        card,
        range_row,
        range_tabs,
        title_row,
        title_area,
        prev: prev_rect,
        next: next_rect,
        count_area,
        grid,
        tiles,
        tile_w,
        tile_h,
        bucket,
        gap_x,
        gap_y,
        legend_area,
        fits,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn golden() -> Metrics {
        Metrics::new(480, 800, 34, 18)
    }

    fn device() -> Metrics {
        Metrics::new(466, 788, 30, 25).with_inset_top(9)
    }

    #[test]
    fn overview_tabs_and_flexible_bars_fill_bottom_with_and_without_note() {
        for (name, metrics) in [("golden", golden()), ("device", device())] {
            for clock_valid in [true, false] {
                let l = stats_layout(0, 0, metrics, 132, PAGE_OVERVIEW, true, clock_valid);
                assert!(l.fits, "{name} clock_valid={clock_valid}");
                assert_eq!(l.tabs_row.h, TABS_H);
                assert_eq!(l.tabs.hits[0].h, TABS_H);
                assert_eq!(l.tabs.hits[1].h, TABS_H);
                assert!(l.tabs.hits[0].w >= 56 && l.tabs.hits[1].w >= 56);
                assert_eq!(l.content.y, l.tabs_row.y);
                assert_eq!(l.eyebrow.y, l.tabs_row.bottom() + TABS_GAP);
                assert_eq!(l.bars.bottom(), l.content_bottom);
                assert!(l.bars_track_h >= BAR_TRACK_MIN_H);
                assert_eq!(l.top.bottom() + l.gap, l.boxes.y);
                assert_eq!(l.boxes.bottom() + l.gap, l.totals.y);
                assert_eq!(l.totals.bottom() + l.gap, l.bars.y);
                assert!(l.days_card.empty());
                if clock_valid {
                    assert!(l.note.is_none());
                } else {
                    assert!(l.note.is_some());
                }
            }
        }
        let g = stats_layout(0, 0, golden(), 132, PAGE_OVERVIEW, true, true);
        assert_eq!(g.tabs_row, RectI::new(20, 102, 440, 56));
        assert_eq!(g.eyebrow, RectI::new(20, 162, 440, 18));
        assert_eq!(g.body_top, 184);
        assert_eq!(g.content_bottom, 792);
        assert_eq!(g.top_h, 116);
        assert_eq!(g.boxes_h, 88);
        assert_eq!(g.totals_h, 88);
        assert_eq!(g.bars_h, 292);
        assert_eq!(g.bars_track_h, 214);
        assert_eq!(g.bars, RectI::new(20, 500, 440, 292));

        let n = stats_layout(0, 0, golden(), 132, PAGE_OVERVIEW, true, false);
        assert_eq!(n.eyebrow, RectI::new(20, 162, 440, 18));
        assert_eq!(n.note, Some(RectI::new(20, 184, 440, 18)));
        assert_eq!(n.body_top, 206);
        assert_eq!(n.bars_h, 270);
        assert_eq!(n.bars_track_h, 192);
        assert_eq!(n.bars.bottom(), 792);
    }

    #[test]
    fn empty_states_hide_tabs_and_use_full_body_card() {
        for clock_valid in [true, false] {
            let l = stats_layout(0, 0, golden(), 132, PAGE_OVERVIEW, false, clock_valid);
            assert_eq!(l.tabs_row, RectI::default());
            assert_eq!(l.tabs.segments, [RectI::default(); 2]);
            assert_eq!(l.eyebrow.y, l.content.y);
            if clock_valid {
                assert_eq!(l.body_top, l.eyebrow.bottom() + 4);
                assert_eq!(l.empty_card.y, 124);
                assert_eq!(l.empty_card.h, 668);
            } else {
                assert_eq!(l.body_top, 146);
                assert_eq!(l.empty_card.h, 646);
            }
            assert_eq!(l.bars, RectI::default());
            assert_eq!(l.days_card, RectI::default());
        }
    }

    #[test]
    fn reading_days_card_ranges_fit_golden_device_and_no_date() {
        for (name, metrics) in [("golden", golden()), ("device", device())] {
            for clock_valid in [true, false] {
                let s = stats_layout(0, 0, metrics, 132, PAGE_READING_DAYS, true, clock_valid);
                assert!(s.fits, "{name} clock_valid={clock_valid}");
                assert_eq!(s.days_card.y, s.body_top);
                assert_eq!(s.days_card.bottom(), s.content_bottom);
                assert!(s.bars.empty());
                // Month pages (4-6 rows): large width-limited cells >= 40 px.
                for rows in 4..=6 {
                    let d = days_layout(s.days_card, metrics.small_lh, rows, true, true, false);
                    assert!(d.fits, "{name} month rows={rows} ck={clock_valid}");
                    assert!(d.cell >= 40, "{name} month cell {} rows {rows}", d.cell);
                    assert_eq!(d.range_row.h, DAYS_RANGE_H);
                    assert_eq!(d.range_tabs.hits[0].h, DAYS_RANGE_H);
                    assert_eq!(d.prev.unwrap().w, 56);
                    assert_eq!(d.prev.unwrap().h, 56);
                    assert_eq!(d.next.unwrap().w, 56);
                    assert_eq!(d.next.unwrap().h, 56);
                    assert!(d.grid.x >= d.card.x + DAYS_PAD_X);
                    assert!(d.grid.right() <= d.card.right() - DAYS_PAD_X);
                    assert!(d.legend_area.bottom() <= d.card.bottom());
                    assert_eq!(d.legend_area.bottom(), d.card.bottom() - DAYS_PAD_Y);
                    assert!(!d.row_labels);
                }
                // 13-week grids (3 months): readable 26-30 px cells.
                for (prev, next) in [(true, true), (true, false), (false, true)] {
                    let d = days_layout(s.days_card, metrics.small_lh, 13, prev, next, true);
                    assert!(d.fits, "{name} 13 rows ck={clock_valid}");
                    assert!(
                        d.cell >= 26 && d.cell <= 30,
                        "{name} 13-row cell {} ck={clock_valid}",
                        d.cell
                    );
                    assert!(d.row_labels);
                    assert_eq!(d.row_label_w, DAYS_ROW_LABEL_W);
                    assert_eq!(d.prev.is_some(), prev);
                    assert_eq!(d.next.is_some(), next);
                    assert_eq!(
                        d.grid.x,
                        d.row_label_x + DAYS_ROW_LABEL_W + DAYS_ROW_LABEL_GAP
                    );
                    assert!(d.grid.right() <= d.card.right() - DAYS_PAD_X);
                    assert!(d.legend_area.bottom() <= d.card.bottom());
                }
            }
        }
        // Exact golden normal/no-date 13-row cell sizes.
        let g = stats_layout(0, 0, golden(), 132, PAGE_READING_DAYS, true, true);
        assert_eq!(days_layout(g.days_card, 18, 13, true, false, true).cell, 30);
        let n = stats_layout(0, 0, golden(), 132, PAGE_READING_DAYS, true, false);
        assert_eq!(days_layout(n.days_card, 18, 13, true, false, true).cell, 29);
        // Device no-date worst case still fits 26 px cells.
        let d = stats_layout(0, 0, device(), 132, PAGE_READING_DAYS, true, false);
        assert_eq!(days_layout(d.days_card, 25, 13, true, false, true).cell, 26);
        // Row labels get 88 px and the column pitch stays >= 48 px for the
        // larger device weekday and week-start fonts.
        let g3 = stats_layout(0, 0, golden(), 132, PAGE_READING_DAYS, true, true);
        let gl = days_layout(g3.days_card, 18, 13, true, false, true);
        assert_eq!(gl.row_label_w, 88);
        assert!(gl.cell + gl.gap_x >= 48);
        let dl = days_layout(d.days_card, 25, 13, true, false, true);
        assert_eq!(dl.row_label_w, 88);
        assert!(dl.cell + dl.gap_x >= 48);
    }

    #[test]
    fn year_month_buckets_fit_golden_device_and_no_date() {
        for (name, metrics) in [("golden", golden()), ("device", device())] {
            for clock_valid in [true, false] {
                let s = stats_layout(0, 0, metrics, 132, PAGE_READING_DAYS, true, clock_valid);
                let y = year_layout(s.days_card, metrics.small_lh, true, true);
                assert!(y.fits, "{name} clock_valid={clock_valid}");
                assert_eq!(y.range_row.h, DAYS_RANGE_H);
                assert_eq!(y.range_tabs.hits[2].h, DAYS_RANGE_H);
                assert_eq!(y.tiles.len(), 12);
                assert!(y.bucket >= 48, "{name} bucket {}", y.bucket);
                assert_eq!(y.grid.x, y.tiles[0].x);
                assert_eq!(y.grid.right(), y.tiles[11].right());
                assert_eq!(y.grid.bottom(), y.tiles[11].bottom());
                for (i, tile) in y.tiles.iter().enumerate() {
                    assert_eq!(tile.w, y.tile_w, "{name} tile {i}");
                    assert_eq!(tile.h, y.tile_h, "{name} tile {i}");
                    assert!(tile.x >= y.card.x + DAYS_PAD_X);
                    assert!(tile.right() <= y.card.right() - DAYS_PAD_X);
                    assert!(tile.bottom() < y.legend_area.y);
                    if i % YEAR_COLS != 0 {
                        assert_eq!(tile.x, y.tiles[i - 1].right() + y.gap_x);
                    }
                    if i >= YEAR_COLS {
                        assert_eq!(tile.y, y.tiles[i - YEAR_COLS].bottom() + y.gap_y);
                    }
                }
            }
        }
        let g = stats_layout(0, 0, golden(), 132, PAGE_READING_DAYS, true, true);
        assert_eq!(year_layout(g.days_card, 18, true, false).bucket, 94);
    }
}
