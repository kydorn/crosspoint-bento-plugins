//! Opinionated action-button component: 56 px pill, Primary (solid black/white)
//! or Outline (paper/black) styling, optional focus ring and disabled state.
//! Pure draw helper: the caller owns layout and interaction wiring; this module
//! owns the visual states and the inspect description.
//!
//! Solid black Primary treatment is for interactive primary actions only.
//! Non-interactive status/info cards use paper cards with a 2 px rounded
//! outline and black icon/text (never a solid-black card that looks tappable).

use xpui::{Font, Ink, Renderer, Shape};

use crate::geometry::{RectI, inset_rect, rect, rect_i};
use crate::glyph::{draw_centered_padded, outline_rounded};

/// Standard action-button height (also the minimum touch target).
pub const ACTION_H: i32 = 56;
/// Standard pill corner radius.
pub const ACTION_RADIUS: i32 = 20;
/// Inset of the focused inner ring inside the pill.
pub const ACTION_FOCUS_INSET: i32 = 4;
/// Inner focus-ring radius.
pub const ACTION_FOCUS_RADIUS: i32 = ACTION_RADIUS - ACTION_FOCUS_INSET;
/// Horizontal padding around the centered label.
pub const ACTION_SIDE_PAD: i32 = 8;

/// Visual family of an action button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    /// Filled solid black with white text at rest and focused.
    Primary,
    /// Paper with a 2 px black outline at rest; solid black with white text and
    /// an inset white ring when focused.
    Outline,
}

/// Standard Bento action button. Construct via [`ActionButton::new`] and the
/// builder methods, or set the public fields directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionButton<'a> {
    /// Visible button label, e.g. `Open`.
    pub label: &'a str,
    /// Accessible/inspect label, e.g. `Open Bento Library`. Empty falls back to
    /// [`ActionButton::label`].
    pub accessible_label: &'a str,
    pub kind: ActionKind,
    /// Whether the button is in the keyboard/touch focus state.
    pub focused: bool,
    /// Disabled buttons draw as a paper outlined control and never show focus.
    /// Callers must also avoid wiring a trigger for them.
    pub disabled: bool,
}

impl<'a> ActionButton<'a> {
    pub fn new(label: &'a str, accessible_label: &'a str, kind: ActionKind) -> Self {
        ActionButton {
            label,
            accessible_label,
            kind,
            focused: false,
            disabled: false,
        }
    }

    pub fn with_focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Effective focus: disabled buttons never show a focus ring.
    pub fn effective_focused(&self) -> bool {
        self.focused && !self.disabled
    }

    /// Inspect style: `prominent` for Primary and focused Outline buttons,
    /// `bordered` for resting Outline and disabled buttons.
    pub fn style_name(&self) -> &'static str {
        if self.disabled {
            "bordered"
        } else if self.kind == ActionKind::Primary || self.effective_focused() {
            "prominent"
        } else {
            "bordered"
        }
    }

    /// Label reported as the component's accessible name.
    pub fn describe_label(&self) -> &str {
        if self.accessible_label.is_empty() {
            self.label
        } else {
            self.accessible_label
        }
    }

    /// Draws the button inside `area` (normally `action_rect` output) and emits
    /// its inspect `button` report.
    pub fn draw(&self, area: RectI) {
        if area.empty() {
            return;
        }
        let font = Font::ui().bold();
        let focused = self.effective_focused();
        if self.disabled {
            outline_rounded(area, ACTION_RADIUS, 2, Ink::Black, Ink::White);
            draw_centered_padded(area, self.label, font, Ink::Black, ACTION_SIDE_PAD);
        } else {
            match self.kind {
                ActionKind::Primary => {
                    Renderer::fill_shape(rect(area), Shape::Rounded(ACTION_RADIUS), Ink::Black);
                    if focused {
                        draw_focus_ring(area);
                    }
                    draw_centered_padded(area, self.label, font, Ink::White, ACTION_SIDE_PAD);
                }
                ActionKind::Outline => {
                    if focused {
                        Renderer::fill_shape(rect(area), Shape::Rounded(ACTION_RADIUS), Ink::Black);
                        draw_focus_ring(area);
                        draw_centered_padded(area, self.label, font, Ink::White, ACTION_SIDE_PAD);
                    } else {
                        outline_rounded(area, ACTION_RADIUS, 2, Ink::Black, Ink::White);
                        draw_centered_padded(area, self.label, font, Ink::Black, ACTION_SIDE_PAD);
                    }
                }
            }
        }
        xpui::describe!(
            "button",
            rect(area),
            self.describe_label(),
            "label" => self.label,
            "style" => self.style_name(),
            "focused" => if focused { "yes" } else { "no" },
            "disabled" => if self.disabled { "yes" } else { "no" }
        );
    }
}

