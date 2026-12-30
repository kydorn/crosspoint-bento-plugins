//! Full-screen progress modal: scrim, centred rounded white card, eyebrow with
//! optional step counter, two-line wrapped title, stage + percent row and a
//! wide outlined progress bar. Solid ink/paper only; presentation-only data.

use alloc::format;
use alloc::string::String;
use xpui::{Font, Ink, Interactions, Node, Point, Rect, Renderer, Seal, Shape, Size, View};

use crate::text::{ELLIPSIS, TwoLines, progress_fill, wrap_two_lines};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProgressStep<'a> {
    /// Noun before the counter, e.g. `Book`.
    pub label: &'a str,
    /// Zero-based index within `total`.
    pub index: usize,
    pub total: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProgressModalData<'a> {
    pub operation: &'a str,
    pub step: Option<ProgressStep<'a>>,
    pub title: &'a str,
    pub stage: &'a str,
    /// Progress share; `None` is indeterminate (no percent text or bar).
    pub percent: Option<u32>,
}

impl ProgressModalData<'_> {
    pub fn clamped_percent(&self) -> Option<u32> {
        self.percent.map(|percent| percent.min(100))
    }

    /// Eyebrow line: `Operation · Book 2 of 4` when the step has multiple
    /// items, otherwise just the operation.
    pub fn eyebrow(&self) -> String {
        match self.step {
            Some(step) if step.total > 1 => format!(
                "{} · {} {} of {}",
                self.operation,
                step.label,
                step.index.saturating_add(1),
                step.total
            ),
            _ => String::from(self.operation),
        }
    }

    /// Filled bar width inside the track's inner width (0 when indeterminate).
    pub fn fill_width(&self, inner_w: i32) -> i32 {
        match self.clamped_percent() {
            Some(percent) => progress_fill(i32::try_from(percent).unwrap_or(100), inner_w),
            None => 0,
        }
    }
}

pub struct ProgressModal<'a> {
    pub data: ProgressModalData<'a>,
    pub measured: Size,
}

fn body_lh() -> i32 {
    Font::ui().line_height().max(1)
}

fn small_lh() -> i32 {
    Font::ui_small().line_height().max(1)
}

fn draw_wrapped(
    origin: Point,
    max_w: i32,
    font: Font,
    line_h: i32,
    text: &str,
    wrap: TwoLines,
    ink: Ink,
) {
    if max_w <= 0 || text.is_empty() {
        return;
    }
    if wrap.lines == 0 {
        Renderer::draw_truncated(Point::new(origin.x, origin.y), text, font, max_w, ink);
        return;
    }
    let first = wrap.first(text);
    if !first.is_empty() {
        Renderer::draw_truncated(Point::new(origin.x, origin.y), first, font, max_w, ink);
    }
    if wrap.lines >= 2 {
        let y2 = origin.y + line_h;
        let second = wrap.second(text);
        let second_w = font.text_width(second);
        if wrap.truncated {
            let ell_w = font.text_width(ELLIPSIS);
            let ell_x = origin.x + second_w.min(max_w);
            if !second.is_empty() && second_w <= max_w {
                Renderer::draw_truncated(Point::new(origin.x, y2), second, font, max_w, ink);
            }
            let room = (origin.x + max_w - ell_x).max(0);
            if room > 0 && ell_w <= room {
                Renderer::draw_truncated(Point::new(ell_x, y2), ELLIPSIS, font, room, ink);
            }
        } else if !second.is_empty() {
            Renderer::draw_truncated(Point::new(origin.x, y2), second, font, max_w, ink);
        }
    }
}

