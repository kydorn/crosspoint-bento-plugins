//! Mid-frame panel refresh helper.

use xpui::{Popup, Rect, Renderer};

/// Hands the frame already painted to the panel, drawing nothing new.
///
/// XPUI's only public mid-frame refresh path is a shown [`Popup`]; clipping
/// it to an empty rectangle suppresses its drawing while its refresh still
/// runs. Use it after an update paints a frame and before the next tick runs
/// blocking work.
///
/// Ceiling: relies on `Popup::show` always refreshing and respecting the
/// active clip. Replace with `xpui::Renderer::refresh` if XPUI exposes it.
pub fn flush_painted() {
    Renderer::clip(Rect::new(0, 0, 0, 0));
    let popup = Popup::new("").show();
    popup.hide();
    Renderer::clear_clip();
}
