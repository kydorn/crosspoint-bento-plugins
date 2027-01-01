//! Layout arithmetic for Bento Home, kept pure so the host unit tests can
//! check module totals, compaction order, shelf-row fallback, paging/scroll
//! limits and the cover frames without an XPUI host.

pub use dessen_ui::geometry::{RectI, three_zones};
// 20x26 flame glyph height; part of the value line's vertical budget.
pub use dessen_ui::glyph::FLAME_H as PULSE_FLAME_H;
#[allow(unused_imports)]
pub use dessen_ui::status::STATUS_HEIGHT;
pub use dessen_ui::status::status_rect;
pub use dessen_ui::tabs::{PILL_H as SHELF_TAB_PILL_H, ROW_H as SHELF_TABS_H};

use dessen_ui::tabs;

pub const MARGIN: i32 = 20;
pub const MIN_TOUCH: i32 = 56;
/// Default list row gap across Home's second-level lists.
pub const ROW_GAP: i32 = 6;
/// Gap below a second-level screen's title subline before its content.
pub const SECOND_LEVEL_SUBLINE_GAP: i32 = 8;
/// Shortcut grid gaps (row gap 8; minimum horizontal gap 8; a row may widen
/// its equal gaps by a pixel or two so equal-width tiles fill the width).
pub const SHORTCUT_GAP: i32 = 8;
pub const SHORTCUT_ROW_GAP: i32 = 8;
pub const MAX_SHORTCUTS: usize = 8;
/// Boxed shortcut grid: one 2 px rounded outer outline on paper, 2 px
/// internal rules between tiles and between rows, compact interior rows.
/// The outer box replaces per-tile outlines and gaps, saving vertical space.
pub const SHORTCUT_BOX_BORDER: i32 = 2;
pub const SHORTCUT_BOX_RADIUS: i32 = 15;
pub const SHORTCUT_DIVIDER: i32 = 2;
pub const SHORTCUT_BOX_PAD_Y: i32 = 2;
pub const MAX_SHORTCUT_COL_DIVIDERS: usize = 6;
/// Boxed shelf list: one 2 px rounded outer outline (~15 radius), full-width
/// 2 px internal rules edge-to-edge, no inter-row gaps. Row height keeps a
/// 56 px touch floor; the box adds the outer border and separators.
pub const SHELF_BOX_BORDER: i32 = 2;
pub const SHELF_BOX_RADIUS: i32 = 15;
pub const SHELF_DIVIDER_H: i32 = 2;
/// Visual gap is carried by the pill's top inset inside the 56 px hit row;
/// the boxed list starts directly under the hit row so the tabs-to-rows
/// spacing stays smaller than the home module separation.
pub const SHELF_TAB_LIST_GAP: i32 = 0;
/// Compact honest empty-state message height when all shelves are empty.
pub const SHELF_EMPTY_PAD_Y: i32 = 8;
/// Boxed row content padding and title/progress spacing (plain floating
/// progress sits on the title line; title ellipsizes before the measured
/// progress width).
pub const SHELF_ROW_PAD: i32 = 8;
pub const SHELF_PROGRESS_GAP: i32 = 8;
/// Unified full-width reading-pulse strip: height is derived from the real
/// value + caption font metrics plus the 2 px border and 4 px vertical
/// clearance inside it, never below the 56 px touch minimum; 15 px rounded
/// ink border, three equal zones split at 1/3 and 2/3 by inset 2 px vertical
/// ink rules.
pub const PULSE_STRIP_MIN_H: i32 = 56;
pub const PULSE_STRIP_BORDER: i32 = 2;
pub const PULSE_STRIP_PAD: i32 = 4;
pub const PULSE_DIVIDER_W: i32 = 2;
pub const PULSE_DIVIDER_INSET: i32 = 7;

/// Real strip height: value line (body font or flame) + caption line + the
/// 2 px ink border on both sides + 4 px inner padding above/below, rounded up
/// to the 56 px touch floor. Device UI fonts (30/25) -> 67 px; golden fonts
/// (34/18) -> 64 px; compact levels keep the same height so captions never
/// clip.
pub fn pulse_strip_height(body_lh: i32, small_lh: i32) -> i32 {
    (body_lh.max(PULSE_FLAME_H).max(1)
        + small_lh.max(1)
        + 2 * PULSE_STRIP_BORDER
        + 2 * PULSE_STRIP_PAD)
        .max(PULSE_STRIP_MIN_H)
}
/// Shelf rows lead with a 20×22 1-bit book glyph and a 4 px gap (24 px column)
/// in place of the old numeric index, keeping the title column at the same x.
pub const SHELF_GLYPH_W: i32 = 20;
pub const SHELF_GLYPH_H: i32 = 22;
pub const SHELF_GLYPH_GAP: i32 = 4;
pub const SHELF_LEADING_W: i32 = SHELF_GLYPH_W + SHELF_GLYPH_GAP;
pub const HERO_COVER_W: i32 = 157;
pub const HERO_COVER_H: i32 = 236;
pub const COVER_FRAME: i32 = 2;
pub const HERO_PAD_BASE: i32 = 8;
pub const HERO_TEXT_GAP: i32 = 12;
pub const HERO_TEXT_OFFSET: i32 = 2 * COVER_FRAME + HERO_COVER_W + HERO_TEXT_GAP;
pub const HERO_BUTTON_CLEARANCE: i32 = 8;
pub const HERO_SEPARATOR_H: i32 = 2;
pub const HERO_SEP_GAP: i32 = 4;
pub const HERO_NOW_TITLE_GAP: i32 = 4;
pub const HERO_TITLE_SERIES_GAP: i32 = 2;
pub const HERO_SERIES_AUTHOR_GAP: i32 = 2;
pub const HERO_AUTHOR_PROGRESS_GAP: i32 = 4;
pub const HERO_PERCENT_BAR_GAP: i32 = 4;
/// Extra right padding for the bottom percent/bar zone so the bar clears the
/// card's rounded bottom-right corner and the block looks optically centered.
pub const HERO_PROGRESS_RIGHT_PAD: i32 = 8;
/// Gap between the status strip bottom and the Hero top; kept tight so the
/// clock and Hero feel flush (unboxed Hero removes another 4 px of card pad).
pub const STATUS_HERO_GAP: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics {
    pub screen_w: i32,
    pub screen_h: i32,
    pub body_lh: i32,
    pub small_lh: i32,
    pub content_x: i32,
    pub content_w: i32,
    pub inset_top: i32,
}

impl Metrics {
    pub fn new(screen_w: i32, screen_h: i32, body_lh: i32, small_lh: i32) -> Metrics {
        let screen_w = screen_w.max(0);
        let screen_h = screen_h.max(0);
        let body_lh = body_lh.max(1);
        let small_lh = small_lh.max(1);
        let content_x = MARGIN.min(screen_w / 2);
        Metrics {
            screen_w,
            screen_h,
            body_lh,
            small_lh,
            content_x,
            content_w: (screen_w - 2 * content_x).max(0),
            inset_top: 0,
        }
    }

    /// Keeps the board's top bezel inset so the status strip lands at the
    /// same panel row as the native Home header.
    pub fn with_inset_top(mut self, inset_top: i32) -> Metrics {
        self.inset_top = inset_top.max(0);
        self
    }
}

/// Segmented shelf-tab geometry re-exported from `dessen_ui::tabs`.
pub type ShelfTabsGeometry = tabs::TabsGeometry<3>;
/// Home shelf-tab geometry whose visual pill top sits `top_inset` below the
/// hit row top (the rest of the 40 px pill sits above the bottom of the
/// 56 px hit row). Lets Home align the visual hero→strip and strip→library
/// gaps while keeping full 56 px non-overlapping hit rects.
pub fn shelf_tabs_geometry_with_inset(row: RectI, top_inset: i32) -> ShelfTabsGeometry {
    tabs::tabs_geometry_with_inset(row, top_inset)
}

/// Centred variant used by Preview/Customize-style rows: the 40 px visual
/// pill is vertically centred in the 56 px row.
pub fn shelf_tabs_geometry(row: RectI) -> ShelfTabsGeometry {
    tabs::tabs_geometry(row)
}

/// Unified reading-pulse geometry: three equal zones across the full outlined
/// strip and two 2 px vertical ink rules at the 1/3 and 2/3 boundaries,
/// inset 7 px top/bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PulseStripGeometry {
    pub zones: [RectI; 3],
    pub dividers: [RectI; 2],
}

pub fn pulse_strip_geometry(strip: RectI) -> PulseStripGeometry {
    let zones = three_zones(strip);
    let div_h = (strip.h - 2 * PULSE_DIVIDER_INSET).max(2);
    let b1 = strip.x + strip.w / 3;
    let b2 = strip.x + (strip.w * 2) / 3;
    let half = PULSE_DIVIDER_W / 2;
    PulseStripGeometry {
        zones,
        dividers: [
            RectI::new(
                b1 - half,
                strip.y + PULSE_DIVIDER_INSET,
                PULSE_DIVIDER_W,
                div_h,
            ),
            RectI::new(
                b2 - half,
                strip.y + PULSE_DIVIDER_INSET,
                PULSE_DIVIDER_W,
                div_h,
            ),
        ],
    }
}

/// Rows reserved for the library module: max actual rows across the three
/// shelves clamped to 0..=3 (stable while switching tabs, compact when sparse).
pub fn shelf_reserved_rows(added: usize, recent: usize, pinned: usize) -> u8 {
    added.max(recent).max(pinned).min(3) as u8
}

