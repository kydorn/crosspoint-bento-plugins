//! Web Novels: on-device check/update surface for books downloaded by the
//! CrossPoint Web Novels browser plugin (`/plugins/webnovel/plugin.js`).
//! Targets stock develop firmware (no patched ABI calls): EPUBs are rebuilt
//! in memory and progress is restored directly or via the reader.open event.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]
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

mod device;
mod dom;
mod epub;
mod error;
mod feed;
mod html;
mod jobs;
mod json;
mod library;
mod progress;
mod progress_restore;
mod pw;
mod screens;
mod session;
mod sites;
mod sys;
mod urls;
mod views;
mod wrap;
mod zip;

use alloc::boxed::Box;

use screens::WebNovelScreen;
use session::Session;
use xpui::App;

// Release heap holds the UI, parsers and the in-memory EPUB builder buffer
// (up to EPUB_MEMORY_CAP): 3.2 MB plus the image and stack fits in the 4 MiB
// X4 Pro PSRAM block. The screen-test build uses dessen's 1 MiB desktop block.
#[cfg(not(feature = "inspect"))]
xpui_dessen::heap!(3_200_000);
#[cfg(feature = "inspect")]
xpui_dessen::heap!(540_000);
#[cfg(not(feature = "inspect"))]
xpui_dessen::stack!(8_960);
#[cfg(feature = "inspect")]
xpui_dessen::stack!(16_384);

fn app() -> App {
    let session: &'static Session = Box::leak(Box::new(Session::empty()));
    App::new(WebNovelScreen::new(session))
}

xpui_dessen::main!(app);
