//! Host unit tests for Web Novels' pure modules, built with `#[path]` so the
//! tests see the very files the app is made of.

#![allow(
    dead_code,
    clippy::chunks_exact_to_as_chunks,
    clippy::collapsible_if,
    clippy::explicit_counter_loop,
    clippy::int_plus_one,
    clippy::manual_contains,
    clippy::manual_is_multiple_of,
    clippy::manual_pattern_char_comparison,
    clippy::manual_range_contains,
    clippy::needless_borrow,
    clippy::needless_lifetimes,
    clippy::question_mark
)]

extern crate alloc;
extern crate std;

#[path = "../../../src/dom.rs"]
mod dom;
#[path = "../../../src/epub.rs"]
mod epub;
#[path = "../../../src/error.rs"]
mod error;
#[path = "../../../src/feed.rs"]
mod feed;
#[path = "../../../src/html.rs"]
mod html;
#[path = "../../../src/json.rs"]
mod json;
#[path = "../../../src/library.rs"]
mod library;
#[path = "../../../src/progress.rs"]
mod progress;
#[path = "../../../src/pw.rs"]
mod pw;
#[path = "../../../src/sites.rs"]
mod sites;
#[path = "../../../src/urls.rs"]
mod urls;
#[path = "../../../src/zip.rs"]
mod zip;

#[cfg(test)]
mod tests;
