//! The plugin-owned pin list: newline-separated card book paths stored in the
//! app folder (`<app folder>/pins`). Pure parsing, encoding and toggling, so
//! the host unit tests can exercise the list without a device.
//!
//! Pin order is newest-first; the list is capped at [`MAX_PINS`] and rejects
//! anything that is not a library book file path (never directories or
//! arbitrary paths).

use alloc::string::String;
use alloc::vec::Vec;

use crate::recents;

pub const MAX_PINS: usize = 32;
/// Upper bound of the pins file: 32 paths of at most 511 bytes plus newlines,
/// rounded up. A larger file is simply truncated at this cap while parsing
/// (the extra pins are dropped, never read past the buffer).
pub const PINS_BUFFER: usize = MAX_PINS * 512 + 64;

/// Parses newline-separated book paths, keeping newest-first order, skipping
/// malformed/non-book/duplicate entries and capping at [`MAX_PINS`].
pub fn parse(bytes: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if out.try_reserve_exact(MAX_PINS).is_err() {
        return out;
    }
    for line in bytes.split(|&byte| byte == b'\n' || byte == b'\r') {
        if out.len() >= MAX_PINS {
            break;
        }
        if line.is_empty() {
            continue;
        }
        let Ok(path) = core::str::from_utf8(line) else {
            continue;
        };
        if !recents::is_library_book_file(path) || out.iter().any(|kept| kept == path) {
            continue;
        }
        let mut owned = String::new();
        if owned.try_reserve_exact(path.len()).is_err() {
            continue;
        }
        owned.push_str(path);
        out.push(owned);
    }
    out
}

/// Encodes paths as the newline-separated pins/deleted file. Returns an empty
/// vector when allocation fails (callers treat that as a save failure when
/// the list is non-empty).
pub fn encode(paths: &[String]) -> Vec<u8> {
    let cap: usize = paths.iter().take(MAX_PINS).map(|path| path.len() + 1).sum();
    let mut out: Vec<u8> = Vec::new();
    if out.try_reserve_exact(cap).is_err() {
        return out;
    }
    for path in paths.iter().take(MAX_PINS) {
        out.extend_from_slice(path.as_bytes());
        out.push(b'\n');
    }
    out
}

/// Used by the host unit tests; the screen keeps resolved pin metadata beside
/// each path and checks its own list.
#[allow(dead_code)]
pub fn contains(paths: &[String], path: &str) -> bool {
    paths.iter().any(|kept| kept == path)
}

/// Pins or unpins `path`: a new pin goes first (newest first); `None` when
/// the path is not a book file or the list is full.
#[allow(dead_code)]
pub fn toggle(paths: &mut Vec<String>, path: &str) -> Option<bool> {
    if !recents::is_library_book_file(path) {
        return None;
    }
    if let Some(at) = paths.iter().position(|kept| kept == path) {
        paths.remove(at);
        return Some(false);
    }
    if paths.len() >= MAX_PINS {
        return None;
    }
    let mut owned = String::new();
    if owned.try_reserve_exact(path.len()).is_err() {
        return None;
    }
    owned.push_str(path);
    paths.insert(0, owned);
    Some(true)
}
