//! The device edge: scanning the SD card into the plugin-owned catalogue,
//! reading/writing its shards and order files, the app-local settings file,
//! the firmware keyboard and opening a book. Every host call lives here; pure
//! parsing/sorting lives in `series`, `catalog`, `recents` and `text`.

use alloc::string::String;
use alloc::vec::Vec;

use xpui_dessen::system::{
    DSN_ERR_TOO_BIG, dsn_fs_app_dir, dsn_fs_delete, dsn_fs_list, dsn_fs_read, dsn_fs_read_at,
    dsn_fs_write, dsn_open_book, dsn_recents, dsn_text_input,
};

use crate::catalog::{
    self, Book, BookLookup, CatalogMeta, CatalogWriter, META_BYTES, SHARD_BYTES, SLOT_BYTES,
    SLOTS_PER_SHARD, SortOrder,
};
use crate::config::{TAB_AUTHOR, TAB_SERIES, TAB_TITLE};
use crate::recents;
use crate::series::{self, ReadAt};

const SETTINGS_NAME: &[u8] = b"/settings";
const CATALOG_META: &[u8] = b"/catalog-meta";
const HASHES_NAME: &[u8] = b"/cat-hashes";
const REBUILD_MARKER: &[u8] = b"/cat-rebuild";
const RECORD_PREFIX: &[u8] = b"/cat-rec-";
const NEW_PREFIX: &[u8] = b"/cat-new-";
const HASH_RECORD_BYTES: usize = 10;
const WALK_BUFFER_BYTES: usize = 48 * 1024;
const MAX_LIBRARY_DEPTH: u8 = 5;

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

fn has_epub_extension(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 5 && bytes[bytes.len() - 5..].eq_ignore_ascii_case(b".epub")
}

fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn hidden_system(name: &str) -> bool {
    name.eq_ignore_ascii_case("System Volume Information") || name.eq_ignore_ascii_case("XTCache")
}

