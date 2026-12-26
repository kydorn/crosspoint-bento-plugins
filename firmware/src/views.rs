//! RoundedRaff-style XPUI components: selectable row cards and the outlined
//! heading chip. They are plain compositions, so the host theme still draws
//! the screen bar, buttons and dialogs.
//!
//! The row uses `.when_focused` to paint a solid black rounded-20 card with
//! white text instead of the normal white/no-fill card with black text; both
//! looks share one layout so focus never moves anything. Geometry follows the
//! firmware's RoundedRaff theme: 20 px row padding, 6 px gaps, 56 px minimum
//! touch height and a 4 px content inset (plus XPUI's 16 px content area =
//! 20 px from the panel).

use xpui::{
    Alignment2D, Font, INFINITY, Ink, Insets, Modifiers, NATURAL, Paint, Shape, Spacer, Text, View,
    hstack, vstack,
};

pub const ROW_GAP: i32 = 6;
pub const CONTENT_INSET: Insets = Insets {
    top: 0,
    right: 4,
    bottom: 0,
    left: 4,
};

const ROW_PAD_X: i32 = 20;
const ROW_PAD_Y: i32 = 8;
const ROW_RADIUS: i32 = 20;
const ROW_MIN_HEIGHT: i32 = 56;
const HEADING_PAD_X: i32 = 12;
const HEADING_PAD_Y: i32 = 7;
const HEADING_RADIUS: i32 = 18;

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
