//! Segmented pill tab geometry and drawing generic over segment count:
//! 56 px touch row; visual outer pill 40 px centred vertically (or inset by
//! the caller); segments inset 4 px inside the outer outline so the active
//! solid-black inner pill has a clean paper gap inside the ink border.
//! Focus rings and active states are solid ink/paper only, never grey/dither.

use xpui::{Font, Ink, Point, Renderer, Shape};

use crate::geometry::{RectI, inset_rect, rect};
use crate::glyph::{draw_centered, draw_text, draw_text_raw, outline_rounded};

/// 56 px touch/hit row height below the visual pill.
pub const ROW_H: i32 = 56;
/// Visual outer pill height inside the 56 px touch row.
pub const PILL_H: i32 = 40;
/// Inner segment inset inside the outer outline.
pub const INSET: i32 = 4;

/// Segmented tab geometry: one 2 px outlined outer pill (`h=40`) inside the
/// 56 px touch row, with `N` equal inner segments inset by 4 px for the
/// active solid-black inner pill. Touch hit rects keep the full 56 px row
/// height while preserving segment x spans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabsGeometry<const N: usize> {
    pub outer: RectI,
    pub segments: [RectI; N],
    pub hits: [RectI; N],
}

/// Segmented pill geometry whose visual pill top sits `top_inset` below the
/// hit row top (the rest of the 40 px pill sits above the bottom of the
/// 56 px hit row). Lets callers align visual gaps while keeping full 56 px
/// non-overlapping hit rects.
#[inline]
pub fn tabs_geometry_with_inset<const N: usize>(row: RectI, top_inset: i32) -> TabsGeometry<N> {
    tabs_geometry_count(row, N, top_inset)
}

/// Dynamic-count variant for callers with a configurable number of visible
/// tabs (1..=N): divides the inner area into `visible` equal segments and
/// leaves the remaining slots default/empty. `visible` is clamped to `0..=N`
/// so a bad count never overlaps segments or panics; `visible == 0` yields an
/// outer pill with no segments/hits. Hit rects keep the full row height.
#[inline]
pub fn tabs_geometry_count<const N: usize>(
    row: RectI,
    visible: usize,
    top_inset: i32,
) -> TabsGeometry<N> {
    let max_top = (row.h - PILL_H).max(0);
    let top_inset = top_inset.clamp(0, max_top);
    let outer = RectI::new(
        row.x,
        row.y + top_inset.min(row.h),
        row.w,
        PILL_H.min(row.h),
    );
    let inner = inset_rect(outer, INSET, INSET);
    let mut segments = [RectI::default(); N];
    let mut hits = [RectI::default(); N];
    let count = visible.min(N);
    if count > 0 {
        let width = inner.w.max(0);
        let count_i = count as i32;
        for i in 0..count {
            let index = i as i32;
            let start = inner.x + width * index / count_i;
            let end = if i + 1 == count {
                inner.x + width
            } else {
                inner.x + width * (index + 1) / count_i
            };
            let segment = RectI::new(start, inner.y, (end - start).max(0), inner.h);
            segments[i] = segment;
            hits[i] = RectI::new(segment.x, row.y, segment.w, row.h);
        }
    }
    TabsGeometry {
        outer,
        segments,
        hits,
    }
}

/// Centred variant: the 40 px visual pill is vertically centred in the
/// 56 px row.
#[inline]
pub fn tabs_geometry<const N: usize>(row: RectI) -> TabsGeometry<N> {
    tabs_geometry_with_inset(row, (row.h - PILL_H).max(0) / 2)
}

/// Sort direction marker drawn inside the active tab's solid-black inner
/// pill: `Ascending` is an up triangle, `Descending` a down triangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabDirection {
    Ascending,
    Descending,
}