fn resource_folder(name: &str) -> bool {
    ["fonts", "dictionaries", "plugins", "sleep", "sleep-overlay"]
        .iter()
        .any(|folder| name.eq_ignore_ascii_case(folder))
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

/// Finds a file's length through `dsn_fs_read_at`, because the host has no
/// stat call. The first 8 KiB read gives the size of small files in one call;
/// larger files get an exponential upper bound plus a binary search.
fn probe_file_size(path: &[u8]) -> Option<u32> {
    const FIRST: usize = 1024;
    let mut first: Vec<u8> = Vec::new();
    if first.try_reserve_exact(FIRST).is_err() {
        return None;
    }
    first.resize(FIRST, 0);
    let got = dsn_fs_read_at(path, 0, &mut first);
    if got < 0 {
        return None;
    }
    let got = got as usize;
    if got < FIRST {
        return Some(got as u32);
    }
    drop(first);
    let mut byte = [0u8; 1];
    let mut low = FIRST as u32;
    let mut high = (FIRST as u32).saturating_mul(2);
    loop {
        if high == 0 {
            return Some(u32::MAX);
        }
        let probe = dsn_fs_read_at(path, high, &mut byte);
        if probe < 0 {
            return None;
        }
        if probe == 0 {
            break;
        }
        low = high;
        high = high.checked_mul(2).unwrap_or(0);
        if high == 0 {
            return Some(u32::MAX);
        }
    }
    while low < high {
        let mid = low + (high - low) / 2;
        let probe = dsn_fs_read_at(path, mid, &mut byte);
        if probe < 0 {
            return None;
        }
        if probe > 0 {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    Some(low)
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

    fn read_shard(&self, shard: u16, out: &mut Vec<u8>) -> bool {
        let mut suffix = [0u8; 24];
        let len = shard_suffix(RECORD_PREFIX, shard, &mut suffix);
        self.read_file_suffix(&suffix[..len], out, SHARD_BYTES)
    }

    fn read_slot_from(&self, temp: bool, ordinal: u16) -> Option<Book> {
        let shard = ordinal / SLOTS_PER_SHARD;
        let slot = usize::from(ordinal % SLOTS_PER_SHARD);
        let prefix = if temp { NEW_PREFIX } else { RECORD_PREFIX };
        let mut suffix = [0u8; 24];
        let len = shard_suffix(prefix, shard, &mut suffix);
        let mut bytes = [0u8; SLOT_BYTES];
        let got = self.read_at_suffix(&suffix[..len], (slot * SLOT_BYTES) as u32, &mut bytes);
        if got != SLOT_BYTES as i32 {
            return None;
        }
        catalog::decode_slot(&bytes)
    }

    fn read_old_slot(&self, ordinal: u16, out: &mut [u8; SLOT_BYTES]) -> Option<Book> {
        let shard = ordinal / SLOTS_PER_SHARD;
        let slot = usize::from(ordinal % SLOTS_PER_SHARD);
        let mut suffix = [0u8; 24];
        let len = shard_suffix(RECORD_PREFIX, shard, &mut suffix);
        let got = self.read_at_suffix(&suffix[..len], (slot * SLOT_BYTES) as u32, out);
        if got != SLOT_BYTES as i32 {
            return None;
        }
        catalog::decode_slot(out)
    }

    fn file_readable(&self, suffix: &[u8]) -> bool {
        let mut byte = [0u8; 1];
        self.read_at_suffix(suffix, 0, &mut byte) >= 0
    }

    fn orders_valid(&self, n: u16) -> bool {
        if n == 0 {
            return true;
        }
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
            if !self.file_readable(order.perm_suffix()) {
                return false;
            }
        }
        for (tab, descending) in [
            (TAB_TITLE, false),
            (TAB_TITLE, true),
            (TAB_AUTHOR, false),
            (TAB_AUTHOR, true),
            (TAB_SERIES, false),
            (TAB_SERIES, true),
        ] {
            let suffix = catalog::group_suffix(tab, descending);
            if !suffix.is_empty() && !self.file_readable(suffix) {
                return false;
            }
        }
        true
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
        self.read_file_suffix(HASHES_NAME, out, len) && out.len() == len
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
            if got == DSN_ERR_TOO_BIG {
                return depth != 0;
            }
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

    /// Validates the card tree against the cached catalogue and rebuilds it
    /// when paths were added, removed or renamed. Unchanged paths keep their
    /// metadata and `first_seen` by path hash; only new EPUB paths are read.
    pub fn refresh(&mut self, mut progress: impl FnMut(u16, u16)) -> bool {
        let mut listing: Vec<u8> = Vec::new();
        if listing.try_reserve_exact(WALK_BUFFER_BYTES).is_err() {
            return false;
        }
        listing.resize(WALK_BUFFER_BYTES, 0);
        let mut entries: Vec<(u32, u16)> = Vec::new();
        let Some((scan_count, scan_hash)) = self.scan_tree(&mut listing, &mut entries) else {
            return false;
        };
        if self.meta_valid
            && self.meta.book_count == scan_count
            && self.meta.tree_hash == scan_hash
            && self.orders_valid(scan_count)
        {
            return true;
        }

        let old_count = if self.meta_valid {
            self.meta.book_count
        } else {
            0
        };
        let old_shards =
            (u32::from(old_count) + u32::from(SLOTS_PER_SHARD) - 1) / u32::from(SLOTS_PER_SHARD);
        let mut old_hashes: Vec<u64> = Vec::new();
        let mut old_perm: Vec<u16> = Vec::new();
        if old_count > 0 {
            let count = usize::from(old_count);
            if old_hashes.try_reserve_exact(count).is_err()
                || old_perm.try_reserve_exact(count).is_err()
            {
                return false;
            }
            old_hashes.resize(count, 0);
            old_perm.extend(0..old_count);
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
            drop(shard_buf);
            old_perm.sort_unstable_by_key(|&ordinal| old_hashes[usize::from(ordinal)]);
        }

        let mut shard_buf: Vec<u8> = Vec::new();
        if shard_buf.try_reserve_exact(SHARD_BYTES).is_err() {
            return false;
        }
        shard_buf.resize(SHARD_BYTES, 0);
        let mut old_slot = [0u8; SLOT_BYTES];
        let mut next_first_seen = if self.meta_valid {
            self.meta.next_first_seen.max(1)
        } else {
            1
        };
        let total = scan_count;
        if total > 0 {
            progress(0, total);
        }
        let mut new_count: u16 = 0;
        let mut shard_index: u16 = 0;
        let mut actual_hash: u64 = 0xCBF2_9CE4_8422_2325;
        let ok = self.walk_books(&mut listing, &mut entries, "/", 0, &mut |path| {
            if new_count == u16::MAX {
                return false;
            }
            let hash = catalog::path_hash(path);
            let mut reused: Option<Book> = None;
            if !old_perm.is_empty() && hash != 0 {
                let mut lo = 0usize;
                let mut hi = old_perm.len();
                while lo < hi {
                    let mid = lo + (hi - lo) / 2;
                    if old_hashes[usize::from(old_perm[mid])] < hash {
                        lo = mid + 1;
                    } else {
                        hi = mid;
                    }
                }
                let mut at = lo;
                while at < old_perm.len() {
                    let ordinal = old_perm[at];
                    if old_hashes[usize::from(ordinal)] != hash {
                        break;
                    }
                    if let Some(old_book) = self.read_old_slot(ordinal, &mut old_slot)
                        && old_book.path == path
                    {
                        reused = Some(old_book);
                        break;
                    }
                    at += 1;
                }
            }
            let book = if let Some(old_book) = reused {
                old_book
            } else {
                let mut meta = series::BookMeta::default();
                let mut file_size = 0u32;
                if has_epub_extension(path) {
                    file_size = probe_file_size(path.as_bytes()).unwrap_or(0);
                    if file_size > 0 {
                        let reader = PathReader {
                            path: path.as_bytes(),
                        };
                        meta =
                            series::extract_epub_metadata(&reader, file_size).unwrap_or_default();
                    }
                }
                let book = Book {
                    path: String::from(path),
                    name: String::from(base_name(path)),
                    title: meta.title,
                    author: meta.author,
                    series: meta.series,
                    series_index: meta.series_index,
                    path_hash: hash,
                    first_seen: next_first_seen,
                    file_size,
                };
                next_first_seen = next_first_seen.saturating_add(1);
                book
            };
            actual_hash = fnv1a_update(actual_hash, path.as_bytes());
            actual_hash = fnv1a_update(actual_hash, &[0]);

            let slot_in_shard = usize::from(new_count % SLOTS_PER_SHARD);
            let start = slot_in_shard * SLOT_BYTES;
            catalog::encode_slot(&book, &mut shard_buf[start..start + SLOT_BYTES]);
            new_count += 1;
            if new_count.is_multiple_of(SLOTS_PER_SHARD) {
                let mut suffix = [0u8; 24];
                let len = shard_suffix(NEW_PREFIX, shard_index, &mut suffix);
                if !self.write_suffix(&suffix[..len], &shard_buf) {
                    return false;
                }
                shard_buf.fill(0);
                shard_index += 1;
                progress(new_count, total.max(new_count));
            }
            true
        });
        if !ok {
            return false;
        }
        let remainder = usize::from(new_count % SLOTS_PER_SHARD);
        if remainder != 0 {
            let mut suffix = [0u8; 24];
            let len = shard_suffix(NEW_PREFIX, shard_index, &mut suffix);
            if !self.write_suffix(&suffix[..len], &shard_buf[..remainder * SLOT_BYTES]) {
                return false;
            }
            shard_index += 1;
        }
        if new_count > 0 {
            progress(new_count, total.max(new_count));
        }
        drop(shard_buf);
        drop(old_perm);
        drop(old_hashes);
        drop(entries);
        drop(listing);

        // Mark the cache as mid-rebuild before touching any canonical order
        // file; the marker is removed only after the new meta is written, so
        // an interrupted rebuild cannot be mistaken for a valid cache.
        if !self.write_suffix(REBUILD_MARKER, b"1") {
            return false;
        }
        let lookup = TempLookup { catalog: self };
        let mut writer = CatalogWriterImpl { catalog: self };
        if !catalog::build_orders_and_store(new_count, &lookup, &mut writer) {
            return false;
        }

        // Copy the staged shards over the canonical ones, then remove the
        // staging files. While copying, build the sorted path-hash -> ordinal
        // index for fast recent-pin lookups on startup.
        let mut hash_entries: Vec<[u8; HASH_RECORD_BYTES]> = Vec::new();
        if hash_entries
            .try_reserve_exact(usize::from(new_count))
            .is_err()
        {
            return false;
        }
        let mut copy_buf: Vec<u8> = Vec::new();
        for shard in 0..shard_index {
            let mut new_suffix = [0u8; 24];
            let new_len = shard_suffix(NEW_PREFIX, shard, &mut new_suffix);
            if !self.read_file_suffix(&new_suffix[..new_len], &mut copy_buf, SHARD_BYTES) {
                return false;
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
                return false;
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
            return false;
        }

        self.meta = CatalogMeta {
            book_count: new_count,
            next_first_seen,
            tree_hash: actual_hash,
        };
        self.meta_valid = true;
        let mut meta_bytes = [0u8; META_BYTES];
        catalog::encode_meta(&self.meta, &mut meta_bytes);
        let wrote = self.write_suffix(CATALOG_META, &meta_bytes);
        if wrote {
            let _ = self.delete_suffix(REBUILD_MARKER);
        }
        wrote
    }

    pub fn load_perm(&self, order: SortOrder, n: u16, out: &mut Vec<u8>) -> bool {
        if n == 0 {
            out.clear();
            return true;
        }
        let len = usize::from(n) * 2;
        self.read_file_suffix(order.perm_suffix(), out, len) && out.len() == len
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
        if !self.read_file_suffix(suffix, &mut raw, cap) || raw.len() < 2 {
            return false;
        }
        let count = usize::from(u16::from_le_bytes([raw[0], raw[1]]));
        if count > usize::from(n) || raw.len() < 2 + count * 2 {
            return false;
        }
        out.clear();
        if out.try_reserve_exact(count).is_err() {
            return false;
        }
        for i in 0..count {
            out.push(u16::from_le_bytes([raw[2 + i * 2], raw[3 + i * 2]]));
        }
        true
    }

    pub fn book(&self, ordinal: u16) -> Option<Book> {
        if ordinal >= self.meta.book_count {
            return None;
        }
        self.read_slot_from(false, ordinal)
    }

    /// Ascending Recent rows for up to ten path hashes, or 0xFFFF for hashes
    /// not in the catalogue. Uses the sorted `cat-hashes` index when present;
    /// older caches without it are scanned once and the index is written.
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
        } else {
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
}

impl BookLookup for TempLookup<'_> {
    fn book(&self, ordinal: u16) -> Option<Book> {
        self.catalog.read_slot_from(true, ordinal)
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
