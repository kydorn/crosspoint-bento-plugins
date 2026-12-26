//! The app's pure modules (`src/text.rs`, `src/config.rs`, `src/catalog.rs`,
//! `src/series.rs`, `src/recents.rs`)
//! built for the computer with `#[path]`, so the tests see the very files the
//! app is made of. Run: cd tests/unit && cargo test
extern crate alloc;

#[path = "../../../src/config.rs"]
pub mod config;

#[path = "../../../src/catalog.rs"]
pub mod catalog;

#[path = "../../../src/pins.rs"]
pub mod pins;

#[path = "../../../src/recents.rs"]
pub mod recents;

#[path = "../../../src/series.rs"]
pub mod series;

#[path = "../../../src/sheet.rs"]
pub mod sheet;

#[path = "../../../src/text.rs"]
pub mod text;

#[cfg(test)]
mod tests;
