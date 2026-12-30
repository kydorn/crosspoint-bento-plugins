//! Read-only view of the Library plugin's CAT3 catalogue cache, the firmware
//! recents store and the Library `pins`/`deleted` path files. Pure encoding,
//! decoding and validation helpers; the caller supplies the bytes through
//! ranged reads and never writes any of these files.

use alloc::string::String;
use alloc::vec::Vec;

pub use crate::fmt::push_u32;
pub use crate::hash::{fnv1a, fnv1a_update, nonempty_hash};

pub const SLOT_BYTES: usize = 1600;
pub const SLOTS_PER_SHARD: u16 = 8;
pub const SHARD_BYTES: usize = SLOT_BYTES * SLOTS_PER_SHARD as usize;
pub const META_BYTES: usize = 32;
pub const META_VERSION: u8 = 3;
pub const MAX_PATH_BYTES: usize = 511;
pub const MAX_FIELD_BYTES: usize = 255;
pub const MAX_INDEX_BYTES: usize = 24;
pub const MAX_HASH_BYTES: usize = 10;

const META_MAGIC: &[u8; 4] = b"CAT3";
const PATH_OFF: usize = 32;
const NAME_OFF: usize = PATH_OFF + MAX_PATH_BYTES;
const TITLE_OFF: usize = NAME_OFF + MAX_FIELD_BYTES;
const AUTHOR_OFF: usize = TITLE_OFF + MAX_FIELD_BYTES;
const SERIES_OFF: usize = AUTHOR_OFF + MAX_FIELD_BYTES;
const INDEX_OFF: usize = SERIES_OFF + MAX_FIELD_BYTES;

pub const MAX_RECENTS: usize = 10;
/// Upper bound of `dsn_recents`' answer: ten rows of the longest path (511 B),
/// title (255 B), author (255 B) and percent column, rounded up.
pub const RECENTS_BUFFER: usize = MAX_RECENTS * 1024 + 512;
pub const MAX_PINS: usize = 32;
/// Upper bound of `pins`/`deleted`: 32 paths of at most 511 bytes plus
/// newlines, rounded up (shared by the Library plugin).
pub const PATHS_BUFFER: usize = MAX_PINS * 512 + 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CatalogMeta {
    pub book_count: u16,
    pub next_first_seen: u32,
    pub tree_hash: u64,
}

/// Decodes the 32-byte `catalog-meta`: magic `CAT3`, version 3. The caller
/// must also reject a file longer than 32 bytes and a present `cat-rebuild`.
#[inline]
pub fn decode_meta(bytes: &[u8]) -> Option<CatalogMeta> {
    if bytes.len() != META_BYTES || &bytes[0..4] != META_MAGIC || bytes[4] != META_VERSION {
        return None;
    }
    Some(CatalogMeta {
        book_count: u16::from_le_bytes([bytes[8], bytes[9]]),
        next_first_seen: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
        tree_hash: u64::from_le_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ]),
    })
}

pub fn encode_meta(meta: &CatalogMeta, out: &mut [u8; META_BYTES]) {
    out.fill(0);
    out[0..4].copy_from_slice(META_MAGIC);
    out[4] = META_VERSION;
    out[8..10].copy_from_slice(&meta.book_count.to_le_bytes());
    out[12..16].copy_from_slice(&meta.next_first_seen.to_le_bytes());
    out[16..24].copy_from_slice(&meta.tree_hash.to_le_bytes());
}

/// Stable path identity used by recents and catalogue shards.
#[inline]
pub fn path_hash(path: &str) -> u64 {
    nonempty_hash(fnv1a(path.as_bytes()))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub path: String,
    pub name: String,
    pub title: String,
    pub author: String,
    pub series: String,
    pub series_index: String,
    pub path_hash: u64,
    pub first_seen: u32,
    pub file_size: u32,
}

impl Book {
    #[inline(never)]
    pub fn display_title(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else if !self.name.is_empty() {
            &self.name
        } else {
            "(untitled)"
        }
    }
}

