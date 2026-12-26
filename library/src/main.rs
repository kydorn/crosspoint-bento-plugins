//! Library: a Dessen app on XPUI that scans the SD card itself into a
//! plugin-owned catalogue and shows it with CrossPoint Library's tabs,
//! grouping, collapse, picker, search and recent pins.
//!
//! The modules, from the device to the screen:
//! - `text`: the firmware's fold, search matching and heading conventions;
//! - `config`: app-local settings (visible tabs, active tab, directions, collapse);
//! - `catalog`: fixed-slot book records, catalogue meta and cached sort/group maps;
//! - `series`: bounded EPUB ZIP/OPF metadata extraction (title, author, series);
//! - `recents`: recent-store rows parsing/filtering and progress badges;
//! - `pins`: plugin-owned pin/deleted path lists;
//! - `sheet`: book action sheet helpers and cover decoding;
//! - `device`: SD walk, catalogue shards, settings file, keyboard and open-book calls;
//! - `views`: the page, tab-picker and action-sheet XPUI nodes;
//! - `screen`: the screen state and input.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

extern crate alloc;

mod catalog;
mod config;
mod device;
mod pins;
mod recents;
mod screen;
mod series;
mod sheet;
mod text;
mod views;

use xpui::{App, SelectionStyle};

xpui_dessen::heap!(config::APP_HEAP_BYTES);
xpui_dessen::stack!(8192);

fn app() -> App {
    App::new(screen::Library::new()).selection_style(SelectionStyle::none())
}

xpui_dessen::main!(app);
