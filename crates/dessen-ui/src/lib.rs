//! Small generic UI primitives shared by dessen apps: neutral geometry,
//! solid-ink text/status/tab drawing, built-in glyphs and pure text/date
//! helpers. No device calls and no `std`; no `unsafe`.
//!
//! Sources are Bento Home's shared primitives, with their CrossPoint/XPUI
//! attributions preserved in each module.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod frame;
pub mod geometry;
pub mod glyph;
pub mod header;
pub mod progress;
pub mod status;
pub mod status_font;
pub mod tabs;
pub mod text;
