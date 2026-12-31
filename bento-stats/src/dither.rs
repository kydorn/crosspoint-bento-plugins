//! Pure 1-bit ordered dithering for Reading days heat cells: 2x2-pixel blocks
//! on a 4x4 tile aligned to the cell interior. Levels 1/2/3 are ~25%, ~50%
//! and ~75% ink drawn as solid black/white block fills (never grey): level 1
//! sparse 2x2 dots on a 4x4 grid, level 2 2x2 checkerboard, level 3 dense
//! inverse dots (black field with 2x2 white holes). No device calls.

pub const BLOCK: i32 = 2;

/// Whether block `(block_x, block_y)` of the cell interior is inked for `level`.
/// Levels 0 and unknown values are paper; edges are clipped by the renderer.
pub fn block_black(level: u8, block_x: i32, block_y: i32) -> bool {
    let bx = block_x.rem_euclid(2);
    let by = block_y.rem_euclid(2);
    match level {
        1 => bx == 0 && by == 0,
        2 => bx == by,
        3 => !(bx == 1 && by == 1),
        _ => false,
    }
}

/// Number of 2-pixel block columns/rows covering an interior span.
pub fn block_count(inner: i32) -> i32 {
    (inner.max(0) + BLOCK - 1) / BLOCK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn black_pixels(level: u8, inner: i32) -> i32 {
        let blocks = block_count(inner);
        let mut count = 0;
        for by in 0..blocks {
            let bh = BLOCK.min(inner - by * BLOCK);
            for bx in 0..blocks {
                let bw = BLOCK.min(inner - bx * BLOCK);
                if block_black(level, bx, by) {
                    count += bw * bh;
                }
            }
        }
        count
    }

    #[test]
    fn dither_levels_are_distinct_increasing_and_coherent() {
        assert!(!block_black(0, 0, 0));
        assert!(!block_black(9, 0, 0));
        assert_eq!(BLOCK, 2);
        assert_eq!(block_count(0), 0);
        assert_eq!(block_count(12), 6);
        // Tile repeats every 2 blocks (4 px) on both axes.
        for level in 1..=3 {
            for by in 0..4 {
                for bx in 0..4 {
                    assert_eq!(
                        block_black(level, bx, by),
                        block_black(level, bx + 2, by + 2)
                    );
                }
            }
        }
        // Actual interiors: 14 px legend swatch (12), 26/30 px cells (22/26)
        // and 54/56 px Month cells (50/52). Every size is visibly increasing
        // and never solid or empty.
        for inner in [12, 22, 26, 30, 50, 52] {
            let total = inner * inner;
            let l1 = black_pixels(1, inner);
            let l2 = black_pixels(2, inner);
            let l3 = black_pixels(3, inner);
            assert!(l1 > 0 && l1 < l2, "inner {inner}: {l1} {l2} {l3}");
            assert!(l2 < l3 && l3 < total, "inner {inner}: {l1} {l2} {l3}");
            // Exact 25% / 50% / 75% at even sizes; odd block grids stay near.
            let p1 = l1 * 100 / total;
            let p2 = l2 * 100 / total;
            let p3 = l3 * 100 / total;
            if inner % 4 == 0 {
                assert_eq!((p1, p2, p3), (25, 50, 75), "inner {inner}");
            } else {
                assert!((20..=32).contains(&p1), "inner {inner} l1 {p1}%");
                assert!((45..=55).contains(&p2), "inner {inner} l2 {p2}%");
                assert!((68..=82).contains(&p3), "inner {inner} l3 {p3}%");
            }
            assert_eq!(black_pixels(0, inner), 0);
        }
    }
}
