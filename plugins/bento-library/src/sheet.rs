//! Pure helpers for the book action sheet: action rows, metadata/progress
//! wording, responsive cover height and decoding `dsn_book_cover` output into
//! an XPUI bitmap. No device calls, so the host unit tests cover them.

use alloc::string::String;
use alloc::vec::Vec;

use crate::config::push_u32;

/// A book as the sheet shows it: stored catalogue metadata when available,
/// otherwise the recent-store title/author or the card filename.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetBook {
    pub path: String,
    pub title: String,
    pub author: String,
    pub series: String,
    pub series_index: String,
    pub in_catalogue: bool,
    pub recent_percent: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Read,
    Pin,
    Unpin,
    Delete,
    Cancel,
}

pub const MAX_ACTIONS: usize = 4;

/// Action rows in display order: Read/Continue first (default focus), then
/// Pin/Unpin, Delete (catalogue books only), and a visible Cancel row. Future
/// actions can slot in between Pin and Cancel.
pub fn actions(in_catalogue: bool, pinned: bool) -> ([Action; MAX_ACTIONS], usize) {
    let mut list = [Action::Read; MAX_ACTIONS];
    list[0] = Action::Read;
    list[1] = if pinned { Action::Unpin } else { Action::Pin };
    if in_catalogue {
        list[2] = Action::Delete;
        list[3] = Action::Cancel;
        (list, 4)
    } else {
        list[2] = Action::Cancel;
        (list, 3)
    }
}

pub fn action_label(action: Action, read_label: &str) -> &str {
    match action {
        Action::Read => read_label,
        Action::Pin => "Pin",
        Action::Unpin => "Unpin",
        Action::Delete => "Delete",
        Action::Cancel => "Cancel",
    }
}

/// The percent the sheet uses: `dsn_book_progress` (0..=100) first, then the
/// firmware recent-store percent fallback, or -1 when both are unknown.
pub fn progress_percent(api: i32, fallback: i32) -> i32 {
    if (0..=100).contains(&api) {
        api
    } else if (0..=100).contains(&fallback) {
        fallback
    } else {
        -1
    }
}

/// Sheet progress text: `Unread` (0/unknown), `N%` (1..=99) or `Read` (100).
pub fn progress_text(percent: i32) -> String {
    if percent >= 100 {
        return String::from("Read");
    }
    if percent >= 1 {
        let mut out = String::new();
        push_u32(&mut out, percent as u32);
        out.push('%');
        return out;
    }
    String::from("Unread")
}

/// Label of the first action: Continue once a book is partly read.
pub fn read_label(percent: i32) -> &'static str {
    if (1..=99).contains(&percent) {
        "Continue"
    } else {
        "Read"
    }
}

/// Series metadata line for the sheet: `Series #3.5`, `Series`, or empty
/// when the book has no series.
pub fn series_line(series: &str, index: &str) -> String {
    if series.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    out.push_str(series);
    if !index.is_empty() {
        out.push_str(" #");
        out.push_str(index);
    }
    out
}

/// Cover height for the sheet: 160 px on large panels, 136 px on portrait
/// panels, and a compact 104 px on short landscape ones.
pub fn cover_height(content_height: i32) -> i32 {
    if content_height >= 900 {
        160
    } else if content_height >= 560 {
        136
    } else {
        104
    }
}

pub const COVER_HEADER: usize = 4;

/// A decoded cover bitmap in XPUI's buffer format (clear bit = ink).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    pub data: Vec<u8>,
    pub width: i32,
    pub height: i32,
}

/// Decodes `dsn_book_cover`'s answer: `{u16 w, u16 h}` little-endian then
/// packed MSB-first rows where a set bit is ink. XPUI's `Image`/`draw_image`
/// uses a clear bit for ink, so every pixel byte is inverted after packing
/// the rows down over the header.
pub fn decode_cover(mut data: Vec<u8>, len: usize) -> Option<Cover> {
    let len = len.min(data.len());
    if len < COVER_HEADER {
        return None;
    }
    let width = i32::from(u16::from_le_bytes([data[0], data[1]]));
    let height = i32::from(u16::from_le_bytes([data[2], data[3]]));
    if width <= 0 || height <= 0 {
        return None;
    }
    let rows = (width as usize).div_ceil(8).checked_mul(height as usize)?;
    if rows == 0 || COVER_HEADER + rows > len {
        return None;
    }
    data.copy_within(COVER_HEADER..COVER_HEADER + rows, 0);
    data.truncate(rows);
    for byte in &mut data {
        *byte = !*byte;
    }
    Some(Cover {
        data,
        width,
        height,
    })
}