#[inline]
fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[inline]
pub fn decode_slot(bytes: &[u8]) -> Option<Book> {
    if bytes.len() < SLOT_BYTES || bytes[0] != 1 {
        return None;
    }
    let name_len = usize::from(bytes[1]).min(MAX_FIELD_BYTES);
    let title_len = usize::from(bytes[2]).min(MAX_FIELD_BYTES);
    let author_len = usize::from(bytes[3]).min(MAX_FIELD_BYTES);
    let series_len = usize::from(bytes[4]).min(MAX_FIELD_BYTES);
    let index_len = usize::from(bytes[5]).min(MAX_INDEX_BYTES);
    let path_len = usize::from(u16::from_le_bytes([bytes[6], bytes[7]])).min(MAX_PATH_BYTES);
    Some(Book {
        path: lossy(&bytes[PATH_OFF..PATH_OFF + path_len]),
        name: lossy(&bytes[NAME_OFF..NAME_OFF + name_len]),
        title: lossy(&bytes[TITLE_OFF..TITLE_OFF + title_len]),
        author: lossy(&bytes[AUTHOR_OFF..AUTHOR_OFF + author_len]),
        series: lossy(&bytes[SERIES_OFF..SERIES_OFF + series_len]),
        series_index: lossy(&bytes[INDEX_OFF..INDEX_OFF + index_len]),
        path_hash: u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]),
        first_seen: u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
        file_size: u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]),
    })
}

/// Borrowed view into one encoded slot, for path/hash comparisons without
/// allocating strings on the scan path.
#[derive(Clone, Copy)]
pub struct SlotView<'a> {
    bytes: &'a [u8],
}

impl<'a> SlotView<'a> {
    pub fn parse(bytes: &'a [u8]) -> Option<SlotView<'a>> {
        if bytes.len() < SLOT_BYTES || bytes[0] != 1 {
            return None;
        }
        Some(SlotView {
            bytes: &bytes[..SLOT_BYTES],
        })
    }

    #[inline]
    fn field_len(&self, at: usize, max: usize) -> usize {
        usize::from(self.bytes[at]).min(max)
    }

    #[inline]
    fn path_len(&self) -> usize {
        usize::from(u16::from_le_bytes([self.bytes[6], self.bytes[7]])).min(MAX_PATH_BYTES)
    }

    #[inline]
    fn text_at(&self, start: usize, len: usize) -> &'a str {
        core::str::from_utf8(&self.bytes[start..start + len]).unwrap_or("")
    }

    #[inline]
    pub fn path(&self) -> &'a str {
        self.text_at(PATH_OFF, self.path_len())
    }

    #[inline]
    pub fn name(&self) -> &'a str {
        self.text_at(NAME_OFF, self.field_len(1, MAX_FIELD_BYTES))
    }

    #[inline]
    pub fn title(&self) -> &'a str {
        self.text_at(TITLE_OFF, self.field_len(2, MAX_FIELD_BYTES))
    }

    #[inline]
    pub fn author(&self) -> &'a str {
        self.text_at(AUTHOR_OFF, self.field_len(3, MAX_FIELD_BYTES))
    }

    #[inline]
    pub fn series(&self) -> &'a str {
        self.text_at(SERIES_OFF, self.field_len(4, MAX_FIELD_BYTES))
    }

    #[inline]
    pub fn series_index(&self) -> &'a str {
        self.text_at(INDEX_OFF, self.field_len(5, MAX_INDEX_BYTES))
    }

    pub fn path_hash(&self) -> u64 {
        u64::from_le_bytes([
            self.bytes[8],
            self.bytes[9],
            self.bytes[10],
            self.bytes[11],
            self.bytes[12],
            self.bytes[13],
            self.bytes[14],
            self.bytes[15],
        ])
    }

    #[inline(never)]
    pub fn first_seen(&self) -> u32 {
        u32::from_le_bytes([
            self.bytes[16],
            self.bytes[17],
            self.bytes[18],
            self.bytes[19],
        ])
    }

    #[inline]
    pub fn file_size(&self) -> u32 {
        u32::from_le_bytes([
            self.bytes[20],
            self.bytes[21],
            self.bytes[22],
            self.bytes[23],
        ])
    }

    #[inline]
    pub fn display_title(&self) -> &'a str {
        let title = self.title();
        if !title.is_empty() {
            title
        } else {
            let name = self.name();
            if !name.is_empty() { name } else { "(untitled)" }
        }
    }
}

#[inline]
pub fn slot_path_hash(bytes: &[u8]) -> Option<u64> {
    SlotView::parse(bytes).map(|view| view.path_hash())
}

#[inline]
pub fn slot_path_matches(bytes: &[u8], path: &str) -> bool {
    SlotView::parse(bytes).is_some_and(|view| view.path() == path)
}

