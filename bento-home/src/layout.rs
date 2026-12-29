//! Layout arithmetic for Bento Home, kept pure so the host unit tests can
//! check module totals, compaction order, shelf-row fallback, paging/scroll
//! limits and the cover frames without an XPUI host.

pub const MARGIN: i32 = 20;
pub const MIN_TOUCH: i32 = 56;
/// Native CrossPoint header status strip (`BaseTheme` constants): top 10 from
/// the panel edge, 20 px tall, 22 px edge inset. The app's safe area starts
/// `inset_top` below the panel edge, so its own y is 10 - inset_top.
pub const STATUS_TOP: i32 = 10;
pub const STATUS_HEIGHT: i32 = 20;
pub const STATUS_INSET: i32 = 22;
/// Shortcut grid gaps (row gap 8; minimum horizontal gap 8; a row may widen
/// its equal gaps by a pixel or two so equal-width tiles fill the width).
pub const SHORTCUT_GAP: i32 = 8;
pub const SHORTCUT_ROW_GAP: i32 = 8;
pub const MAX_SHORTCUTS: usize = 8;
pub const SHELF_TABS_H: i32 = 56;
/// Segmented shelf tab control: 56 px touch row; visual outer pill 40 px
/// centred vertically; segments inset 4 px inside the outer outline so the
/// active black inner pill has a clean paper gap inside the ink border.
pub const SHELF_TAB_PILL_H: i32 = 40;
pub const SHELF_TAB_INSET: i32 = 4;
/// Boxed shelf list: one 2 px rounded outer outline (~15 radius), full-width
/// 2 px internal rules edge-to-edge, no inter-row gaps. Row height keeps a
/// 56 px touch floor; the box adds the outer border and separators.
pub const SHELF_BOX_BORDER: i32 = 2;
pub const SHELF_BOX_RADIUS: i32 = 15;
pub const SHELF_DIVIDER_H: i32 = 2;
/// Space between the 56 px shelf-tab hit row and the boxed list / degraded
/// note; kept small so the module's outer spacing can be larger and equal.
pub const SHELF_TAB_LIST_GAP: i32 = 2;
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
/// 20x26 flame glyph height; part of the value line's vertical budget.
pub const PULSE_FLAME_H: i32 = 26;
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
pub const HERO_COVER_W: i32 = 88;
pub const HERO_COVER_H: i32 = 132;
pub const STRIP_COVER_W: i32 = 64;
pub const STRIP_COVER_H: i32 = 96;
pub const COVER_FRAME: i32 = 2;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectI {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> RectI {
        RectI { x, y, w, h }
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

/// Shared status-strip rect for Home, Customize, Stats and the skeleton:
/// native 22 px side inset, strip top at native `STATUS_TOP` in panel space.
pub fn status_rect(screen_w: i32, inset_top: i32) -> RectI {
    let screen_w = screen_w.max(0);
    let inset = STATUS_INSET.min(screen_w / 2).max(0);
    RectI::new(
        inset,
        (STATUS_TOP - inset_top.max(0)).max(0),
        (screen_w - 2 * inset).max(0),
        STATUS_HEIGHT,
    )
}

/// Splits `area` into three contiguous equal columns at `w/3` and `2w/3`
/// (integer remainder stays in later columns).
pub fn three_zones(area: RectI) -> [RectI; 3] {
    let x = area.x;
    let y = area.y;
    let w = area.w.max(0);
    let h = area.h;
    let b1 = x + w / 3;
    let b2 = x + (w * 2) / 3;
    [
        RectI::new(x, y, (b1 - x).max(0), h),
        RectI::new(b1, y, (b2 - b1).max(0), h),
        RectI::new(b2, y, (x + w - b2).max(0), h),
    ]
}

/// Segmented shelf-tab geometry: one 2 px outlined outer pill (`h=40`)
/// inside the 56 px touch row, with three equal inner segments inset by
/// 4 px for the active solid-black inner pill. Touch hit rects keep the full
/// 56 px row height while preserving segment x spans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShelfTabsGeometry {
    pub outer: RectI,
    pub segments: [RectI; 3],
    pub hits: [RectI; 3],
}

/// Minimum gap between a previous section and the next control's hit rect so
/// no touch targets overlap even when the visual pill is aligned tightly.
const SECTION_HIT_GAP: i32 = 2;

/// Home shelf-tab geometry whose visual pill top sits `top_inset` below the
/// hit row top (the rest of the 40 px pill sits above the bottom of the
/// 56 px hit row). Lets Home align the visual hero→strip and strip→library
/// gaps while keeping full 56 px non-overlapping hit rects.
pub fn shelf_tabs_geometry_with_inset(row: RectI, top_inset: i32) -> ShelfTabsGeometry {
    let max_top = (row.h - SHELF_TAB_PILL_H).max(0);
    let top_inset = top_inset.clamp(0, max_top);
    let outer = RectI::new(
        row.x,
        row.y + top_inset.min(row.h),
        row.w,
        SHELF_TAB_PILL_H.min(row.h),
    );
    let inner = RectI::new(
        outer.x + SHELF_TAB_INSET,
        outer.y + SHELF_TAB_INSET,
        (outer.w - 2 * SHELF_TAB_INSET).max(0),
        (outer.h - 2 * SHELF_TAB_INSET).max(0),
    );
    let segments = three_zones(inner);
    let hits = [
        RectI::new(segments[0].x, row.y, segments[0].w, row.h),
        RectI::new(segments[1].x, row.y, segments[1].w, row.h),
        RectI::new(segments[2].x, row.y, segments[2].w, row.h),
    ];
    ShelfTabsGeometry {
        outer,
        segments,
        hits,
    }
}

/// Centred variant used by Preview/Customize-style rows: the 40 px visual
/// pill is vertically centred in the 56 px row.
pub fn shelf_tabs_geometry(row: RectI) -> ShelfTabsGeometry {
    shelf_tabs_geometry_with_inset(row, (row.h - SHELF_TAB_PILL_H).max(0) / 2)
}

/// Two-column segmented pill geometry for the Customize Modules / Shortcuts
/// tabs: same visual 40 px outlined outer pill inside a 56 px touch row with
/// 4 px inner inset segments and equal heights/widths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CustomizeTabsGeometry {
    pub outer: RectI,
    pub segments: [RectI; 2],
    pub hits: [RectI; 2],
}

