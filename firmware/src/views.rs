//! RoundedRaff-style XPUI components: selectable row cards, the outlined
//! heading chip and the shared status/header chrome. Rows and headings are
//! plain compositions; the chrome is a custom Node so the status strip and
//! header match Bento Home instead of the stock XPUI bar.
//!
//! The row uses `.when_focused` to paint a solid black rounded-20 card with
//! white text instead of the normal white/no-fill card with black text; both
//! looks share one layout so focus never moves anything. Geometry follows the
//! firmware's RoundedRaff theme: 20 px row padding, 6 px gaps, 56 px minimum
//! touch height and a 20 px screen margin applied directly by the full-screen
//! chrome (no XPUI stock bar content padding).

use xpui::{
    Alignment2D, Font, Hint, INFINITY, Ink, InputMask, Insets, Interactions, Modifiers, NATURAL,
    Node, Paint, Point, Renderer, ScreenChrome, Seal, Shape, Size, Spacer, Text, ThemeMetric,
    Trigger, View, hstack, vstack,
};

use dessen_ui::geometry::{RectI, rect};
use dessen_ui::header::{HeaderGeometry, draw_header, header_layout};
use dessen_ui::status::Status;

pub const ROW_GAP: i32 = 6;
// Full-screen chrome has no XPUI stock bar content padding, so the 20 px
// screen margin is applied here directly (rows keep their 20 px panel inset).
pub const CONTENT_INSET: Insets = Insets {
    top: 0,
    right: 20,
    bottom: 0,
    left: 20,
};

const ROW_PAD_X: i32 = 20;
const ROW_PAD_Y: i32 = 8;
const ROW_RADIUS: i32 = 20;
const ROW_MIN_HEIGHT: i32 = 56;
const HEADING_PAD_X: i32 = 12;
const HEADING_PAD_Y: i32 = 7;
const HEADING_RADIUS: i32 = 18;

fn shift_i(r: RectI, origin: Point) -> RectI {
    RectI::new(r.x + origin.x, r.y + origin.y, r.w, r.h)
}

fn shifted_header(mut g: HeaderGeometry, origin: Point) -> HeaderGeometry {
    g.status = shift_i(g.status, origin);
    g.header = shift_i(g.header, origin);
    g.arrow = shift_i(g.arrow, origin);
    g.back_target = shift_i(g.back_target, origin);
    g.title = shift_i(g.title, origin);
    g.trailing = shift_i(g.trailing, origin);
    g.rule = shift_i(g.rule, origin);
    g.content_top += origin.y;
    g
}

/// Shared status strip + pushed-screen header (back arrow, bold title, rule)
/// drawn at the same native coordinates as Bento Home. Occupies the header's
/// `content_top` height so the content stack starts below the rule.
pub struct HeaderChrome<'a> {
    pub status: Status,
    pub inset_top: i32,
    pub title: &'a str,
    geometry: Option<HeaderGeometry>,
    measured: Size,
}

impl<'a> HeaderChrome<'a> {
    pub fn new(status: Status, inset_top: i32, title: &'a str) -> HeaderChrome<'a> {
        HeaderChrome {
            status,
            inset_top,
            title,
            geometry: None,
            measured: Size::ZERO,
        }
    }
}

impl<M> Node<M> for HeaderChrome<'_> {
    fn measure(&mut self, available: Size) {
        let screen_w = available.width.max(0);
        let title_w = Font::ui().bold().text_width(self.title);
        let body_lh = Font::ui().line_height().max(1);
        let g = header_layout(screen_w, self.inset_top, title_w, body_lh);
        self.measured = Size::new(screen_w, g.content_top.max(0));
        self.geometry = Some(g);
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        if let Some(g) = self.geometry {
            draw_header(&shifted_header(g, origin), &self.status, self.title);
        }
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<M>) {
        if let Some(g) = self.geometry {
            out.declare(
                rect(shift_i(g.back_target, origin)),
                InputMask::TAP,
                Trigger::Back,
            );
        }
    }
}

impl<M> View<M> for HeaderChrome<'_> {
    fn body(self) -> impl View<M> {
        self
    }

    fn lower(self, _: Seal) -> impl Node<M> {
        self
    }
}

/// Centred small bottom hint line (the screen's status/next-step message)
/// with room for the host's button-hint band below it.
pub struct HintLine<'a> {
    pub text: &'a str,
    measured: Size,
}

