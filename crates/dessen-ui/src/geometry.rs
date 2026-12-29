//! Neutral integer rectangle geometry and conversion to XPUI's `Rect`.

use xpui::Rect;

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

pub fn rect(r: RectI) -> Rect {
    Rect::new(r.x, r.y, r.w.max(0), r.h.max(0))
}

pub fn rect_i(x: i32, y: i32, w: i32, h: i32) -> RectI {
    RectI::new(x, y, w, h)
}

pub fn inset_rect(r: RectI, dx: i32, dy: i32) -> RectI {
    RectI::new(
        r.x + dx,
        r.y + dy,
        (r.w - 2 * dx).max(0),
        (r.h - 2 * dy).max(0),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_edges_empty_and_three_zones() {
        let r = RectI::new(10, 20, 30, 40);
        assert_eq!(r.right(), 40);
        assert_eq!(r.bottom(), 60);
        assert!(!r.empty());
        assert!(RectI::new(0, 0, 0, 10).empty());
        assert!(RectI::new(0, 0, 10, 0).empty());
        let zones = three_zones(RectI::new(0, 0, 10, 5));
        assert_eq!(zones[0], RectI::new(0, 0, 3, 5));
        assert_eq!(zones[1], RectI::new(3, 0, 3, 5));
        assert_eq!(zones[2], RectI::new(6, 0, 4, 5));
    }
}
