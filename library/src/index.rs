//! The CLX1 library index reader: header validation, sort permutations,
//! fixed 128-byte records and the range-read blob fields.
//!
//! Everything here is generic over [`ReadAt`], a ranged file read. On the
//! reader that is the device's SD card through `dsn_fs_read_at`; the unit
//! tests hand it a byte slice. When the firmware grows a library-query call,
//! replacing this file (or its reader) is the only change the app needs.
//!
//! Nothing proportional to the library is kept in memory: the header is 64
//! bytes and every row is read from the card when it is shown.

use alloc::string::String;
use alloc::vec::Vec;

use crate::text;

pub const CLIX_ALIGN: u32 = 512;
pub const CLIX_FOLD_VERSION: u8 = 5;
pub const CLIX_MAX_RECORDS: u16 = 4096;
pub const CLIX_FLAG_SERIES_DEGRADED: u8 = 1 << 2;
const CLIX_METADATA_SERIES_READ: u8 = 1 << 2;
const CLIX_FOLD_BYTES: usize = 96;
const CLIX_AUTHOR_KEY_BYTES: usize = 12;
const RECORD_BYTES: u32 = 128;
const HEADER_BYTES: usize = 64;

/// A ranged read over one file: up to `out.len()` bytes from `offset`, the
/// number of bytes read (0 at end of file), or a negative error.
pub trait ReadAt {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32;
}

impl<T: ReadAt + ?Sized> ReadAt for &T {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        (**self).read_at(offset, out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexError {
    /// The index could not be opened or read.
    Missing,
    /// The header or file is cut short.
    Truncated,
    BadMagic,
    UnsupportedVersion(u8),
    StaleFold(u8),
    /// Header counts or section offsets do not fit together.
    BadLayout,
    /// The file's real length is not `selfSize` (longer, or a probe failed).
    SizeMismatch,
    /// A record carried undefined metadata status bits.
    BadRecord,
    /// A read failed after the header was accepted.
    Io,
}

impl IndexError {
    /// The user-facing explanation: a heading and up to three short lines.
    pub fn describe(&self) -> (String, Vec<String>) {
        let mut lines = Vec::new();
        let heading = match self {
            IndexError::Missing => {
                lines.push(String::from("Open the reader's Library once to"));
                lines.push(String::from("build /.crosspoint/library.idx, then"));
                lines.push(String::from("reopen this app."));
                "No library index found"
            }
            IndexError::UnsupportedVersion(version) => {
                let mut first = String::from("The index is format v");
                crate::config::push_u8(&mut first, *version);
                first.push('.');
                lines.push(first);
                lines.push(String::from("This app reads v2 and v4 indexes."));
                lines.push(String::from("Rebuild it in the reader's Library."));
                "Unsupported library index"
            }
            IndexError::StaleFold(version) => {
                let mut first = String::from("The index needs rebuilding (fold v");
                crate::config::push_u8(&mut first, *version);
                first.push_str(").");
                lines.push(first);
                lines.push(String::from("Rebuild it in the reader's Library."));
                "Unsupported library index"
            }
            IndexError::BadMagic
            | IndexError::BadLayout
            | IndexError::SizeMismatch
            | IndexError::BadRecord => {
                lines.push(String::from("The index is damaged or incomplete."));
                lines.push(String::from("Rebuild it in the reader's Library."));
                "Library index unreadable"
            }
            IndexError::Truncated => {
                lines.push(String::from("The index was cut short."));
                lines.push(String::from("Rebuild it in the reader's Library."));
                "Library index unreadable"
            }
            IndexError::Io => {
                lines.push(String::from("The card could not be read."));
                lines.push(String::from("Close other apps and try again."));
                "Library index unreadable"
            }
        };
        (String::from(heading), lines)
    }
}

/// The eight sort orders the shelf offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortOrder {
    RecentAsc,
    RecentDesc,
    TitleAsc,
    TitleDesc,
    AuthorAsc,
    AuthorDesc,
    SeriesAsc,
    SeriesDesc,
}

impl SortOrder {
    pub fn for_tab(tab: u8, descending_mask: u8) -> SortOrder {
        let desc = (descending_mask & (1 << tab)) != 0;
        match tab {
            crate::config::TAB_TITLE => {
                if desc {
                    SortOrder::TitleDesc
                } else {
                    SortOrder::TitleAsc
                }
            }
            crate::config::TAB_AUTHOR => {
                if desc {
                    SortOrder::AuthorDesc
                } else {
                    SortOrder::AuthorAsc
                }
            }
            crate::config::TAB_SERIES => {
                if desc {
                    SortOrder::SeriesDesc
                } else {
                    SortOrder::SeriesAsc
                }
            }
            _ => {
                if desc {
                    SortOrder::RecentDesc
                } else {
                    SortOrder::RecentAsc
                }
            }
        }
    }

    pub fn is_descending(self) -> bool {
        matches!(
            self,
            SortOrder::RecentDesc
                | SortOrder::TitleDesc
                | SortOrder::AuthorDesc
                | SortOrder::SeriesDesc
        )
    }