/// Height of the boxed shelf list for `rows` rows (0 when empty): 2 px outer
/// border both ends + `rows * row_h` interiors + 2 px full-width separators
/// between rows. No gaps between rows.
pub fn shelf_box_height(rows: usize, row_h: i32) -> i32 {
    let n = rows.min(3) as i32;
    if n == 0 {
        0
    } else {
        2 * SHELF_BOX_BORDER + n * row_h.max(0) + (n - 1) * SHELF_DIVIDER_H
    }
}

/// Compact honest empty-state message height when all shelves have zero rows.
pub fn shelf_empty_height(small_lh: i32) -> i32 {
    small_lh.max(1) + 2 * SHELF_EMPTY_PAD_Y
}

/// Boxed list geometry for the active shelf's actual rows, anchored at the
/// top-left of the reserved list area. Rows are interior rects; touch hit
/// rects cover full box width and keep `row_h` height; dividers span the full
/// box width edge-to-edge and are all 2 px thick with the outer border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShelfBoxGeometry {
    pub box_rect: RectI,
    pub rows: [RectI; 3],
    pub hits: [RectI; 3],
    pub dividers: [RectI; 2],
}

pub fn shelf_box_geometry(area: RectI, rows: usize, row_h: i32) -> ShelfBoxGeometry {
    let n = rows.min(3);
    let row_h = row_h.max(1);
    let box_rect = RectI::new(area.x, area.y, area.w, shelf_box_height(n, row_h));
    let inner_x = area.x + SHELF_BOX_BORDER;
    let inner_w = (area.w - 2 * SHELF_BOX_BORDER).max(0);
    let mut row_rects = [RectI::default(); 3];
    let mut hits = [RectI::default(); 3];
    let mut dividers = [RectI::default(); 2];
    for i in 0..n {
        let y = area.y + SHELF_BOX_BORDER + i as i32 * (row_h + SHELF_DIVIDER_H);
        row_rects[i] = RectI::new(inner_x, y, inner_w, row_h);
        hits[i] = RectI::new(area.x, y, area.w, row_h);
        if i > 0 {
            dividers[i - 1] = RectI::new(area.x, y - SHELF_DIVIDER_H, area.w, SHELF_DIVIDER_H);
        }
    }
    ShelfBoxGeometry {
        box_rect,
        rows: row_rects,
        hits,
        dividers,
    }
}

/// Text layout inside a shelf row interior: returns `(text_x, title_w,
/// subtitle_w, progress_x)`. A non-zero measured progress width is reserved
/// at the right edge on the title line; the title gets the remaining width
/// with an 8 px gap and ellipsizes before it; the subtitle spans the full row.
pub fn shelf_text_metrics(row: RectI, progress_w: i32) -> (i32, i32, i32, i32) {
    let text_x = row.x + SHELF_ROW_PAD + SHELF_LEADING_W;
    let right = row.right() - SHELF_ROW_PAD;
    let full_w = (right - text_x).max(0);
    let progress_w = progress_w.max(0);
    if progress_w == 0 {
        (text_x, full_w, full_w, right)
    } else {
        let progress_x = (right - progress_w).max(text_x);
        let title_w = (progress_x - SHELF_PROGRESS_GAP - text_x).max(0);
        (text_x, title_w, full_w, progress_x)
    }
}

/// Balanced shortcut rows for up to 8 visible entries: 1 row for N<=4,
/// otherwise two rows with row1=ceil(N/2) and row2=floor(N/2) (5 -> 3+2,
/// 6 -> 3+3, 7 -> 4+3, 8 -> 4+4). More than 8 are never drawn.
pub fn shortcut_row_counts(visible: usize) -> (usize, usize) {
    let n = visible.min(MAX_SHORTCUTS);
    if n <= 4 {
        (n, 0)
    } else {
        (n.div_ceil(2), n / 2)
    }
}

pub fn shortcut_row_count(visible: usize) -> i32 {
    let (first, second) = shortcut_row_counts(visible);
    if first == 0 {
        0
    } else if second == 0 {
        1
    } else {
        2
    }
}

/// Tile rectangles for the visible shortcuts in `deck`: one row for N<=4,
/// two balanced rows otherwise. Within a row all tiles have the same width
/// and all gaps are equal, and the row spans `deck.w` exactly (the gap widens
/// from 8 if needed). Row 2 uses its own equal width (wider for 3+2/4+3).
pub fn shortcut_tiles(deck: RectI, tile_h: i32, visible: usize) -> ([RectI; MAX_SHORTCUTS], usize) {
    let n = visible.min(MAX_SHORTCUTS);
    let (row1, row2) = shortcut_row_counts(n);
    let mut out = [RectI::default(); MAX_SHORTCUTS];
    if deck.empty() || tile_h <= 0 || n == 0 {
        return (out, 0);
    }
    let place_row = |out: &mut [RectI; MAX_SHORTCUTS], offset: usize, count: usize, y: i32| {
        if count == 0 {
            return;
        }
        if count == 1 {
            out[offset] = RectI::new(deck.x, y, deck.w, tile_h);
            return;
        }
        let c = count as i32;
        let gaps = c - 1;
        let mut tile_w = (deck.w - gaps * SHORTCUT_GAP) / c;
        while tile_w > 0 && (deck.w - c * tile_w) % gaps != 0 {
            tile_w -= 1;
        }
        if tile_w <= 0 {
            tile_w = (deck.w / c).max(1);
        }
        let gap = (deck.w - c * tile_w) / gaps;
        for i in 0..count {
            out[offset + i] = RectI::new(deck.x + i as i32 * (tile_w + gap), y, tile_w, tile_h);
        }
    };
    place_row(&mut out, 0, row1, deck.y);
    if row2 > 0 {
        place_row(&mut out, row1, row2, deck.y + tile_h + SHORTCUT_ROW_GAP);
    }
    (out, n)
}

/// Compact interior row height for the boxed shortcut grid: the 32 px icon,
/// 2 px icon/label gap and small label line plus 2 px vertical padding each
/// side. Always shorter than the unboxed individually outlined tile height.
pub fn shortcut_box_row_h(small_lh: i32) -> i32 {
    32 + 2 + small_lh.max(1) + 2 * SHORTCUT_BOX_PAD_Y
}

/// Height of the boxed shortcut grid for rows rows (0 when empty): 2 px
/// outer border both ends + rows * row_h interiors + 2 px full-width rule
/// between rows.
pub fn shortcut_box_height(rows: usize, row_h: i32) -> i32 {
    let n = rows.min(2) as i32;
    if n == 0 {
        0
    } else {
        2 * SHORTCUT_BOX_BORDER + n * row_h.max(0) + (n - 1) * SHORTCUT_DIVIDER
    }
}

/// Boxed shortcut grid geometry: outer box rect, equal-width interior tile
/// rects per balanced row, 2 px vertical dividers between tiles in a row and
/// one 2 px full-width horizontal rule between rows. Tiles fill the inner
/// width within up to count-1 pixels of symmetric edge slack (dividers stay
/// exactly 2 px and tiles stay equal width).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutBoxGeometry {
    pub box_rect: RectI,
    pub tiles: [RectI; MAX_SHORTCUTS],
    pub tile_count: usize,
    pub col_dividers: [RectI; MAX_SHORTCUT_COL_DIVIDERS],
    pub col_divider_count: usize,
    pub row_divider: Option<RectI>,
}

pub fn shortcut_box_geometry(area: RectI, row_h: i32, visible: usize) -> ShortcutBoxGeometry {
    let n = visible.min(MAX_SHORTCUTS);
    let row_h = row_h.max(1);
    let (row1, row2) = shortcut_row_counts(n);
    let rows = if row2 > 0 {
        2
    } else if row1 > 0 {
        1
    } else {
        0
    };
    let mut geom = ShortcutBoxGeometry {
        box_rect: RectI::default(),
        tiles: [RectI::default(); MAX_SHORTCUTS],
        tile_count: 0,
        col_dividers: [RectI::default(); MAX_SHORTCUT_COL_DIVIDERS],
        col_divider_count: 0,
        row_divider: None,
    };
    if area.empty() || n == 0 {
        return geom;
    }
    geom.box_rect = RectI::new(area.x, area.y, area.w, shortcut_box_height(rows, row_h));
    geom.tile_count = n;
    let inner_x = area.x + SHORTCUT_BOX_BORDER;
    let inner_w = (area.w - 2 * SHORTCUT_BOX_BORDER).max(0);
    let place_row = |geom: &mut ShortcutBoxGeometry, offset: usize, count: usize, y: i32| {
        if count == 0 {
            return;
        }
        if count == 1 {
            geom.tiles[offset] = RectI::new(inner_x, y, inner_w, row_h);
            return;
        }
        let c = count as i32;
        let dividers = (c - 1) * SHORTCUT_DIVIDER;
        let avail = (inner_w - dividers).max(0);
        let tile_w = (avail / c).max(1);
        let used = c * tile_w + dividers;
        let slack = (inner_w - used).max(0);
        let start_x = inner_x + slack / 2;
        for i in 0..count {
            let x = start_x + i as i32 * (tile_w + SHORTCUT_DIVIDER);
            geom.tiles[offset + i] = RectI::new(x, y, tile_w, row_h);
            if i + 1 < count && geom.col_divider_count < MAX_SHORTCUT_COL_DIVIDERS {
                geom.col_dividers[geom.col_divider_count] =
                    RectI::new(x + tile_w, y, SHORTCUT_DIVIDER, row_h);
                geom.col_divider_count += 1;
            }
        }
    };
    let y0 = area.y + SHORTCUT_BOX_BORDER;
    place_row(&mut geom, 0, row1, y0);
    if row2 > 0 {
        let y1 = y0 + row_h + SHORTCUT_DIVIDER;
        place_row(&mut geom, row1, row2, y1);
        geom.row_divider = Some(RectI::new(
            area.x,
            y1 - SHORTCUT_DIVIDER,
            area.w,
            SHORTCUT_DIVIDER,
        ));
    }
    geom
}

