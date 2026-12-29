//! The plugin-owned pin list: newline-separated card book paths stored in the
//! app folder (`<app folder>/pins`). Pure parsing, encoding and toggling, so
//! the host unit tests can exercise the list without a device.
//!
//! Pin order is newest-first; the list is capped at [`MAX_PINS`] and rejects
//! anything that is not a library book file path (never directories or
//! arbitrary paths). The path-list format parsing/encoding lives in
//! `dessen_data::library`; toggling and membership stay app-local.

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::library::is_library_book_file;
pub use dessen_data::library::{
    MAX_PINS, PATHS_BUFFER as PINS_BUFFER, encode_paths as encode, parse_path_list as parse,
};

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
    if !is_library_book_file(path) {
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