impl<M> Node<M> for ProgressModal<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }
    fn size(&self) -> Size {
        self.measured
    }
    fn render(&self, origin: Point) {
        let w = self.measured.width.max(0);
        let h = self.measured.height.max(0);
        let full = Rect::new(origin.x, origin.y, w, h);
        Renderer::scrim(full);
        let card_w = (w - 48).clamp(280, 520).min(w);
        let p = &self.data;
        let pct = p.clamped_percent();
        let card_h = if pct.is_some() { 248 } else { 220 }.min(h);
        let card = Rect::new(
            origin.x + (w - card_w) / 2,
            origin.y + (h - card_h) / 2,
            card_w,
            card_h,
        );
        Renderer::fill_shape(card, Shape::Rounded(20), Ink::White);
        Renderer::stroke_shape(card, Shape::Rounded(20), 2, Ink::Black);
        let pad = 24;
        let x = card.x() + pad;
        let inner_w = (card.width() - 2 * pad).max(0);
        let small = Font::ui_small();
        let small_bold = small.bold();
        let body = Font::ui().bold();
        let mut y = card.y() + 26;
        let eyebrow = p.eyebrow();
        Renderer::draw_truncated(Point::new(x, y), &eyebrow, small_bold, inner_w, Ink::Black);
        y += small_lh() + 8;
        let title_wrap = wrap_two_lines(p.title, inner_w, |line| body.text_width(line));
        draw_wrapped(
            Point::new(x, y),
            inner_w,
            body,
            body_lh(),
            p.title,
            title_wrap,
            Ink::Black,
        );
        y += body_lh() * 2 + 8;
        if let Some(pct) = pct {
            let pct_text = format!("{pct}%");
            let stage_w = (inner_w - body.text_width(&pct_text) - 12).max(0);
            Renderer::draw_truncated(Point::new(x, y), p.stage, small_bold, stage_w, Ink::Black);
            let pct_w = body.text_width(&pct_text);
            Renderer::draw_truncated(
                Point::new(x + inner_w - pct_w, y - 6),
                &pct_text,
                body,
                inner_w,
                Ink::Black,
            );
            y += small_lh() + 14;
            let track = Rect::new(x, y, inner_w, 14);
            Renderer::fill_shape(track, Shape::Rounded(7), Ink::White);
            Renderer::stroke_shape(track, Shape::Rounded(7), 2, Ink::Black);
            let fill_w = p.fill_width((inner_w - 6).max(0));
            if fill_w > 0 {
                Renderer::fill_shape(
                    Rect::new(track.x() + 3, track.y() + 3, fill_w, 8),
                    Shape::Rounded(4),
                    Ink::Black,
                );
            }
            xpui::describe!(
                "progress",
                track,
                p.stage,
                "percent" => format!("{}", pct).as_str()
            );
        } else {
            Renderer::draw_truncated(Point::new(x, y), p.stage, small_bold, inner_w, Ink::Black);
            xpui::describe!("progress", card, p.stage);
        }
    }
    fn interactions(&mut self, _origin: Point, _out: &mut Interactions<M>) {}
}

impl<M> View<M> for ProgressModal<'_> {
    fn body(self) -> impl View<M> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<M> {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyebrow_step_and_progress_helpers() {
        let base = ProgressModalData {
            operation: "Checking",
            step: None,
            title: "A Book",
            stage: "Fetching",
            percent: Some(150),
        };
        assert_eq!(base.eyebrow(), "Checking");
        assert_eq!(base.clamped_percent(), Some(100));
        assert_eq!(base.fill_width(94), 94);
        assert_eq!(base.fill_width(-1), 0);

        let indeterminate = ProgressModalData {
            percent: None,
            ..base
        };
        assert_eq!(indeterminate.clamped_percent(), None);
        assert_eq!(indeterminate.fill_width(94), 0);

        let single = ProgressModalData {
            step: Some(ProgressStep {
                label: "Book",
                index: 0,
                total: 1,
            }),
            ..base
        };
        assert_eq!(single.eyebrow(), "Checking");

        let multi = ProgressModalData {
            operation: "Updating",
            step: Some(ProgressStep {
                label: "Book",
                index: 1,
                total: 4,
            }),
            percent: Some(50),
            ..base
        };
        assert_eq!(multi.eyebrow(), "Updating · Book 2 of 4");
        assert_eq!(multi.clamped_percent(), Some(50));
        assert_eq!(multi.fill_width(120), 60);
        assert_eq!(multi.fill_width(0), 0);
    }
}
