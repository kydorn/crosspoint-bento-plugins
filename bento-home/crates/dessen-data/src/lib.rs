//! Pure data formats shared by Bento Home (and, later, other dessen apps):
//! the Library plugin's CAT3 catalogue cache, CrossPoint's reading-session
//! log, and a small bounded JSON scanner. No device calls and no `std`; only
//! `alloc`.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod json;
pub mod library;
pub mod reading;