pub const MODULE_STATS: u8 = 2;
pub const MODULE_LIBRARY: u8 = 4;
pub const MODULES_ALL: u8 = MODULE_STATS | MODULE_LIBRARY;

/// Movable module ids in `module_order` after fixed-first Hero.
pub const ORDER_READING_PULSE: u8 = 0;
pub const ORDER_LIBRARY: u8 = 1;
pub const ORDER_SHORTCUTS: u8 = 2;
pub const MODULE_ORDER_DEFAULT: [u8; 3] = [ORDER_READING_PULSE, ORDER_LIBRARY, ORDER_SHORTCUTS];

fn valid_module_order(order: [u8; 3]) -> [u8; 3] {
    let valid = order[0] < 3
        && order[1] < 3
        && order[2] < 3
        && order[0] != order[1]
        && order[0] != order[2]
        && order[1] != order[2];
    if valid { order } else { MODULE_ORDER_DEFAULT }
}

/// Content visible in the Home/Preview Hero card for the current settings and
/// data; line counts are measured by the view with the active font metrics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeroSpec {
    pub has_book: bool,
    pub greeting: bool,
    pub date: bool,
    pub title_lines: u8,
    pub series_lines: u8,
    pub author: bool,
    pub progress: bool,
    pub boxed: bool,
    pub corner_button: bool,
}

