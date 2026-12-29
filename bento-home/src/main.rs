//! Bento Home: a calm e-ink home launcher plugin for the Xteink X4 Pro, on
//! dessen + XPUI. Modules: pure data (`dessen-data`), settings, entries,
//! discovery, Library adapter, icon decoding, layout, custom views, stats
//! views/screen, device edge and the screen state machine.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

extern crate alloc;

mod adapter;
mod device;
mod discovery;
mod entries;
mod icon;
mod layout;
mod screen;
mod settings;
mod stats_screen;
mod stats_view;
mod status_bar;
mod status_font;
mod text;
mod views;

use xpui::{App, SelectionStyle};

// Measured on the release build with `dsn test --peaks`: heap peak 33,264 B,
// stack peak 4,260 B. Both reservations are multiples of 256 B and within
// peak+10%..+50% (heap +10%, stack +20%).
xpui_dessen::heap!(38912);
xpui_dessen::stack!(5120);

fn app() -> App {
    App::new(screen::Home::new())
        .keep_root()
        .selection_style(SelectionStyle::none())
}

xpui_dessen::main!(app);
