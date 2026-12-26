//! Library: a Dessen app on XPUI that reads CrossPoint's CLX1 library index
//! (`/.crosspoint/library.idx`, v2 and v4) straight from the SD card and shows
//! it with the firmware Library's tabs, grouping, collapse, picker and search.
//!
//! The modules, from the device to the screen:
//! - `text`: the firmware's fold, search matching and heading conventions;
//! - `config`: app-local settings (visible tabs, active tab, directions, collapse);
//! - `index`: the streaming CLX1 reader over a ranged-read trait;
//! - `device`: the SD card, settings file, keyboard and open-book calls;
//! - `views`: the page and tab-picker XPUI nodes;
//! - `screen`: the screen state and input.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

extern crate alloc;

mod config;
mod device;
mod index;
mod recents;
mod screen;
mod text;
mod views;

use xpui::{App, SelectionStyle};

// The 4,096-book fast group scan's worst-case working set must fit the
// declared heap with 8 KiB left for the XPUI runtime and pinned recent rows.
const _: () = assert!(index::MAX_FAST_GROUP_SCAN_BYTES + 8 * 1024 <= config::APP_HEAP_BYTES);

xpui_dessen::heap!(config::APP_HEAP_BYTES);
xpui_dessen::stack!(3712);

fn app() -> App {
    App::new(screen::Library::new()).selection_style(SelectionStyle::none())
}

xpui_dessen::main!(app);