    pub fn tab(self) -> u8 {
        match self {
            SortOrder::RecentAsc | SortOrder::RecentDesc => crate::config::TAB_RECENT,
            SortOrder::TitleAsc | SortOrder::TitleDesc => crate::config::TAB_TITLE,
            SortOrder::AuthorAsc | SortOrder::AuthorDesc => crate::config::TAB_AUTHOR,
            SortOrder::SeriesAsc | SortOrder::SeriesDesc => crate::config::TAB_SERIES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub version: u8,
    pub fold_version: u8,
    pub flags: u8,
    pub metadata_enabled: bool,
    metadata_raw: u8,
    pub book_count: u16,
    pub folder_count: u16,
    pub next_first_seen: u16,
    pub folder_start: u32,
    pub folder_len: u32,
    pub record_start: u32,
    pub perm_start: u32,
    pub name_start: u32,
    pub name_len: u32,
    pub self_size: u32,
}

impl Header {
    fn parse(bytes: &[u8; HEADER_BYTES]) -> Header {
        Header {
            version: bytes[4],
            fold_version: bytes[5],
            flags: bytes[6],
            metadata_enabled: bytes[7] != 0,
            metadata_raw: bytes[7],
            book_count: le_u16(&bytes[8..10]),
            folder_count: le_u16(&bytes[10..12]),
            next_first_seen: le_u16(&bytes[12..14]),
            folder_start: le_u32(&bytes[16..20]),
            folder_len: le_u32(&bytes[20..24]),
            record_start: le_u32(&bytes[24..28]),
            perm_start: le_u32(&bytes[28..32]),
            name_start: le_u32(&bytes[32..36]),
            name_len: le_u32(&bytes[36..40]),
            self_size: le_u32(&bytes[40..44]),
        }
    }

    /// Whether this index carries the series permutations and blob fields.
    pub fn supports_series(&self) -> bool {
        self.version >= 4
    }

    /// Whether the Series tab may be offered: v4 layout and trustworthy order.
    pub fn series_available(&self) -> bool {
        self.supports_series() && (self.flags & CLIX_FLAG_SERIES_DEGRADED) == 0
    }

    #[allow(dead_code)]
    pub fn series_degraded(&self) -> bool {
        (self.flags & CLIX_FLAG_SERIES_DEGRADED) != 0
    }

    fn author_offset(&self, k: u16) -> u32 {
        self.perm_start + u32::from(k) * 2
    }

    fn arrival_offset(&self, k: u16) -> u32 {
        self.perm_start + (u32::from(self.book_count) + u32::from(k)) * 2
    }

    fn series_asc_offset(&self, k: u16) -> u32 {
        self.perm_start + (u32::from(self.book_count) * 2 + u32::from(k)) * 2
    }

    fn series_desc_offset(&self, k: u16) -> u32 {
        self.perm_start + (u32::from(self.book_count) * 3 + u32::from(k)) * 2
    }

    fn record_offset(&self, ordinal: u16) -> u32 {
        self.record_start + u32::from(ordinal) * RECORD_BYTES
    }
}

fn le_u16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

const RECORD_CHUNK_RECORDS: usize = 16;
const RECORD_CHUNK_BYTES: usize = RECORD_CHUNK_RECORDS * RECORD_BYTES as usize;
const PERM_CHUNK_ENTRIES: usize = RECORD_CHUNK_BYTES / 2;
const SECTION_CHUNK_BYTES: usize = 2048;

/// Worst-case heap needed by the fast Author/Series group scan at the index
/// format's 4,096-book maximum: the per-book `u64` key hash array, the `u16`
/// group-start map and the reused chunk scratch buffer. The host test holds
/// the declared app heap above this with room for the XPUI/runtime state.
pub const MAX_FAST_GROUP_SCAN_BYTES: usize = (CLIX_MAX_RECORDS as usize)
    * (core::mem::size_of::<u64>() + core::mem::size_of::<u16>())
    + RECORD_CHUNK_BYTES
    + if SECTION_CHUNK_BYTES > PERM_CHUNK_ENTRIES * 2 {
        SECTION_CHUNK_BYTES
    } else {
        PERM_CHUNK_ENTRIES * 2
    };

/// Fallible zeroed scratch buffer for the chunked scans: `None` when the
/// heap cannot hold it, which callers turn into leaving the view expanded.
fn alloc_zeroed(len: usize) -> Option<Vec<u8>> {
    let mut buf: Vec<u8> = Vec::new();
    if buf.try_reserve_exact(len).is_err() {
        return None;
    }
    buf.resize(len, 0);
    Some(buf)
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

/// Parses one fixed 128-byte record with the same clamping and status checks
/// as `read_record`, shared by the per-row reader and the chunked scans.
fn parse_record_slice(
    bytes: &[u8],
    version: u8,
    name_section_len: u32,
) -> Result<Record, IndexError> {
    if bytes.len() < RECORD_BYTES as usize {
        return Err(IndexError::Truncated);
    }
    let mut record = Record {
        name_off: le_u32(&bytes[0..4]),
        file_size: le_u32(&bytes[4..8]),
        first_seen: le_u16(&bytes[8..10]),
        folder_id: le_u16(&bytes[10..12]),
        name_len: bytes[12],
        fold_len: bytes[13].min(CLIX_FOLD_BYTES as u8),
        author_key_len: bytes[14].min(CLIX_AUTHOR_KEY_BYTES as u8),
        metadata_status: bytes[15],
        fold: [0; CLIX_FOLD_BYTES],
        author_key: [0; CLIX_AUTHOR_KEY_BYTES],
        modification_time: le_u32(&bytes[124..128]),
    };
    record
        .fold
        .copy_from_slice(&bytes[16..16 + CLIX_FOLD_BYTES]);
    record
        .author_key
        .copy_from_slice(&bytes[112..112 + CLIX_AUTHOR_KEY_BYTES]);
    // Same status validation as the firmware: known low bits, plus the
    // series-read marker only on a v4 record.
    let base = record.metadata_status & !CLIX_METADATA_SERIES_READ;
    if base > 2 || (version < 4 && record.metadata_status & CLIX_METADATA_SERIES_READ != 0) {
        return Err(IndexError::BadRecord);
    }
    // A forged offset cannot wrap a later offset + length addition.
    if record.name_off > name_section_len {
        record.name_len = 0;
        record.name_off = 0;
    }
    Ok(record)
}

/// Chunked sequential reader over the name section, borrowing a caller-owned
/// scratch buffer so nothing large sits on the stack. The name section is
/// walked in ascending blob order, so each 2 KiB read serves many records;
/// an out-of-order (corrupt) offset simply refills the window there.
struct SectionWindow<'a, 'b, R: ReadAt> {
    index: &'a Index<R>,
    start: u32,
    end: u32,
    buf: &'b mut [u8],
    base: u32,
    len: u32,
}

impl<'a, 'b, R: ReadAt> SectionWindow<'a, 'b, R> {
    fn new(index: &'a Index<R>, buf: &'b mut [u8]) -> SectionWindow<'a, 'b, R> {
        let start = index.header.name_start;
        let end = start.saturating_add(index.header.name_len);
        SectionWindow {
            index,
            start,
            end,
            buf,
            base: 0,
            len: 0,
        }
    }

    fn fill(&mut self, at: u32) -> Result<(), IndexError> {
        if self.len != 0 && at >= self.base && at - self.base < self.len {
            return Ok(());
        }
        if at < self.start || at >= self.end || self.buf.is_empty() {
            return Ok(());
        }
        let want = (self.end - at).min(self.buf.len() as u32) as usize;
        let got = self.index.reader.read_at(at, &mut self.buf[..want]);
        if got < 0 {
            return Err(IndexError::Io);
        }
        if got as usize != want {
            return Err(IndexError::Truncated);
        }
        self.base = at;
        self.len = want as u32;
        Ok(())
    }

    fn byte(&mut self, at: u32) -> Result<Option<u8>, IndexError> {
        if at < self.start || at >= self.end {
            return Ok(None);
        }
        self.fill(at)?;
        if at < self.base || at - self.base >= self.len {
            return Ok(None);
        }
        Ok(self.buf.get((at - self.base) as usize).copied())
    }

    fn copy_into(&mut self, at: u32, out: &mut [u8]) -> Result<bool, IndexError> {
        if at < self.start || at >= self.end {
            return Ok(false);
        }
        if out.len() as u64 > u64::from(self.end - at) {
            return Ok(false);
        }
        self.fill(at)?;
        let offset = (at - self.base) as usize;
        if at >= self.base && offset + out.len() <= self.len as usize {
            out.copy_from_slice(&self.buf[offset..offset + out.len()]);
            Ok(true)
        } else if self.buf.is_empty() {
            Ok(false)
        } else {
            // A field can only straddle the buffer if it is longer than the
            // window, which a 255-byte field never is; keep a direct fallback.
            self.index.read_exact(at, out)?;
            Ok(true)
        }
    }
}

fn align_up(value: u32) -> Option<u32> {
    value
        .checked_add(CLIX_ALIGN - 1)
        .map(|v| v & !(CLIX_ALIGN - 1))
}

/// Expected section offsets and file size for a version, book count and the
/// two variable section lengths. `None` when anything would overflow.
fn expected_layout(
    version: u8,
    book_count: u16,
    folder_len: u32,
    name_len: u32,
) -> Option<(u32, u32, u32, u32, u32)> {
    let permutations: u32 = match version {
        2 => 2,
        4 => 4,
        _ => return None,
    };
    let folder_start = CLIX_ALIGN;
    let record_start = align_up(folder_start.checked_add(folder_len)?)?;
    let perm_start = align_up(record_start.checked_add(u32::from(book_count) * RECORD_BYTES)?)?;
    let name_start = align_up(perm_start.checked_add(u32::from(book_count) * permutations * 2)?)?;
    let self_size = name_start.checked_add(name_len)?;
    Some((
        folder_start,
        record_start,
        perm_start,
        name_start,
        self_size,
    ))
}

/// Validates the header fields and section layout against the expected
/// layout. The file's actual size is checked separately by `open` using
/// probes, since the file API has no stat call.
fn validate_header(h: &Header) -> Result<(), IndexError> {
    if h.version != 2 && h.version != 4 {
        return Err(IndexError::UnsupportedVersion(h.version));
    }
    if h.fold_version != CLIX_FOLD_VERSION {
        return Err(IndexError::StaleFold(h.fold_version));
    }
    if h.metadata_raw > 1 || usize::from(h.book_count) > usize::from(CLIX_MAX_RECORDS) {
        return Err(IndexError::BadLayout);
    }
    if h.folder_count > h.book_count {
        return Err(IndexError::BadLayout);
    }
    if h.folder_len > 256u32.saturating_mul(u32::from(h.folder_count)) {
        return Err(IndexError::BadLayout);
    }
    if h.self_size < CLIX_ALIGN || h.folder_len > h.self_size || h.name_len > h.self_size {
        return Err(IndexError::BadLayout);
    }
    let Some((folder_start, record_start, perm_start, name_start, self_size)) =
        expected_layout(h.version, h.book_count, h.folder_len, h.name_len)
    else {
        return Err(IndexError::BadLayout);
    };
    if folder_start != h.folder_start
        || record_start != h.record_start
        || perm_start != h.perm_start
        || name_start != h.name_start
        || self_size != h.self_size
    {
        return Err(IndexError::BadLayout);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Record {
    pub name_off: u32,
    pub file_size: u32,
    pub first_seen: u16,
    pub folder_id: u16,
    pub name_len: u8,
    pub fold_len: u8,
    pub author_key_len: u8,
    pub metadata_status: u8,
    pub fold: [u8; CLIX_FOLD_BYTES],
    pub author_key: [u8; CLIX_AUTHOR_KEY_BYTES],
    pub modification_time: u32,
}

impl Record {
    pub fn folded(&self) -> &[u8] {
        &self.fold[..usize::from(self.fold_len)]
    }
}

impl Default for Record {
    fn default() -> Self {
        Record {
            name_off: 0,
            file_size: 0,
            first_seen: 0,
            folder_id: 0,
            name_len: 0,
            fold_len: 0,
            author_key_len: 0,
            metadata_status: 0,
            fold: [0; CLIX_FOLD_BYTES],
            author_key: [0; CLIX_AUTHOR_KEY_BYTES],
            modification_time: 0,
        }
    }
}

/// One book's strings from its name blob. Any field may legitimately be
/// empty (an unknown author, a title never read, a book without a series).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blob {
    pub name: String,
    pub author: String,
    pub title: String,
    pub series: String,
    pub series_index: String,
}

pub struct Index<R: ReadAt> {
    header: Header,
    reader: R,
}

impl<R: ReadAt> Index<R> {
    pub fn open(reader: R) -> Result<Index<R>, IndexError> {
        let mut bytes = [0u8; HEADER_BYTES];
        let got = reader.read_at(0, &mut bytes);
        if got < 0 {
            return Err(IndexError::Missing);
        }
        if got < HEADER_BYTES as i32 {
            return Err(IndexError::Truncated);
        }
        if &bytes[0..4] != b"CLX1" {
            return Err(IndexError::BadMagic);
        }
        let header = Header::parse(&bytes);
        validate_header(&header)?;

        // The file API has no stat call: the last byte exists and the byte
        // after `selfSize` is end-of-file exactly when the size matches.
        let mut probe = [0u8; 1];
        let last = reader.read_at(header.self_size - 1, &mut probe);
        if last < 0 {
            return Err(IndexError::Io);
        }
        if last != 1 {
            return Err(IndexError::Truncated);
        }
        let eof = reader.read_at(header.self_size, &mut probe);
        if eof < 0 {
            return Err(IndexError::Io);
        }
        if eof != 0 {
            return Err(IndexError::SizeMismatch);
        }
        Ok(Index { header, reader })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn book_count(&self) -> u16 {
        self.header.book_count
    }

    fn read_exact(&self, offset: u32, out: &mut [u8]) -> Result<(), IndexError> {
        let got = self.reader.read_at(offset, out);
        if got == out.len() as i32 {
            Ok(())
        } else if got < 0 {
            Err(IndexError::Io)
        } else {
            Err(IndexError::Truncated)
        }
    }

    /// Ordinal of the record at display position `row` in `order`, or `None`
    /// out of range (or for a series order an index does not carry).
    pub fn ordinal_for_row(&self, order: SortOrder, row: u16) -> Result<Option<u16>, IndexError> {
        if row >= self.header.book_count {
            return Ok(None);
        }
        let n = self.header.book_count;
        match order {
            SortOrder::TitleAsc => Ok(Some(row)),
            SortOrder::TitleDesc => Ok(Some(n - 1 - row)),
            SortOrder::AuthorAsc | SortOrder::AuthorDesc => {
                let k = if order == SortOrder::AuthorAsc {
                    row
                } else {
                    n - 1 - row
                };
                self.read_ordinal(self.header.author_offset(k))
            }
            SortOrder::RecentAsc | SortOrder::RecentDesc => {
                let k = if order == SortOrder::RecentAsc {
                    row
                } else {
                    n - 1 - row
                };
                self.read_ordinal(self.header.arrival_offset(k))
            }
            SortOrder::SeriesAsc | SortOrder::SeriesDesc => {
                if !self.header.supports_series() {
                    return Ok(None);
                }
                let offset = if order == SortOrder::SeriesAsc {
                    self.header.series_asc_offset(row)
                } else {
                    self.header.series_desc_offset(row)
                };
                self.read_ordinal(offset)
            }
        }
    }

    fn read_ordinal(&self, offset: u32) -> Result<Option<u16>, IndexError> {
        let mut bytes = [0u8; 2];
        self.read_exact(offset, &mut bytes)?;
        let ordinal = le_u16(&bytes);
        if ordinal < self.header.book_count {
            Ok(Some(ordinal))
        } else {
            Ok(None)
        }
    }

    pub fn read_record(&self, ordinal: u16) -> Result<Option<Record>, IndexError> {
        if ordinal >= self.header.book_count {
            return Ok(None);
        }
        let mut bytes = [0u8; RECORD_BYTES as usize];
        self.read_exact(self.header.record_offset(ordinal), &mut bytes)?;
        Ok(Some(parse_record_slice(
            &bytes,
            self.header.version,
            self.header.name_len,
        )?))
    }

    /// FNV-1a 64 over a complete card path: the same fingerprint the index
    /// builder and the firmware's recent-book lookup store in every blob.
    pub fn path_hash(path: &[u8]) -> u64 {
        fnv1a64(path)
    }

    /// The group-start row positions for `order`, built from bulk sequential
    /// reads instead of one random open per book.
    ///
    /// - Title: scans the fixed 128-byte record section in 2 KiB chunks and
    ///   compares folded initials; no permutation or blob read at all.
    /// - Author / Series: one chunked pass over the records and the name
    ///   section hashes each book's key into a compact per-book `u64` array
    ///   (at most 32 KiB at the 4,096-book cap), then one chunked pass over
    ///   the permutation finds the boundaries in sort order.
    ///
    /// `Ok(None)` means the heap could not hold that array (or the group map),
    /// so the caller can leave the list expanded rather than fail the screen.
    pub fn group_starts(&self, order: SortOrder) -> Result<Option<Vec<u16>>, IndexError> {
        let h = &self.header;
        let n = h.book_count;
        if n == 0 {
            return Ok(Some(Vec::new()));
        }
        let tab = order.tab();
        if tab == crate::config::TAB_RECENT {
            return Ok(Some(Vec::new()));
        }
        if tab == crate::config::TAB_SERIES && !h.supports_series() {
            return Ok(Some(Vec::new()));
        }
        let mut groups: Vec<u16> = Vec::new();
        if groups.try_reserve_exact(usize::from(n)).is_err() {
            return Ok(None);
        }
        match tab {
            crate::config::TAB_TITLE => {
                let Some(mut buf) = alloc_zeroed(RECORD_CHUNK_BYTES) else {
                    return Ok(None);
                };
                self.title_group_starts(order.is_descending(), &mut groups, &mut buf)?;
            }
            crate::config::TAB_AUTHOR | crate::config::TAB_SERIES => {
                let field: usize = if tab == crate::config::TAB_AUTHOR {
                    0
                } else {
                    3
                };
                let mut hashes: Vec<u64> = Vec::new();
                if hashes.try_reserve_exact(usize::from(n)).is_err() {
                    return Ok(None);
                }
                hashes.resize(usize::from(n), 0);
                let section_len = (h.name_len as usize).min(SECTION_CHUNK_BYTES);
                let section_len = section_len.max(PERM_CHUNK_ENTRIES * 2);
                let Some(mut scratch) = alloc_zeroed(RECORD_CHUNK_BYTES + section_len) else {
                    return Ok(None);
                };
                {
                    let (record_buf, section_buf) = scratch.split_at_mut(RECORD_CHUNK_BYTES);
                    self.hash_group_keys(field, &mut hashes, record_buf, section_buf)?;
                }
                self.permutation_group_starts(order, &hashes, &mut groups, &mut scratch)?;
            }
            _ => {}
        }
        Ok(Some(groups))
    }

    fn title_group_starts(
        &self,
        descending: bool,
        groups: &mut Vec<u16>,
        buf: &mut [u8],
    ) -> Result<(), IndexError> {
        let n = self.header.book_count;
        let mut have_previous = false;
        let mut previous: u32 = 0;
        let mut row: u16 = 0;
        if !descending {
            let mut base: u16 = 0;
            while base < n {
                let batch = usize::from((n - base).min(RECORD_CHUNK_RECORDS as u16));
                self.read_exact(
                    self.header.record_offset(base),
                    &mut buf[..batch * RECORD_BYTES as usize],
                )?;
                for chunk in buf[..batch * RECORD_BYTES as usize].as_chunks::<128>().0 {
                    let record =
                        parse_record_slice(chunk, self.header.version, self.header.name_len)?;
                    let initial = crate::text::folded_group_initial(record.folded());
                    if !have_previous || initial != previous {
                        groups.push(row);
                        previous = initial;
                        have_previous = true;
                    }
                    row = row.wrapping_add(1);
                }
                base += batch as u16;
            }
        } else {
            let chunks = usize::from(n).div_ceil(RECORD_CHUNK_RECORDS);
            for chunk_index in (0..chunks).rev() {
                let base = (chunk_index * RECORD_CHUNK_RECORDS) as u16;
                let batch = usize::from((n - base).min(RECORD_CHUNK_RECORDS as u16));
                self.read_exact(
                    self.header.record_offset(base),
                    &mut buf[..batch * RECORD_BYTES as usize],
                )?;
                for chunk in buf[..batch * RECORD_BYTES as usize]
                    .as_chunks::<128>()
                    .0
                    .iter()
                    .rev()
                {
                    let record =
                        parse_record_slice(chunk, self.header.version, self.header.name_len)?;
                    let initial = crate::text::folded_group_initial(record.folded());
                    if !have_previous || initial != previous {
                        groups.push(row);
                        previous = initial;
                        have_previous = true;
                    }
                    row = row.wrapping_add(1);
                }
            }
        }
        Ok(())
    }

    /// One chunked pass over the records and the name section hashes every
    /// ordinal's group key (field 0 = author, field 3 = series name).
    /// Both buffers live on the heap and are reused for every chunk.
    fn hash_group_keys(
        &self,
        field: usize,
        hashes: &mut [u64],
        record_buf: &mut [u8],
        section_buf: &mut [u8],
    ) -> Result<(), IndexError> {
        let h = &self.header;
        let n = h.book_count;
        let mut window = SectionWindow::new(self, section_buf);
        let mut base: u16 = 0;
        while base < n {
            let batch = usize::from((n - base).min(RECORD_CHUNK_RECORDS as u16));
            self.read_exact(
                h.record_offset(base),
                &mut record_buf[..batch * RECORD_BYTES as usize],
            )?;
            for (i, chunk) in record_buf[..batch * RECORD_BYTES as usize]
                .as_chunks::<128>()
                .0
                .iter()
                .enumerate()
            {
                let record = parse_record_slice(chunk, h.version, h.name_len)?;
                let ordinal = usize::from(base) + i;
                hashes[ordinal] = self.hash_group_key(&mut window, &record, field)?;
            }
            base += batch as u16;
        }
        Ok(())
    }

    /// Hashes one record's group key exactly as the per-book reader would
    /// build `GroupKey`: lossy display author bytes, or the folded series name
    /// with `0xFF` as the no-series sentinel (distinct from a punctuation-only
    /// name that folds to empty).
    fn hash_group_key(
        &self,
        window: &mut SectionWindow<'_, '_, R>,
        record: &Record,
        field: usize,
    ) -> Result<u64, IndexError> {
        let empty_key = |field: usize| -> u64 {
            if field == 3 {
                fnv1a64(&[0xFF])
            } else {
                fnv1a64(&[])
            }
        };
        if record.name_len == 0 {
            return Ok(empty_key(field));
        }
        let h = &self.header;
        let section = u64::from(h.name_len);
        let name_off = u64::from(record.name_off);
        if name_off + 8 > section {
            return Ok(empty_key(field));
        }
        let fields_at = name_off + 8 + u64::from(record.name_len);
        if fields_at >= section {
            return Ok(empty_key(field));
        }
        let section_start = u64::from(h.name_start);
        let end = section_start + section;
        let mut pos = section_start + fields_at;
        let mut value = [0u8; 255];
        for current in 0..=field {
            if pos >= end {
                return Ok(empty_key(field));
            }
            let Some(length) = window.byte(pos as u32)? else {
                return Ok(empty_key(field));
            };
            let length = usize::from(length);
            pos += 1;
            if pos + length as u64 > end {
                return Ok(empty_key(field));
            }
            if current == field {
                if length == 0 {
                    return Ok(empty_key(field));
                }
                if !window.copy_into(pos as u32, &mut value[..length])? {
                    return Ok(empty_key(field));
                }
                let text = String::from_utf8_lossy(&value[..length]);
                if field == 3 {
                    let folded = crate::text::fold(&text);
                    return Ok(fnv1a64(folded.as_bytes()));
                }
                return Ok(fnv1a64(text.as_bytes()));
            }
            pos += length as u64;
        }
        Ok(empty_key(field))
    }

    /// Walks the sort permutation in sequential chunks and records a
    /// group start wherever the key hash changes from the previous row.
    fn permutation_group_starts(
        &self,
        order: SortOrder,
        hashes: &[u64],
        groups: &mut Vec<u16>,
        buf: &mut [u8],
    ) -> Result<(), IndexError> {
        let h = &self.header;
        let n = h.book_count;
        let (base_offset, reverse) = match order {
            SortOrder::AuthorAsc => (h.author_offset(0), false),
            SortOrder::AuthorDesc => (h.author_offset(0), true),
            SortOrder::SeriesAsc => (h.series_asc_offset(0), false),
            SortOrder::SeriesDesc => (h.series_desc_offset(0), false),
            _ => return Ok(()),
        };
        let mut row: u16 = 0;
        let mut previous: u64 = 0;
        let mut have_previous = false;
        if !reverse {
            let mut k: u16 = 0;
            while k < n {
                let batch = usize::from((n - k).min(PERM_CHUNK_ENTRIES as u16));
                self.read_exact(base_offset + u32::from(k) * 2, &mut buf[..batch * 2])?;
                for pair in buf[..batch * 2].as_chunks::<2>().0 {
                    let ordinal = le_u16(pair);
                    if let Some(&hash) = hashes.get(usize::from(ordinal))
                        && (!have_previous || hash != previous)
                    {
                        groups.push(row);
                        previous = hash;
                        have_previous = true;
                    }
                    row = row.wrapping_add(1);
                }
                k += batch as u16;
            }
        } else {
            let mut remaining = n;
            while remaining > 0 {
                let batch = remaining.min(PERM_CHUNK_ENTRIES as u16);
                let start = remaining - batch;
                self.read_exact(
                    base_offset + u32::from(start) * 2,
                    &mut buf[..usize::from(batch) * 2],
                )?;
                for pair in buf[..usize::from(batch) * 2]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .rev()
                {
                    let ordinal = le_u16(pair);
                    if let Some(&hash) = hashes.get(usize::from(ordinal))
                        && (!have_previous || hash != previous)
                    {
                        groups.push(row);
                        previous = hash;
                        have_previous = true;
                    }
                    row = row.wrapping_add(1);
                }
                remaining = start;
            }
        }
        Ok(())
    }

    /// Ascending arrival rows for up to a page of path fingerprints, or
    /// `0xFFFF` for a fingerprint the index does not contain. One chunked
    /// pass over the records and their leading path hashes plus one over the
    /// arrival permutation: the same streaming lookup as the firmware's
    /// `recentRowsFor`, reading only ranges. `Ok(false)` means the scratch
    /// buffer could not be reserved and no lookup was attempted.
    pub fn arrival_rows_for_hashes(
        &self,
        hashes: &[u64],
        out_rows: &mut [u16],
    ) -> Result<bool, IndexError> {
        const NONE: u16 = 0xFFFF;
        for row in out_rows.iter_mut() {
            *row = NONE;
        }
        let h = &self.header;
        let n = h.book_count;
        if hashes.is_empty() || n == 0 || hashes.len() != out_rows.len() {
            return Ok(true);
        }
        let mut matched_ordinals = [NONE; 10];
        let count = hashes.len().min(matched_ordinals.len());
        let section_len = (h.name_len as usize).min(SECTION_CHUNK_BYTES);
        let section_len = section_len.max(PERM_CHUNK_ENTRIES * 2);
        let Some(mut scratch) = alloc_zeroed(RECORD_CHUNK_BYTES + section_len) else {
            return Ok(false);
        };
        let section = u64::from(h.name_len);
        let section_start = u64::from(h.name_start);
        {
            let (record_buf, section_buf) = scratch.split_at_mut(RECORD_CHUNK_BYTES);
            let mut window = SectionWindow::new(self, section_buf);
            let mut hash_bytes = [0u8; 8];
            let mut base: u16 = 0;
            let mut unmatched = count;
            while base < n && unmatched > 0 {
                let batch = usize::from((n - base).min(RECORD_CHUNK_RECORDS as u16));
                self.read_exact(
                    h.record_offset(base),
                    &mut record_buf[..batch * RECORD_BYTES as usize],
                )?;
                for (i, chunk) in record_buf[..batch * RECORD_BYTES as usize]
                    .as_chunks::<128>()
                    .0
                    .iter()
                    .enumerate()
                {
                    let record = parse_record_slice(chunk, h.version, h.name_len)?;
                    let at = u64::from(record.name_off);
                    if at + 8 > section {
                        continue;
                    }
                    if !window.copy_into((section_start + at) as u32, &mut hash_bytes)? {
                        continue;
                    }
                    let stored = u64::from_le_bytes(hash_bytes);
                    let ordinal = base + i as u16;
                    for pin in 0..count {
                        if matched_ordinals[pin] == NONE && hashes[pin] == stored {
                            matched_ordinals[pin] = ordinal;
                            unmatched -= 1;
                        }
                    }
                }
                base += batch as u16;
            }
            if unmatched == count {
                return Ok(true);
            }
        }
        // Walk the arrival permutation (oldest first) in chunks.
        let mut k: u16 = 0;
        let mut unresolved = count;
        while k < n && unresolved > 0 {
            let batch = usize::from((n - k).min(PERM_CHUNK_ENTRIES as u16));
            self.read_exact(
                h.arrival_offset(0) + u32::from(k) * 2,
                &mut scratch[..batch * 2],
            )?;
            for (i, pair) in scratch[..batch * 2].as_chunks::<2>().0.iter().enumerate() {
                let ordinal = le_u16(pair);
                for pin in 0..count {
                    if matched_ordinals[pin] == ordinal {
                        out_rows[pin] = k + i as u16;
                        unresolved -= 1;
                    }
                }
            }
            k += batch as u16;
        }
        Ok(true)
    }

    /// Reads a book's filename and blob fields (author, title, series name,
    /// volume text). The tail of the blob is fetched in one read when it fits
    /// in the chunk; anything longer falls back to ranged field reads.
    pub fn read_blob(&self, record: &Record) -> Result<Blob, IndexError> {
        let mut blob = Blob::default();
        if record.name_len == 0 {
            return Ok(blob);
        }
        let h = &self.header;
        let section = u64::from(h.name_len);
        let name_off = u64::from(record.name_off);
        if name_off + 8 > section {
            return Ok(blob);
        }
        let name_at = name_off + 8;
        let name_len = u64::from(record.name_len);
        if name_at + name_len > section {
            return Ok(blob);
        }
        let mut name_buf = [0u8; 255];
        self.read_exact(
            h.name_start + name_at as u32,
            &mut name_buf[..usize::from(record.name_len)],
        )?;
        blob.name = String::from_utf8_lossy(&name_buf[..usize::from(record.name_len)]).into_owned();

        let fields_at = name_at + name_len;
        if fields_at >= section {
            return Ok(blob);
        }
        let fields_avail = section - fields_at;
        let field_count: usize = if h.version == 2 { 3 } else { 5 };

        // One bounded read of the field tail (nameLen is not the blob size;
        // the fields follow the filename inside the name section).
        let chunk_cap = fields_avail.min(512) as usize;
        let mut chunk = [0u8; 512];
        let chunk_got = {
            let got = self
                .reader
                .read_at(h.name_start + fields_at as u32, &mut chunk[..chunk_cap]);
            if got < 0 {
                return Err(IndexError::Io);
            }
            (got as usize).min(chunk_cap)
        };
        let mut in_chunk = chunk_got > 0;
        let mut pos: u64 = 0;

        for field in 0..field_count {
            if fields_at + pos >= section {
                break;
            }
            let value: String;
            if in_chunk && (pos as usize) < chunk_got {
                let p = pos as usize;
                let field_len = chunk[p] as usize;
                if p + 1 + field_len <= chunk_got {
                    let raw = &chunk[p + 1..p + 1 + field_len];
                    value = String::from_utf8_lossy(raw).into_owned();
                    pos += 1 + field_len as u64;
                } else {
                    in_chunk = false;
                    let Some((v, next)) = self.read_field_ranged(fields_at + pos, section)? else {
                        break;
                    };
                    value = v;
                    pos = next;
                }
            } else {
                in_chunk = false;
                let Some((v, next)) = self.read_field_ranged(fields_at + pos, section)? else {
                    break;
                };
                value = v;
                pos = next;
            }
            match field {
                0 => blob.author = value,
                1 => blob.title = value,
                3 => blob.series = value,
                4 => blob.series_index = value,
                _ => {}
            }
        }
        Ok(blob)
    }

    /// Reads one length-prefixed field at `offset` relative to the name
    /// section; returns its text and the offset just past it.
    fn read_field_ranged(
        &self,
        offset: u64,
        section: u64,
    ) -> Result<Option<(String, u64)>, IndexError> {
        if offset >= section {
            return Ok(None);
        }
        let mut len_byte = [0u8; 1];
        self.read_exact(self.header.name_start + offset as u32, &mut len_byte)?;
        let len = u64::from(len_byte[0]);
        let data_at = offset + 1;
        if data_at + len > section {
            return Ok(None);
        }
        let mut buf = [0u8; 255];
        self.read_exact(
            self.header.name_start + data_at as u32,
            &mut buf[..len as usize],
        )?;
        Ok(Some((
            String::from_utf8_lossy(&buf[..len as usize]).into_owned(),
            data_at + len,
        )))
    }

    /// The book's absolute path on the card, rebuilt from its folder record
    /// and filename. Folder records are variable length, so this walks the
    /// folder section in 512-byte blocks; it runs only when opening a book.
    pub fn read_path(&self, record: &Record) -> Result<Option<String>, IndexError> {
        let h = &self.header;
        if record.folder_id >= h.folder_count || record.name_len == 0 {
            return Ok(None);
        }
        let end = h.folder_start + h.folder_len;
        if end > h.self_size || h.folder_start > end {
            return Ok(None);
        }
        let mut offset = h.folder_start;
        let mut block = [0u8; CLIX_ALIGN as usize];
        let mut block_start = 0u32;
        let mut block_end = 0u32;

        for id in 0..=record.folder_id {
            if offset >= end {
                return Ok(None);
            }
            if offset < block_start || offset >= block_end {
                block_start = offset;
                let want = (end - offset).min(CLIX_ALIGN) as usize;
                let got = self.reader.read_at(block_start, &mut block[..want]);
                if got < 0 {
                    return Err(IndexError::Io);
                }
                if got == 0 {
                    return Ok(None);
                }
                block_end = block_start + got as u32;
            }
            let path_len = block[(offset - block_start) as usize] as usize;
            if path_len == 0 {
                return Ok(None);
            }
            offset += 1;
            if u64::from(offset) + path_len as u64 > u64::from(end) {
                return Ok(None);
            }
            if id == record.folder_id {
                let mut dir_buf = [0u8; 255];
                if offset + path_len as u32 <= block_end {
                    let from = (offset - block_start) as usize;
                    dir_buf[..path_len].copy_from_slice(&block[from..from + path_len]);
                } else {
                    let got = self.reader.read_at(offset, &mut dir_buf[..path_len]);
                    if got < 0 {
                        return Err(IndexError::Io);
                    }
                    if got as usize != path_len {
                        return Ok(None);
                    }
                }
                let dir = core::str::from_utf8(&dir_buf[..path_len]).unwrap_or("");
                let name = self.read_name(record)?;
                let Some(name) = name else {
                    return Ok(None);
                };
                return Ok(Some(text::join_path(dir, &name)));
            }
            offset += path_len as u32;
        }
        Ok(None)
    }

    fn read_name(&self, record: &Record) -> Result<Option<String>, IndexError> {
        if record.name_len == 0 {
            return Ok(None);
        }
        let section = u64::from(self.header.name_len);
        let at = u64::from(record.name_off) + 8;
        let len = u64::from(record.name_len);
        if at + len > section {
            return Ok(None);
        }
        let mut buf = [0u8; 255];
        self.read_exact(
            self.header.name_start + at as u32,
            &mut buf[..record.name_len as usize],
        )?;
        Ok(Some(
            String::from_utf8_lossy(&buf[..record.name_len as usize]).into_owned(),
        ))
    }
}
