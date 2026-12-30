//! The device edge: scanning the SD card into the plugin-owned catalogue,
//! reading/writing its shards and order files, the app-local settings file,
//! the firmware keyboard and opening a book. Every host call lives here; pure
//! parsing/sorting lives in `series`, `catalog`, `recents` and `text`.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::hash::fnv1a_update;
use dessen_ui::status::Status;
use dessen_ui::text::Clock;
use xpui_dessen::system::{
    DSN_PWR_CHARGING, DSN_PWR_FULL, dsn_battery, dsn_book_cover, dsn_book_progress, dsn_clock,
    dsn_device, dsn_fs_app_dir, dsn_fs_delete, dsn_fs_list, dsn_fs_read, dsn_fs_read_at,
    dsn_fs_write, dsn_open_book, dsn_recents, dsn_text_input,
};

use crate::catalog::{
    self, Book, BookLookup, CatalogMeta, CatalogWriter, META_BYTES, SHARD_BYTES, SLOT_BYTES,
    SLOTS_PER_SHARD, SortOrder,
};
use crate::config::{TAB_AUTHOR, TAB_SERIES, TAB_TITLE};
use crate::recents;
use crate::series::{self, ReadAt};
use crate::sheet;

const SETTINGS_NAME: &[u8] = b"/settings";
const PINS_NAME: &[u8] = b"/pins";
const DELETED_NAME: &[u8] = b"/deleted";
const CATALOG_META: &[u8] = b"/catalog-meta";
const HASHES_NAME: &[u8] = b"/cat-hashes";
const REBUILD_MARKER: &[u8] = b"/cat-rebuild";
const RECORD_PREFIX: &[u8] = b"/cat-rec-";
const NEW_PREFIX: &[u8] = b"/cat-new-";
const HASH_RECORD_BYTES: usize = 10;
const WALK_BUFFER_BYTES: usize = 48 * 1024;
const MAX_LIBRARY_DEPTH: u8 = 5;

/// Stepwise changed-size metadata refresh state (one shard per step so the
/// screen can render progress between chunks without walking directories).
pub struct SizeRefreshJob {
    count: u16,
    done: u16,
    old_shards: u16,
    next_shard: u16,
    changed: bool,
    saving: bool,
    shard_buf: Vec<u8>,
}

struct WalkFrame {
    dir: String,
    depth: u8,
    subdirs: Vec<String>,
    next_subdir: usize,
    next_entry: usize,
    files_done: bool,
}

/// Stepwise full rebuild state: resumable depth-first card walk plus staged
/// shard writing and the old catalogue lookup index.
pub struct RebuildJob {
    total: u16,
    done: u16,
    old_count: u16,
    old_shards: u32,
    old_hash_records: Vec<u8>,
    old_hashes: Vec<u64>,
    old_perm: Vec<u16>,
    old_slot: Vec<u8>,
    next_first_seen: u32,
    shard_buf: Vec<u8>,
    shard_index: u16,
    actual_hash: u64,
    listing: Vec<u8>,
    entries: Vec<(u32, u16)>,
    frames: Vec<WalkFrame>,
    saving: bool,
}

pub enum RefreshJob {
    Sizes(SizeRefreshJob),
    Rebuild(Box<RebuildJob>),
}

impl RefreshJob {
    pub fn progress(&self) -> (u16, u16, &'static str) {
        match self {
            RefreshJob::Sizes(job) => (job.done, job.count, "Checking books"),
            RefreshJob::Rebuild(job) => (job.done, job.total, "Reading books"),
        }
    }
}

pub enum RefreshStep {
    Continue,
    Saving,
    Done(bool),
}

pub enum RefreshOutcome {
    Unchanged,
    Job(RefreshJob),
}

/// Reads ranges of one book file on the card for the EPUB metadata parser.
pub struct PathReader<'a> {
    pub path: &'a [u8],
}

impl ReadAt for PathReader<'_> {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        dsn_fs_read_at(self.path, offset, out)
    }
}

fn app_path_suffix(suffix: &[u8], buf: &mut [u8; 256]) -> Option<usize> {
    let n = dsn_fs_app_dir(&mut buf[..255]);
    if n <= 0 {
        return None;
    }
    let n = (n as usize).min(buf.len());
    if n + suffix.len() > buf.len() {
        return None;
    }
    buf[n..n + suffix.len()].copy_from_slice(suffix);
    Some(n + suffix.len())
}

/// The app-local settings (`<app folder>/settings`), or 0 when missing.
pub fn load_config(out: &mut [u8]) -> i32 {
    let mut path = [0u8; 256];
    let Some(len) = app_path_suffix(SETTINGS_NAME, &mut path) else {
        return 0;
    };
    let got = dsn_fs_read_at(&path[..len], 0, out);
    if got < 0 { 0 } else { got }
}

/// Writes the settings file; false when the card refused it.
pub fn save_config(data: &[u8]) -> bool {
    let mut path = [0u8; 256];
    let Some(len) = app_path_suffix(SETTINGS_NAME, &mut path) else {
        return false;
    };
    dsn_fs_write(&path[..len], data) == 0
}

fn read_app_file(suffix: &[u8], out: &mut [u8]) -> i32 {
    let mut path = [0u8; 256];
    let Some(len) = app_path_suffix(suffix, &mut path) else {
        return -1;
    };
    dsn_fs_read_at(&path[..len], 0, out)
}

fn write_app_file(suffix: &[u8], data: &[u8]) -> bool {
    let mut path = [0u8; 256];
    let Some(len) = app_path_suffix(suffix, &mut path) else {
        return false;
    };
    dsn_fs_write(&path[..len], data) == 0
}

/// Reads the plugin-owned pin list paths; 0 when missing/empty, negative on
/// error.
pub fn load_pins(out: &mut [u8]) -> i32 {
    read_app_file(PINS_NAME, out)
}

pub fn save_pins(data: &[u8]) -> bool {
    write_app_file(PINS_NAME, data)
}

/// Reads the deleted-path tombstones used to hide stale firmware recents.
pub fn load_deleted(out: &mut [u8]) -> i32 {
    read_app_file(DELETED_NAME, out)
}

pub fn save_deleted(data: &[u8]) -> bool {
    write_app_file(DELETED_NAME, data)
}

/// What `dsn_book_progress` answers for `path`: -1 unknown, 0..=100 percent.
pub fn book_progress(path: &[u8]) -> i32 {
    dsn_book_progress(path)
}

/// Deletes one file (the caller validates it is a catalogue book file path).
pub fn delete_file(path: &[u8]) -> i32 {
    dsn_fs_delete(path)
}