/// Draws a segmented pill tab control: 2 px outlined outer pill, one solid
/// black inner pill (`radius 14`) under the active segment with white text,
/// inactive segments on paper with black text, and solid ink/paper focus
/// rings inset 3 px (active) or 2 px (inactive). `labels` are the fitted
/// labels chosen by the caller for each segment. Existing Bento callers use
/// this exact no-marker form; see [`draw_tabs_with_direction`] for an active
/// sort-direction triangle.
#[inline]
pub fn draw_tabs<const N: usize>(
    geometry: &TabsGeometry<N>,
    labels: &[&str],
    font: Font,
    active: usize,
    focused: Option<usize>,
) {
    draw_tabs_with_direction(geometry, labels, font, active, focused, None);
}

/// Extended tab draw matching Library's RoundedRaff strip: the active solid
/// black pill may carry a white 10 px sort-direction triangle (with the
/// label + triangle group centred, like the old Library tab strip); inactive
/// labels stay centred. Focus rings remain white inset 3 px on the active
/// pill and black inset 2 px on an inactive segment; never grey/dither.
/// `direction` only marks the active segment.
#[inline]
pub fn draw_tabs_with_direction<const N: usize>(
    geometry: &TabsGeometry<N>,
    labels: &[&str],
    font: Font,
    active: usize,
    focused: Option<usize>,
    direction: Option<TabDirection>,
) {
    // Radius 18/14 keeps the pill look while staying just below the capsule
    // heuristic (the real 56 px hit rects are declared by the caller).
    outline_rounded(geometry.outer, 18, 2, Ink::Black, Ink::White);
    for (i, segment) in geometry.segments.iter().enumerate() {
        // Dynamic-count geometry leaves unused segments empty: draw nothing
        // there even if the caller passed labels for hidden tabs.
        if segment.w <= 0 || segment.h <= 0 {
            continue;
        }
        let label = labels.get(i).copied().unwrap_or("");
        let is_active = i == active;
        let is_focused = focused == Some(i);
        if is_active {
            Renderer::fill_shape(rect(*segment), Shape::Rounded(14), Ink::Black);
            if is_focused {
                outline_rounded(inset_rect(*segment, 3, 3), 11, 2, Ink::White, Ink::Black);
            }
            match direction {
                None => draw_centered(*segment, label, font, Ink::White),
                Some(arrow) => {
                    let indicator = 10;
                    let natural = font.text_width(label);
                    let avail = (segment.w - indicator).max(4);
                    let shown_w = natural.min(avail);
                    let total = shown_w + indicator;
                    let start_x = segment.x + (segment.w - total) / 2;
                    let text_y = segment.y + (segment.h - font.line_height()) / 2;
                    if natural <= avail {
                        draw_text_raw(start_x, text_y, label, font, Ink::White);
                    } else {
                        draw_text(start_x, text_y, label, font, avail, Ink::White);
                    }
                    let tri_x = start_x + shown_w + 2;
                    let tri_y = segment.y + segment.h / 2;
                    match arrow {
                        TabDirection::Descending => {
                            Renderer::fill_triangle(
                                Point::new(tri_x, tri_y - 3),
                                Point::new(tri_x + 8, tri_y - 3),
                                Point::new(tri_x + 4, tri_y + 3),
                                Ink::White,
                            );
                        }
                        TabDirection::Ascending => {
                            Renderer::fill_triangle(
                                Point::new(tri_x + 4, tri_y - 3),
                                Point::new(tri_x, tri_y + 3),
                                Point::new(tri_x + 8, tri_y + 3),
                                Ink::White,
                            );
                        }
                    }
                }
            }
        } else {
            if is_focused {
                outline_rounded(inset_rect(*segment, 2, 2), 12, 2, Ink::Black, Ink::White);
            }
            draw_centered(*segment, label, font, Ink::Black);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_exact_division<const N: usize>(width: i32) {
        let row = RectI::new(20, 100, width, ROW_H);
        let tabs = tabs_geometry::<N>(row);
        assert_eq!(tabs.outer.x, row.x);
        assert_eq!(tabs.outer.w, row.w);
        assert_eq!(tabs.outer.h, PILL_H);
        assert_eq!(tabs.outer.y, row.y + (ROW_H - PILL_H) / 2);
        let inner_x = tabs.outer.x + INSET;
        let inner_w = tabs.outer.w - 2 * INSET;
        assert_eq!(tabs.segments[0].x, inner_x);
        assert_eq!(tabs.segments[N - 1].right(), inner_x + inner_w);
        for i in 0..N {
            let expected_x = inner_x + inner_w * i as i32 / N as i32;
            let expected_end = if i + 1 == N {
                inner_x + inner_w
            } else {
                inner_x + inner_w * (i as i32 + 1) / N as i32
            };
            assert_eq!(tabs.segments[i].x, expected_x, "segment {i} x");
            assert_eq!(tabs.segments[i].w, expected_end - expected_x);
            assert_eq!(tabs.segments[i].y, tabs.outer.y + INSET);
            assert_eq!(tabs.segments[i].h, PILL_H - 2 * INSET);
            if i > 0 {
                assert_eq!(tabs.segments[i - 1].right(), tabs.segments[i].x);
            }
            let hit = tabs.hits[i];
            assert_eq!(hit.x, tabs.segments[i].x);
            assert_eq!(hit.w, tabs.segments[i].w);
            assert_eq!(hit.y, row.y);
            assert_eq!(hit.h, ROW_H);
            assert!(hit.h >= 56);
        }
    }

    fn assert_dynamic_count<const N: usize>(width: i32, visible: usize) {
        let row = RectI::new(20, 100, width, ROW_H);
        let tabs = tabs_geometry_count::<N>(row, visible, 0);
        let inner_x = tabs.outer.x + INSET;
        let inner_w = tabs.outer.w - 2 * INSET;
        let count = visible.min(N);
        assert_eq!(tabs.segments[count - 1].right(), inner_x + inner_w);
        for i in 0..count {
            let expected_x = inner_x + inner_w * i as i32 / count as i32;
            let expected_end = if i + 1 == count {
                inner_x + inner_w
            } else {
                inner_x + inner_w * (i as i32 + 1) / count as i32
            };
            assert_eq!(tabs.segments[i].x, expected_x, "N={N} v={visible} seg {i}");
            assert_eq!(tabs.segments[i].w, expected_end - expected_x);
            assert_eq!(tabs.hits[i].x, tabs.segments[i].x);
            assert_eq!(tabs.hits[i].w, tabs.segments[i].w);
            assert_eq!(tabs.hits[i].y, row.y);
            assert_eq!(tabs.hits[i].h, ROW_H);
            assert!(tabs.hits[i].h >= 56);
            if i > 0 {
                assert_eq!(tabs.segments[i - 1].right(), tabs.segments[i].x);
                assert_eq!(tabs.hits[i - 1].right(), tabs.hits[i].x);
            }
        }
        for i in count..N {
            assert_eq!(tabs.segments[i], RectI::default());
            assert_eq!(tabs.hits[i], RectI::default());
        }
    }

    #[test]
    fn four_tabs_dynamic_visible_count_and_clamp() {
        for width in [426, 440, 423, 425, 427] {
            for visible in 1..=4 {
                assert_dynamic_count::<4>(width, visible);
            }
        }
        let row = RectI::new(20, 100, 426, ROW_H);
        let clamped = tabs_geometry_count::<4>(row, 9, 8);
        let full = tabs_geometry_count::<4>(row, 4, 8);
        assert_eq!(clamped, full);
        let zero = tabs_geometry_count::<4>(row, 0, 0);
        assert_eq!(zero.segments, [RectI::default(); 4]);
        assert_eq!(zero.hits, [RectI::default(); 4]);
        assert_eq!(zero.outer.h, PILL_H);
    }

    #[test]
    fn two_and_three_segments_divide_exactly() {
        for width in [426, 440, 423, 425, 427] {
            assert_exact_division::<2>(width);
            assert_exact_division::<3>(width);
        }
        let row = RectI::new(20, 100, 422, ROW_H);
        let inset = tabs_geometry_with_inset::<3>(row, 8);
        assert_eq!(inset.outer.y, row.y + 8);
        assert_eq!(inset.hits[0].y, row.y);
        assert_eq!(inset.hits[2].h, ROW_H);
        let clamped = tabs_geometry_with_inset::<3>(row, 999);
        assert_eq!(clamped.outer.y, row.y + ROW_H - PILL_H);
    }
}
