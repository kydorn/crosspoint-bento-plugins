//! Reading Stats: a standalone dessen plugin for the Xteink X4 Pro (PSRAM),
//! on XPUI. Modules: pure shared-data/device edge (`device`), heat-map grid
//! math (`heat`), host-tested layout (`layout`), generic text re-exports
//! (`text`), the custom node drawing (`views`) and the root screen (`screen`).

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

extern crate alloc;

mod device;
mod dither;
mod format;
mod heat;
mod layout;
mod screen;
mod text;
mod views;

use xpui::{App, SelectionStyle};

// Measured on the release build with `dsn test --peaks`: heap peak 4,456 B,
// stack peak 4,670 B (Reading days card layout/draw). Both reservations are
// multiples of 256 B and within peak+10%..+50% (heap 5,120 B +14%, stack
// 5,632 B +20%).
xpui_dessen::heap!(5120);
xpui_dessen::stack!(5632);

fn app() -> App {
    App::new(screen::StatsScreen::new()).selection_style(SelectionStyle::none())
}

xpui_dessen::main!(app);
