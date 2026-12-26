//! The firmware's recently-opened books as the app reads them: rows of
//! `path<TAB>title<TAB>author<TAB>percent` from `dsn_recents` (the
//! RecentBooksStore, newest read first), filtered to library book files and
//! capped at the store's ten entries.
//!
//! Pure parsing and row arithmetic, so the host unit tests can exercise the
//! pinned Recent overlay without a device.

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
        let (Some(path), Some(title), Some(author), Some(_percent)) =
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

/// Descending display rows of pinned books that also live in the index, from
/// their ascending arrival rows. Sorted and deduplicated, matching the
/// firmware's `overlapRows`.
pub fn overlap_desc_rows(book_count: u16, asc_rows: &[u16]) -> Vec<u16> {
    let mut rows: Vec<u16> = Vec::new();
    if rows.try_reserve_exact(asc_rows.len()).is_err() {
        return rows;
    }
    for &asc in asc_rows {
        if asc < book_count {
            let row = book_count - 1 - asc;
            if !rows.contains(&row) {
                rows.push(row);
            }
        }
    }
    rows.sort_unstable();
    rows
}

/// Maps a non-pinned entry of the pinned Recent list (so `entry >= pinned`)
/// to its row in the sort order, stepping past the index rows replaced by
/// pinned books. Identity while `pinned == 0`.
pub fn row_for_entry(entry: usize, pinned: usize, overlap_desc: &[u16]) -> usize {
    if pinned == 0 || entry < pinned {
        return entry;
    }
    let mut row = entry - pinned;
    for &overlap in overlap_desc {
        if usize::from(overlap) <= row {
            row += 1;
        } else {
            break;
        }
    }
    row
}

/// Number of rows in the pinned Recent shelf: the index plus recent books the
/// index does not hold, with pinned books that are indexed replacing their
/// index rows (the firmware's `bookRowCount`).
pub fn pinned_row_count(book_count: u16, pinned: usize, overlap: usize) -> usize {
    usize::from(book_count) + pinned.saturating_sub(overlap)
}

/// Whether the pinned overlay is shown: only the unfiltered, descending
/// Recent shelf. Ascending asks for oldest-first and search is index-only.
pub fn pins_visible(active_tab: u8, descending: bool, query_empty: bool) -> bool {
    active_tab == crate::config::TAB_RECENT && descending && query_empty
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
