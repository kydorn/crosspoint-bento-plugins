//! The firmware's recently-opened books as the app reads them: rows of
//! `path<TAB>title<TAB>author<TAB>percent` from `dsn_recents` (the
//! RecentBooksStore, newest read first), filtered to library book files and
//! capped at the store's ten entries.
//!
//! Pure parsing and progress-badge text, so the host unit tests can exercise
//! the pinned Recent shelf without a device.

use alloc::string::String;
use alloc::vec::Vec;

pub const MAX_RECENTS: usize = 10;
/// Upper bound of `dsn_recents`' answer: ten rows of the longest path (511
/// bytes), title (255) and author (255) plus separators and percent (10,290
/// bytes total), rounded up. The host returns DSN_ERR_TOO_BIG above it, in
/// which case the overlay is simply left off.
pub const RECENTS_BUFFER: usize = 10 * 1024 + 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentEntry {
    pub path: String,
    pub title: String,
    pub author: String,
    /// Signed percent column from the store: 1..=99 shows "N%", 100 shows
    /// "Read"; 0, negative, invalid or out-of-range values show no badge.
    pub percent: i32,
}

/// Parses the recent-books rows, keeping the store's order (newest read
/// first), skipping malformed rows and non-library files, and dropping
/// duplicate paths. At most [`MAX_RECENTS`] entries are kept.
pub fn parse(bytes: &[u8]) -> Vec<RecentEntry> {
    let mut out: Vec<RecentEntry> = Vec::new();
    if out.try_reserve_exact(MAX_RECENTS).is_err() {
        return out;
    }
    for line in bytes.split(|&byte| byte == b'\n') {
        if line.is_empty() || out.len() >= MAX_RECENTS {
            continue;
        }
        let mut fields = line.splitn(4, |&byte| byte == b'\t');
        let (Some(path), Some(title), Some(author), Some(percent)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Some(path) = copy_text(path) else {
            continue;
        };
        if !is_library_book_file(&path) || out.iter().any(|entry| entry.path == path) {
            continue;
        }
        let (Some(title), Some(author)) = (copy_text(title), copy_text(author)) else {
            continue;
        };
        out.push(RecentEntry {
            path,
            title,
            author,
            percent: parse_percent(percent),
        });
    }
    out
}

/// Copies one TAB-separated text field into a fallibly reserved String,
/// skipping a row with invalid UTF-8 instead of risking an allocation abort.
fn copy_text(bytes: &[u8]) -> Option<String> {
    let text = core::str::from_utf8(bytes).ok()?;
    let mut out = String::new();
    if out.try_reserve_exact(text.len()).is_err() {
        return None;
    }
    out.push_str(text);
    Some(out)
}

/// Signed percent column: -1/0/negative/out-of-range/invalid become no badge
/// (invalid is stored as 0), while 1..=99 and 100 keep their value.
fn parse_percent(bytes: &[u8]) -> i32 {
    if bytes.is_empty() || bytes.len() > 11 {
        return 0;
    }
    let (negative, digits) = match bytes[0] {
        b'-' => (true, &bytes[1..]),
        b'+' => (false, &bytes[1..]),
        _ => (false, bytes),
    };
    if digits.is_empty() {
        return 0;
    }
    let mut value: i32 = 0;
    for &byte in digits {
        if !byte.is_ascii_digit() {
            return 0;
        }
        let Some(next) = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(i32::from(byte - b'0')))
        else {
            return 0;
        };
        value = next;
    }
    if negative {
        value.checked_neg().unwrap_or(0)
    } else {
        value
    }
}

/// Right-aligned badge text for a progress percent, or `None` for no badge.
pub fn progress_badge(percent: i32) -> Option<String> {
    if !(1..=100).contains(&percent) {
        return None;
    }
    if percent == 100 {
        return Some(String::from("Read"));
    }
    let mut out = String::new();
    crate::config::push_u32(&mut out, percent as u32);
    out.push('%');
    Some(out)
}

/// Whether the pinned Recent shelf is shown: only the unfiltered Recent tab
/// (in both directions). Search stays catalogue-only.
pub fn pins_visible(active_tab: u8, query_empty: bool) -> bool {
    active_tab == crate::config::TAB_RECENT && query_empty
}

/// Whether `path` is a book file the firmware's Library would index: a
/// non-hidden file under the card root with an EPUB, XTC/XTCH, TXT or MD
/// extension, outside the firmware's root resource folders and generated
/// root text files. A compact port of the builder's `isLibraryBookFile`.
pub fn is_library_book_file(path: &str) -> bool {
    if path.is_empty() || path.len() > 511 || !path.starts_with('/') {
        return false;
    }
    if path
        .bytes()
        .any(|byte| byte < 0x20 || byte == 0x7f || byte == b'\\')
    {
        return false;
    }
    let mut first_component = true;
    let mut last_component = "";
    for component in path.split('/') {
        if component.is_empty() || component == "." {
            continue;
        }
        if component == ".." || component.starts_with('.') || is_hidden_system(component) {
            return false;
        }
        if first_component {
            if is_resource_folder(component) {
                return false;
            }
            first_component = false;
        }
        last_component = component;
    }
    if last_component.is_empty() {
        return false;
    }
    // Generated text files at the card root are not library books.
    if path.trim_matches('/').eq_ignore_ascii_case(last_component)
        && (last_component.eq_ignore_ascii_case("My Clippings.txt")
            || last_component.eq_ignore_ascii_case("crash_report.txt"))
    {
        return false;
    }
    has_book_extension(last_component)
}

/// System folders the firmware skips anywhere in the tree (HiddenItems.h).
fn is_hidden_system(component: &str) -> bool {
    component.eq_ignore_ascii_case("System Volume Information")
        || component.eq_ignore_ascii_case("XTCache")
}

fn is_resource_folder(component: &str) -> bool {
    const FOLDERS: [&str; 5] = ["fonts", "dictionaries", "plugins", "sleep", "sleep-overlay"];
    FOLDERS
        .iter()
        .any(|folder| component.eq_ignore_ascii_case(folder))
}

fn has_book_extension(name: &str) -> bool {
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    if stem.is_empty() {
        return false;
    }
    ["epub", "txt", "md", "xtc", "xtch"]
        .iter()
        .any(|wanted| extension.eq_ignore_ascii_case(wanted))
}
