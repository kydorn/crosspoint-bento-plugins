//! The app's pure modules (`src/config.rs`, `src/json.rs`, `src/online.rs`)
//! built for the computer with `#[path]`, so the tests see the very files the
//! app is made of. Run: cd tests/unit && cargo test
extern crate alloc;

#[path = "../../../src/config.rs"]
pub mod config;

#[path = "../../../src/json.rs"]
pub mod json;

#[path = "../../../src/online.rs"]
pub mod online;

#[cfg(test)]
mod tests;
