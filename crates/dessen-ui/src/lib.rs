//! Small generic UI primitives and opinionated components shared by dessen
//! apps: neutral geometry, solid-ink text/status/tab drawing, built-in glyphs,
//! pure text/date helpers, header chrome/actions, action buttons, list rhythm/
//! rows, pager/footer helpers and detail status/actions. No device calls and
//! no `std`; no `unsafe`.
//!
//! Sources are Bento Home's shared primitives, with their CrossPoint/XPUI
//! attributions preserved in each module.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod button;
pub mod detail;
pub mod frame;
pub mod geometry;
pub mod glyph;
pub mod header;
pub mod list;
pub mod pager;
pub mod progress;
pub mod status;
pub mod status_font;
pub mod tabs;
pub mod text;
