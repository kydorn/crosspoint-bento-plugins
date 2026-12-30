//! Pure data formats shared by dessen apps: the Library plugin's CAT3
//! catalogue cache, CrossPoint's reading-session log, a small bounded JSON
//! scanner, the Firmware Downloader's streaming ranged-read JSON parser and a
//! forward-only streaming gzip reader.
//! No device calls and no `std`; only `alloc`.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod fmt;
pub mod gzip;
pub mod hash;
pub mod json;
pub mod library;
pub mod reading;
