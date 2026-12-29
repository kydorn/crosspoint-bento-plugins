//! Host unit tests for Reading Stats' pure modules, built with `#[path]` so the
//! tests see the very files the app is made of.

#![allow(dead_code)]

extern crate alloc;

#[path = "../../../src/dither.rs"]
mod dither;
#[path = "../../../src/format.rs"]
mod format;
#[path = "../../../src/heat.rs"]
mod heat;
#[path = "../../../src/layout.rs"]
mod layout;
#[path = "../../../src/text.rs"]
mod text;

#[cfg(test)]
mod tests;
