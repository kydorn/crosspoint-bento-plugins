//! Bento Apps: update-only Bento plugin manager for CrossPoint Reader (PSRAM).

#![no_std]
#![no_main]
#![forbid(unsafe_code)]
#![allow(
    clippy::collapsible_if,
    clippy::comparison_chain,
    clippy::manual_contains,
    clippy::manual_is_multiple_of,
    clippy::manual_range_contains,
    clippy::needless_borrow,
    clippy::needless_lifetimes,
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::unnecessary_map_or
)]

extern crate alloc;

mod backup;
mod cache;
mod device;
mod discovery;
mod icon;
mod job;
mod manifest;
mod model;
mod package;
mod releases;
mod screens;
mod semver;
mod views;

use xpui::{App, SelectionStyle};

#[cfg(not(feature = "inspect"))]
xpui_dessen::heap!(786_432);
#[cfg(feature = "inspect")]
xpui_dessen::heap!(655_360);
xpui_dessen::stack!(8_192);

fn app() -> App {
    App::new(screens::AppsScreen::new()).selection_style(SelectionStyle::none())
}

xpui_dessen::main!(app);