impl<'a> HintLine<'a> {
    pub fn new(text: &'a str) -> HintLine<'a> {
        HintLine {
            text,
            measured: Size::ZERO,
        }
    }
}

impl<M> Node<M> for HintLine<'_> {
    fn measure(&mut self, available: Size) {
        let line = if self.text.is_empty() {
            0
        } else {
            Font::ui_small().line_height().max(1)
        };
        let hints = xpui::Theme::metric(ThemeMetric::ButtonHintsHeight).max(0);
        self.measured = Size::new(available.width.max(0), line + 8 + hints);
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        if self.text.is_empty() || self.measured.width <= 0 {
            return;
        }
        let font = Font::ui_small();
        let avail = (self.measured.width - 16).max(0);
        let width = font.text_width(self.text).min(avail);
        let x = origin.x + (self.measured.width - width) / 2;
        Renderer::draw_truncated(Point::new(x, origin.y), self.text, font, avail, Ink::Black);
    }

    fn interactions(&mut self, _: Point, _: &mut Interactions<M>) {}
}

impl<M> View<M> for HintLine<'_> {
    fn body(self) -> impl View<M> {
        self
    }

    fn lower(self, _: Seal) -> impl Node<M> {
        self
    }
}

/// Draws the host's standard four button hints at the panel bottom (as the
/// stock `NavigationScreen` did) without reserving a stacking slot.
pub struct HostHints;

impl<M> Node<M> for HostHints {
    fn measure(&mut self, _: Size) {}

    fn size(&self) -> Size {
        Size::ZERO
    }

    fn render(&self, _: Point) {
        ScreenChrome::draw_button_hints(
            &Hint::Standard,
            &Hint::Standard,
            &Hint::Standard,
            &Hint::Standard,
        );
    }

    fn interactions(&mut self, _: Point, _: &mut Interactions<M>) {}
}

impl<M> View<M> for HostHints {
    fn body(self) -> impl View<M> {
        self
    }

    fn lower(self, _: Seal) -> impl Node<M> {
        self
    }
}

/// One selectable settings/channel row: bold title, optional small subtitle
/// and optional right-aligned value.
pub struct Row<'a, M> {
    title: &'a str,
    subtitle: &'a str,
    value: Option<&'a str>,
    message: M,
}

impl<'a, M: Clone + 'static> Row<'a, M> {
    pub fn new(title: &'a str, message: M) -> Self {
        Row {
            title,
            subtitle: "",
            value: None,
            message,
        }
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = subtitle;
        self
    }

    pub fn value(mut self, value: &'a str) -> Self {
        if !value.is_empty() {
            self.value = Some(value);
        }
        self
    }

    fn look(&self, focused: bool) -> impl View<M> + use<'a, M> {
        let (ink, paint) = if focused {
            (Ink::White, Paint::Fill(Ink::Black))
        } else {
            (Ink::Black, Paint::None)
        };
        let title = Text::new(self.title).bold().foreground(ink);
        let value = self.value.map(|value| Text::new(value).foreground(ink));
        let top = hstack![8; title, Spacer::new(), value];
        let subtitle = (!self.subtitle.is_empty()).then(|| {
            Text::new(self.subtitle)
                .font(Font::ui_small())
                .foreground(ink)
        });
        vstack![0; top, subtitle]
            .padding(Insets::symmetric(ROW_PAD_X, ROW_PAD_Y))
            .frame(NATURAL.max_width(INFINITY).min_height(ROW_MIN_HEIGHT))
            .background(Shape::Rounded(ROW_RADIUS), paint)
    }
}

impl<M: Clone + 'static> View<M> for Row<'_, M> {
    fn body(self) -> impl View<M> {
        let normal = self.look(false);
        let focused = self.look(true);
        normal.on_tap(self.message).when_focused(focused)
    }
}

/// A RoundedRaff outlined section heading: uppercase small bold text in a
/// 2 px black rounded-18 frame with no fill.
pub struct Heading<'a> {
    label: &'a str,
}

impl<'a> Heading<'a> {
    pub fn new(label: &'a str) -> Self {
        Heading { label }
    }
}

impl<M: Clone + 'static> View<M> for Heading<'_> {
    fn body(self) -> impl View<M> {
        Text::new(self.label)
            .font(Font::ui_small())
            .bold()
            .padding(Insets::symmetric(HEADING_PAD_X, HEADING_PAD_Y))
            .frame(NATURAL.max_width(INFINITY).alignment(Alignment2D::LEADING))
            .background(Shape::Rounded(HEADING_RADIUS), Paint::Stroke(2, Ink::Black))
    }
}
