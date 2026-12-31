//! Pure read-only adapter over firmware recents/progress and the Library
//! plugin's CAT3 cache (`catalog-meta`, `cat-rec-*`, `cat-recent-desc`,
//! `cat-hashes`, `pins`, `deleted`). The storage edge implements [`CacheIo`];
//! host tests implement it over memory. Nothing here writes to the card or
//! Library files, walks books, or parses EPUBs.

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::library::push_u32;
use dessen_data::library::{
    self, MAX_HASH_BYTES, PATHS_BUFFER, ProgressMark, RECENTS_BUFFER, SHARD_BYTES, SLOT_BYTES,
    SlotView, decode_meta,
};

const HASH_CHUNK: usize = 2048;
const ORDER_CHUNK: usize = 2048;
const MAX_RECENT_ROWS: usize = 3;
const MAX_SHELF_ROWS: usize = 3;
const MAX_ORDER_ATTEMPTS: usize = 16;

/// Storage operations the adapter needs, all read-only. `read_at`'s relative
/// path refers to a file in the Library plugin folder (e.g. `catalog-meta`,
/// `cat-rec-0`, `pins`).
pub trait CacheIo {
    fn read_at(&mut self, rel: &str, offset: u32, out: &mut [u8]) -> i32;
    fn probe_file(&mut self, path: &str) -> bool;
    fn book_progress(&mut self, path: &str) -> i32;
    fn load_recents(&mut self, out: &mut [u8]) -> i32;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CurrentBook {
    pub path: String,
    pub title: String,
    pub author: String,
    pub series: String,
    /// -1 when unknown, otherwise 0..=100.
    pub percent: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShelfRow {
    pub path: String,
    pub title: String,
    pub author: String,
    pub series: String,
    /// "" or "N%" / "Read" for Recent/Pinned; "" for Recently Added.
    pub badge: String,
    /// Compact progress kind corresponding to `badge` (Read draws a check).
    pub mark: ProgressMark,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shelves {
    pub added: Vec<ShelfRow>,
    pub recent: Vec<ShelfRow>,
    pub pinned: Vec<ShelfRow>,
    pub library_ready: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HomeData {
    pub current: Option<CurrentBook>,
    pub shelves: Shelves,
    /// Show the quiet "Library data unavailable" note under the shelves.
    pub degraded: bool,
}

#[derive(Clone, Copy, Debug)]
enum NeedSource {
    Current,
    Pin(usize),
    Recent(usize),
}

#[derive(Clone, Copy)]
struct Need {
    hash: u64,
    source: NeedSource,
    ordinal: Option<u16>,
}

fn alloc_bytes(len: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    if out.try_reserve_exact(len).is_err() {
        return None;
    }
    out.resize(len, 0);
    Some(out)
}

fn record_rel(shard: u16) -> Option<String> {
    let mut out = String::new();
    out.try_reserve_exact(16).ok()?;
    out.push_str("cat-rec-");
    push_u32(&mut out, u32::from(shard));
    Some(out)
}

fn read_slot_rel(io: &mut impl CacheIo, ordinal: u16, out: &mut [u8]) -> bool {
    if out.len() < SLOT_BYTES {
        return false;
    }
    let shard = ordinal / library::SLOTS_PER_SHARD;
    let slot = usize::from(ordinal % library::SLOTS_PER_SHARD);
    let Some(rel) = record_rel(shard) else {
        return false;
    };
    io.read_at(&rel, (slot * SLOT_BYTES) as u32, &mut out[..SLOT_BYTES]) == SLOT_BYTES as i32
}

fn dup(text: &str) -> Option<String> {
    crate::text::copy_string(text)
}

fn try_push_row(rows: &mut Vec<ShelfRow>, row: ShelfRow) -> bool {
    if rows.len() >= rows.capacity() && rows.try_reserve(1).is_err() {
        return false;
    }
    rows.push(row);
    true
}

const RECENTS_PROBE_TOO_BIG: i32 = -3;
const PROGRESS_UNSET: i32 = i32::MIN;

fn make_current(entry: &library::RecentEntry, percent: i32) -> Option<CurrentBook> {
    let title = if entry.title.is_empty() {
        dup(crate::text::basename(&entry.path))?
    } else {
        dup(&entry.title)?
    };
    Some(CurrentBook {
        path: dup(&entry.path)?,
        title,
        author: dup(&entry.author)?,
        series: String::new(),
        percent,
    })
}

fn recent_index_for(recents: &[library::RecentEntry], path: &str) -> Option<usize> {
    recents
        .iter()
        .take(library::MAX_RECENTS)
        .position(|entry| entry.path == path)
}

fn recent_progress(
    cache: &mut [i32; library::MAX_RECENTS],
    recents: &[library::RecentEntry],
    index: usize,
) -> i32 {
    if cache[index] == PROGRESS_UNSET {
        // `dsn_recents` already called loadBookProgress for every recent row
        // while building this response; reuse that live percent instead of
        // opening progress.bin a second time in Home.
        let percent = recents[index].percent;
        cache[index] = if (0..=100).contains(&percent) {
            percent
        } else {
            -1
        };
    }
    cache[index]
}

/// Path probes already done for opened recents are reused by pins/added rows
/// whose path matches one, so a book is never opened just to check existence
/// twice in the same load. A recent marked absent (after tombstone checks)
/// is missing on the card, so it stays absent for those shelves too.
fn exists_cached(
    io: &mut impl CacheIo,
    recents: &[library::RecentEntry],
    recent_valid: &[bool; library::MAX_RECENTS],
    path: &str,
) -> bool {
    if let Some(index) = recent_index_for(recents, path) {
        return recent_valid.get(index).copied().unwrap_or(false);
    }
    io.probe_file(path)
}

fn read_path_list_into(io: &mut impl CacheIo, rel: &str, small: &mut [u8], out: &mut Vec<String>) {
    if small.len() < SLOT_BYTES {
        return;
    }
    let got = io.read_at(rel, 0, &mut small[..SLOT_BYTES]);
    if got <= 0 {
        return;
    }
    let len = (got as usize).min(SLOT_BYTES);
    if len < SLOT_BYTES {
        *out = library::parse_path_list(&small[..len]);
        return;
    }
    let Some(mut scratch) = alloc_bytes(PATHS_BUFFER) else {
        return;
    };
    let got = io.read_at(rel, 0, &mut scratch);
    if got > 0 {
        let len = (got as usize).min(scratch.len());
        *out = library::parse_path_list(&scratch[..len]);
    }
}

fn load_recents_into(io: &mut impl CacheIo, small: &mut [u8]) -> Vec<library::RecentEntry> {
    if small.len() < SLOT_BYTES {
        return Vec::new();
    }
    let first = io.load_recents(&mut small[..SLOT_BYTES]);
    if first > 0 {
        let len = (first as usize).min(SLOT_BYTES);
        return library::parse_recents(&small[..len]);
    }
    if first == RECENTS_PROBE_TOO_BIG
        && let Some(mut buffer) = alloc_bytes(RECENTS_BUFFER)
    {
        let got = io.load_recents(&mut buffer);
        if got > 0 {
            let len = (got as usize).min(buffer.len());
            return library::parse_recents(&buffer[..len]);
        }
    }
    Vec::new()
}

fn badge_for(percent: i32) -> String {
    library::progress_badge(percent).unwrap_or_default()
}

fn mark_for(percent: i32) -> ProgressMark {
    library::progress_mark(percent)
}

fn deleted_contains(deleted: &[String], path: &str) -> bool {
    deleted.iter().any(|kept| kept == path)
}

fn progress_for(io: &mut impl CacheIo, path: &str, fallback: i32) -> i32 {
    let api = io.book_progress(path);
    if (0..=100).contains(&api) {
        api
    } else if (0..=100).contains(&fallback) {
        fallback
    } else {
        -1
    }
}

fn recent_percent_for(recents: &[library::RecentEntry], path: &str) -> i32 {
    recents
        .iter()
        .find(|entry| entry.path == path)
        .map(|entry| entry.percent)
        .unwrap_or(-1)
}

/// Reads everything Home needs for the dashboard in one bounded pass.
/// `library_present` is true only when the Library plugin was discovered and
/// its `app.bin` passed DSN1 validation.
pub fn load_home_data(io: &mut impl CacheIo, library_present: bool) -> HomeData {
    let mut degraded = true;
    let mut meta = None;
    if library_present {
        let mut meta_buf = [0u8; library::META_BYTES + 1];
        let got = io.read_at("catalog-meta", 0, &mut meta_buf);
        let meta_ok = got == library::META_BYTES as i32
            && decode_meta(&meta_buf[..library::META_BYTES]).is_some();
        let mut marker = [0u8; 1];
        let rebuild_present = io.read_at("cat-rebuild", 0, &mut marker) >= 0;
        if meta_ok && !rebuild_present {
            meta = decode_meta(&meta_buf[..library::META_BYTES]);
            degraded = false;
        }
    }
    let cache_ok = meta.is_some();
    let book_count = meta.map(|meta| meta.book_count).unwrap_or(0);

    // One 1,600 B slot buffer is allocated early and reused as the small
    // first try for path lists/recents; the full 16,448 B / 10,752 B buffers
    // are only allocated when a file actually exceeds it (still capped).
    let mut slot_buf = alloc_bytes(SLOT_BYTES).unwrap_or_default();
    let have_slot_buf = slot_buf.len() == SLOT_BYTES;

    let mut deleted: Vec<String> = Vec::new();
    let mut pins: Vec<String> = Vec::new();
    if cache_ok && have_slot_buf {
        read_path_list_into(io, "deleted", &mut slot_buf, &mut deleted);
        read_path_list_into(io, "pins", &mut slot_buf, &mut pins);
    }

    // Firmware recents: opened rows only, newest first, capped at ten.
    let recents = if have_slot_buf {
        load_recents_into(io, &mut slot_buf)
    } else {
        Vec::new()
    };
    let mut recent_valid = [false; library::MAX_RECENTS];
    for (index, entry) in recents.iter().enumerate().take(library::MAX_RECENTS) {
        // Bounded: at most 10 opened recents are probed.
        recent_valid[index] =
            !deleted_contains(&deleted, &entry.path) && io.probe_file(&entry.path);
    }

    // Current book: only a path present in opened recents (never the
    // recently-added shelf fallback); skip deleted/missing rows.
    let mut recent_percent = [PROGRESS_UNSET; library::MAX_RECENTS];
    let mut current: Option<CurrentBook> = None;
    for (index, entry) in recents.iter().enumerate() {
        if index >= library::MAX_RECENTS || !recent_valid[index] {
            continue;
        }
        let percent = recent_progress(&mut recent_percent, &recents, index);
        if let Some(book) = make_current(entry, percent) {
            current = Some(book);
            break;
        }
    }
    let mut recent_row_indices = [0usize; MAX_RECENT_ROWS];
    let mut recent_row_count = 0usize;
    for (index, _) in recents.iter().enumerate() {
        if recent_row_count >= MAX_RECENT_ROWS {
            break;
        }
        if index < library::MAX_RECENTS && recent_valid[index] {
            recent_row_indices[recent_row_count] = index;
            recent_row_count += 1;
        }
    }

    // Pin candidates: newest first, skip deleted/missing, stop after the
    // first three existing candidates (the Pinned shelf's capacity) so extra
    // pins never enter the lookup set or force a full slot scan.
    let mut pin_candidates = [0usize; MAX_SHELF_ROWS];
    let mut pin_candidate_count = 0usize;
    if cache_ok && have_slot_buf {
        for (index, path) in pins.iter().enumerate() {
            if pin_candidate_count >= MAX_SHELF_ROWS {
                break;
            }
            if deleted_contains(&deleted, path) {
                continue;
            }
            if exists_cached(io, &recents, &recent_valid, path) {
                pin_candidates[pin_candidate_count] = index;
                pin_candidate_count += 1;
            }
        }
    }

    // Path lookups for the hero series, the first three pinned candidates
    // and the first three shown recent rows (deduplicated by matching hash
    // inside the lookup passes).
    let empty_need = Need {
        hash: 0,
        source: NeedSource::Current,
        ordinal: None,
    };
    let mut needs = [empty_need; 1 + MAX_SHELF_ROWS + MAX_RECENT_ROWS];
    let mut needs_len = 0usize;
    if cache_ok && book_count > 0 && have_slot_buf {
        if let Some(book) = current.as_ref() {
            needs[needs_len] = Need {
                hash: library::path_hash(&book.path),
                source: NeedSource::Current,
                ordinal: None,
            };
            needs_len += 1;
        }
        for &pin_index in &pin_candidates[..pin_candidate_count] {
            if let Some(path) = pins.get(pin_index) {
                needs[needs_len] = Need {
                    hash: library::path_hash(path),
                    source: NeedSource::Pin(pin_index),
                    ordinal: None,
                };
                needs_len += 1;
            }
        }
        for &recent_index in &recent_row_indices[..recent_row_count] {
            if let Some(entry) = recents.get(recent_index) {
                needs[needs_len] = Need {
                    hash: library::path_hash(&entry.path),
                    source: NeedSource::Recent(recent_index),
                    ordinal: None,
                };
                needs_len += 1;
            }
        }
    }
    let needs = &mut needs[..needs_len];
    if !needs.is_empty() {
        resolve_lookups(
            io,
            book_count,
            needs,
            &current,
            &pins,
            &recents,
            &mut slot_buf,
        );
    }
    let ordinal_for = |needs: &[Need], source: NeedSource| -> Option<u16> {
        let is_same = |s: NeedSource| match (s, source) {
            (NeedSource::Current, NeedSource::Current) => true,
            (NeedSource::Pin(a), NeedSource::Pin(b)) => a == b,
            (NeedSource::Recent(a), NeedSource::Recent(b)) => a == b,
            _ => false,
        };
        needs
            .iter()
            .find(|need| is_same(need.source))
            .and_then(|need| need.ordinal)
    };

    // Hero series from the catalogue (formatted ` · #N`; empty for
    // standalone/absent, never a dangling separator).
    if cache_ok
        && book_count > 0
        && have_slot_buf
        && let Some(book) = current.as_mut()
        && let Some(ordinal) = ordinal_for(needs, NeedSource::Current)
        && read_slot_rel(io, ordinal, &mut slot_buf)
        && let Some(view) = SlotView::parse(&slot_buf)
        && view.path() == book.path
        && let Some(series) = crate::text::series_text(view.series(), view.series_index())
    {
        book.series = series;
    }

    // Recently Added: stream cat-recent-desc (<= 2 * book_count bytes) in
    // 2 KiB chunks, skipping corrupt/out-of-range/duplicate ordinals and
    // corrupt/deleted/missing slots, max 16 slot attempts, max 3 rows.
    let mut added: Vec<ShelfRow> = Vec::new();
    if cache_ok
        && book_count > 0
        && have_slot_buf
        && added.try_reserve_exact(MAX_SHELF_ROWS).is_ok()
    {
        load_added_rows(
            io,
            book_count,
            &deleted,
            &recents,
            &recent_valid,
            &mut slot_buf,
            &mut added,
        );
    }

    // Pinned: first three valid pins resolved via catalogue lookup; series
    // comes from the same validated slot read.
    let mut pinned: Vec<ShelfRow> = Vec::new();
    if cache_ok
        && book_count > 0
        && have_slot_buf
        && pinned.try_reserve_exact(MAX_SHELF_ROWS).is_ok()
    {
        for &pin_index in &pin_candidates[..pin_candidate_count] {
            if pinned.len() >= MAX_SHELF_ROWS {
                break;
            }
            let Some(path) = pins.get(pin_index) else {
                continue;
            };
            let Some(ordinal) = ordinal_for(needs, NeedSource::Pin(pin_index)) else {
                continue;
            };
            if !read_slot_rel(io, ordinal, &mut slot_buf) {
                continue;
            }
            let Some(view) = SlotView::parse(&slot_buf) else {
                continue;
            };
            if view.path() != path.as_str() || !library::slot_is_row(&slot_buf) {
                continue;
            }
            let percent = match recent_index_for(&recents, path) {
                Some(index) => recent_progress(&mut recent_percent, &recents, index),
                None => progress_for(io, path, recent_percent_for(&recents, path)),
            };
            let series =
                crate::text::series_text(view.series(), view.series_index()).unwrap_or_default();
            let (Some(row_path), Some(title), Some(author)) = (
                dup(path.as_str()),
                dup(view.display_title()),
                dup(view.author()),
            ) else {
                continue;
            };
            let row = ShelfRow {
                path: row_path,
                title,
                author,
                series,
                badge: badge_for(percent),
                mark: mark_for(percent),
            };
            if !try_push_row(&mut pinned, row) {
                break;
            }
        }
    }

    // Recent: firmware recents newest first, 3 valid rows; reuse the hero or
    // pinned series when the path matches, otherwise read its resolved slot
    // once (at most 3 extra bounded slot reads).
    let mut recent_rows: Vec<ShelfRow> = Vec::new();
    if recent_rows.try_reserve_exact(MAX_RECENT_ROWS).is_ok() {
        for &index in &recent_row_indices[..recent_row_count] {
            if recent_rows.len() >= MAX_RECENT_ROWS {
                break;
            }
            let Some(entry) = recents.get(index) else {
                continue;
            };
            let Some(title) = (if entry.title.is_empty() {
                dup(crate::text::basename(&entry.path))
            } else {
                dup(&entry.title)
            }) else {
                continue;
            };
            let Some(path) = dup(&entry.path) else {
                continue;
            };
            let Some(author) = dup(&entry.author) else {
                continue;
            };
            let series = if let Some(book) = current.as_ref()
                && book.path == path
            {
                dup(&book.series).unwrap_or_default()
            } else if let Some(row) = pinned.iter().find(|row| row.path == path) {
                dup(&row.series).unwrap_or_default()
            } else if cache_ok
                && book_count > 0
                && have_slot_buf
                && let Some(ordinal) = ordinal_for(needs, NeedSource::Recent(index))
                && read_slot_rel(io, ordinal, &mut slot_buf)
                && let Some(view) = SlotView::parse(&slot_buf)
                && view.path() == path.as_str()
                && library::slot_is_row(&slot_buf)
            {
                crate::text::series_text(view.series(), view.series_index()).unwrap_or_default()
            } else {
                String::new()
            };
            let percent = recent_progress(&mut recent_percent, &recents, index);
            let row = ShelfRow {
                path,
                title,
                author,
                series,
                badge: badge_for(percent),
                mark: mark_for(percent),
            };
            if !try_push_row(&mut recent_rows, row) {
                break;
            }
        }
    }

    HomeData {
        current,
        shelves: Shelves {
            added,
            recent: recent_rows,
            pinned,
            library_ready: cache_ok,
        },
        degraded,
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_lookups(
    io: &mut impl CacheIo,
    book_count: u16,
    needs: &mut [Need],
    current: &Option<CurrentBook>,
    pins: &[String],
    recents: &[library::RecentEntry],
    slot_buf: &mut [u8],
) {
    if needs.iter().all(|need| need.ordinal.is_some()) {
        return;
    }
    let expected = usize::from(book_count) * MAX_HASH_BYTES;
    let hash_ok = resolve_via_hashes(
        io, book_count, needs, current, pins, recents, expected, slot_buf,
    );
    if hash_ok {
        // A valid index with no matching hash means the path is not in the
        // catalogue; do not scan the slots.
        return;
    }
    for need in needs.iter_mut() {
        need.ordinal = None;
    }
    resolve_via_slots(io, book_count, needs, current, pins, recents);
}

fn path_for<'a>(
    source: NeedSource,
    current: &'a Option<CurrentBook>,
    pins: &'a [String],
    recents: &'a [library::RecentEntry],
) -> Option<&'a str> {
    match source {
        NeedSource::Current => current.as_ref().map(|book| book.path.as_str()),
        NeedSource::Pin(index) => pins.get(index).map(String::as_str),
        NeedSource::Recent(index) => recents.get(index).map(|entry| entry.path.as_str()),
    }
}

/// Streams and validates `cat-hashes`, resolving matching path hashes to
/// ordinals. Returns false when the file is missing, short, long, corrupt or
/// a read fails, so the caller falls back to the bounded slot scan.
#[allow(clippy::too_many_arguments)]
fn resolve_via_hashes(
    io: &mut impl CacheIo,
    book_count: u16,
    needs: &mut [Need],
    current: &Option<CurrentBook>,
    pins: &[String],
    recents: &[library::RecentEntry],
    expected: usize,
    slot_buf: &mut [u8],
) -> bool {
    if slot_buf.len() < SLOT_BYTES {
        return false;
    }
    let Some(mut chunk) = alloc_bytes(HASH_CHUNK) else {
        return false;
    };
    let mut carry = [0u8; MAX_HASH_BYTES];
    let mut carry_len = 0usize;
    let mut offset = 0usize;
    let mut previous_hash: Option<u64> = None;
    let mut records = 0usize;
    let mut ok = true;
    while offset < expected && ok {
        let want = (expected - offset).min(HASH_CHUNK);
        let got = io.read_at("cat-hashes", offset as u32, &mut chunk[..want]);
        if got <= 0 {
            ok = false;
            break;
        }
        let got = got as usize;
        if got > want {
            ok = false;
            break;
        }
        for &byte in &chunk[..got] {
            carry[carry_len] = byte;
            carry_len += 1;
            if carry_len < MAX_HASH_BYTES {
                continue;
            }
            carry_len = 0;
            let hash = u64::from_be_bytes([
                carry[0], carry[1], carry[2], carry[3], carry[4], carry[5], carry[6], carry[7],
            ]);
            let ordinal = u16::from_be_bytes([carry[8], carry[9]]);
            if ordinal >= book_count || previous_hash.is_some_and(|prev| hash < prev) {
                ok = false;
                break;
            }
            previous_hash = Some(hash);
            records += 1;
            let mut any = false;
            for need in needs.iter() {
                if need.ordinal.is_none() && need.hash == hash {
                    any = true;
                    break;
                }
            }
            if any
                && read_slot_rel(io, ordinal, slot_buf)
                && let Some(view) = SlotView::parse(slot_buf)
            {
                let slot_path = view.path();
                for need in needs.iter_mut() {
                    if need.ordinal.is_none()
                        && need.hash == hash
                        && let Some(path) = path_for(need.source, current, pins, recents)
                        && path == slot_path
                    {
                        need.ordinal = Some(ordinal);
                    }
                }
            }
        }
        offset += got;
        if got < want {
            ok = false;
            break;
        }
    }
    if !ok || carry_len != 0 || records != usize::from(book_count) || offset != expected {
        return false;
    }
    let mut eof = [0u8; 1];
    io.read_at("cat-hashes", expected as u32, &mut eof) == 0
}

/// Bounded sequential slot scan (one shard read per eight books) used when
/// `cat-hashes` is missing/short/corrupt. Stops once all needed paths are
/// resolved or on EOF/read failure.
fn resolve_via_slots(
    io: &mut impl CacheIo,
    book_count: u16,
    needs: &mut [Need],
    current: &Option<CurrentBook>,
    pins: &[String],
    recents: &[library::RecentEntry],
) {
    if book_count == 0 {
        return;
    }
    let Some(mut shard_buf) = alloc_bytes(SHARD_BYTES) else {
        return;
    };
    let shards = (u32::from(book_count) + u32::from(library::SLOTS_PER_SHARD) - 1)
        / u32::from(library::SLOTS_PER_SHARD);
    for shard in 0..shards as u16 {
        if needs.iter().all(|need| need.ordinal.is_some()) {
            break;
        }
        let Some(rel) = record_rel(shard) else {
            break;
        };
        let got = io.read_at(&rel, 0, &mut shard_buf[..SHARD_BYTES]);
        if got <= 0 {
            break;
        }
        let available = (got as usize / SLOT_BYTES).min(usize::from(library::SLOTS_PER_SHARD));
        let base = shard * library::SLOTS_PER_SHARD;
        for i in 0..available {
            if needs.iter().all(|need| need.ordinal.is_some()) {
                break;
            }
            let start = i * SLOT_BYTES;
            let Some(slot) = shard_buf.get(start..start + SLOT_BYTES) else {
                break;
            };
            let Some(view) = SlotView::parse(slot) else {
                continue;
            };
            let hash = view.path_hash();
            let slot_path = view.path();
            let ordinal = base + i as u16;
            if ordinal >= book_count {
                break;
            }
            for need in needs.iter_mut() {
                if need.ordinal.is_none()
                    && need.hash == hash
                    && let Some(path) = path_for(need.source, current, pins, recents)
                    && path == slot_path
                {
                    need.ordinal = Some(ordinal);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn load_added_rows(
    io: &mut impl CacheIo,
    book_count: u16,
    deleted: &[String],
    recents: &[library::RecentEntry],
    recent_valid: &[bool; library::MAX_RECENTS],
    slot_buf: &mut [u8],
    rows: &mut Vec<ShelfRow>,
) {
    let Some(mut chunk) = alloc_bytes(ORDER_CHUNK) else {
        return;
    };
    let limit = usize::from(book_count) * 2;
    let mut offset = 0usize;
    let mut attempts = 0usize;
    let mut seen = [0u16; MAX_ORDER_ATTEMPTS];
    let mut seen_len = 0usize;
    let mut carry: Option<u8> = None;
    'stream: while rows.len() < MAX_SHELF_ROWS && attempts < MAX_ORDER_ATTEMPTS && offset < limit {
        let want = (limit - offset).min(ORDER_CHUNK);
        let got = io.read_at("cat-recent-desc", offset as u32, &mut chunk[..want]);
        if got <= 0 {
            break;
        }
        let got = got as usize;
        let data = &chunk[..got.min(want)];
        for &byte in data {
            let Some(low) = carry.replace(byte) else {
                continue;
            };
            // We have a complete little-endian u16 ordinal (low, high).
            let ordinal = u16::from_le_bytes([low, byte]);
            carry = None;
            if ordinal >= book_count {
                continue;
            }
            if seen[..seen_len].contains(&ordinal) {
                continue;
            }
            if attempts >= MAX_ORDER_ATTEMPTS || rows.len() >= MAX_SHELF_ROWS {
                break 'stream;
            }
            seen[seen_len] = ordinal;
            seen_len += 1;
            attempts += 1;
            if !read_slot_rel(io, ordinal, slot_buf) || !library::slot_is_row(slot_buf) {
                continue;
            }
            let Some(view) = SlotView::parse(slot_buf) else {
                continue;
            };
            let Some(path) = dup(view.path()) else {
                continue;
            };
            if deleted_contains(deleted, &path) {
                continue;
            }
            if !exists_cached(io, recents, recent_valid, &path) {
                continue;
            }
            let (Some(title), Some(author), Some(series)) = (
                dup(view.display_title()),
                dup(view.author()),
                crate::text::series_text(view.series(), view.series_index()),
            ) else {
                continue;
            };
            if !try_push_row(
                rows,
                ShelfRow {
                    path,
                    title,
                    author,
                    series,
                    badge: String::new(),
                    mark: ProgressMark::None,
                },
            ) {
                break 'stream;
            }
            if rows.len() >= MAX_SHELF_ROWS {
                break 'stream;
            }
        }
        offset += got;
        if got < want {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeMap;

    struct MemCache {
        files: BTreeMap<String, Vec<u8>>,
        present: BTreeMap<String, bool>,
        recents: Vec<u8>,
        progress: BTreeMap<String, i32>,
        progress_calls: usize,
        reads: BTreeMap<String, usize>,
        probes: usize,
    }

    impl MemCache {
        fn new() -> MemCache {
            MemCache {
                files: BTreeMap::new(),
                present: BTreeMap::new(),
                recents: Vec::new(),
                progress: BTreeMap::new(),
                progress_calls: 0,
                reads: BTreeMap::new(),
                probes: 0,
            }
        }
        fn book(&mut self, path: &str, present: bool) {
            self.present.insert(String::from(path), present);
        }
    }

    impl CacheIo for MemCache {
        fn read_at(&mut self, rel: &str, offset: u32, out: &mut [u8]) -> i32 {
            *self.reads.entry(String::from(rel)).or_insert(0) += 1;
            let Some(bytes) = self.files.get(rel) else {
                return -2;
            };
            let start = offset as usize;
            if start >= bytes.len() {
                return 0;
            }
            let n = (bytes.len() - start).min(out.len());
            out[..n].copy_from_slice(&bytes[start..start + n]);
            n as i32
        }
        fn probe_file(&mut self, path: &str) -> bool {
            self.probes += 1;
            self.present.get(path).copied().unwrap_or(false)
        }
        fn book_progress(&mut self, path: &str) -> i32 {
            self.progress_calls += 1;
            self.progress.get(path).copied().unwrap_or(-1)
        }
        fn load_recents(&mut self, out: &mut [u8]) -> i32 {
            if self.recents.len() > out.len() {
                return -3;
            }
            let n = self.recents.len();
            out[..n].copy_from_slice(&self.recents[..n]);
            n as i32
        }
    }

    fn meta_bytes(count: u16) -> Vec<u8> {
        let mut out = [0u8; 32];
        library::encode_meta(
            &library::CatalogMeta {
                book_count: count,
                next_first_seen: 5,
                tree_hash: 9,
            },
            &mut out,
        );
        out.to_vec()
    }

    fn slot_bytes_indexed(
        path: &str,
        title: &str,
        author: &str,
        series: &str,
        index: &str,
    ) -> Vec<u8> {
        let book = library::Book {
            path: String::from(path),
            name: String::from(crate::text::basename(path)),
            title: String::from(title),
            author: String::from(author),
            series: String::from(series),
            series_index: String::from(index),
            path_hash: library::path_hash(path),
            first_seen: 1,
            file_size: 0,
        };
        let mut out = [0u8; SLOT_BYTES];
        library::encode_slot(&book, &mut out);
        out.to_vec()
    }

    fn slot_bytes(path: &str, title: &str, author: &str, series: &str) -> Vec<u8> {
        slot_bytes_indexed(path, title, author, series, "")
    }

    fn shard_map(slots: &[Vec<u8>]) -> BTreeMap<String, Vec<u8>> {
        let mut out = BTreeMap::new();
        for (shard, chunk) in slots.chunks(library::SLOTS_PER_SHARD as usize).enumerate() {
            let mut bytes = Vec::new();
            for slot in chunk {
                bytes.extend_from_slice(slot);
            }
            out.insert(record_rel(shard as u16).unwrap(), bytes);
        }
        out
    }

    fn hashes(slots: &[Vec<u8>]) -> Vec<u8> {
        let mut pairs: Vec<(u64, u16)> = slots
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                let view = SlotView::parse(slot).unwrap();
                (view.path_hash(), i as u16)
            })
            .collect();
        pairs.sort_by_key(|(hash, ordinal)| (*hash, *ordinal));
        let mut out = Vec::new();
        for (hash, ordinal) in pairs {
            out.extend_from_slice(&hash.to_be_bytes());
            out.extend_from_slice(&ordinal.to_be_bytes());
        }
        out
    }

    fn fixture(io: &mut MemCache) -> Vec<Vec<u8>> {
        let slots = alloc::vec![
            slot_bytes("/books/a.epub", "A Book", "Author A", "Series A"),
            slot_bytes("/books/b.epub", "B Book", "Author B", "Series B"),
            slot_bytes("/books/c.epub", "C Book", "Author C", ""),
            slot_bytes("/books/d.epub", "D Book", "Author D", ""),
        ];
        io.files.insert(String::from("catalog-meta"), meta_bytes(4));
        for (rel, bytes) in shard_map(&slots) {
            io.files.insert(rel, bytes);
        }
        io.files.insert(String::from("cat-hashes"), hashes(&slots));
        io.files.insert(
            String::from("cat-recent-desc"),
            alloc::vec![2u8, 0, 3, 0, 0, 0, 1, 0],
        );
        io.files.insert(
            String::from("pins"),
            b"/books/a.epub\n/books/b.epub\n/books/c.epub\n".to_vec(),
        );
        io.files
            .insert(String::from("deleted"), b"/books/c.epub\n".to_vec());
        io.recents = b"/books/b.epub\tB Recent\tWriter B\t55\n/books/c.epub\tC Deleted\tWriter C\t80\n/books/missing.epub\tMissing\tNobody\t10\n".to_vec();
        for path in [
            "/books/a.epub",
            "/books/b.epub",
            "/books/c.epub",
            "/books/d.epub",
        ] {
            io.book(path, true);
        }
        slots
    }

    #[test]
    fn full_cache_current_shelves_and_series_rules() {
        let mut io = MemCache::new();
        fixture(&mut io);
        let data = load_home_data(&mut io, true);
        assert!(!data.degraded);
        let current = data.current.unwrap();
        assert_eq!(current.path, "/books/b.epub");
        assert_eq!(current.title, "B Recent");
        assert_eq!(current.series, "Series B");
        assert_eq!(current.percent, 55);
        // Added order: ord 2 (C, deleted -> skip), 3 (D), 0 (A), 1 (B).
        let added: Vec<&str> = data
            .shelves
            .added
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(added, ["D Book", "A Book", "B Book"]);
        assert_eq!(data.shelves.added[0].series, "");
        assert_eq!(data.shelves.added[1].series, "Series A");
        assert!(data.shelves.added.iter().all(|r| r.badge.is_empty()));
        // Recent skips deleted C and missing row, shows B with its catalogue
        // series (from slot B) and its progress badge.
        assert_eq!(data.shelves.recent.len(), 1);
        assert_eq!(data.shelves.recent[0].title, "B Recent");
        assert_eq!(data.shelves.recent[0].series, "Series B");
        assert_eq!(data.shelves.recent[0].badge, "55%");
        assert_eq!(data.shelves.recent[0].mark, ProgressMark::Percent);
        // Pinned: deleted C skipped, a/b rows resolved with series; badge.
        let pinned: Vec<&str> = data
            .shelves
            .pinned
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(pinned, ["A Book", "B Book"]);
        assert_eq!(data.shelves.pinned[0].series, "Series A");
        assert_eq!(data.shelves.pinned[1].series, "Series B");
        assert_eq!(data.shelves.pinned[1].badge, "55%");
        assert_eq!(data.shelves.pinned[1].mark, ProgressMark::Percent);
        assert!(io.reads.get("cat-rec-0").unwrap() >= &1);
    }

    #[test]
    fn series_resolved_for_added_recent_and_pinned_with_index_standalone_and_long() {
        let mut io = MemCache::new();
        let long_series = "The Extraordinarily Long Chronicle of Harbor Lights and Beyond";
        let slots = alloc::vec![
            slot_bytes_indexed("/books/a.epub", "A Book", "Author A", "Standalone", "1"),
            slot_bytes_indexed("/books/b.epub", "B Book", "Author B", "Tidefall Saga", "2"),
            slot_bytes_indexed("/books/d.epub", "D Book", "Author D", long_series, "12",),
            slot_bytes_indexed(
                "/books/raw.epub",
                "Raw Book",
                "Author R",
                "Tidefall Saga · Book 2",
                "2",
            ),
        ];
        io.files.insert(String::from("catalog-meta"), meta_bytes(4));
        for (rel, bytes) in shard_map(&slots) {
            io.files.insert(rel, bytes);
        }
        io.files.insert(String::from("cat-hashes"), hashes(&slots));
        // Added order: B, A, raw, D -> shows B, A, raw.
        io.files.insert(
            String::from("cat-recent-desc"),
            alloc::vec![1u8, 0, 0, 0, 3, 0, 2, 0],
        );
        io.files.insert(
            String::from("pins"),
            b"/books/a.epub\n/books/raw.epub\n".to_vec(),
        );
        io.files.insert(String::from("deleted"), Vec::new());
        // Recent rows: B (hero/current too), D (not pinned; slot read), and a
        // present file absent from the catalogue (series omitted cleanly).
        io.recents = b"/books/b.epub\tB Recent\tWriter B\t55\n/books/d.epub\tD Recent\tWriter D\t-1\n/books/ghost.epub\tGhost Recent\tWriter G\t78\n".to_vec();
        for path in [
            "/books/a.epub",
            "/books/b.epub",
            "/books/d.epub",
            "/books/raw.epub",
            "/books/ghost.epub",
        ] {
            io.book(path, true);
        }
        io.book("/books/ghost.epub", true);
        let data = load_home_data(&mut io, true);
        assert!(!data.degraded);
        assert_eq!(data.current.as_ref().unwrap().series, "Tidefall Saga · #2");

        assert!(
            data.shelves
                .added
                .iter()
                .all(|r| r.mark == ProgressMark::None)
        );
        let added: Vec<(&str, &str)> = data
            .shelves
            .added
            .iter()
            .map(|r| (r.title.as_str(), r.series.as_str()))
            .collect();
        assert_eq!(
            added,
            [
                ("B Book", "Tidefall Saga · #2"),
                ("A Book", ""),                         // Standalone is omitted
                ("Raw Book", "Tidefall Saga · Book 2"), // already marked; no duplicate
            ]
        );

        let recent: Vec<(&str, &str, &str)> = data
            .shelves
            .recent
            .iter()
            .map(|r| (r.title.as_str(), r.series.as_str(), r.badge.as_str()))
            .collect();
        assert_eq!(
            recent,
            [
                ("B Recent", "Tidefall Saga · #2", "55%"),
                (
                    "D Recent",
                    "The Extraordinarily Long Chronicle of Harbor Lights and Beyond · #12",
                    ""
                ),
                ("Ghost Recent", "", "78%"),
            ]
        );

        let pinned: Vec<(&str, &str)> = data
            .shelves
            .pinned
            .iter()
            .map(|r| (r.title.as_str(), r.series.as_str()))
            .collect();
        assert_eq!(
            pinned,
            [("A Book", ""), ("Raw Book", "Tidefall Saga · Book 2")]
        );
    }

    #[test]
    fn rejected_cache_falls_back_and_reads_no_private_files() {
        for mode in ["missing", "newer", "rebuild"] {
            let mut io = MemCache::new();
            fixture(&mut io);
            match mode {
                "missing" => {
                    io.files.remove("catalog-meta");
                }
                "newer" => {
                    let mut meta = meta_bytes(4);
                    meta[4] = 4;
                    io.files.insert(String::from("catalog-meta"), meta);
                }
                "rebuild" => {
                    io.files.insert(String::from("cat-rebuild"), b"1".to_vec());
                }
                _ => {}
            }
            for private in ["pins", "deleted", "cat-recent-desc", "cat-hashes"] {
                io.reads.remove(private);
            }
            let data = load_home_data(&mut io, true);
            assert!(data.degraded, "{mode}");
            assert!(data.shelves.added.is_empty());
            assert!(data.shelves.pinned.is_empty());
            // Without a trusted cache the deleted tombstone is not read; a
            // book whose file still exists can show in the recents fallback.
            assert_eq!(data.shelves.recent.len(), 2);
            assert!(data.shelves.recent.iter().all(|row| row.series.is_empty()));
            let current = data.current.unwrap();
            assert_eq!(current.series, "");
            assert!(!io.reads.contains_key("pins"));
            assert!(!io.reads.contains_key("cat-recent-desc"));
        }
        let mut io = MemCache::new();
        fixture(&mut io);
        let data = load_home_data(&mut io, false);
        assert!(data.degraded);
        assert!(data.shelves.pinned.is_empty());
        assert!(io.reads.is_empty());
    }

    #[test]
    fn missing_hashes_uses_bounded_slot_scan_and_resolves() {
        let mut io = MemCache::new();
        fixture(&mut io);
        io.files.remove("cat-hashes");
        let data = load_home_data(&mut io, true);
        assert!(!data.degraded);
        assert_eq!(data.current.unwrap().series, "Series B");
        assert_eq!(data.shelves.recent[0].series, "Series B");
        assert_eq!(data.shelves.pinned.len(), 2);
        assert_eq!(data.shelves.pinned[0].title, "A Book");
        assert_eq!(data.shelves.pinned[0].series, "Series A");
        assert_eq!(data.shelves.pinned[1].series, "Series B");
        assert!(io.reads.get("cat-rec-0").copied().unwrap_or(0) >= 1);
    }

    #[test]
    fn corrupt_hashes_and_short_hashes_fall_back() {
        for corruption in ["short", "order", "missing"] {
            let mut io = MemCache::new();
            fixture(&mut io);
            match corruption {
                "short" => {
                    io.files
                        .insert(String::from("cat-hashes"), alloc::vec![0u8; 15]);
                }
                "order" => {
                    let mut bytes = io.files.get("cat-hashes").unwrap().clone();
                    bytes[0] = 0xff;
                    io.files.insert(String::from("cat-hashes"), bytes);
                }
                "missing" => {
                    io.files.remove("cat-hashes");
                }
                _ => {}
            }
            let data = load_home_data(&mut io, true);
            assert_eq!(data.shelves.pinned.len(), 2, "{corruption}");
            // Two matched pinned rows plus the hero series slot read.
            assert!(io.reads.get("cat-rec-0").copied().unwrap_or(0) >= 1);
        }
    }

    #[test]
    fn pins_cap_to_three_candidates_and_stop_shard_scan_early() {
        // 32 slots across 4 shards; only the first three pinned paths are in
        // the catalogue (in shard 0). 29 extra pins exist on disk but are not
        // in the catalogue. With cat-hashes missing, old code looked up all
        // 32 pins and scanned every shard; we must stop after 3 pins/shard 0.
        let mut io = MemCache::new();
        let mut slots = Vec::new();
        for i in 0..32u16 {
            let path = if i < 3 {
                alloc::format!("/books/pin{i}.epub")
            } else {
                alloc::format!("/books/other{i}.epub")
            };
            let title = if i < 3 {
                alloc::format!("Pin Book {i}")
            } else {
                alloc::format!("Other Book {i}")
            };
            slots.push(slot_bytes(&path, &title, "Author", ""));
        }
        io.files
            .insert(String::from("catalog-meta"), meta_bytes(32));
        for (rel, bytes) in shard_map(&slots) {
            io.files.insert(rel, bytes);
        }
        let mut pin_list = String::new();
        for i in 0..3u16 {
            pin_list.push_str(&alloc::format!("/books/pin{i}.epub\n"));
            io.book(&alloc::format!("/books/pin{i}.epub"), true);
        }
        for i in 0..29u16 {
            pin_list.push_str(&alloc::format!("/books/extra{i}.epub\n"));
            io.book(&alloc::format!("/books/extra{i}.epub"), true);
        }
        io.files.insert(String::from("pins"), pin_list.into_bytes());
        io.files.insert(String::from("deleted"), Vec::new());
        io.files.insert(String::from("cat-recent-desc"), Vec::new());
        // No recents -> no current book; no cat-hashes -> shard fallback.
        let data = load_home_data(&mut io, true);
        assert!(!data.degraded);
        assert!(data.current.is_none());
        assert_eq!(data.shelves.pinned.len(), 3);
        assert_eq!(data.shelves.pinned[0].title, "Pin Book 0");
        assert_eq!(data.shelves.pinned[2].title, "Pin Book 2");
        // Only the first three existing pins were probed/looked up.
        assert_eq!(io.probes, 3);
        // All needed paths resolved in shard 0; later shards were never read.
        assert!(io.reads.get("cat-rec-0").copied().unwrap_or(0) >= 1);
        assert!(!io.reads.contains_key("cat-rec-1"));
        assert!(!io.reads.contains_key("cat-rec-2"));
        assert!(!io.reads.contains_key("cat-rec-3"));
    }

    #[test]
    fn corrupt_order_ordinals_skip_and_continue() {
        let mut io = MemCache::new();
        fixture(&mut io);
        // 0xFFFF invalid, then valid 0, 1 and 3 within the 2*book_count bound.
        io.files.insert(
            String::from("cat-recent-desc"),
            alloc::vec![0xff, 0xff, 0, 0, 1, 0, 3, 0],
        );
        let data = load_home_data(&mut io, true);
        let added: Vec<&str> = data
            .shelves
            .added
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(added, ["A Book", "B Book", "D Book"]);
        // Duplicate early ordinals are skipped without using a slot attempt.
        io.files.insert(
            String::from("cat-recent-desc"),
            alloc::vec![0, 0, 0, 0, 1, 0, 3, 0],
        );
        let data = load_home_data(&mut io, true);
        let added: Vec<&str> = data
            .shelves
            .added
            .iter()
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(added, ["A Book", "B Book", "D Book"]);
    }

    #[test]
    fn current_book_requires_opened_recents_and_progress_fallback() {
        let mut io = MemCache::new();
        fixture(&mut io);
        // No opened rows (an added-only card has an empty dsn_recents).
        io.recents.clear();
        let data = load_home_data(&mut io, true);
        assert!(data.current.is_none());
        assert!(data.shelves.recent.is_empty());
        // Recent percent fallback when dsn_book_progress is invalid.
        io.recents = b"/books/a.epub\tA Added\tWriter\t42\n".to_vec();
        io.book("/books/a.epub", true);
        io.progress.insert(String::from("/books/a.epub"), -1);
        let data = load_home_data(&mut io, true);
        assert_eq!(data.current.unwrap().percent, 42);
        assert_eq!(data.shelves.recent[0].badge, "42%");
    }

    #[test]
    fn progress_probed_once_per_unique_recent_path() {
        let mut io = MemCache::new();
        fixture(&mut io);
        let data = load_home_data(&mut io, true);
        assert_eq!(data.current.unwrap().title, "B Recent");
        // Recents percent comes from dsn_recents (no Home book_progress call
        // for current/recent b); only pinned a, absent from recents, calls
        // book_progress. c is deleted and missing is absent.
        assert_eq!(io.progress_calls, 1);
    }

    #[test]
    fn recent_progress_reuses_dsn_recents_without_book_progress_calls() {
        let mut io = MemCache::new();
        fixture(&mut io);
        // Only recent rows: no pins/added lookups need progress_for at all.
        io.files.insert(String::from("pins"), Vec::new());
        io.files.insert(String::from("deleted"), Vec::new());
        io.files.insert(String::from("cat-recent-desc"), Vec::new());
        io.recents = b"/books/a.epub\tA Recent\tWriter A\t33\n/books/b.epub\tB Recent\tWriter B\t77\n/books/d.epub\tD Recent\tWriter D\t-1\n".to_vec();
        let data = load_home_data(&mut io, true);
        let current = data.current.unwrap();
        assert_eq!(current.path, "/books/a.epub");
        assert_eq!(current.percent, 33);
        let recent: Vec<(&str, &str)> = data
            .shelves
            .recent
            .iter()
            .map(|row| (row.title.as_str(), row.badge.as_str()))
            .collect();
        assert_eq!(
            recent,
            [
                ("A Recent", "33%"),
                ("B Recent", "77%"),
                ("D Recent", "") // invalid -1 percent clamps to unknown
            ]
        );
        assert_eq!(io.progress_calls, 0);
    }

    #[test]
    fn recents_over_small_buffer_falls_back_to_full_buffer() {
        let mut io = MemCache::new();
        fixture(&mut io);
        let long_title = alloc::string::String::from("A").repeat(300);
        let mut recents = alloc::vec::Vec::new();
        for i in 0..8u16 {
            let path = alloc::format!("/books/b{i}.epub");
            io.book(&path, true);
            recents.extend_from_slice(
                alloc::format!("{path}\t{long_title}{i}\tWriter {i}\t50\n").as_bytes(),
            );
        }
        assert!(recents.len() > SLOT_BYTES);
        io.recents = recents;
        let data = load_home_data(&mut io, true);
        assert_eq!(data.shelves.recent.len(), 3);
        assert_eq!(data.shelves.recent[0].title.len(), 301);
        assert_eq!(data.current.unwrap().title.len(), 301);
    }
}