/// Boxed Hero uses the level padding for its black card; unboxed contents sit
/// directly on paper with 4 px less padding.
pub fn hero_effective_pad(hero_pad: i32, boxed: bool) -> i32 {
    let pad = hero_pad.max(0);
    if boxed { pad } else { (pad - 4).max(2) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeSpec {
    pub metrics: Metrics,
    pub modules: u8,
    pub module_order: [u8; 3],
    pub hero: HeroSpec,
    /// Boxed Shortcuts grid (one outline + internal rules) vs tiled tiles.
    pub shortcuts_boxed: bool,
    pub degraded: bool,
    /// Reserved library rows: max rows across all three shelves, 0..=3.
    pub shelf_rows: u8,
    /// Shortcut rows (1 for up to 4 visible, 2 for 5..8; skeleton uses 2).
    pub entry_rows: u8,
}

/// Pure Hero geometry: card, 157x236 cover frame, corner Customize button,
/// right-column lines, separator, centered percent and progress bar, or the
/// compact empty-state message block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeroGeometry {
    pub card: RectI,
    pub cover_frame: RectI,
    pub cover: RectI,
    pub corner: Option<RectI>,
    pub text_x: i32,
    pub text_w: i32,
    pub greeting: Option<RectI>,
    pub date: Option<RectI>,
    pub separator: Option<RectI>,
    pub now_reading: Option<RectI>,
    pub title: Option<RectI>,
    pub series: Option<RectI>,
    pub author: Option<RectI>,
    pub percent: Option<RectI>,
    pub bar: Option<RectI>,
    pub empty_title: Option<RectI>,
    pub empty_subtitle: Option<RectI>,
}

impl HeroGeometry {
    pub fn shift(&mut self, dx: i32, dy: i32) {
        let shift_rect = |r: &mut RectI| {
            r.x += dx;
            r.y += dy;
        };
        shift_rect(&mut self.card);
        shift_rect(&mut self.cover_frame);
        shift_rect(&mut self.cover);
        if let Some(r) = self.corner.as_mut() {
            shift_rect(r);
        }
        self.text_x += dx;
        for r in [
            self.greeting.as_mut(),
            self.date.as_mut(),
            self.separator.as_mut(),
            self.now_reading.as_mut(),
            self.title.as_mut(),
            self.series.as_mut(),
            self.author.as_mut(),
            self.percent.as_mut(),
            self.bar.as_mut(),
            self.empty_title.as_mut(),
            self.empty_subtitle.as_mut(),
        ]
        .into_iter()
        .flatten()
        {
            shift_rect(r);
        }
    }
}

/// Right-column text width at base hero padding for the current content width,
/// used by the screen/view to measure title and series wrapping consistently.
pub fn hero_text_width(content_w: i32) -> i32 {
    (content_w - 2 * HERO_PAD_BASE - HERO_TEXT_OFFSET).max(0)
}

fn hero_header_flags(spec: &HeroSpec) -> (bool, bool) {
    (spec.greeting, spec.date)
}

fn hero_header_bottom(spec: &HeroSpec, pad: i32, small_lh: i32) -> (i32, bool, bool) {
    let (greeting, date) = hero_header_flags(spec);
    let mut y = pad;
    if greeting {
        y += small_lh;
    }
    if date {
        y += small_lh;
    }
    let visible = greeting || date;
    if visible {
        y += HERO_SEP_GAP + HERO_SEPARATOR_H + HERO_SEP_GAP;
    }
    (y, greeting, date)
}

fn hero_empty_message_top(spec: &HeroSpec, pad: i32, small_lh: i32) -> i32 {
    let (header_bottom, header_visible, _) = hero_header_bottom(spec, pad, small_lh);
    let header_gap = if header_visible { 8 } else { 0 };
    let after_header = header_bottom + header_gap;
    if spec.corner_button {
        let corner_bottom = pad + MIN_TOUCH;
        (corner_bottom + HERO_BUTTON_CLEARANCE).max(after_header)
    } else {
        after_header
    }
}

fn hero_book_content_bottom(spec: &HeroSpec, metrics: &Metrics, pad: i32) -> i32 {
    let (mut y, _, _) = hero_header_bottom(spec, pad, metrics.small_lh);
    if !spec.has_book {
        return y;
    }
    y += metrics.small_lh + HERO_NOW_TITLE_GAP;
    if spec.corner_button {
        y = y.max(pad + MIN_TOUCH + HERO_BUTTON_CLEARANCE);
    }
    y += i32::from(spec.title_lines.max(1)) * metrics.body_lh;
    if spec.series_lines > 0 {
        y += HERO_TITLE_SERIES_GAP + metrics.small_lh;
    }
    if spec.author {
        y += HERO_SERIES_AUTHOR_GAP + metrics.small_lh;
    }
    if spec.progress {
        y += HERO_AUTHOR_PROGRESS_GAP + metrics.small_lh + HERO_PERCENT_BAR_GAP + 8;
    }
    y
}

pub fn hero_height(spec: &HeroSpec, metrics: &Metrics, hero_pad: i32) -> i32 {
    let pad = hero_pad.max(0);
    let content_h = if spec.has_book {
        hero_book_content_bottom(spec, metrics, pad) + pad
    } else {
        let message_top = hero_empty_message_top(spec, pad, metrics.small_lh);
        let message_h = metrics.body_lh + 2 + metrics.small_lh;
        message_top + message_h + pad
    };
    let cover_h = if spec.has_book {
        HERO_COVER_H + 2 * COVER_FRAME + 2 * pad
    } else {
        0
    };
    content_h.max(cover_h)
}

fn hero_line_rect(_hero: RectI, x: i32, y: i32, w: i32, h: i32) -> RectI {
    RectI::new(x, y, w, h)
}

fn hero_line_width(
    hero: RectI,
    corner: Option<RectI>,
    text_x: i32,
    text_w: i32,
    y: i32,
    h: i32,
    pad: i32,
) -> i32 {
    if let Some(corner) = corner
        && y < corner.bottom()
        && y + h > corner.y
    {
        let right = corner.x - 8;
        return (right - text_x).max(0);
    }
    let _ = (hero, pad);
    text_w
}

pub fn hero_geometry(
    metrics: &Metrics,
    hero: RectI,
    hero_pad: i32,
    spec: &HeroSpec,
) -> HeroGeometry {
    let pad = hero_pad.max(0);
    let (header_bottom, header_greeting, header_date) =
        hero_header_bottom(spec, pad, metrics.small_lh);
    let book_x = hero.x + pad + COVER_FRAME + HERO_COVER_W + COVER_FRAME + HERO_TEXT_GAP;
    let text_x = if spec.has_book { book_x } else { hero.x + pad };
    let full_text_w = (hero.right() - pad - text_x).max(0);
    let corner = spec.corner_button.then(|| {
        RectI::new(
            hero.right() - pad - MIN_TOUCH,
            hero.y + pad,
            MIN_TOUCH,
            MIN_TOUCH,
        )
    });
    let cover_frame_h = HERO_COVER_H + 2 * COVER_FRAME;
    let cover_frame_y = hero.y + (hero.h - cover_frame_h).max(0) / 2;
    let cover_frame = if spec.has_book {
        RectI::new(
            hero.x + pad,
            cover_frame_y,
            HERO_COVER_W + 2 * COVER_FRAME,
            cover_frame_h,
        )
    } else {
        RectI::default()
    };
    let cover = if spec.has_book {
        RectI::new(
            cover_frame.x + COVER_FRAME,
            cover_frame.y + COVER_FRAME,
            HERO_COVER_W,
            HERO_COVER_H,
        )
    } else {
        RectI::default()
    };

    let mut y = hero.y + pad;
    let greeting = if header_greeting {
        let h = metrics.small_lh;
        let w = hero_line_width(hero, corner, text_x, full_text_w, y, h, pad);
        let r = hero_line_rect(hero, text_x, y, w, h);
        y += h;
        Some(r)
    } else {
        None
    };
    let date = if header_date {
        let h = metrics.small_lh;
        let w = hero_line_width(hero, corner, text_x, full_text_w, y, h, pad);
        let r = hero_line_rect(hero, text_x, y, w, h);
        y += h;
        Some(r)
    } else {
        None
    };
    let separator = if header_greeting || header_date {
        let h = HERO_SEPARATOR_H;
        let sep_y = y + HERO_SEP_GAP;
        let right = corner.map(|c| c.x - 8).unwrap_or(hero.right() - pad);
        let sep = RectI::new(text_x, sep_y, (right - text_x).max(0), h);
        y = sep_y + h + HERO_SEP_GAP;
        Some(sep)
    } else {
        None
    };

    let mut now_reading = None;
    let mut title = None;
    let mut series = None;
    let mut author = None;
    let mut percent = None;
    let mut bar = None;
    let mut empty_title = None;
    let mut empty_subtitle = None;

    if spec.has_book {
        if header_bottom >= 0 {
            let h = metrics.small_lh;
            let w = hero_line_width(hero, corner, text_x, full_text_w, y, h, pad);
            now_reading = Some(hero_line_rect(hero, text_x, y, w, h));
            y += h + HERO_NOW_TITLE_GAP;
        }
        if spec.corner_button {
            y = y.max(hero.y + pad + MIN_TOUCH + HERO_BUTTON_CLEARANCE);
        }
        let title_h = i32::from(spec.title_lines.max(1)) * metrics.body_lh;
        title = Some(RectI::new(text_x, y, full_text_w, title_h));
        y += title_h;
        if spec.series_lines > 0 {
            y += HERO_TITLE_SERIES_GAP;
            let h = metrics.small_lh;
            series = Some(RectI::new(text_x, y, full_text_w, h));
            y += h;
        }
        if spec.author {
            y += HERO_SERIES_AUTHOR_GAP;
            author = Some(RectI::new(text_x, y, full_text_w, metrics.small_lh));
            y += metrics.small_lh;
        }
        let _ = y;
        if spec.progress {
            let bar_y = hero.bottom() - pad - 8;
            let pct_y = bar_y - HERO_PERCENT_BAR_GAP - metrics.small_lh;
            let progress_w = (full_text_w - HERO_PROGRESS_RIGHT_PAD).max(0);
            percent = Some(RectI::new(text_x, pct_y, progress_w, metrics.small_lh));
            bar = Some(RectI::new(text_x, bar_y, progress_w, 8));
        }
    } else {
        let message_top = hero_empty_message_top(spec, pad, metrics.small_lh);
        let title_y = hero.y + message_top;
        empty_title = Some(RectI::new(hero.x, title_y, hero.w, metrics.body_lh));
        empty_subtitle = Some(RectI::new(
            hero.x,
            title_y + metrics.body_lh + 2,
            hero.w,
            metrics.small_lh,
        ));
    }

    HeroGeometry {
        card: hero,
        cover_frame,
        cover,
        corner,
        text_x,
        text_w: full_text_w,
        greeting,
        date,
        separator,
        now_reading,
        title,
        series,
        author,
        percent,
        bar,
        empty_title,
        empty_subtitle,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeLayout {
    pub level: u8,
    pub shelf_rows: u8,
    pub top: i32,
    pub bottom: i32,
    pub inter_gap: i32,
    pub inner_gap: i32,
    pub hero_pad: i32,
    pub stats_h: i32,
    /// Distance from the shelf-tab hit row top to the visual pill top.
    pub tabs_top_inset: i32,
    pub status: RectI,
    pub hero: RectI,
    pub hero_geo: HeroGeometry,
    pub stats: RectI,
    pub library: RectI,
    pub entries: RectI,
    pub hero_cover: RectI,
    pub tabs: RectI,
    pub list: RectI,
    pub deck: RectI,
    pub shelf_row_h: i32,
    pub deck_tile_h: i32,
    pub deck_box_row_h: i32,
    pub shortcuts_boxed: bool,
    pub total_h: i32,
    pub fits: bool,
}

struct Level {
    top: i32,
    bottom: i32,
    inter_gap: i32,
    inner_gap: i32,
    hero_pad: i32,
}

const LEVELS: [Level; 3] = [
    Level {
        top: 8,
        bottom: 12,
        inter_gap: 10,
        inner_gap: 4,
        hero_pad: 8,
    },
    Level {
        top: 6,
        bottom: 8,
        inter_gap: 9,
        inner_gap: 3,
        hero_pad: 7,
    },
    Level {
        top: 4,
        bottom: 4,
        inter_gap: 9,
        inner_gap: 2,
        hero_pad: 5,
    },
];

/// Computes the full Home layout, trying base spacing, trimming non-content
/// gaps/padding, and only then the 3 → 2 shelf-row last-resort fallback.
pub fn layout_home(spec: &HomeSpec) -> HomeLayout {
    let first = build_layout(spec, 0, 3);
    if first.fits {
        return first;
    }
    for level in 1..LEVELS.len() {
        let candidate = build_layout(spec, level as u8, 3);
        if candidate.fits {
            return candidate;
        }
    }
    build_layout(spec, 2, 2)
}

fn build_layout(spec: &HomeSpec, level: u8, shelf_rows: u8) -> HomeLayout {
    let m = spec.metrics;
    let cfg = &LEVELS[usize::from(level.min(2))];
    let inner = cfg.inner_gap;
    let stats_h = pulse_strip_height(m.body_lh, m.small_lh);
    let effective_shelf_rows = spec.shelf_rows.min(shelf_rows).min(3);
    let shelf_row_h = MIN_TOUCH.max(m.body_lh + m.small_lh + 2);
    let list_gap = SHELF_TAB_LIST_GAP;
    let degraded_h = if spec.degraded {
        m.small_lh + list_gap
    } else {
        0
    };
    let box_h = shelf_box_height(effective_shelf_rows as usize, shelf_row_h);
    let list_content_h = if effective_shelf_rows > 0 {
        box_h
    } else {
        shelf_empty_height(m.small_lh)
    };
    let library_h = SHELF_TABS_H + list_gap + degraded_h + list_content_h;
    let deck_tile_h = 64.max(32 + 2 + m.small_lh + 10);
    let deck_box_row_h = shortcut_box_row_h(m.small_lh);
    let entry_rows = spec.entry_rows.min(2) as i32;
    let deck_h = if entry_rows == 0 {
        0
    } else if spec.shortcuts_boxed {
        shortcut_box_height(entry_rows as usize, deck_box_row_h)
    } else {
        entry_rows * deck_tile_h + (entry_rows - 1) * SHORTCUT_ROW_GAP
    };
    let entries_h = deck_h;
    let hero_pad = hero_effective_pad(cfg.hero_pad, spec.hero.boxed);
    let hero_h = hero_height(&spec.hero, &m, hero_pad);

    let x = m.content_x;
    let w = m.content_w;
    let status = status_rect(m.screen_w, m.inset_top);
    let mut y = status.bottom() + STATUS_HERO_GAP;

    // Hero is mandatory and fixed first, tight under the status strip.
    let hero = RectI::new(x, y, w, hero_h);
    y += hero_h;
    let hero_geo = hero_geometry(&m, hero, hero_pad, &spec.hero);

    let mut stats = RectI::default();
    let mut library = RectI::default();
    let mut entries = RectI::default();
    let mut tabs_top_inset = 0;
    let order = valid_module_order(spec.module_order);
    for module in order {
        match module {
            ORDER_READING_PULSE => {
                if spec.modules & MODULE_STATS != 0 {
                    y += cfg.inter_gap;
                    stats = RectI::new(x, y, w, stats_h);
                    y += stats_h;
                }
            }
            ORDER_LIBRARY => {
                if spec.modules & MODULE_LIBRARY != 0 {
                    // Align the visual pill top to the module gap while the
                    // 56 px hit row starts at the previous module's bottom;
                    // this keeps the tabs-to-list spacing smaller than the
                    // separation between Home modules.
                    tabs_top_inset = cfg.inter_gap.min(SHELF_TABS_H - SHELF_TAB_PILL_H);
                    let row_y = y + cfg.inter_gap - tabs_top_inset;
                    library = RectI::new(x, row_y, w, library_h);
                    y = library.bottom();
                }
            }
            ORDER_SHORTCUTS => {
                y += cfg.inter_gap;
                entries = RectI::new(x, y, w, entries_h);
                y += entries_h;
            }
            _ => {}
        }
    }
    let total_h = y + cfg.bottom;

    let tabs = if library.empty() {
        RectI::default()
    } else {
        RectI::new(library.x, library.y, library.w, SHELF_TABS_H)
    };
    let list = if library.empty() {
        RectI::default()
    } else {
        let list_y = library.y + SHELF_TABS_H + list_gap + degraded_h;
        RectI::new(library.x, list_y, library.w, list_content_h)
    };
    let deck = if entries.empty() {
        RectI::default()
    } else {
        RectI::new(entries.x, entries.y, entries.w, deck_h)
    };

    HomeLayout {
        level,
        shelf_rows: effective_shelf_rows,
        top: cfg.top,
        bottom: cfg.bottom,
        inter_gap: cfg.inter_gap,
        inner_gap: inner,
        hero_pad,
        stats_h,
        tabs_top_inset,
        status,
        hero,
        hero_geo,
        stats,
        library,
        entries,
        hero_cover: hero_geo.cover,
        tabs,
        list,
        deck,
        shelf_row_h,
        deck_tile_h,
        deck_box_row_h,
        shortcuts_boxed: spec.shortcuts_boxed,
        total_h,
        fits: total_h <= m.screen_h,
    }
}

/// The cover is drawn at its own bitmap size inside the frame, centred and
/// clipped to the frame: wider (up to 3:4) covers crop at the sides; a cover
/// shorter than the frame centres vertically.
pub fn cover_draw_rect(frame: RectI, cover_w: i32, cover_h: i32) -> RectI {
    let cover_w = cover_w.max(1);
    let cover_h = cover_h.max(1);
    let x = frame.x + (frame.w - cover_w).div_euclid(2);
    let y = frame.y + (frame.h - cover_h).div_euclid(2);
    RectI::new(x, y, cover_w, cover_h)
}

/// Module-row reorder arrows: 56x56 actions packed from the row's right edge
/// with 4 px gaps; the first movable row has no up arrow, the last has no down
/// arrow, and missing arrows leave no placeholder.
pub fn module_actions_with_settings(
    row: RectI,
    index: usize,
    count: usize,
    has_settings: bool,
) -> (Option<RectI>, Option<RectI>, Option<RectI>) {
    let size = MIN_TOUCH;
    let y = row.y + (row.h - size).max(0) / 2;
    let mut cursor = row.right() - 4;
    let mut down = None;
    if count > 1 && index + 1 < count {
        cursor -= size;
        down = Some(RectI::new(cursor, y, size, size));
        cursor -= 4;
    }
    let mut up = None;
    if count > 1 && index > 0 {
        cursor -= size;
        up = Some(RectI::new(cursor, y, size, size));
        cursor -= 4;
    }
    let mut gear = None;
    if has_settings {
        cursor -= size;
        gear = Some(RectI::new(cursor, y, size, size));
    }
    let _ = cursor;
    (up, down, gear)
}

/// 56x56 right-edge action on the fixed-first Hero row (settings gear).
pub fn row_action(row: RectI) -> RectI {
    let size = MIN_TOUCH;
    RectI::new(
        row.right() - 4 - size,
        row.y + (row.h - size).max(0) / 2,
        size,
        size,
    )
}

/// Cover bitmap buffer cap for `dsn_book_cover`: `4 + ceil(height*3/4 / 8) * height`.
pub fn cover_buffer_cap(height: i32) -> usize {
    let tall = height.max(1) as usize;
    let wide = (tall * 3 / 4).max(1);
    4 + wide.div_ceil(8) * tall
}

/// Trailing 56x56 Customize row actions: rename/edit always, plus only the
/// reorder arrows that exist for this row (first row has no up arrow, last row
/// has no down arrow, single-entry row has neither). Buttons are packed from
/// the right edge with a 4 px gap; missing arrows leave no placeholder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryActions {
    pub rename: RectI,
    pub up: Option<RectI>,
    pub down: Option<RectI>,
}

pub fn entry_actions(row: RectI, index: usize, count: usize) -> EntryActions {
    let size = MIN_TOUCH;
    let y = row.y + (row.h - size).max(0) / 2;
    let mut cursor = row.right() - 4;
    let mut down = None;
    if count > 1 && index + 1 < count {
        cursor -= size;
        down = Some(RectI::new(cursor, y, size, size));
        cursor -= 4;
    }
    let mut up = None;
    if count > 1 && index > 0 {
        cursor -= size;
        up = Some(RectI::new(cursor, y, size, size));
        cursor -= 4;
    }
    cursor -= size;
    let rename = RectI::new(cursor, y, size, size);
    EntryActions { rename, up, down }
}

pub fn entry_row_h(body_lh: i32, small_lh: i32) -> i32 {
    (body_lh + small_lh + 8).max(60)
}

pub fn entries_content_height(count: usize, row_h: i32, gap: i32) -> i32 {
    if count == 0 {
        return 0;
    }
    count as i32 * row_h + (count as i32 - 1) * gap
}

pub fn max_scroll(total_h: i32, viewport_h: i32) -> i32 {
    (total_h - viewport_h).max(0)
}

pub fn clamp_scroll(scroll: i32, total_h: i32, viewport_h: i32) -> i32 {
    scroll.clamp(0, max_scroll(total_h, viewport_h))
}

/// The smallest scroll offset that keeps a focused row fully inside the
/// viewport (does nothing when it already is).
pub fn scroll_to_show(row_top: i32, row_bottom: i32, viewport_h: i32, scroll: i32) -> i32 {
    let mut next = scroll;
    if row_top - next < 0 {
        next = row_top;
    }
    if row_bottom - next > viewport_h {
        next = row_bottom - viewport_h;
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use dessen_ui::tabs::INSET as SHELF_TAB_INSET;

    fn device_metrics() -> Metrics {
        // Real firmware UI_12/UI_10 advanceY (30 / 25 px), X4 Pro safe-area
        // top inset 9 px (panel status top 10 = app y 1).
        Metrics::new(466, 788, 30, 25).with_inset_top(9)
    }

    fn golden_metrics() -> Metrics {
        Metrics::new(480, 800, 34, 18)
    }

    fn book_hero(corner: bool) -> HeroSpec {
        HeroSpec {
            has_book: true,
            greeting: false,
            date: true,
            title_lines: 1,
            series_lines: 1,
            author: true,
            progress: true,
            boxed: true,
            corner_button: corner,
        }
    }

    fn all_spec(metrics: Metrics) -> HomeSpec {
        HomeSpec {
            metrics,
            modules: MODULES_ALL,
            module_order: MODULE_ORDER_DEFAULT,
            hero: book_hero(true),
            shortcuts_boxed: false,
            degraded: false,
            shelf_rows: 3,
            entry_rows: 2,
        }
    }

    #[test]
    fn reference_device_and_golden_fit_at_base_spacing() {
        let all = all_spec(device_metrics());
        let layout = layout_home(&all);
        assert_eq!(layout.level, 0);
        assert_eq!(layout.shelf_rows, 3);
        assert_eq!(layout.status, RectI::new(22, 1, 422, 20));
        assert_eq!(layout.total_h, 761);
        assert_eq!(layout.stats_h, pulse_strip_height(30, 25));
        assert_eq!(layout.stats_h, 67);
        assert_eq!(layout.inter_gap, 10);
        assert!(layout.fits);
        assert_eq!(layout.hero.h, 256);
        assert_eq!(layout.hero.y, layout.status.bottom() + STATUS_HERO_GAP);
        assert_eq!(layout.hero_cover.w, 157);
        assert_eq!(layout.hero_cover.h, 236);
        assert_eq!(layout.hero_geo.cover_frame.w, 161);
        assert_eq!(layout.hero_geo.cover_frame.h, 240);

        let mut unboxed = all_spec(device_metrics());
        unboxed.hero.boxed = false;
        let unboxed_layout = layout_home(&unboxed);
        assert_eq!(unboxed_layout.hero_pad, 4);
        assert_eq!(unboxed_layout.hero.h, 248);
        assert_eq!(
            unboxed_layout.hero.y,
            unboxed_layout.status.bottom() + STATUS_HERO_GAP
        );
        assert!(unboxed_layout.fits);

        let golden = layout_home(&all_spec(golden_metrics()));
        assert_eq!(golden.status, RectI::new(22, 10, 436, 20));
        assert_eq!(golden.total_h, 754);
        assert_eq!(golden.stats_h, pulse_strip_height(34, 18));
        assert_eq!(golden.stats_h, 64);
        assert_eq!(golden.level, 0);
        assert!(golden.fits);
        assert_eq!(golden.hero.h, 256);
    }

    #[test]
    fn hero_cover_corner_separator_and_clearance_geometry() {
        let metrics = device_metrics();
        let layout = layout_home(&all_spec(metrics));
        let geo = layout.hero_geo;
        let hero = layout.hero;
        let corner = geo.corner.unwrap();
        assert_eq!(corner.w, 56);
        assert_eq!(corner.h, 56);
        assert_eq!(corner.right(), hero.right() - layout.hero_pad);
        assert_eq!(corner.y, hero.y + layout.hero_pad);
        assert!(geo.separator.is_some());
        let sep = geo.separator.unwrap();
        assert_eq!(sep.h, 2);
        assert_eq!(sep.x, geo.text_x);
        assert_eq!(sep.right(), corner.x - 8);
        assert_eq!(geo.title.unwrap().y, corner.bottom() + 8);

        // Without the corner button the separator reaches the text column's
        // right edge and the title is free of the button clearance.
        let mut no_corner = all_spec(metrics);
        no_corner.hero.corner_button = false;
        let gc = layout_home(&no_corner).hero_geo;
        assert!(gc.corner.is_none());
        let sep = gc.separator.unwrap();
        assert_eq!(sep.right(), layout.hero.right() - layout.hero_pad);
        let title = gc.title.unwrap();
        assert!(title.y <= corner_bottom(layout.hero, layout.hero_pad) + 8);

        // All four header states: separator only below a visible header block;
        // title always starts >=8 px below the corner button when present.
        for greeting in [false, true] {
            for date in [false, true] {
                for corner_on in [false, true] {
                    let mut spec = all_spec(metrics);
                    spec.hero.greeting = greeting;
                    spec.hero.date = date;
                    spec.hero.corner_button = corner_on;
                    let l = layout_home(&spec);
                    let g = l.hero_geo;
                    assert_eq!(
                        g.separator.is_some(),
                        greeting || date,
                        "greeting={greeting} date={date}"
                    );
                    if corner_on {
                        let c = g.corner.unwrap();
                        assert!(
                            g.title.unwrap().y >= c.bottom() + 8,
                            "title clearance greeting={greeting} date={date}"
                        );
                        if let Some(sep) = g.separator {
                            assert_eq!(sep.right(), c.x - 8);
                        }
                    }
                }
            }
        }
    }

    fn corner_bottom(hero: RectI, pad: i32) -> i32 {
        hero.y + pad + MIN_TOUCH
    }

    #[test]
    fn hero_wrapping_and_tall_content_geometry() {
        let metrics = device_metrics();
        let mut tall = all_spec(metrics);
        tall.hero.greeting = true;
        tall.hero.title_lines = 2;
        tall.hero.series_lines = 2;
        let layout = layout_home(&tall);
        let geo = layout.hero_geo;
        assert!(layout.hero.h > 256);
        assert_eq!(geo.title.unwrap().h, 2 * metrics.body_lh);
        assert_eq!(geo.series.unwrap().h, metrics.small_lh);
        assert!(geo.title.unwrap().bottom() <= geo.series.unwrap().y);
        assert!(geo.series.unwrap().bottom() <= geo.author.unwrap().y);
        assert!(geo.author.unwrap().bottom() <= geo.percent.unwrap().y);
        assert!(geo.percent.unwrap().bottom() <= geo.bar.unwrap().y);
        assert_eq!(
            geo.bar.unwrap().bottom(),
            layout.hero.bottom() - layout.hero_pad
        );
        assert_eq!(geo.bar.unwrap().w, geo.text_w - HERO_PROGRESS_RIGHT_PAD);
        assert_eq!(geo.percent.unwrap().w, geo.bar.unwrap().w);
        assert_eq!(
            geo.bar.unwrap().right(),
            layout.hero.right() - layout.hero_pad - HERO_PROGRESS_RIGHT_PAD
        );
    }

    #[test]
    fn hero_empty_geometry_is_compact_and_clears_button() {
        for (greeting, date, corner_on) in [
            (false, true, true),
            (false, false, true),
            (false, false, false),
            (true, true, true),
        ] {
            let mut spec = all_spec(device_metrics());
            spec.hero = HeroSpec {
                has_book: false,
                greeting,
                date,
                title_lines: 0,
                series_lines: 0,
                author: false,
                progress: false,
                boxed: true,
                corner_button: corner_on,
            };
            let layout = layout_home(&spec);
            let g = layout.hero_geo;
            assert!(g.cover.empty());
            assert!(g.now_reading.is_none());
            assert!(g.title.is_none());
            assert!(g.series.is_none());
            assert!(g.author.is_none());
            assert!(g.percent.is_none());
            assert!(g.bar.is_none());
            assert!(g.empty_title.is_some() && g.empty_subtitle.is_some());
            assert!(layout.hero.h < 256);
            assert_eq!(g.separator.is_some(), greeting || date);
            if corner_on {
                let c = g.corner.unwrap();
                assert_eq!(c.w, 56);
                assert_eq!(c.h, 56);
                assert!(g.empty_title.unwrap().y >= c.bottom() + 8);
            }
            let sub = g.empty_subtitle.unwrap();
            assert!(sub.bottom() <= layout.hero.bottom());
        }
    }

    #[test]
    fn cover_frame_crop_math_and_cover_buffer_cap() {
        let frame = RectI::new(100, 100, 157, 236);
        // 3:4 cover (177x236): centre crop inside the 2:3 slot.
        let wide = cover_draw_rect(frame, 177, 236);
        assert_eq!(wide, RectI::new(90, 100, 177, 236));
        assert!(wide.x < frame.x && wide.right() > frame.right());
        // 2:3 cover: exact fit.
        assert_eq!(cover_draw_rect(frame, 157, 236), frame);
        assert_eq!(
            cover_draw_rect(RectI::new(0, 0, 64, 96), 72, 96),
            RectI::new(-4, 0, 72, 96)
        );
        assert_eq!(cover_buffer_cap(236), 5432);
        assert_eq!(cover_buffer_cap(132), 1720);
        assert!(
            (HERO_COVER_W * 3 - HERO_COVER_H * 2).abs() <= 1,
            "2:3 cover ratio"
        );
        assert_eq!(COVER_FRAME, 2);
    }

    #[test]
    fn arbitrary_module_order_flows_after_fixed_first_hero() {
        let metrics = device_metrics();
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for order in orders {
            let mut spec = all_spec(metrics);
            spec.module_order = order;
            let l = layout_home(&spec);
            assert_eq!(l.level, 0);
            assert!(l.fits);
            assert!(l.hero.bottom() < l.stats.y || order[0] != 0);
            let mut previous_bottom = l.hero.bottom();
            for module in order {
                match module {
                    0 => {
                        assert_eq!(l.stats.y, previous_bottom + l.inter_gap);
                        previous_bottom = l.stats.bottom();
                    }
                    1 => {
                        let tabs = shelf_tabs_geometry_with_inset(l.tabs, l.tabs_top_inset);
                        assert_eq!(tabs.outer.y, previous_bottom + l.inter_gap);
                        previous_bottom = l.library.bottom();
                    }
                    2 => {
                        assert_eq!(l.entries.y, previous_bottom + l.inter_gap);
                        previous_bottom = l.entries.bottom();
                    }
                    _ => unreachable!(),
                }
            }
            assert_eq!(l.total_h, previous_bottom + l.bottom);
        }
    }

    #[test]
    fn module_row_actions_omit_boundary_arrows_and_keep_56px_targets() {
        let row = RectI::new(20, 200, 426, 64);
        let single = module_actions_with_settings(row, 0, 1, false);
        assert!(single.0.is_none() && single.1.is_none() && single.2.is_none());
        for (index, has_up, has_down) in [(0, false, true), (1, true, true), (2, true, false)] {
            let (up, down, _) = module_actions_with_settings(row, index, 3, false);
            assert_eq!(up.is_some(), has_up, "row {index}");
            assert_eq!(down.is_some(), has_down, "row {index}");
            let mut last_right = row.right() - 4;
            if let Some(down) = down {
                assert_eq!(down.w, 56);
                assert_eq!(down.h, 56);
                assert_eq!(down.right(), last_right);
                last_right = down.x - 4;
            }
            if let Some(up) = up {
                assert_eq!(up.w, 56);
                assert_eq!(up.h, 56);
                assert_eq!(up.right(), last_right);
            }
        }
        let gear = row_action(row);
        assert_eq!(gear.w, 56);
        assert_eq!(gear.h, 56);
        assert_eq!(gear.right(), row.right() - 4);
        // Shortcuts row: settings gear rightmost, arrows packed left of it.
        for (index, has_up, has_down) in [(0, false, true), (1, true, true), (2, true, false)] {
            let (up, down, gear) = module_actions_with_settings(row, index, 3, true);
            let gear = gear.unwrap();
            assert_eq!(gear.w, 56);
            assert_eq!(gear.h, 56);
            assert_eq!(up.is_some(), has_up);
            assert_eq!(down.is_some(), has_down);
            let mut last = row.right() - 4;
            if let Some(down) = down {
                assert_eq!(down.right(), last);
                last = down.x - 4;
            }
            if let Some(up) = up {
                assert_eq!(up.right(), last);
                last = up.x - 4;
            }
            assert_eq!(gear.right(), last, "gear is the leftmost action icon");
        }
    }

    #[test]
    fn entry_actions_omit_disabled_end_arrows_and_keep_56px_targets() {
        let row = RectI::new(20, 200, 440, 64);
        let single = entry_actions(row, 0, 1);
        assert!(single.up.is_none() && single.down.is_none());
        assert_eq!(single.rename.w, 56);
        assert_eq!(single.rename.h, 56);
        assert_eq!(single.rename.right(), row.right() - 4);
        for count in [2usize, 3, 4] {
            for index in 0..count {
                let actions = entry_actions(row, index, count);
                assert_eq!(actions.rename.w, 56);
                assert_eq!(actions.rename.h, 56);
                assert_eq!(actions.rename.y, row.y + 4);
                assert_eq!(actions.up.is_some(), index > 0, "up {index}/{count}");
                assert_eq!(
                    actions.down.is_some(),
                    index + 1 < count,
                    "down {index}/{count}"
                );
                let mut buttons = [None; 3];
                let mut n = 0;
                for rect in [Some(actions.rename), actions.up, actions.down]
                    .into_iter()
                    .flatten()
                {
                    assert_eq!(rect.w, 56);
                    assert_eq!(rect.h, 56);
                    buttons[n] = Some(rect);
                    n += 1;
                }
                assert_eq!(buttons[n - 1].unwrap().right(), row.right() - 4);
                for i in 1..n {
                    assert_eq!(
                        buttons[i].unwrap().x,
                        buttons[i - 1].unwrap().right() + 4,
                        "4 px gaps"
                    );
                }
            }
        }
        let first = entry_actions(row, 0, 4);
        assert!(first.up.is_none());
        assert_eq!(first.down.unwrap().right(), row.right() - 4);
        let middle = entry_actions(row, 1, 4);
        assert_eq!(middle.down.unwrap().right(), row.right() - 4);
        assert_eq!(middle.up.unwrap().right() + 4, middle.down.unwrap().x);
        let last = entry_actions(row, 3, 4);
        assert!(last.down.is_none());
        assert_eq!(last.up.unwrap().right(), row.right() - 4);
    }

    #[test]
    fn pulse_strip_three_equal_zones_dividers_and_segmented_tab_geometry() {
        let cases = [
            ("device standard", all_spec(device_metrics())),
            ("golden standard", all_spec(golden_metrics())),
            (
                "device compacted degraded",
                HomeSpec {
                    degraded: true,
                    ..all_spec(device_metrics())
                },
            ),
            (
                "device library hidden",
                HomeSpec {
                    modules: MODULE_STATS,
                    ..all_spec(device_metrics())
                },
            ),
        ];
        for (name, spec) in cases {
            let layout = layout_home(&spec);
            assert_eq!(
                layout.stats_h,
                pulse_strip_height(spec.metrics.body_lh, spec.metrics.small_lh),
                "{name}: pulse height {}",
                layout.stats_h
            );
            assert!(
                layout.stats_h >= PULSE_STRIP_MIN_H,
                "{name}: pulse floor {}",
                layout.stats_h
            );
            let value_lh = spec.metrics.body_lh.max(PULSE_FLAME_H);
            let caption_lh = spec.metrics.small_lh;
            assert!(
                layout.stats_h
                    >= value_lh + caption_lh + 2 * PULSE_STRIP_BORDER + 2 * PULSE_STRIP_PAD,
                "{name}: strip {} < block",
                layout.stats_h
            );
            assert_eq!(layout.stats.w, spec.metrics.content_w);
            let pulse = pulse_strip_geometry(layout.stats);
            assert_eq!(pulse.zones[0].x, layout.stats.x);
            assert_eq!(pulse.zones[0].y, layout.stats.y);
            assert_eq!(pulse.zones[0].h, layout.stats.h);
            assert_eq!(pulse.zones[2].right(), layout.stats.right());
            assert_eq!(pulse.zones[0].right(), pulse.zones[1].x);
            assert_eq!(pulse.zones[1].right(), pulse.zones[2].x);
            let widths = [pulse.zones[0].w, pulse.zones[1].w, pulse.zones[2].w];
            assert!(widths.iter().max().unwrap() - widths.iter().min().unwrap() <= 1);
            let expected_b1 = layout.stats.x + layout.stats.w / 3;
            let expected_b2 = layout.stats.x + (layout.stats.w * 2) / 3;
            assert_eq!(pulse.zones[1].x, expected_b1);
            assert_eq!(pulse.zones[2].x, expected_b2);
            for (i, divider) in pulse.dividers.iter().enumerate() {
                assert_eq!(divider.w, PULSE_DIVIDER_W);
                assert_eq!(divider.h, layout.stats.h - 2 * PULSE_DIVIDER_INSET);
                assert_eq!(divider.y, layout.stats.y + PULSE_DIVIDER_INSET);
                let boundary = if i == 0 { expected_b1 } else { expected_b2 };
                assert_eq!(divider.x + PULSE_DIVIDER_W / 2, boundary);
            }
            if !layout.tabs.empty() {
                let tabs = shelf_tabs_geometry_with_inset(layout.tabs, layout.tabs_top_inset);
                assert_eq!(tabs.outer.x, layout.tabs.x);
                assert_eq!(tabs.outer.w, layout.tabs.w);
                assert_eq!(tabs.outer.h, SHELF_TAB_PILL_H);
                assert_eq!(tabs.outer.y, layout.tabs.y + layout.tabs_top_inset);
                for hit in tabs.hits {
                    assert_eq!(hit.y, layout.tabs.y);
                    assert_eq!(hit.h, SHELF_TABS_H);
                    assert!(hit.h >= MIN_TOUCH);
                }
                let sw = [tabs.segments[0].w, tabs.segments[1].w, tabs.segments[2].w];
                assert!(sw.iter().max().unwrap() - sw.iter().min().unwrap() <= 1);
                assert_eq!(tabs.segments[0].x, tabs.outer.x + SHELF_TAB_INSET);
                assert_eq!(
                    tabs.segments[2].right(),
                    tabs.outer.right() - SHELF_TAB_INSET
                );
                let diffs = [
                    (pulse.dividers[0].x - tabs.segments[0].right()).abs(),
                    (pulse.dividers[1].x - tabs.segments[1].right()).abs(),
                ];
                assert!(diffs[0] <= 4 && diffs[1] <= 4);
            }
        }
        let device = layout_home(&all_spec(device_metrics()));
        assert_eq!(device.tabs_top_inset, 10);
        let device_tabs = shelf_tabs_geometry_with_inset(device.tabs, device.tabs_top_inset);
        assert_eq!(device_tabs.outer.y - device.stats.bottom(), 10);
        assert_eq!(device.stats.y - device.hero.bottom(), 10);
        let device_box = shelf_box_geometry(device.list, 3, device.shelf_row_h);
        assert_eq!(device.deck.y - device_box.box_rect.bottom(), 10);
        assert_eq!(device.deck.y, device.entries.y);
        assert_eq!(
            device.tabs.y,
            device.hero.bottom() + device.inter_gap + device.stats.h
        );
        assert!(
            device.list.y - device_tabs.outer.bottom() < device.stats.y - device.hero.bottom(),
            "library tabs-to-rows spacing must be smaller than module separation"
        );
    }

    #[test]
    fn boxed_shelf_heights_rules_and_plain_progress_bounds() {
        assert_eq!(shelf_reserved_rows(0, 0, 0), 0);
        assert_eq!(shelf_reserved_rows(1, 0, 0), 1);
        assert_eq!(shelf_reserved_rows(2, 2, 0), 2);
        assert_eq!(shelf_reserved_rows(3, 1, 2), 3);
        assert_eq!(shelf_reserved_rows(9, 9, 9), 3);

        let row_h = 57;
        assert_eq!(shelf_box_height(0, row_h), 0);
        assert_eq!(shelf_box_height(1, row_h), 2 * SHELF_BOX_BORDER + row_h);
        assert_eq!(
            shelf_box_height(2, row_h),
            2 * SHELF_BOX_BORDER + 2 * row_h + SHELF_DIVIDER_H
        );
        assert_eq!(shelf_box_height(3, row_h), 179);
        assert_eq!(shelf_empty_height(25), 41);

        let area = RectI::new(20, 300, 426, 0);
        for rows in 1..=3usize {
            let geom = shelf_box_geometry(area, rows, row_h);
            assert_eq!(geom.box_rect.x, area.x);
            assert_eq!(geom.box_rect.y, area.y);
            assert_eq!(geom.box_rect.w, area.w);
            assert_eq!(geom.box_rect.h, shelf_box_height(rows, row_h));
            for i in 0..rows {
                let row = geom.rows[i];
                let hit = geom.hits[i];
                assert_eq!(row.h, row_h);
                assert!(row.h >= MIN_TOUCH);
                assert_eq!(row.x, area.x + SHELF_BOX_BORDER);
                assert_eq!(row.w, area.w - 2 * SHELF_BOX_BORDER);
                assert_eq!(hit.x, area.x);
                assert_eq!(hit.w, area.w);
                assert_eq!(hit.y, row.y);
                assert_eq!(hit.h, row_h);
                if i > 0 {
                    let divider = geom.dividers[i - 1];
                    assert_eq!(divider.h, SHELF_DIVIDER_H);
                    assert_eq!(divider.h, SHELF_BOX_BORDER, "same 2 px thickness");
                    assert_eq!(divider.x, geom.box_rect.x, "reaches left border");
                    assert_eq!(divider.w, geom.box_rect.w, "reaches right border");
                    assert_eq!(divider.bottom(), row.y, "no gap/overlap before row");
                    assert_eq!(divider.y, geom.rows[i - 1].bottom());
                }
            }
            assert_eq!(
                geom.box_rect.h,
                (geom.rows[rows - 1].bottom() - geom.box_rect.y) + SHELF_BOX_BORDER,
                "uniform border at both ends"
            );
        }

        let base = all_spec(device_metrics());
        let l3 = layout_home(&base);
        let l2 = layout_home(&HomeSpec {
            shelf_rows: 2,
            ..base
        });
        let l1 = layout_home(&HomeSpec {
            shelf_rows: 1,
            ..base
        });
        let l0 = layout_home(&HomeSpec {
            shelf_rows: 0,
            ..base
        });
        assert!(l3.fits && l2.fits && l1.fits && l0.fits);
        assert_eq!(
            (l3.shelf_rows, l2.shelf_rows, l1.shelf_rows, l0.shelf_rows),
            (3, 2, 1, 0)
        );
        assert!(l3.total_h > l2.total_h && l2.total_h > l1.total_h && l1.total_h > l0.total_h);
        assert_eq!(l0.list.h, shelf_empty_height(25));
        let huge = layout_home(&HomeSpec {
            metrics: Metrics::new(466, 788, 44, 32),
            degraded: true,
            ..all_spec(Metrics::new(466, 788, 44, 32))
        });
        assert_eq!(huge.shelf_rows, 2);

        let row = RectI::new(29, 0, 422, 57);
        let (tx, tw, sw, px) = shelf_text_metrics(row, 0);
        assert_eq!(tx, 29 + SHELF_ROW_PAD + SHELF_LEADING_W);
        assert_eq!(tw, row.right() - SHELF_ROW_PAD - tx);
        assert_eq!(sw, tw);
        assert_eq!(px, row.right() - SHELF_ROW_PAD);
        let progress_w = 59;
        let (tx2, tw2, sw2, px2) = shelf_text_metrics(row, progress_w);
        assert_eq!(tx2, tx);
        assert_eq!(px2, row.right() - SHELF_ROW_PAD - progress_w);
        assert_eq!(px2 + progress_w, row.right() - SHELF_ROW_PAD);
        assert_eq!(tw2, px2 - SHELF_PROGRESS_GAP - tx2);
        assert_eq!(sw2, row.right() - SHELF_ROW_PAD - tx);
        assert!(tw2 > 0 && tw2 < tw);
        assert!(tx2 + tw2 + SHELF_PROGRESS_GAP == px2);
        assert!(px2 >= tx2);
    }

    #[test]
    fn degraded_and_large_metrics_compact_then_drop_shelf_rows() {
        let degraded = layout_home(&HomeSpec {
            degraded: true,
            ..all_spec(device_metrics())
        });
        assert_eq!(degraded.shelf_rows, 3);
        assert!(degraded.fits);
        assert!(degraded.total_h <= 788);
        let degraded_box = shelf_box_geometry(degraded.list, 3, degraded.shelf_row_h);
        assert_eq!(
            degraded.deck.y - degraded_box.box_rect.bottom(),
            degraded.inter_gap
        );
        let degraded_tabs = shelf_tabs_geometry_with_inset(degraded.tabs, degraded.tabs_top_inset);
        assert!(
            degraded_tabs.outer.y - degraded.stats.bottom()
                == degraded.stats.y - degraded.hero.bottom()
        );
        assert!(degraded.tabs.y >= degraded.stats.bottom());

        let huge_metrics = Metrics::new(466, 788, 44, 32);
        let huge = HomeSpec {
            metrics: huge_metrics,
            degraded: true,
            ..all_spec(huge_metrics)
        };
        let fallback = layout_home(&huge);
        assert_eq!(fallback.shelf_rows, 2);
    }

    #[test]
    fn hidden_modules_shrink_total_and_keep_shortcuts() {
        let mut spec = all_spec(golden_metrics());
        spec.modules = 0;
        let focus = layout_home(&spec);
        assert!(focus.stats.empty() && focus.library.empty());
        assert!(!focus.entries.empty());
        assert!(!focus.hero.empty());
        assert!(focus.total_h < 500);
    }

    #[test]
    fn shortcut_row_counts_and_equal_full_width_tiles() {
        assert_eq!(shortcut_row_counts(1), (1, 0));
        assert_eq!(shortcut_row_counts(4), (4, 0));
        assert_eq!(shortcut_row_counts(5), (3, 2));
        assert_eq!(shortcut_row_counts(6), (3, 3));
        assert_eq!(shortcut_row_counts(7), (4, 3));
        assert_eq!(shortcut_row_counts(8), (4, 4));
        assert_eq!(shortcut_row_counts(12), (4, 4));
        for width in [440, 426, 478] {
            let deck = RectI::new(20, 600, width, 136);
            for n in 1..=8 {
                let (tiles, count) = shortcut_tiles(deck, 64, n);
                assert_eq!(count, n);
                let (r1, r2) = shortcut_row_counts(n);
                assert_eq!(r1 + r2, n);
                let expected = match n {
                    1 => (1, 0),
                    2 => (2, 0),
                    3 => (3, 0),
                    4 => (4, 0),
                    5 => (3, 2),
                    6 => (3, 3),
                    7 => (4, 3),
                    8 => (4, 4),
                    _ => (0, 0),
                };
                assert_eq!((r1, r2), expected, "row split for N={n}");
                let rows = if r2 == 0 { 1 } else { 2 };
                for row in 0..rows {
                    let start = if row == 0 { 0 } else { r1 };
                    let cnt = if row == 0 { r1 } else { r2 };
                    let tw = tiles[start].w;
                    assert!(tw >= 56, "touch width {tw}");
                    assert_eq!(tiles[start].h, 64);
                    for i in 0..cnt {
                        let t = tiles[start + i];
                        assert_eq!(t.w, tw, "equal row width");
                        assert_eq!(t.h, 64);
                    }
                    let total = cnt as i32 * tw
                        + (cnt as i32 - 1).max(0)
                            * (tiles[start + 1].x - tiles[start].right()).max(0);
                    if cnt == 1 {
                        assert_eq!(tiles[start].w, width);
                    } else {
                        let gap = tiles[start + 1].x - tiles[start].right();
                        assert!(gap >= SHORTCUT_GAP);
                        assert_eq!(total, width);
                    }
                }
                if rows == 2 {
                    assert_eq!(tiles[r1].y, tiles[0].y + tiles[0].h + SHORTCUT_ROW_GAP);
                    if n == 5 {
                        assert_eq!((r1, r2), (3, 2));
                        assert!(tiles[3].w > tiles[0].w, "3+2 row2 wider");
                    }
                }
            }
        }
        let mut base = all_spec(device_metrics());
        base.entry_rows = 1;
        let one = layout_home(&base);
        let two = layout_home(&HomeSpec {
            entry_rows: 2,
            ..base
        });
        assert_eq!(
            two.total_h - one.total_h,
            two.deck_tile_h + SHORTCUT_ROW_GAP
        );
        assert!(one.fits);
    }

    #[test]
    fn shortcut_boxed_geometry_compacts_and_divides_rows() {
        for (metrics, widths) in [
            (device_metrics(), [426, 422, 478]),
            (golden_metrics(), [440, 436, 478]),
        ] {
            let box_row_h = shortcut_box_row_h(metrics.small_lh);
            for width in widths {
                let deck = RectI::new(20, 600, width, 200);
                for n in 1..=8 {
                    let (r1, r2) = shortcut_row_counts(n);
                    let rows: usize = if r2 == 0 { 1 } else { 2 };
                    let unboxed_h = rows as i32 * 64.max(32 + 2 + metrics.small_lh + 10)
                        + (rows as i32 - 1) * SHORTCUT_ROW_GAP;
                    let geom = shortcut_box_geometry(deck, box_row_h, n);
                    assert_eq!(geom.tile_count, n);
                    assert_eq!(geom.box_rect.x, deck.x);
                    assert_eq!(geom.box_rect.w, width);
                    assert_eq!(geom.box_rect.y, deck.y);
                    let box_h = shortcut_box_height(rows, box_row_h);
                    assert_eq!(geom.box_rect.h, box_h);
                    assert!(
                        box_h < unboxed_h,
                        "boxed height {box_h} vs unboxed {unboxed_h}"
                    );
                    assert_eq!(
                        geom.col_divider_count,
                        r1.saturating_sub(1) + r2.saturating_sub(1)
                    );
                    assert_eq!(geom.row_divider.is_some(), rows == 2);
                    if let Some(rule) = geom.row_divider {
                        assert_eq!(rule.x, deck.x);
                        assert_eq!(rule.w, width);
                        assert_eq!(rule.h, SHORTCUT_DIVIDER);
                        assert_eq!(rule.y, geom.tiles[r1].y - SHORTCUT_DIVIDER);
                        assert_eq!(rule.bottom(), geom.tiles[r1].y);
                    }
                    let mut divider_index = 0usize;
                    for row in 0..rows {
                        let (start, count) = if row == 0 { (0, r1) } else { (r1, r2) };
                        let tw = geom.tiles[start].w;
                        assert!(tw >= 56 || width < 400, "touch width {tw}");
                        if row == 0 {
                            assert_eq!(geom.tiles[start].y, deck.y + SHORTCUT_BOX_BORDER);
                        } else {
                            assert_eq!(
                                geom.tiles[start].y,
                                geom.tiles[0].y + box_row_h + SHORTCUT_DIVIDER
                            );
                        }
                        assert_eq!(geom.tiles[start].h, box_row_h);
                        for i in 0..count {
                            let tile = geom.tiles[start + i];
                            assert_eq!(tile.w, tw, "equal width row {row} n={n}");
                            assert_eq!(tile.h, box_row_h);
                            assert!(tile.x >= deck.x + SHORTCUT_BOX_BORDER);
                            assert!(tile.right() <= deck.right() - SHORTCUT_BOX_BORDER);
                            if i > 0 {
                                let prev = geom.tiles[start + i - 1];
                                let div = geom.col_dividers[divider_index];
                                assert_eq!(div.x, prev.right());
                                assert_eq!(div.w, SHORTCUT_DIVIDER);
                                assert_eq!(div.y, tile.y);
                                assert_eq!(div.h, box_row_h);
                                assert_eq!(tile.x, div.right());
                                divider_index += 1;
                            }
                        }
                        let total =
                            count as i32 * tw + (count as i32 - 1).max(0) * SHORTCUT_DIVIDER;
                        let inner_w = width - 2 * SHORTCUT_BOX_BORDER;
                        assert!(total <= inner_w);
                        assert!(inner_w - total < count as i32);
                    }
                }
            }
            let mut spec = all_spec(metrics);
            spec.entry_rows = 2;
            let unboxed = layout_home(&spec);
            let boxed = layout_home(&HomeSpec {
                shortcuts_boxed: true,
                ..spec
            });
            assert!(boxed.shortcuts_boxed);
            assert_eq!(boxed.deck.w, unboxed.deck.w);
            assert!(boxed.deck.h < unboxed.deck.h);
            assert_eq!(
                unboxed.deck.h - boxed.deck.h,
                2 * (unboxed.deck_tile_h - unboxed.deck_box_row_h) + SHORTCUT_ROW_GAP
                    - 2 * SHORTCUT_BOX_BORDER
                    - SHORTCUT_DIVIDER
            );
            assert_eq!(
                unboxed.total_h - boxed.total_h,
                unboxed.deck.h - boxed.deck.h
            );
            spec.entry_rows = 1;
            let unboxed1 = layout_home(&spec);
            let boxed1 = layout_home(&HomeSpec {
                shortcuts_boxed: true,
                ..spec
            });
            assert!(boxed1.deck.h < unboxed1.deck.h);
            assert!(boxed1.total_h < unboxed1.total_h);
        }
    }

    #[test]
    fn entry_scroll_math() {
        assert_eq!(entries_content_height(8, 60, 4), 508);
        assert_eq!(max_scroll(744, 608), 136);
        assert_eq!(clamp_scroll(200, 744, 608), 136);
        assert_eq!(clamp_scroll(-5, 744, 608), 0);
        assert_eq!(scroll_to_show(620, 680, 608, 0), 72);
        assert_eq!(scroll_to_show(40, 100, 608, 72), 40);
        assert_eq!(scroll_to_show(200, 260, 608, 0), 0);
    }
}