fn draw_focus_ring(area: RectI) {
    let ring = inset_rect(area, ACTION_FOCUS_INSET, ACTION_FOCUS_INSET);
    Renderer::stroke_shape(
        rect(ring),
        Shape::Rounded(ACTION_FOCUS_RADIUS),
        2,
        Ink::White,
    );
}

/// Standard 56 px-high action rect at `(x, y)` with width `w`.
pub fn action_rect(x: i32, y: i32, w: i32) -> RectI {
    rect_i(x, y, w.max(0), ACTION_H)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_action_rect() {
        assert_eq!(ACTION_H, 56);
        assert_eq!(ACTION_RADIUS, 20);
        assert_eq!(ACTION_FOCUS_INSET, 4);
        assert_eq!(ACTION_FOCUS_RADIUS, 16);
        assert_eq!(
            action_rect(20, 724, 440),
            RectI::new(20, 724, 440, ACTION_H)
        );
        assert_eq!(action_rect(20, 724, -5).w, 0);
    }

    #[test]
    fn style_focus_disabled_and_accessible_label() {
        let primary = ActionButton::new("Update", "Update Bento Library", ActionKind::Primary);
        assert_eq!(primary.style_name(), "prominent");
        assert!(!primary.effective_focused());
        assert_eq!(primary.describe_label(), "Update Bento Library");

        let outline = ActionButton::new("Open", "", ActionKind::Outline);
        assert_eq!(outline.style_name(), "bordered");
        assert_eq!(outline.describe_label(), "Open");
        let focused = outline.with_focused(true);
        assert!(focused.effective_focused());
        assert_eq!(focused.style_name(), "prominent");

        let disabled = focused.with_disabled(true);
        assert!(!disabled.effective_focused());
        assert_eq!(disabled.style_name(), "bordered");
    }

    #[cfg(feature = "inspect")]
    #[test]
    fn renders_inspect_states() {
        use xpui::testing;

        testing::install();
        testing::reset();
        let area = action_rect(20, 656, 440);
        ActionButton::new("Open", "Open Bento Library", ActionKind::Outline).draw(area);
        let reports = testing::descriptions();
        assert_eq!(reports.len(), 1);
        let open = &reports[0];
        assert_eq!(open.kind, "button");
        assert_eq!(open.label, "Open Bento Library");
        assert_eq!(open.prop("label"), Some("Open"));
        assert_eq!(open.prop("style"), Some("bordered"));
        assert_eq!(open.prop("focused"), Some("no"));
        assert_eq!(open.prop("disabled"), Some("no"));

        testing::reset();
        ActionButton::new("Update", "Update Bento Library", ActionKind::Primary)
            .with_focused(true)
            .draw(area);
        let reports = testing::descriptions();
        let update = &reports[0];
        assert_eq!(update.prop("style"), Some("prominent"));
        assert_eq!(update.prop("focused"), Some("yes"));
        assert_eq!(update.prop("disabled"), Some("no"));

        testing::reset();
        ActionButton::new("Open", "Open Bento Library", ActionKind::Primary)
            .with_focused(true)
            .with_disabled(true)
            .draw(area);
        let reports = testing::descriptions();
        let disabled = &reports[0];
        assert_eq!(disabled.prop("style"), Some("bordered"));
        assert_eq!(disabled.prop("focused"), Some("no"));
        assert_eq!(disabled.prop("disabled"), Some("yes"));
    }
}