/// Whether a catalogue slot represents a usable book row: valid slot marker,
/// path begins with `/`, and a non-empty display title/name.
#[inline]
pub fn slot_is_row(bytes: &[u8]) -> bool {
    let Some(view) = SlotView::parse(bytes) else {
        return false;
    };
    let path = view.path();
    if path.is_empty() || !path.starts_with('/') {
        return false;
    }
    // Use the stored lengths: invalid UTF-8 decodes lossily into replacement
    // characters, which are still a non-empty title/name.
    let name_len = usize::from(bytes[1]).min(MAX_FIELD_BYTES);
    let title_len = usize::from(bytes[2]).min(MAX_FIELD_BYTES);
    name_len > 0 || title_len > 0
}

/// Encodes one slot for fixtures/tests and format checks; the app itself
/// never writes catalogue slots. A slice shorter than [`SLOT_BYTES`] is left
/// untouched, and bytes past the slot in a longer slice are left untouched.
#[inline]
pub fn encode_slot(book: &Book, out: &mut [u8]) {
    if out.len() < SLOT_BYTES {
        return;
    }
    let out = &mut out[..SLOT_BYTES];
    out.fill(0);
    let path = clamp_utf8(&book.path, MAX_PATH_BYTES);
    let name = clamp_utf8(&book.name, MAX_FIELD_BYTES);
    let title = clamp_utf8(book.title.trim_ascii(), MAX_FIELD_BYTES);
    let author = clamp_utf8(book.author.trim_ascii(), MAX_FIELD_BYTES);
    let series = clamp_utf8(book.series.trim_ascii(), MAX_FIELD_BYTES);
    let index = if series.is_empty() {
        ""
    } else {
        clamp_utf8(book.series_index.trim_ascii(), MAX_INDEX_BYTES)
    };
    let path = path.as_bytes();
    let name = name.as_bytes();
    let title = title.as_bytes();
    let author = author.as_bytes();
    let series = series.as_bytes();
    let index = index.as_bytes();
    out[0] = 1;
    out[1] = name.len() as u8;
    out[2] = title.len() as u8;
    out[3] = author.len() as u8;
    out[4] = series.len() as u8;
    out[5] = index.len() as u8;
    out[6..8].copy_from_slice(&(path.len() as u16).to_le_bytes());
    out[8..16].copy_from_slice(&book.path_hash.to_le_bytes());
    out[16..20].copy_from_slice(&book.first_seen.to_le_bytes());
    out[20..24].copy_from_slice(&book.file_size.to_le_bytes());
    out[PATH_OFF..PATH_OFF + path.len()].copy_from_slice(path);
    out[NAME_OFF..NAME_OFF + name.len()].copy_from_slice(name);
    out[TITLE_OFF..TITLE_OFF + title.len()].copy_from_slice(title);
    out[AUTHOR_OFF..AUTHOR_OFF + author.len()].copy_from_slice(author);
    out[SERIES_OFF..SERIES_OFF + series.len()].copy_from_slice(series);
    out[INDEX_OFF..INDEX_OFF + index.len()].copy_from_slice(index);
}