/// Decodes a book cover at `height` pixels through `dsn_book_cover` into an
/// XPUI bitmap. Falls back to `None` (placeholder) when the board refuses,
/// there is no cover, or allocation/decoding fails.
pub fn load_cover(path: &str, height: i32) -> Option<sheet::Cover> {
    if !(16..=512).contains(&height) {
        return None;
    }
    let tall = height as usize;
    // Book covers are at most three quarters as wide as tall; the firmware's
    // placeholder is 2:3 and real thumbnails stay inside that box.
    let wide = tall * 3 / 4;
    let cap = sheet::COVER_HEADER + wide.div_ceil(8) * tall;
    let mut data: Vec<u8> = Vec::new();
    if data.try_reserve_exact(cap).is_err() {
        return None;
    }
    data.resize(cap, 0);
    let got = dsn_book_cover(path.as_bytes(), height, &mut data);
    let len = usize::try_from(got).ok()?;
    sheet::decode_cover(data, len)
}

/// Opens the firmware's own text-input keyboard with `prompt` and returns
/// the length written into `out`, or a negative error / -1 on cancel.
pub fn ask_search(prompt: &[u8], out: &mut [u8]) -> i32 {
    dsn_text_input(prompt, out)
}

/// Reads the firmware's recent-books store (`path<TAB>title<TAB>author<TAB>percent`
/// per line, newest read first). Returns bytes written, 0 when empty, or a
/// negative error when the host has no recent store or the buffer is too small.
pub fn load_recents(out: &mut [u8]) -> i32 {
    dsn_recents(out)
}

/// Hands the book at `path` to the firmware's reader; on success this ends
/// the app.
pub fn open_book(path: &[u8]) -> i32 {
    dsn_open_book(path)
}

/// Reads the device clock once at screen creation for the shared status line.
pub fn load_clock() -> Option<Clock> {
    let mut bytes = [0u8; 8];
    let ok = dsn_clock(&mut bytes) >= 0;
    Clock::from_bytes(&bytes, ok)
}

/// Builds the shared status line from the device clock and battery; the low
/// battery byte is the percent and the high byte says whether external power
/// is charging or full.
pub fn load_status(clock: Option<Clock>) -> Status {
    let raw = dsn_battery();
    let power = if raw >= 0 { (raw >> 8) & 0xff } else { 0 };
    let charging = power == DSN_PWR_CHARGING || power == DSN_PWR_FULL;
    Status::from_device(clock, raw, charging)
}

/// Top bezel inset of the app's safe area (panel pixels), so the shared
/// status strip lands on the native header row on a real device.
pub fn inset_top() -> i32 {
    let mut info = [0u8; 24];
    let filled = dsn_device(&mut info) as usize;
    if filled >= 10 {
        i32::from(u16::from_le_bytes([info[8], info[9]]))
    } else {
        0
    }
}

fn has_epub_extension(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 5 && bytes[bytes.len() - 5..].eq_ignore_ascii_case(b".epub")
}

fn epub_size_matches(path: &str, cached_size: u32) -> bool {
    if cached_size == 0 {
        return true;
    }
    let reader = PathReader {
        path: path.as_bytes(),
    };
    series::file_size_matches(&reader, cached_size)
}

fn epub_size_changed(path: &str, cached_size: u32) -> bool {
    if cached_size == 0 {
        return false;
    }
    let reader = PathReader {
        path: path.as_bytes(),
    };
    series::file_size_changed(&reader, cached_size) == Some(true)
}

fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Fills a missing series from the sibling `metadata.opf` sidecar (Calibre,
/// BookOrbit) when one exists next to the book.
fn merge_sidecar_series(path: &str, meta: &mut series::BookMeta) {
    if !meta.series.is_empty() {
        return;
    }
    let Some(slash) = path.rfind('/') else {
        return;
    };
    let mut sidecar = String::new();
    if sidecar.try_reserve_exact(slash + 1 + 12).is_err() {
        return;
    }
    sidecar.push_str(&path[..=slash]);
    sidecar.push_str("metadata.opf");
    let reader = PathReader {
        path: sidecar.as_bytes(),
    };
    if let Some(side) = series::extract_opf_metadata(&reader)
        && !side.series.is_empty()
    {
        meta.series = side.series;
        meta.series_index = side.series_index;
    }
}

fn hidden_system(name: &str) -> bool {
    name.eq_ignore_ascii_case("System Volume Information") || name.eq_ignore_ascii_case("XTCache")
}

fn resource_folder(name: &str) -> bool {
    ["fonts", "dictionaries", "plugins", "sleep", "sleep-overlay"]
        .iter()
        .any(|folder| name.eq_ignore_ascii_case(folder))
}

fn shard_suffix(prefix: &[u8], shard: u16, out: &mut [u8; 24]) -> usize {
    out[..prefix.len()].copy_from_slice(prefix);
    let mut at = prefix.len();
    let mut digits = [0u8; 5];
    let mut len = 0;
    let mut n = u32::from(shard);
    if n == 0 {
        digits[0] = b'0';
        len = 1;
    } else {
        while n > 0 {
            digits[len] = b'0' + (n % 10) as u8;
            n /= 10;
            len += 1;
        }
    }
    for i in (0..len).rev() {
        out[at] = digits[i];
        at += 1;
    }
    at
}

/// The plugin's own library catalogue stored under the app folder.
pub struct Catalog {
    dir: [u8; 255],
    dir_len: usize,
    meta: CatalogMeta,
    meta_valid: bool,
}

impl Catalog {
    pub fn open() -> Option<Catalog> {
        let mut dir = [0u8; 255];
        let n = dsn_fs_app_dir(&mut dir);
        if n <= 0 {
            return None;
        }
        let dir_len = (n as usize).min(dir.len());
        let mut catalog = Catalog {
            dir,
            dir_len,
            meta: CatalogMeta::default(),
            meta_valid: false,
        };
        let mut bytes = Vec::new();
        if catalog.read_file_suffix(CATALOG_META, &mut bytes, META_BYTES)
            && let Some(meta) = catalog::decode_meta(&bytes)
            && !catalog.file_readable(REBUILD_MARKER)
        {
            catalog.meta = meta;
            catalog.meta_valid = true;
        }
        Some(catalog)
    }

    pub fn has_cache(&self) -> bool {
        self.meta_valid
    }

    /// Drops the on-card catalogue meta and the interrupted-rebuild marker so
    /// the next open rebuilds from scratch instead of trusting a bad cache.
    pub fn invalidate_cache(&mut self) {
        self.meta_valid = false;
        self.meta = CatalogMeta::default();
        if self.delete_suffix(CATALOG_META) {
            let _ = self.delete_suffix(REBUILD_MARKER);
        } else {
            // Leaving the marker forces the next open to discard a meta that
            // could not be removed.
            let _ = self.write_suffix(REBUILD_MARKER, b"1");
        }
    }

    pub fn book_count(&self) -> u16 {
        self.meta.book_count
    }

    fn path(&self, suffix: &[u8], out: &mut [u8; 256]) -> Option<usize> {
        let end = self.dir_len + suffix.len();
        if end > out.len() {
            return None;
        }
        out[..self.dir_len].copy_from_slice(&self.dir[..self.dir_len]);
        out[self.dir_len..end].copy_from_slice(suffix);
        Some(end)
    }

    fn read_at_suffix(&self, suffix: &[u8], offset: u32, out: &mut [u8]) -> i32 {
        let mut path = [0u8; 256];
        let Some(len) = self.path(suffix, &mut path) else {
            return -1;
        };
        dsn_fs_read_at(&path[..len], offset, out)
    }

    fn write_suffix(&self, suffix: &[u8], data: &[u8]) -> bool {
        let mut path = [0u8; 256];
        let Some(len) = self.path(suffix, &mut path) else {
            return false;
        };
        dsn_fs_write(&path[..len], data) == 0
    }

    fn delete_suffix(&self, suffix: &[u8]) -> bool {
        let mut path = [0u8; 256];
        let Some(len) = self.path(suffix, &mut path) else {
            return false;
        };
        dsn_fs_delete(&path[..len]) == 0
    }

    fn read_file_suffix(&self, suffix: &[u8], out: &mut Vec<u8>, cap: usize) -> bool {
        out.clear();
        if out.try_reserve_exact(cap).is_err() {
            return false;
        }
        out.resize(cap, 0);
        let mut path = [0u8; 256];
        let Some(len) = self.path(suffix, &mut path) else {
            out.clear();
            return false;
        };
        let got = dsn_fs_read(&path[..len], out);
        if got < 0 {
            out.clear();
            return false;
        }
        out.truncate((got as usize).min(cap));
        true
    }

    fn read_shard_from(&self, prefix: &[u8], shard: u16, out: &mut Vec<u8>) -> bool {
        let mut suffix = [0u8; 24];
        let len = shard_suffix(prefix, shard, &mut suffix);
        self.read_file_suffix(&suffix[..len], out, SHARD_BYTES)
    }

    fn read_shard(&self, shard: u16, out: &mut Vec<u8>) -> bool {
        self.read_shard_from(RECORD_PREFIX, shard, out)
    }

    fn read_slot(&self, ordinal: u16) -> Option<Book> {
        let shard = ordinal / SLOTS_PER_SHARD;
        let slot = usize::from(ordinal % SLOTS_PER_SHARD);
        let mut suffix = [0u8; 24];
        let len = shard_suffix(RECORD_PREFIX, shard, &mut suffix);
        let mut bytes = [0u8; SLOT_BYTES];
        let got = self.read_at_suffix(&suffix[..len], (slot * SLOT_BYTES) as u32, &mut bytes);
        if got != SLOT_BYTES as i32 {
            return None;
        }
        catalog::decode_slot(&bytes)
    }

    fn read_old_slot_bytes(&self, ordinal: u16, out: &mut [u8]) -> bool {
        if out.len() != SLOT_BYTES {
            return false;
        }
        let shard = ordinal / SLOTS_PER_SHARD;
        let slot = usize::from(ordinal % SLOTS_PER_SHARD);
        let mut suffix = [0u8; 24];
        let len = shard_suffix(RECORD_PREFIX, shard, &mut suffix);
        self.read_at_suffix(&suffix[..len], (slot * SLOT_BYTES) as u32, out) == SLOT_BYTES as i32
    }

    fn file_readable(&self, suffix: &[u8]) -> bool {
        let mut byte = [0u8; 1];
        self.read_at_suffix(suffix, 0, &mut byte) >= 0
    }

    fn orders_valid(&self, n: u16) -> bool {
        if n == 0 {
            return true;
        }
        let mut perm: Vec<u8> = Vec::new();
        for order in [
            SortOrder::RecentAsc,
            SortOrder::RecentDesc,
            SortOrder::TitleAsc,
            SortOrder::TitleDesc,
            SortOrder::AuthorAsc,
            SortOrder::AuthorDesc,
            SortOrder::SeriesAsc,
            SortOrder::SeriesDesc,
        ] {
            if !self.load_perm(order, n, &mut perm) {
                return false;
            }
        }
        let mut groups: Vec<u16> = Vec::new();
        for (tab, descending) in [
            (TAB_TITLE, false),
            (TAB_TITLE, true),
            (TAB_AUTHOR, false),
            (TAB_AUTHOR, true),
            (TAB_SERIES, false),
            (TAB_SERIES, true),
        ] {
            if !self.load_groups(tab, descending, n, &mut groups) {
                return false;
            }
        }
        let mut records: Vec<u8> = Vec::new();
        self.load_hash_records(&mut records)
    }

    fn write_hash_entries(&self, entries: &mut Vec<[u8; HASH_RECORD_BYTES]>) -> bool {
        if entries.is_empty() {
            return true;
        }
        entries.sort_unstable();
        let mut bytes: Vec<u8> = Vec::new();
        let cap = entries.len() * HASH_RECORD_BYTES;
        if bytes.try_reserve_exact(cap).is_err() {
            return false;
        }
        for record in entries.iter() {
            bytes.extend_from_slice(record);
        }
        self.write_suffix(HASHES_NAME, &bytes)
    }

    fn load_hash_records(&self, out: &mut Vec<u8>) -> bool {
        if self.meta.book_count == 0 {
            out.clear();
            return true;
        }
        let len = usize::from(self.meta.book_count) * HASH_RECORD_BYTES;
        if !self.read_file_suffix(HASHES_NAME, out, len + 1) || out.len() != len {
            out.clear();
            return false;
        }
        let mut previous_hash: Option<u64> = None;
        for record in out.as_chunks::<HASH_RECORD_BYTES>().0 {
            let hash = u64::from_be_bytes([
                record[0], record[1], record[2], record[3], record[4], record[5], record[6],
                record[7],
            ]);
            let ordinal = u16::from_be_bytes([record[8], record[9]]);
            if ordinal >= self.meta.book_count || previous_hash.is_some_and(|prev| hash < prev) {
                out.clear();
                return false;
            }
            previous_hash = Some(hash);
        }
        true
    }

    fn list_dir(&self, dir: &str, listing: &mut [u8]) -> i32 {
        dsn_fs_list(dir.as_bytes(), listing)
    }

    /// Walks the card depth-first, calling `visit` for each book path. Files
    /// at a directory level are visited in sorted order, then its sorted
    /// subdirectories. The listing buffer is reused at every depth, so a
    /// large directory costs one buffer plus one entry-index vector.
    fn walk_books(
        &self,
        listing: &mut Vec<u8>,
        entries: &mut Vec<(u32, u16)>,
        dir: &str,
        depth: u8,
        visit: &mut impl FnMut(&str) -> bool,
    ) -> bool {
        let got = self.list_dir(dir, listing);
        if got < 0 {
            // Root listing failures fail the scan; an unreadable or too-big
            // nested folder is skipped.
            return depth != 0;
        }
        let len = (got as usize).min(listing.len());
        entries.clear();
        let mut pos = 0usize;
        while pos < len {
            let end = listing[pos..len]
                .iter()
                .position(|&byte| byte == b'\n')
                .map(|at| pos + at)
                .unwrap_or(len);
            if end > pos {
                let line_len = end - pos;
                if line_len <= u16::MAX as usize {
                    entries.push((pos as u32, line_len as u16));
                }
            }
            pos = if end < len { end + 1 } else { len };
        }
        entries.sort_unstable_by(|&(sa, la), &(sb, lb)| {
            let a = &listing[sa as usize..sa as usize + usize::from(la)];
            let b = &listing[sb as usize..sb as usize + usize::from(lb)];
            a.cmp(b)
        });

        let mut subdirs: Vec<String> = Vec::new();
        let mut path = String::new();
        for &(start, line_len) in entries.iter() {
            let raw = &listing[start as usize..start as usize + usize::from(line_len)];
            let is_dir = raw.last() == Some(&b'/');
            let name_bytes = if is_dir { &raw[..raw.len() - 1] } else { raw };
            let Ok(name) = core::str::from_utf8(name_bytes) else {
                continue;
            };
            if name.is_empty()
                || name.starts_with('.')
                || hidden_system(name)
                || (depth == 0 && is_dir && resource_folder(name))
            {
                continue;
            }
            path.clear();
            path.push_str(dir);
            if !path.ends_with('/') {
                path.push('/');
            }
            path.push_str(name);
            if path.len() > catalog::MAX_PATH_BYTES {
                continue;
            }
            if is_dir {
                if depth < MAX_LIBRARY_DEPTH {
                    subdirs.push(String::from(path.as_str()));
                }
            } else if recents::is_library_book_file(&path) && !visit(&path) {
                return false;
            }
        }
        for child in subdirs {
            if !self.walk_books(listing, entries, &child, depth + 1, visit) {
                return false;
            }
        }
        true
    }

    fn scan_tree(
        &self,
        listing: &mut Vec<u8>,
        entries: &mut Vec<(u32, u16)>,
    ) -> Option<(u16, u64)> {
        let mut count: u32 = 0;
        let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
        let ok = self.walk_books(listing, entries, "/", 0, &mut |path| {
            count = count.saturating_add(1);
            hash = fnv1a_update(hash, path.as_bytes());
            hash = fnv1a_update(hash, &[0]);
            count <= u32::from(u16::MAX)
        });
        if !ok || count > u32::from(u16::MAX) {
            return None;
        }
        Some((count as u16, hash))
    }

    fn load_old_index(&self, old_count: u16) -> Option<(Vec<u8>, Vec<u64>, Vec<u16>)> {
        let mut old_hash_records: Vec<u8> = Vec::new();
        let mut old_hashes: Vec<u64> = Vec::new();
        let mut old_perm: Vec<u16> = Vec::new();
        if old_count == 0 {
            return Some((old_hash_records, old_hashes, old_perm));
        }
        let mut records = Vec::new();
        if self.load_hash_records(&mut records) {
            old_hash_records = records;
            return Some((old_hash_records, old_hashes, old_perm));
        }
        let count = usize::from(old_count);
        if old_hashes.try_reserve_exact(count).is_err()
            || old_perm.try_reserve_exact(count).is_err()
        {
            return None;
        }
        old_hashes.resize(count, 0);
        old_perm.extend(0..old_count);
        let old_shards =
            (u32::from(old_count) + u32::from(SLOTS_PER_SHARD) - 1) / u32::from(SLOTS_PER_SHARD);
        let mut shard_buf: Vec<u8> = Vec::new();
        for shard in 0..old_shards as u16 {
            if !self.read_shard(shard, &mut shard_buf) {
                continue;
            }
            let base = shard * SLOTS_PER_SHARD;
            let slots = usize::from((old_count - base).min(SLOTS_PER_SHARD));
            for i in 0..slots {
                let start = i * SLOT_BYTES;
                let Some(slot) = shard_buf.get(start..start + SLOT_BYTES) else {
                    break;
                };
                if let Some(hash) = catalog::slot_path_hash(slot)
                    && hash != 0
                {
                    old_hashes[usize::from(base + i as u16)] = hash;
                }
            }
        }
        old_perm.sort_unstable_by_key(|&ordinal| (old_hashes[usize::from(ordinal)], ordinal));
        Some((old_hash_records, old_hashes, old_perm))
    }

    pub fn begin_size_refresh(&self) -> Option<SizeRefreshJob> {
        if !self.meta_valid || self.meta.book_count == 0 {
            return None;
        }
        let count = self.meta.book_count;
        let old_shards =
            (u32::from(count) + u32::from(SLOTS_PER_SHARD) - 1) / u32::from(SLOTS_PER_SHARD);
        let mut shard_buf: Vec<u8> = Vec::new();
        if shard_buf.try_reserve_exact(SHARD_BYTES).is_err() {
            return None;
        }
        if !self.write_suffix(REBUILD_MARKER, b"1") {
            return None;
        }
        Some(SizeRefreshJob {
            count,
            old_shards: old_shards as u16,
            next_shard: 0,
            done: 0,
            changed: false,
            saving: false,
            shard_buf,
        })
    }

    pub fn step_size_refresh(&mut self, job: &mut SizeRefreshJob) -> Result<RefreshStep, ()> {
        if job.saving {
            let count = job.count;
            let mut lookup = TempLookup::new_canonical(self);
            let mut writer = CatalogWriterImpl { catalog: self };
            if !catalog::build_orders_and_store(count, &mut lookup, &mut writer) {
                self.invalidate_cache();
                return Err(());
            }
            drop(lookup);
            if !self.delete_suffix(REBUILD_MARKER) {
                self.invalidate_cache();
                return Err(());
            }
            return Ok(RefreshStep::Done(true));
        }
        if job.next_shard < job.old_shards {
            let shard = job.next_shard;
            if !self.read_shard(shard, &mut job.shard_buf) {
                self.invalidate_cache();
                return Err(());
            }
            let base = shard * SLOTS_PER_SHARD;
            let slots = usize::from((job.count - base).min(SLOTS_PER_SHARD));
            let bytes = slots * SLOT_BYTES;
            if job.shard_buf.len() != bytes {
                self.invalidate_cache();
                return Err(());
            }
            let mut shard_changed = false;
            for i in 0..slots {
                let start = i * SLOT_BYTES;
                let (path, name, path_hash, first_seen) = {
                    let Some(slot) = job.shard_buf.get(start..start + SLOT_BYTES) else {
                        self.invalidate_cache();
                        return Err(());
                    };
                    let Some(view) = catalog::SlotView::parse(slot) else {
                        self.invalidate_cache();
                        return Err(());
                    };
                    if !has_epub_extension(view.path())
                        || !epub_size_changed(view.path(), view.file_size())
                    {
                        continue;
                    }
                    (
                        String::from(view.path()),
                        String::from(view.name()),
                        view.path_hash(),
                        view.first_seen(),
                    )
                };
                shard_changed = true;
                job.changed = true;
                let reader = PathReader {
                    path: path.as_bytes(),
                };
                let (mut meta, file_size) = series::extract_epub_metadata(&reader)
                    .unwrap_or_else(|_| (series::BookMeta::default(), 0));
                merge_sidecar_series(&path, &mut meta);
                let book = Book {
                    path,
                    name,
                    title: meta.title,
                    author: meta.author,
                    series: meta.series,
                    series_index: meta.series_index,
                    path_hash,
                    first_seen,
                    file_size,
                };
                catalog::encode_slot(&book, &mut job.shard_buf[start..start + SLOT_BYTES]);
            }
            if shard_changed {
                let mut suffix = [0u8; 24];
                let len = shard_suffix(RECORD_PREFIX, shard, &mut suffix);
                if !self.write_suffix(&suffix[..len], &job.shard_buf[..bytes]) {
                    self.invalidate_cache();
                    return Err(());
                }
            }
            job.next_shard += 1;
            job.done = job.done.saturating_add(slots as u16);
            if job.next_shard < job.old_shards {
                return Ok(RefreshStep::Continue);
            }
        }
        if !job.changed {
            let _ = self.delete_suffix(REBUILD_MARKER);
            return Ok(RefreshStep::Done(false));
        }
        job.saving = true;
        Ok(RefreshStep::Saving)
    }

    /// Validates the card tree against the cached catalogue. Returns
    /// `Unchanged` when the cache is current, or a stepped refresh job:
    /// `Sizes` when only cached EPUB sizes need checking, `Rebuild` when paths
    /// were added, removed or renamed. Unchanged paths keep their metadata and
    /// `first_seen` by path hash; only new or resized EPUBs are read.
    pub fn refresh_start(&mut self) -> Result<RefreshOutcome, ()> {
        let mut listing: Vec<u8> = Vec::new();
        if listing.try_reserve_exact(WALK_BUFFER_BYTES).is_err() {
            return Err(());
        }
        listing.resize(WALK_BUFFER_BYTES, 0);
        let mut entries: Vec<(u32, u16)> = Vec::new();
        let Some((scan_count, scan_hash)) = self.scan_tree(&mut listing, &mut entries) else {
            return Err(());
        };
        let old_count = if self.meta_valid {
            self.meta.book_count
        } else {
            0
        };
        if self.meta_valid
            && self.meta.book_count == scan_count
            && self.meta.tree_hash == scan_hash
            && self.orders_valid(scan_count)
        {
            if self.meta.book_count == 0 {
                return Ok(RefreshOutcome::Unchanged);
            }
            drop(listing);
            drop(entries);
            let job = self.begin_size_refresh().ok_or(())?;
            return Ok(RefreshOutcome::Job(RefreshJob::Sizes(job)));
        }
        let job = self
            .begin_rebuild_job(old_count, scan_count, listing, entries)
            .ok_or(())?;
        Ok(RefreshOutcome::Job(RefreshJob::Rebuild(Box::new(job))))
    }

    fn begin_rebuild_job(
        &self,
        old_count: u16,
        total: u16,
        listing: Vec<u8>,
        entries: Vec<(u32, u16)>,
    ) -> Option<RebuildJob> {
        let (old_hash_records, old_hashes, old_perm) = self.load_old_index(old_count)?;
        let old_shards =
            (u32::from(old_count) + u32::from(SLOTS_PER_SHARD) - 1) / u32::from(SLOTS_PER_SHARD);
        let mut shard_buf: Vec<u8> = Vec::new();
        if shard_buf.try_reserve_exact(SHARD_BYTES).is_err() {
            return None;
        }
        shard_buf.resize(SHARD_BYTES, 0);
        let mut old_slot: Vec<u8> = Vec::new();
        if old_slot.try_reserve_exact(SLOT_BYTES).is_err() {
            return None;
        }
        old_slot.resize(SLOT_BYTES, 0);
        let mut job = RebuildJob {
            total,
            done: 0,
            old_count,
            old_shards,
            old_hash_records,
            old_hashes,
            old_perm,
            old_slot,
            next_first_seen: if self.meta_valid {
                self.meta.next_first_seen.max(1)
            } else {
                1
            },
            shard_buf,
            shard_index: 0,
            actual_hash: 0xCBF2_9CE4_8422_2325,
            listing,
            entries,
            frames: Vec::new(),
            saving: false,
        };
        match self.load_walk_frame(&mut job, "/", 0) {
            Ok(Some(frame)) => {
                job.frames.push(frame);
                Some(job)
            }
            _ => None,
        }
    }

    fn load_walk_frame(
        &self,
        job: &mut RebuildJob,
        dir: &str,
        depth: u8,
    ) -> Result<Option<WalkFrame>, ()> {
        let got = self.list_dir(dir, &mut job.listing);
        if got < 0 {
            return if depth == 0 { Err(()) } else { Ok(None) };
        }
        let len = (got as usize).min(job.listing.len());
        job.entries.clear();
        let mut pos = 0usize;
        while pos < len {
            let end = job.listing[pos..len]
                .iter()
                .position(|&byte| byte == b'\n')
                .map(|at| pos + at)
                .unwrap_or(len);
            if end > pos {
                let line_len = end - pos;
                if line_len <= u16::MAX as usize {
                    job.entries.push((pos as u32, line_len as u16));
                }
            }
            pos = if end < len { end + 1 } else { len };
        }
        job.entries.sort_unstable_by(|&(sa, la), &(sb, lb)| {
            let a = &job.listing[sa as usize..sa as usize + usize::from(la)];
            let b = &job.listing[sb as usize..sb as usize + usize::from(lb)];
            a.cmp(b)
        });
        let mut subdirs: Vec<String> = Vec::new();
        let mut path = String::new();
        for &(start, line_len) in job.entries.iter() {
            let raw = &job.listing[start as usize..start as usize + usize::from(line_len)];
            let is_dir = raw.last() == Some(&b'/');
            let name_bytes = if is_dir { &raw[..raw.len() - 1] } else { raw };
            let Ok(name) = core::str::from_utf8(name_bytes) else {
                continue;
            };
            if !is_dir {
                continue;
            }
            if name.is_empty()
                || name.starts_with('.')
                || hidden_system(name)
                || (depth == 0 && resource_folder(name))
            {
                continue;
            }
            path.clear();
            path.push_str(dir);
            if !path.ends_with('/') {
                path.push('/');
            }
            path.push_str(name);
            if path.len() > catalog::MAX_PATH_BYTES {
                continue;
            }
            if depth < MAX_LIBRARY_DEPTH {
                subdirs.push(String::from(path.as_str()));
            }
        }
        Ok(Some(WalkFrame {
            dir: String::from(dir),
            depth,
            subdirs,
            next_subdir: 0,
            next_entry: 0,
            files_done: false,
        }))
    }

    fn next_walk_path(&self, job: &mut RebuildJob) -> Option<String> {
        loop {
            {
                let frame = job.frames.last_mut()?;
                if !frame.files_done {
                    let entries_len = job.entries.len();
                    let mut found: Option<String> = None;
                    while frame.next_entry < entries_len {
                        let index = frame.next_entry;
                        frame.next_entry += 1;
                        let (start, line_len) = job.entries[index];
                        let raw =
                            &job.listing[start as usize..start as usize + usize::from(line_len)];
                        if raw.last() == Some(&b'/') {
                            continue;
                        }
                        let Ok(name) = core::str::from_utf8(raw) else {
                            continue;
                        };
                        if name.is_empty() || name.starts_with('.') || hidden_system(name) {
                            continue;
                        }
                        let mut path = String::from(frame.dir.as_str());
                        if !path.ends_with('/') {
                            path.push('/');
                        }
                        path.push_str(name);
                        if path.len() > catalog::MAX_PATH_BYTES {
                            continue;
                        }
                        if recents::is_library_book_file(&path) {
                            found = Some(path);
                            break;
                        }
                    }
                    if frame.next_entry >= entries_len {
                        frame.files_done = true;
                    }
                    if let Some(path) = found {
                        return Some(path);
                    }
                }
            }
            loop {
                let next = {
                    let frame = job.frames.last_mut()?;
                    if frame.next_subdir < frame.subdirs.len() {
                        let child = frame.subdirs[frame.next_subdir].clone();
                        frame.next_subdir += 1;
                        Some((child, frame.depth.saturating_add(1)))
                    } else {
                        job.frames.pop();
                        None
                    }
                };
                match next {
                    Some((child, depth)) => {
                        if let Ok(Some(frame)) = self.load_walk_frame(job, &child, depth) {
                            job.frames.push(frame);
                            break;
                        }
                    }
                    None if job.frames.is_empty() => return None,
                    None => {}
                }
            }
        }
    }

    pub fn step_rebuild(&mut self, job: &mut RebuildJob) -> Result<RefreshStep, ()> {
        if job.saving {
            if !self.write_suffix(REBUILD_MARKER, b"1") {
                return Err(());
            }
            return match self.finalize_rebuild(
                job.done,
                job.next_first_seen,
                job.actual_hash,
                job.shard_index,
                job.old_shards,
            ) {
                Ok(meta) => {
                    self.meta = meta;
                    self.meta_valid = true;
                    Ok(RefreshStep::Done(true))
                }
                Err(()) => {
                    self.invalidate_cache();
                    Err(())
                }
            };
        }
        let started = job.done;
        while job.done < job.total && job.done - started < SLOTS_PER_SHARD {
            let Some(path) = self.next_walk_path(job) else {
                return Err(());
            };
            let hash = catalog::path_hash(&path);
            let reused = if !job.old_hash_records.is_empty() {
                self.match_hash_records(
                    &job.old_hash_records,
                    hash,
                    &path,
                    job.old_count,
                    &mut job.old_slot,
                )
            } else {
                self.match_hash_hashes(
                    &job.old_hashes,
                    &job.old_perm,
                    hash,
                    &path,
                    &mut job.old_slot,
                )
            };
            job.actual_hash = fnv1a_update(job.actual_hash, path.as_bytes());
            job.actual_hash = fnv1a_update(job.actual_hash, &[0]);
            let slot_in_shard = usize::from(job.done % SLOTS_PER_SHARD);
            let start = slot_in_shard * SLOT_BYTES;
            let keep_old = match reused {
                Some(_) if !has_epub_extension(&path) => true,
                Some(_) => catalog::SlotView::parse(&job.old_slot)
                    .is_some_and(|view| epub_size_matches(&path, view.file_size())),
                None => false,
            };
            if keep_old {
                job.shard_buf[start..start + SLOT_BYTES].copy_from_slice(&job.old_slot);
            } else {
                let old_first_seen =
                    catalog::SlotView::parse(&job.old_slot).map(|view| view.first_seen());
                let first_seen = match (reused.is_some(), old_first_seen) {
                    (true, Some(seen)) => seen,
                    _ => {
                        let seen = job.next_first_seen;
                        job.next_first_seen = job.next_first_seen.saturating_add(1);
                        seen
                    }
                };
                let (mut meta, file_size) = if has_epub_extension(&path) {
                    let reader = PathReader {
                        path: path.as_bytes(),
                    };
                    series::extract_epub_metadata(&reader)
                        .unwrap_or_else(|_| (series::BookMeta::default(), 0))
                } else {
                    (series::BookMeta::default(), 0)
                };
                merge_sidecar_series(&path, &mut meta);
                let name = String::from(base_name(&path));
                let book = Book {
                    path,
                    name,
                    title: meta.title,
                    author: meta.author,
                    series: meta.series,
                    series_index: meta.series_index,
                    path_hash: hash,
                    first_seen,
                    file_size,
                };
                catalog::encode_slot(&book, &mut job.shard_buf[start..start + SLOT_BYTES]);
            }
            job.done += 1;
            if job.done.is_multiple_of(SLOTS_PER_SHARD) {
                let mut suffix = [0u8; 24];
                let len = shard_suffix(NEW_PREFIX, job.shard_index, &mut suffix);
                if !self.write_suffix(&suffix[..len], &job.shard_buf) {
                    return Err(());
                }
                job.shard_buf.fill(0);
                job.shard_index += 1;
            }
        }
        if job.done < job.total {
            return Ok(RefreshStep::Continue);
        }
        let remainder = usize::from(job.done % SLOTS_PER_SHARD);
        if remainder != 0 {
            let mut suffix = [0u8; 24];
            let len = shard_suffix(NEW_PREFIX, job.shard_index, &mut suffix);
            if !self.write_suffix(&suffix[..len], &job.shard_buf[..remainder * SLOT_BYTES]) {
                return Err(());
            }
            job.shard_index += 1;
        }
        job.saving = true;
        Ok(RefreshStep::Saving)
    }

    fn match_hash_records(
        &self,
        records: &[u8],
        hash: u64,
        path: &str,
        old_count: u16,
        old_slot: &mut [u8],
    ) -> Option<u16> {
        if hash == 0 || records.is_empty() {
            return None;
        }
        let record_count = records.len() / HASH_RECORD_BYTES;
        let target = hash.to_be_bytes();
        let mut lo = 0usize;
        let mut hi = record_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let at = mid * HASH_RECORD_BYTES;
            if records[at..at + 8] < target[..] {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let mut record = lo;
        while record < record_count {
            let at = record * HASH_RECORD_BYTES;
            if records[at..at + 8] != target[..] {
                break;
            }
            let ordinal = u16::from_be_bytes([records[at + 8], records[at + 9]]);
            if ordinal < old_count
                && self.read_old_slot_bytes(ordinal, old_slot)
                && catalog::slot_path_matches(old_slot, path)
            {
                return Some(ordinal);
            }
            record += 1;
        }
        None
    }

    fn match_hash_hashes(
        &self,
        hashes: &[u64],
        perm: &[u16],
        hash: u64,
        path: &str,
        old_slot: &mut [u8],
    ) -> Option<u16> {
        if hash == 0 || perm.is_empty() {
            return None;
        }
        let mut lo = 0usize;
        let mut hi = perm.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if hashes[usize::from(perm[mid])] < hash {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let mut at = lo;
        while at < perm.len() {
            let ordinal = perm[at];
            if hashes[usize::from(ordinal)] != hash {
                break;
            }
            if self.read_old_slot_bytes(ordinal, old_slot)
                && catalog::slot_path_matches(old_slot, path)
            {
                return Some(ordinal);
            }
            at += 1;
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_rebuild(
        &self,
        new_count: u16,
        next_first_seen: u32,
        actual_hash: u64,
        shard_index: u16,
        old_shards: u32,
    ) -> Result<CatalogMeta, ()> {
        let mut lookup = TempLookup::new(self);
        let mut writer = CatalogWriterImpl { catalog: self };
        if !catalog::build_orders_and_store(new_count, &mut lookup, &mut writer) {
            return Err(());
        }
        drop(lookup);

        // Copy the staged shards over the canonical ones, then remove the
        // staging files. While copying, build the sorted path-hash -> ordinal
        // index for fast recent-pin lookups on startup.
        let mut hash_entries: Vec<[u8; HASH_RECORD_BYTES]> = Vec::new();
        if hash_entries
            .try_reserve_exact(usize::from(new_count))
            .is_err()
        {
            return Err(());
        }
        let mut copy_buf: Vec<u8> = Vec::new();
        for shard in 0..shard_index {
            let mut new_suffix = [0u8; 24];
            let new_len = shard_suffix(NEW_PREFIX, shard, &mut new_suffix);
            if !self.read_file_suffix(&new_suffix[..new_len], &mut copy_buf, SHARD_BYTES) {
                return Err(());
            }
            let base = shard * SLOTS_PER_SHARD;
            let slots = usize::from((new_count - base).min(SLOTS_PER_SHARD));
            for i in 0..slots {
                let start = i * SLOT_BYTES;
                if let Some(slot) = copy_buf.get(start..start + SLOT_BYTES)
                    && let Some(hash) = catalog::slot_path_hash(slot)
                    && hash != 0
                {
                    let mut record = [0u8; HASH_RECORD_BYTES];
                    record[..8].copy_from_slice(&hash.to_be_bytes());
                    record[8..].copy_from_slice(&(base + i as u16).to_be_bytes());
                    hash_entries.push(record);
                }
            }
            let mut rec_suffix = [0u8; 24];
            let rec_len = shard_suffix(RECORD_PREFIX, shard, &mut rec_suffix);
            if !self.write_suffix(&rec_suffix[..rec_len], &copy_buf) {
                return Err(());
            }
            let _ = self.delete_suffix(&new_suffix[..new_len]);
        }
        if old_shards > u32::from(shard_index) {
            for shard in shard_index..old_shards as u16 {
                let mut suffix = [0u8; 24];
                let len = shard_suffix(RECORD_PREFIX, shard, &mut suffix);
                let _ = self.delete_suffix(&suffix[..len]);
            }
        }
        if !self.write_hash_entries(&mut hash_entries) {
            return Err(());
        }

        let new_meta = CatalogMeta {
            book_count: new_count,
            next_first_seen,
            tree_hash: actual_hash,
        };
        let mut meta_bytes = [0u8; META_BYTES];
        catalog::encode_meta(&new_meta, &mut meta_bytes);
        if !self.write_suffix(CATALOG_META, &meta_bytes) {
            return Err(());
        }
        if !self.delete_suffix(REBUILD_MARKER) {
            return Err(());
        }
        Ok(new_meta)
    }

    pub fn load_perm(&self, order: SortOrder, n: u16, out: &mut Vec<u8>) -> bool {
        if n == 0 {
            out.clear();
            return true;
        }
        let len = usize::from(n) * 2;
        if !self.read_file_suffix(order.perm_suffix(), out, len + 1) || out.len() != len {
            return false;
        }
        let mut ranks: Vec<u16> = Vec::new();
        if !catalog::build_rank_map(out, n, &mut ranks) {
            out.clear();
            return false;
        }
        true
    }

    pub fn load_groups(&self, tab: u8, descending: bool, n: u16, out: &mut Vec<u16>) -> bool {
        if n == 0 {
            out.clear();
            return true;
        }
        let suffix = catalog::group_suffix(tab, descending);
        if suffix.is_empty() {
            return false;
        }
        let cap = 2 + usize::from(n) * 2;
        let mut raw = Vec::new();
        if !self.read_file_suffix(suffix, &mut raw, cap + 1) || raw.len() < 2 {
            return false;
        }
        let count = usize::from(u16::from_le_bytes([raw[0], raw[1]]));
        if count == 0 || count > usize::from(n) || raw.len() != 2 + count * 2 {
            return false;
        }
        out.clear();
        if out.try_reserve_exact(count).is_err() {
            return false;
        }
        let mut previous = None;
        for i in 0..count {
            let start = u16::from_le_bytes([raw[2 + i * 2], raw[3 + i * 2]]);
            if start >= n || previous.is_some_and(|prev| start <= prev) {
                out.clear();
                return false;
            }
            previous = Some(start);
            out.push(start);
        }
        if out.first().copied() != Some(0) {
            out.clear();
            return false;
        }
        true
    }

    pub fn book(&self, ordinal: u16) -> Option<Book> {
        if ordinal >= self.meta.book_count {
            return None;
        }
        self.read_slot(ordinal)
    }

    /// Finds the catalogue ordinal for an exact card path, using `cat-hashes`
    /// when available and falling back to a sequential slot scan for older
    /// caches. `None` when the path is not in the catalogue or on failure.
    pub fn find_ordinal(&self, path: &str) -> Option<u16> {
        if self.meta.book_count == 0 || path.is_empty() {
            return None;
        }
        let hash = catalog::path_hash(path);
        let mut records: Vec<u8> = Vec::new();
        if self.load_hash_records(&mut records) {
            let count = records.len() / HASH_RECORD_BYTES;
            let target = hash.to_be_bytes();
            let mut lo = 0usize;
            let mut hi = count;
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                let at = mid * HASH_RECORD_BYTES;
                if records[at..at + 8] < target[..] {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            let mut at = lo;
            while at < count {
                let offset = at * HASH_RECORD_BYTES;
                if records[offset..offset + 8] != target[..] {
                    break;
                }
                let ordinal = u16::from_be_bytes([records[offset + 8], records[offset + 9]]);
                if let Some(book) = self.read_slot(ordinal)
                    && book.path == path
                {
                    return Some(ordinal);
                }
                at += 1;
            }
            return None;
        }
        let mut found = None;
        let _ = self.visit_slots(|ordinal, slot| {
            if let Some(book) = catalog::decode_slot(slot)
                && book.path == path
            {
                found = Some(ordinal);
                return false;
            }
            true
        });
        found
    }

    /// Finds the catalogue record for an exact card path.
    pub fn find_path(&self, path: &str) -> Option<Book> {
        self.read_slot(self.find_ordinal(path)?)
    }

    /// Visits every catalogue slot sequentially, one shard read per eight
    /// books, with borrowed raw slot bytes for search without String decode.
    /// Stops and returns false if a shard or slot cannot be read.
    pub fn visit_slots(&self, mut visit: impl FnMut(u16, &[u8]) -> bool) -> bool {
        if self.meta.book_count == 0 {
            return true;
        }
        let shards = (u32::from(self.meta.book_count) + u32::from(SLOTS_PER_SHARD) - 1)
            / u32::from(SLOTS_PER_SHARD);
        let mut shard_buf: Vec<u8> = Vec::new();
        for shard in 0..shards as u16 {
            if !self.read_shard(shard, &mut shard_buf) {
                return false;
            }
            let base = shard * SLOTS_PER_SHARD;
            let slots = usize::from((self.meta.book_count - base).min(SLOTS_PER_SHARD));
            for i in 0..slots {
                let start = i * SLOT_BYTES;
                let Some(slot) = shard_buf.get(start..start + SLOT_BYTES) else {
                    return false;
                };
                if !visit(base + i as u16, slot) {
                    return false;
                }
            }
        }
        true
    }

    /// Ascending Recent rows for up to ten path hashes, or 0xFFFF for hashes
    /// not in the catalogue. Uses the sorted `cat-hashes` index when present;
    /// older caches without it are scanned once and the index is written.
    /// Kept for the cache format, though the sectioned pinned Recent shelf no
    /// longer resolves pins against catalogue rows at startup.
    #[allow(dead_code)]
    pub fn arrival_rows_for_hashes(&self, hashes: &[u64], out_rows: &mut [u16]) -> bool {
        const NONE: u16 = 0xFFFF;
        for row in out_rows.iter_mut() {
            *row = NONE;
        }
        if hashes.is_empty() || self.meta.book_count == 0 || hashes.len() != out_rows.len() {
            return true;
        }
        let count = hashes.len().min(10);
        let mut matched = [NONE; 10];
        let loaded = {
            let mut records: Vec<u8> = Vec::new();
            if self.load_hash_records(&mut records) {
                let record_count = usize::from(self.meta.book_count);
                for pin in 0..count {
                    let target = hashes[pin].to_be_bytes();
                    let mut lo = 0usize;
                    let mut hi = record_count;
                    while lo < hi {
                        let mid = lo + (hi - lo) / 2;
                        let at = mid * HASH_RECORD_BYTES;
                        if records[at..at + 8] < target[..] {
                            lo = mid + 1;
                        } else {
                            hi = mid;
                        }
                    }
                    if lo < record_count {
                        let at = lo * HASH_RECORD_BYTES;
                        if records[at..at + 8] == target[..] {
                            matched[pin] = u16::from_be_bytes([records[at + 8], records[at + 9]]);
                        }
                    }
                }
                true
            } else {
                false
            }
        };
        if !loaded {
            let mut entries: Vec<[u8; HASH_RECORD_BYTES]> = Vec::new();
            if entries
                .try_reserve_exact(usize::from(self.meta.book_count))
                .is_err()
            {
                return false;
            }
            let shards = (u32::from(self.meta.book_count) + u32::from(SLOTS_PER_SHARD) - 1)
                / u32::from(SLOTS_PER_SHARD);
            let mut shard_buf: Vec<u8> = Vec::new();
            for shard in 0..shards as u16 {
                if !self.read_shard(shard, &mut shard_buf) {
                    return false;
                }
                let base = shard * SLOTS_PER_SHARD;
                let slots = usize::from((self.meta.book_count - base).min(SLOTS_PER_SHARD));
                for i in 0..slots {
                    let start = i * SLOT_BYTES;
                    let Some(slot) = shard_buf.get(start..start + SLOT_BYTES) else {
                        break;
                    };
                    let Some(path_hash) = catalog::slot_path_hash(slot) else {
                        continue;
                    };
                    if path_hash == 0 {
                        continue;
                    }
                    let ordinal = base + i as u16;
                    let mut record = [0u8; HASH_RECORD_BYTES];
                    record[..8].copy_from_slice(&path_hash.to_be_bytes());
                    record[8..].copy_from_slice(&ordinal.to_be_bytes());
                    entries.push(record);
                    for pin in 0..count {
                        if matched[pin] == NONE && hashes[pin] == path_hash {
                            matched[pin] = ordinal;
                        }
                    }
                }
            }
            let _ = self.write_hash_entries(&mut entries);
        }
        let mut perm: Vec<u8> = Vec::new();
        if !self.load_perm(SortOrder::RecentAsc, self.meta.book_count, &mut perm) {
            return false;
        }
        let mut unresolved = 0usize;
        for &pin in matched.iter().take(count) {
            if pin != NONE {
                unresolved += 1;
            }
        }
        for row in 0..usize::from(self.meta.book_count) {
            if unresolved == 0 {
                break;
            }
            let ordinal = u16::from_le_bytes([perm[row * 2], perm[row * 2 + 1]]);
            for pin in 0..count {
                if matched[pin] == ordinal && out_rows[pin] == NONE {
                    out_rows[pin] = row as u16;
                    unresolved -= 1;
                }
            }
        }
        true
    }
}

struct TempLookup<'a> {
    catalog: &'a Catalog,
    prefix: &'static [u8],
    shard_index: Option<u16>,
    shard_buf: Vec<u8>,
}

impl<'a> TempLookup<'a> {
    fn new(catalog: &'a Catalog) -> Self {
        TempLookup {
            catalog,
            prefix: NEW_PREFIX,
            shard_index: None,
            shard_buf: Vec::new(),
        }
    }

    fn new_canonical(catalog: &'a Catalog) -> Self {
        TempLookup {
            catalog,
            prefix: RECORD_PREFIX,
            shard_index: None,
            shard_buf: Vec::new(),
        }
    }
}

impl BookLookup for TempLookup<'_> {
    fn slot(&mut self, ordinal: u16) -> Option<&[u8]> {
        let shard = ordinal / SLOTS_PER_SHARD;
        if self.shard_index != Some(shard) {
            if !self
                .catalog
                .read_shard_from(self.prefix, shard, &mut self.shard_buf)
            {
                self.shard_index = None;
                return None;
            }
            self.shard_index = Some(shard);
        }
        let slot = usize::from(ordinal % SLOTS_PER_SHARD);
        let start = slot * SLOT_BYTES;
        self.shard_buf.get(start..start + SLOT_BYTES)
    }
}

struct CatalogWriterImpl<'a> {
    catalog: &'a Catalog,
}

impl CatalogWriter for CatalogWriterImpl<'_> {
    fn write_perm(&mut self, order: SortOrder, bytes: &[u8]) -> bool {
        if bytes.is_empty() {
            return true;
        }
        self.catalog.write_suffix(order.perm_suffix(), bytes)
    }

    fn write_groups(&mut self, tab: u8, descending: bool, groups: &[u16]) -> bool {
        let suffix = catalog::group_suffix(tab, descending);
        if suffix.is_empty() {
            return false;
        }
        let mut bytes: Vec<u8> = Vec::new();
        let cap = 2 + groups.len() * 2;
        if bytes.try_reserve_exact(cap).is_err() {
            return false;
        }
        let count = groups.len() as u16;
        bytes.push(count as u8);
        bytes.push((count >> 8) as u8);
        for &group in groups {
            bytes.push(group as u8);
            bytes.push((group >> 8) as u8);
        }
        self.catalog.write_suffix(suffix, &bytes)
    }
}