pub fn customize_tabs_geometry(row: RectI) -> CustomizeTabsGeometry {
    let outer = RectI::new(
        row.x,
        row.y + (row.h - SHELF_TAB_PILL_H).max(0) / 2,
        row.w,
        SHELF_TAB_PILL_H.min(row.h),
    );
    let inner = RectI::new(
        outer.x + SHELF_TAB_INSET,
        outer.y + SHELF_TAB_INSET,
        (outer.w - 2 * SHELF_TAB_INSET).max(0),
        (outer.h - 2 * SHELF_TAB_INSET).max(0),
    );
    let mid = inner.x + inner.w / 2;
    let segments = [
        RectI::new(inner.x, inner.y, (mid - inner.x).max(0), inner.h),
        RectI::new(mid, inner.y, (inner.x + inner.w - mid).max(0), inner.h),
    ];
    let hits = [
        RectI::new(segments[0].x, row.y, segments[0].w, row.h),
        RectI::new(segments[1].x, row.y, segments[1].w, row.h),
    ];
    CustomizeTabsGeometry {
        outer,
        segments,
        hits,
    }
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

pub const MODULE_BOOK: u8 = 1;
pub const MODULE_STATS: u8 = 2;
pub const MODULE_LIBRARY: u8 = 4;
pub const MODULES_ALL: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeSpec {
    pub metrics: Metrics,
    pub modules: u8,
    pub has_book: bool,
    pub degraded: bool,
    /// Reserved library rows: max rows across all three shelves, 0..=3.
    pub shelf_rows: u8,
    /// Shortcut rows (1 for up to 4 visible, 2 for 5..8; skeleton uses 2).
    pub entry_rows: u8,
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
    pub header: RectI,
    pub hero: RectI,
    pub stats: RectI,
    pub library: RectI,
    pub entries: RectI,
    pub hero_cover: RectI,
    pub tabs: RectI,
    pub list: RectI,
    pub deck: RectI,
    pub shelf_row_h: i32,
    pub deck_tile_h: i32,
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
        inter_gap: 16,
        inner_gap: 4,
        hero_pad: 8,
    },
    Level {
        top: 6,
        bottom: 8,
        inter_gap: 10,
        inner_gap: 3,
        hero_pad: 7,
    },
    Level {
        top: 6,
        bottom: 8,
        inter_gap: 6,
        inner_gap: 2,
        hero_pad: 6,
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
    let status_h = m.small_lh;
    let header_h = MIN_TOUCH.max(m.body_lh + 2 + m.small_lh);
    let hero_h = if spec.has_book {
        (HERO_COVER_H + 2 * COVER_FRAME + 2 * cfg.hero_pad)
            .max(2 * cfg.hero_pad + m.small_lh + m.body_lh + m.small_lh + 10 + 8)
    } else {
        88.max(2 * cfg.hero_pad + m.body_lh + 2 + m.small_lh)
    };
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
    let entry_rows = spec.entry_rows.min(2) as i32;
    let deck_h = if entry_rows == 0 {
        0
    } else {
        entry_rows * deck_tile_h + (entry_rows - 1) * SHORTCUT_ROW_GAP
    };
    let entries_h = deck_h;

    let x = m.content_x;
    let w = m.content_w;
    let mut y = cfg.top;
    let status = status_rect(m.screen_w, m.inset_top);
    y += status_h + 4;
    let header = RectI::new(x, y, w, header_h);
    y += header_h;

    let mut hero = RectI::default();
    let mut stats = RectI::default();
    let mut library = RectI::default();
    let mut tabs_top_inset = 0;
    if spec.modules & MODULE_BOOK != 0 {
        y += cfg.inter_gap;
        hero = RectI::new(x, y, w, hero_h);
        y += hero_h;
    }
    if spec.modules & MODULE_STATS != 0 {
        y += cfg.inter_gap;
        stats = RectI::new(x, y, w, stats_h);
        y += stats_h;
    }
    if spec.modules & MODULE_LIBRARY != 0 {
        // Align the visual shelf-tab pill top to the same gap as the
        // hero→strip border gap: the pill normally sits 8 px inside the
        // 56 px hit row, so pull the row up by that inset while leaving a
        // 2 px hit-rect clearance (compact levels use a smaller top inset).
        let centered_inset = (SHELF_TABS_H - SHELF_TAB_PILL_H) / 2;
        tabs_top_inset = centered_inset.min((cfg.inter_gap - SECTION_HIT_GAP).max(0));
        let row_y = y + cfg.inter_gap - tabs_top_inset;
        library = RectI::new(x, row_y, w, library_h);
        y = library.bottom();
    }
    y += cfg.inter_gap;
    let entries = RectI::new(x, y, w, entries_h);
    y += entries_h;
    let total_h = y + cfg.bottom;

    let hero_cover = if !hero.empty() {
        RectI::new(
            hero.x + cfg.hero_pad + COVER_FRAME,
            hero.y + (hero.h - (HERO_COVER_H + 2 * COVER_FRAME)) / 2 + COVER_FRAME,
            HERO_COVER_W,
            HERO_COVER_H,
        )
    } else {
        RectI::default()
    };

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
        hero_pad: cfg.hero_pad,
        stats_h,
        tabs_top_inset,
        status,
        header,
        hero,
        stats,
        library,
        entries,
        hero_cover,
        tabs,
        list,
        deck,
        shelf_row_h,
        deck_tile_h,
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

    fn device_metrics() -> Metrics {
        // Real firmware UI_12/UI_10 advanceY (30 / 25 px), X4 Pro safe-area
        // top inset 9 px (panel status top 10 = app y 1).
        Metrics::new(466, 788, 30, 25).with_inset_top(9)
    }

    fn golden_metrics() -> Metrics {
        Metrics::new(480, 800, 34, 18)
    }

    #[test]
    fn reference_device_and_golden_fit() {
        let all = HomeSpec {
            metrics: device_metrics(),
            modules: MODULES_ALL,
            has_book: true,
            degraded: false,
            shelf_rows: 3,
            entry_rows: 2,
        };
        let layout = layout_home(&all);
        assert_eq!(layout.level, 0);
        assert_eq!(layout.shelf_rows, 3);
        assert_eq!(layout.status, RectI::new(22, 1, 422, 20));
        assert_eq!(layout.total_h, 764);
        assert_eq!(layout.stats_h, pulse_strip_height(30, 25));
        assert_eq!(layout.stats_h, 67);
        assert_eq!(layout.inter_gap, 16);
        assert!(layout.fits);
        assert_eq!(layout.hero.h, 152);
        assert_eq!(layout.hero_cover.w, 88);
        assert_eq!(layout.hero_cover.h, 132);

        let golden = layout_home(&HomeSpec {
            metrics: golden_metrics(),
            modules: MODULES_ALL,
            has_book: true,
            degraded: false,
            shelf_rows: 3,
            entry_rows: 2,
        });
        assert_eq!(golden.status, RectI::new(22, 10, 436, 20));
        assert_eq!(golden.total_h, 740);
        assert_eq!(golden.stats_h, pulse_strip_height(34, 18));
        assert_eq!(golden.stats_h, 64);
        assert!(golden.fits);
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
        // Last row's only arrow is the rightmost action; first row's only
        // arrow is also rightmost; middle rows show up then down.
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
            (
                "device standard",
                HomeSpec {
                    metrics: device_metrics(),
                    modules: MODULES_ALL,
                    has_book: true,
                    degraded: false,
                    shelf_rows: 3,
                    entry_rows: 2,
                },
            ),
            (
                "golden standard",
                HomeSpec {
                    metrics: golden_metrics(),
                    modules: MODULES_ALL,
                    has_book: true,
                    degraded: false,
                    shelf_rows: 3,
                    entry_rows: 2,
                },
            ),
            (
                "device compacted degraded",
                HomeSpec {
                    metrics: device_metrics(),
                    modules: MODULES_ALL,
                    has_book: true,
                    degraded: true,
                    shelf_rows: 3,
                    entry_rows: 2,
                },
            ),
            (
                "device library hidden",
                HomeSpec {
                    metrics: device_metrics(),
                    modules: MODULE_BOOK | MODULE_STATS,
                    has_book: true,
                    degraded: false,
                    shelf_rows: 3,
                    entry_rows: 2,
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
            // Value line + caption line + 2 px border on each side + 4 px
            // inner clearance above and below always fit inside the strip.
            let value_lh = spec.metrics.body_lh.max(PULSE_FLAME_H);
            let caption_lh = spec.metrics.small_lh;
            assert!(
                layout.stats_h
                    >= value_lh + caption_lh + 2 * PULSE_STRIP_BORDER + 2 * PULSE_STRIP_PAD,
                "{name}: strip {} < block {}+{}+borders/padding",
                layout.stats_h,
                value_lh,
                caption_lh
            );
            assert_eq!(
                layout.stats.w, spec.metrics.content_w,
                "{name}: full content width"
            );
            let pulse = pulse_strip_geometry(layout.stats);
            // Three contiguous equal zones cover the full strip width.
            assert_eq!(pulse.zones[0].x, layout.stats.x);
            assert_eq!(pulse.zones[0].y, layout.stats.y);
            assert_eq!(pulse.zones[0].h, layout.stats.h);
            assert_eq!(pulse.zones[2].right(), layout.stats.right());
            assert_eq!(pulse.zones[0].right(), pulse.zones[1].x);
            assert_eq!(pulse.zones[1].right(), pulse.zones[2].x);
            let widths = [pulse.zones[0].w, pulse.zones[1].w, pulse.zones[2].w];
            assert!(
                widths.iter().max().unwrap() - widths.iter().min().unwrap() <= 1,
                "{name}: equal zones {widths:?}"
            );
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
                // The hit row never overlaps the strip/previous section and
                // the visual pill top gap equals the hero→strip gap.
                if !layout.hero.empty() && !layout.stats.empty() {
                    assert!(layout.tabs.y >= layout.stats.bottom());
                    let visual_hero_gap = layout.stats.y - layout.hero.bottom();
                    let visual_library_gap = tabs.outer.y - layout.stats.bottom();
                    assert_eq!(
                        visual_library_gap, visual_hero_gap,
                        "{name}: hero→strip {visual_hero_gap} vs strip→library pill {visual_library_gap}"
                    );
                    assert_eq!(visual_hero_gap, layout.inter_gap);
                }
                let sw = [tabs.segments[0].w, tabs.segments[1].w, tabs.segments[2].w];
                assert!(
                    sw.iter().max().unwrap() - sw.iter().min().unwrap() <= 1,
                    "{name}: equal segments {sw:?}"
                );
                assert_eq!(tabs.segments[0].x, tabs.outer.x + SHELF_TAB_INSET);
                assert_eq!(
                    tabs.segments[2].right(),
                    tabs.outer.right() - SHELF_TAB_INSET
                );
                // Outer padding accounts for the small difference between the
                // strip's 1/3 and 2/3 dividers and segmented tab edges.
                let diffs = [
                    (pulse.dividers[0].x - tabs.segments[0].right()).abs(),
                    (pulse.dividers[1].x - tabs.segments[1].right()).abs(),
                ];
                assert!(
                    diffs[0] <= 4 && diffs[1] <= 4,
                    "{name}: divider/segment alignment {diffs:?}"
                );
            }
        }
        // Device standard safe-area check: level 0, 16 px equal module gaps,
        // 3 boxed shelf rows + 2 shortcut rows, 67 px strip, within 788 px.
        let device = layout_home(&HomeSpec {
            metrics: device_metrics(),
            modules: MODULES_ALL,
            has_book: true,
            degraded: false,
            shelf_rows: 3,
            entry_rows: 2,
        });
        assert_eq!(device.level, 0);
        assert_eq!(device.inter_gap, 16);
        assert_eq!(device.stats_h, pulse_strip_height(30, 25));
        assert_eq!(device.total_h, 764);
        assert!(device.fits);
        assert_eq!(device.shelf_rows, 3);
        assert_eq!(device.tabs_top_inset, 8);
        let device_tabs = shelf_tabs_geometry_with_inset(device.tabs, device.tabs_top_inset);
        assert_eq!(device_tabs.outer.y - device.stats.bottom(), 16);
        assert_eq!(device.stats.y - device.hero.bottom(), 16);
        assert!(device.tabs.y >= device.stats.bottom());
        let device_box = shelf_box_geometry(device.list, 3, device.shelf_row_h);
        assert_eq!(device.deck.y - device_box.box_rect.bottom(), 16);
        assert_eq!(device.deck.y, device.entries.y);
        let golden = layout_home(&HomeSpec {
            metrics: golden_metrics(),
            modules: MODULES_ALL,
            has_book: true,
            degraded: false,
            shelf_rows: 3,
            entry_rows: 2,
        });
        assert_eq!(golden.level, 0);
        assert_eq!(golden.stats_h, pulse_strip_height(34, 18));
        assert_eq!(golden.total_h, 740);
        assert!(golden.fits);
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

        // Max-across-shelves reserve: 3/2/1/0 row layouts shrink and fit;
        // the fallback 3->2 cap still works when styles need it.
        let base = HomeSpec {
            metrics: device_metrics(),
            modules: MODULES_ALL,
            has_book: true,
            degraded: false,
            shelf_rows: 3,
            entry_rows: 2,
        };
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
        assert_eq!(
            layout_home(&HomeSpec {
                metrics: Metrics::new(466, 788, 44, 32),
                modules: MODULES_ALL,
                has_book: true,
                degraded: true,
                shelf_rows: 3,
                entry_rows: 2,
            })
            .shelf_rows,
            2
        );

        // Plain progress reserves its measured width on the title line and
        // the title gets the remaining width with an 8 px gap.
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
        // Long titles ellipsize within tw2 and can never overlap progress.
        assert!(tx2 + tw2 + SHELF_PROGRESS_GAP == px2);
        assert!(px2 >= tx2);
    }

    #[test]
    fn customize_two_segment_pill_geometry_and_touch_targets() {
        for w in [426, 440] {
            let row = RectI::new(20, 100, w, SHELF_TABS_H);
            let tabs = customize_tabs_geometry(row);
            assert_eq!(tabs.outer.x, row.x);
            assert_eq!(tabs.outer.w, row.w);
            assert_eq!(tabs.outer.h, SHELF_TAB_PILL_H);
            assert_eq!(tabs.outer.y, row.y + (SHELF_TABS_H - SHELF_TAB_PILL_H) / 2);
            assert_eq!(tabs.segments[0].x, tabs.outer.x + SHELF_TAB_INSET);
            assert_eq!(
                tabs.segments[1].right(),
                tabs.outer.right() - SHELF_TAB_INSET
            );
            assert_eq!(tabs.segments[0].h, SHELF_TAB_PILL_H - 2 * SHELF_TAB_INSET);
            assert!((tabs.segments[0].w - tabs.segments[1].w).abs() <= 1);
            for i in 0..2 {
                assert_eq!(tabs.hits[i].x, tabs.segments[i].x);
                assert_eq!(tabs.hits[i].w, tabs.segments[i].w);
                assert_eq!(tabs.hits[i].y, row.y);
                assert_eq!(tabs.hits[i].h, SHELF_TABS_H);
                assert!(tabs.hits[i].h >= MIN_TOUCH);
            }
        }
    }

    #[test]
    fn degraded_device_compacts_then_drops_to_two_rows_only_if_needed() {
        let degraded = layout_home(&HomeSpec {
            metrics: device_metrics(),
            modules: MODULES_ALL,
            has_book: true,
            degraded: true,
            shelf_rows: 3,
            entry_rows: 2,
        });
        assert_eq!(degraded.shelf_rows, 3);
        assert_eq!(degraded.level, 1);
        assert_eq!(degraded.total_h, 759);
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

        let huge = HomeSpec {
            metrics: Metrics::new(466, 788, 44, 32),
            modules: MODULES_ALL,
            has_book: true,
            degraded: true,
            shelf_rows: 3,
            entry_rows: 2,
        };
        let fallback = layout_home(&huge);
        assert_eq!(fallback.shelf_rows, 2);
    }

    #[test]
    fn hidden_modules_shrink_total_and_keep_entries() {
        let focus = layout_home(&HomeSpec {
            metrics: golden_metrics(),
            modules: MODULE_BOOK,
            has_book: true,
            degraded: false,
            shelf_rows: 3,
            entry_rows: 2,
        });
        assert!(focus.stats.empty() && focus.library.empty());
        assert!(!focus.entries.empty());
        assert!(focus.total_h < 600);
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
                    // Full content width with equal gaps.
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
        // One-row Home is more compact than two rows.
        let base = HomeSpec {
            metrics: device_metrics(),
            modules: MODULES_ALL,
            has_book: true,
            degraded: false,
            shelf_rows: 3,
            entry_rows: 1,
        };
        let one = layout_home(&base);
        let two = layout_home(&HomeSpec {
            shelf_rows: 3,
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
    fn cover_frame_and_crop_math() {
        let frame = RectI::new(100, 100, 88, 132);
        // 3:4 cover (99x132): centre crop inside the 2:3 slot.
        let wide = cover_draw_rect(frame, 99, 132);
        assert_eq!(wide, RectI::new(94, 100, 99, 132));
        assert!(wide.x < frame.x && wide.right() > frame.right());
        // 2:3 cover: exact fit.
        assert_eq!(cover_draw_rect(frame, 88, 132), frame);
        assert_eq!(
            cover_draw_rect(RectI::new(0, 0, 64, 96), 72, 96),
            RectI::new(-4, 0, 72, 96)
        );
        assert_eq!(cover_buffer_cap(132), 1720);
        assert_eq!(cover_buffer_cap(96), 868);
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