fn clamp_utf8(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentEntry {
    pub path: String,
    pub title: String,
    pub author: String,
    /// Signed percent column from the store: 1..=99 shows "N%", 100 shows
    /// "Read"; 0, negative, invalid or out-of-range show no badge.
    pub percent: i32,
}

/// Parses the firmware's recent-books rows (`path<TAB>title<TAB>author<TAB>percent`),
/// keeping the store's order (newest read first), skipping malformed rows and
/// non-library files, dropping duplicate paths, keeping at most ten.
#[inline]
pub fn parse_recents(bytes: &[u8]) -> Vec<RecentEntry> {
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

#[inline]
fn copy_text(bytes: &[u8]) -> Option<String> {
    let text = core::str::from_utf8(bytes).ok()?;
    let mut out = String::new();
    if out.try_reserve_exact(text.len()).is_err() {
        return None;
    }
    out.push_str(text);
    Some(out)
}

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

/// How a book's reading progress is shown compactly: a percent badge for
/// 1..=99, a checkmark for a finished book (100), or nothing for unknown/0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressMark {
    #[default]
    None,
    Percent,
    Read,
}

/// Classifies a 0..=100 progress percent so views can pick a text badge or
/// the finished checkmark without comparing rendered strings.
#[inline]
pub fn progress_mark(percent: i32) -> ProgressMark {
    if percent == 100 {
        ProgressMark::Read
    } else if (1..=99).contains(&percent) {
        ProgressMark::Percent
    } else {
        ProgressMark::None
    }
}

/// Right-aligned progress badge for Recent/Pinned rows: `N%` (1..=99),
/// `Read` (100), or `None` for unknown/0.
#[inline]
pub fn progress_badge(percent: i32) -> Option<String> {
    match progress_mark(percent) {
        ProgressMark::None => None,
        ProgressMark::Read => copy_text(b"Read"),
        ProgressMark::Percent => {
            let mut out = String::new();
            out.try_reserve_exact(8).ok()?;
            push_u32(&mut out, percent as u32);
            out.push('%');
            Some(out)
        }
    }
}

/// Parses newline/CR separated card book paths (Library `pins` and `deleted`
/// files): keeps order, skips malformed/non-book/duplicate paths, caps at 32.
#[inline]
pub fn parse_path_list(bytes: &[u8]) -> Vec<String> {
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
        if !is_library_book_file(path) || out.iter().any(|kept| kept == path) {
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

#[inline]
pub fn encode_paths(paths: &[String]) -> Vec<u8> {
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

/// Whether `path` is a book file the firmware's Library would index: a
/// non-hidden file under the card root with an EPUB, XTC/XTCH, TXT or MD
/// extension, outside the root resource folders and generated root text
/// files. A compact port of the builder's `isLibraryBookFile`.
#[inline]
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
    let raw = path.as_bytes();
    let mut start = 0;
    while start < raw.len() && raw[start] == b'/' {
        start += 1;
    }
    let mut end = raw.len();
    while end > start && raw[end - 1] == b'/' {
        end -= 1;
    }
    if path[start..end].eq_ignore_ascii_case(last_component)
        && (last_component.eq_ignore_ascii_case("My Clippings.txt")
            || last_component.eq_ignore_ascii_case("crash_report.txt"))
    {
        return false;
    }
    has_book_extension(last_component)
}

#[inline]
fn is_hidden_system(component: &str) -> bool {
    component.eq_ignore_ascii_case("System Volume Information")
        || component.eq_ignore_ascii_case("XTCache")
}

#[inline]
fn is_resource_folder(component: &str) -> bool {
    const FOLDERS: [&str; 5] = ["fonts", "dictionaries", "plugins", "sleep", "sleep-overlay"];
    FOLDERS
        .iter()
        .any(|folder| component.eq_ignore_ascii_case(folder))
}

#[inline]
fn has_book_extension(name: &str) -> bool {
    let bytes = name.as_bytes();
    let mut dot = None;
    let mut i = bytes.len();
    while i > 0 {
        i -= 1;
        if bytes[i] == b'.' {
            dot = Some(i);
            break;
        }
    }
    let Some(dot) = dot else {
        return false;
    };
    if dot == 0 {
        return false;
    }
    let extension = &name[dot + 1..];
    ["epub", "txt", "md", "xtc", "xtch"]
        .iter()
        .any(|wanted| extension.eq_ignore_ascii_case(wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_roundtrip_and_version() {
        let meta = CatalogMeta {
            book_count: 12,
            next_first_seen: 42,
            tree_hash: 0x0123_4567_89ab_cdef,
        };
        let mut bytes = [0u8; META_BYTES];
        encode_meta(&meta, &mut bytes);
        assert_eq!(decode_meta(&bytes), Some(meta));
        bytes[4] = 4;
        assert_eq!(decode_meta(&bytes), None);
        assert_eq!(decode_meta(&bytes[..31]), None);
    }

    #[test]
    fn slot_roundtrip() {
        let book = Book {
            path: String::from("/books/a.epub"),
            name: String::from("a.epub"),
            title: String::from("A Book"),
            author: String::from("An Author"),
            series: String::from("A Series"),
            series_index: String::from("2"),
            path_hash: path_hash("/books/a.epub"),
            first_seen: 7,
            file_size: 123,
        };
        let mut bytes = [0u8; SLOT_BYTES];
        encode_slot(&book, &mut bytes);
        let view = SlotView::parse(&bytes).unwrap();
        assert_eq!(view.path(), "/books/a.epub");
        assert_eq!(view.display_title(), "A Book");
        assert_eq!(view.series(), "A Series");
        assert_eq!(view.first_seen(), 7);
        assert_eq!(view.file_size(), 123);
        assert_eq!(decode_slot(&bytes).unwrap(), book);
        assert!(!slot_is_row(&bytes[..SLOT_BYTES - 1]));
    }

    #[test]
    fn encode_slot_slice_length_bounds() {
        let book = Book {
            path: String::from("/books/a.epub"),
            path_hash: path_hash("/books/a.epub"),
            first_seen: 3,
            ..Book::default()
        };
        let mut short = [0xEEu8; SLOT_BYTES - 1];
        encode_slot(&book, &mut short);
        assert!(short.iter().all(|&byte| byte == 0xEE));
        let mut long = [0xEEu8; SLOT_BYTES + 8];
        encode_slot(&book, &mut long);
        assert_eq!(&long[..SLOT_BYTES], &{
            let mut expected = [0u8; SLOT_BYTES];
            encode_slot(&book, &mut expected);
            expected
        });
        assert!(long[SLOT_BYTES..].iter().all(|&byte| byte == 0xEE));
    }

    #[test]
    fn path_lists_cap_dedupe_and_recents_limits() {
        let mut text = String::new();
        for i in 0..40 {
            text.push_str("/books/");
            push_u32(&mut text, i);
            text.push_str(".epub\r\n");
        }
        text.push_str("/books/1.epub\n../escape.epub\n/plugins/x.epub\n");
        let paths = parse_path_list(text.as_bytes());
        assert_eq!(paths.len(), MAX_PINS);
        assert_eq!(paths[0], "/books/0.epub");
        assert_eq!(paths[31], "/books/31.epub");

        let mut recents = String::new();
        for i in 0..15 {
            recents.push_str("/books/b");
            push_u32(&mut recents, i);
            recents.push_str(".epub\tTitle\tAuthor\t");
            push_u32(&mut recents, i * 7);
            recents.push('\n');
        }
        let rows = parse_recents(recents.as_bytes());
        assert_eq!(rows.len(), MAX_RECENTS);
        assert_eq!(rows[9].percent, 63);
        assert_eq!(
            parse_recents(b"bad\n/books/a.epub\tT\tA\tnotnum\n")[0].percent,
            0
        );
    }

    #[test]
    fn corrupt_slots_and_clamped_lengths() {
        assert!(decode_slot(&[0u8; SLOT_BYTES]).is_none());
        let mut slot = [0u8; SLOT_BYTES];
        slot[0] = 1;
        slot[6..8].copy_from_slice(&511u16.to_le_bytes());
        // Path bytes left zero: empty path is not a usable row.
        assert!(!slot_is_row(&slot));
        let mut bad_utf8 = [0u8; SLOT_BYTES];
        bad_utf8[0] = 1;
        bad_utf8[1] = 3;
        bad_utf8[6..8].copy_from_slice(&7u16.to_le_bytes());
        bad_utf8[32..39].copy_from_slice(b"/a.epub");
        bad_utf8[543..546].copy_from_slice(&[0xff, 0xfe, b'x']);
        let book = decode_slot(&bad_utf8).unwrap();
        assert_eq!(book.path, "/a.epub");
        assert!(book.name.contains('x'));
        assert!(slot_is_row(&bad_utf8));
    }

    #[test]
    fn recents_and_paths_parse() {
        let bytes = b"/books/a.epub\tA\tAuthor\t42\nbad\n/books/a.epub\tDup\tX\t1\n/books/b.txt\t\tWriter\t-1\n";
        let rows = parse_recents(bytes);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].percent, 42);
        assert_eq!(rows[1].path, "/books/b.txt");
        assert_eq!(progress_badge(42).as_deref(), Some("42%"));
        assert_eq!(progress_badge(100).as_deref(), Some("Read"));
        assert_eq!(progress_badge(0), None);
        assert_eq!(progress_mark(-1), ProgressMark::None);
        assert_eq!(progress_mark(0), ProgressMark::None);
        assert_eq!(progress_mark(1), ProgressMark::Percent);
        assert_eq!(progress_mark(99), ProgressMark::Percent);
        assert_eq!(progress_mark(100), ProgressMark::Read);
        assert_eq!(progress_mark(101), ProgressMark::None);
        assert_eq!(progress_badge(99).as_deref(), Some("99%"));
        assert_eq!(progress_badge(101), None);
        let paths = parse_path_list(b"/books/a.epub\r\n/books/a.epub\nnot/a/book\n/books/c.epub");
        assert_eq!(
            paths,
            [String::from("/books/a.epub"), String::from("/books/c.epub")]
        );
    }
}
