//! Host unit tests for Bento Home's pure modules, built with `#[path]` so the
//! tests see the very files the app is made of.

#![allow(dead_code)]

extern crate alloc;

#[path = "../../../src/adapter.rs"]
mod adapter;
#[path = "../../../src/discovery.rs"]
mod discovery;
#[path = "../../../src/entries.rs"]
mod entries;
#[path = "../../../src/icon.rs"]
mod icon;
#[path = "../../../src/layout.rs"]
mod layout;
#[path = "../../../src/settings.rs"]
mod settings;
#[path = "../../../src/snapshot.rs"]
mod snapshot;
#[path = "../../../src/text.rs"]
mod text;

#[cfg(test)]
mod tests;
