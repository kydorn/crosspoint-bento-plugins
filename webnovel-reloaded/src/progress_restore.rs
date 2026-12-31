//! Reading-position preservation across EPUB updates on stock develop
//! firmware (no mkdir/stat/rename ABI calls).
//!
//! CrossPoint names a book cache `.crosspoint/epub_<hash>_<size>_<mtime>`
//! and migrates only a plain legacy `epub_<hash>` dir. Before replacing an
//! EPUB we capture the old `progress.bin` and clippings, remap the spine by
//! chapter identity (cover?, #title, chapter ids), and then:
//!
//! 1. If the old cache is the plain legacy dir, overwrite its `progress.bin`
//!    in place; CrossPoint's `findCachePath` moves it to the new name on open.
//! 2. If a cache dir for the new size already exists, write there directly.
//! 3. Otherwise save a pending record and add `webnovel_restore` to the
//!    book's sidecar `<book>.meta.json`. `device.json` subscribes to the
//!    firmware `reader.open` event with that filter and launch mode; after
//!    the reader creates the new cache dir and emits the event, this app
//!    launches, writes the remapped progress, removes the marker and reopens
//!    the book. Without the event (subscription not loaded yet), the next
//!    manual launch restores the pending position with a clear notice.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::epub::EpubInfo;
use crate::progress::{
    CacheDir, Progress, cache_dir_name, candidate_cache_dirs, clippings_name, hex_decode,
    hex_encode, map_spine, remap_clippings, spine_map, spine_of, std_hash32,
};
use crate::sys;
use crate::urls::{decode as url_decode, encode as url_encode};

pub const RESTORE_KEY: &str = "webnovel_restore";
pub const DEVICE_JSON: &str = "{\"events\":{\"reader.open\":{\"app\":\"app.bin\",\"mode\":\"launch\",\"require_meta\":\"webnovel_restore\"}}}\n";

#[derive(Clone, Debug, Default)]
pub struct CapturedProgress {
    pub old_cache: Option<String>,
    pub progress: Option<Vec<u8>>,
    pub clippings: Option<Vec<u8>>,
    pub clippings_deleted: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreOutcome {
    Nothing,
    ExistingDir,
    PlainLegacy,
    Pending,
}

#[derive(Clone, Debug)]
pub struct PendingRestore {
    pub book_path: String,
    pub folder: String,
    pub filename: String,
    pub hash: String,
    pub new_size: u32,
    pub old_cache: String,
    pub progress: Vec<u8>,
    pub has_clips: bool,
    pub has_clips_deleted: bool,
    pub sidecar_had_orig: bool,
}

impl PendingRestore {
    fn state_path(&self) -> String {
        sys::app_path(&format!("pending_{}.state", self.hash))
    }
    fn clips_path(&self) -> String {
        sys::app_path(&format!("pending_{}.clips", self.hash))
    }
    fn clips_deleted_path(&self) -> String {
        sys::app_path(&format!("pending_{}.clips.deleted", self.hash))
    }
    fn sidecar_backup_path(&self) -> String {
        sys::app_path(&format!("pending_{}.sidecar", self.hash))
    }
}

fn clippings_dir() -> &'static str {
    "/.crosspoint/clippings"
}

fn clippings_path_for(book_path: &str) -> String {
    format!("{}/{}", clippings_dir(), clippings_name(book_path))
}

fn sidecar_path(book_path: &str) -> String {
    format!("{book_path}.meta.json")
}

/// Read the old cache's progress and clippings before replacing an EPUB.
pub fn capture_old(book_path: &str, old_size: Option<u32>) -> CapturedProgress {
    let mut captured = CapturedProgress::default();
    let names = sys::list_dir("/.crosspoint").unwrap_or_default();
    let mut dirs: Vec<CacheDir> = candidate_cache_dirs(&names, book_path, old_size);
    if dirs.is_empty() {
        let prefix = format!("epub_{}", std_hash32(book_path.as_bytes()));
        if let Some(plain) = CacheDir::parse(&prefix) {
            dirs.push(plain);
        }
    }
    for dir in dirs {
        let path = format!("/.crosspoint/{}/progress.bin", dir.name);
        if let Ok(bytes) = sys::read_file_capped(&path, 16) {
            if Progress::parse(&bytes).is_some() {
                captured.progress = Some(bytes);
                captured.old_cache = Some(dir.name);
                break;
            }
        }
    }
    let clip_base = clippings_path_for(book_path);
    if let Ok(bytes) = sys::read_file_capped(&clip_base, 65536) {
        captured.clippings = Some(bytes);
    } else if let Ok(bytes) = sys::read_file_capped(&format!("{clip_base}.bak"), 65536) {
        captured.clippings = Some(bytes);
    }
    if let Ok(bytes) = sys::read_file_capped(&format!("{clip_base}.deleted"), 16384) {
        captured.clippings_deleted = Some(bytes);
    }
    captured
}

/// Remap captured progress and clippings from the old spine to the new one.
/// `old_ids`/`new_ids` are chapter ids; the cover slot is present in the spine
/// when the EPUB has a cover (the plugin's `spineOf`).
pub fn remap_captured(
    captured: &CapturedProgress,
    old_ids: Option<&[String]>,
    old_has_cover: bool,
    new_ids: &[String],
    new_has_cover: bool,
) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let new_refs: Vec<&str> = new_ids.iter().map(String::as_str).collect();
    let new_spine = spine_of(new_has_cover, &new_refs);
    let map: Vec<u16> = if let Some(old_ids) = old_ids {
        let old_refs: Vec<&str> = old_ids.iter().map(String::as_str).collect();
        let old_spine = spine_of(old_has_cover, &old_refs);
        spine_map(&old_spine, &new_spine)
    } else {
        (0..=new_spine.len().max(1))
            .map(|i| i.min(new_spine.len().saturating_sub(1)) as u16)
            .collect()
    };
    let progress = captured.progress.as_ref().and_then(|bytes| {
        let parsed = Progress::parse(bytes)?;
        parsed.remapped(bytes, &|index| map_spine(index, &map))
    });
    let clippings = captured
        .clippings
        .as_ref()
        .map(|bytes| remap_clippings(bytes, &map).unwrap_or_else(|_| bytes.clone()));
    (progress, clippings)
}

pub fn ids_from_info(info: &EpubInfo) -> Vec<String> {
    info.chapters.iter().map(|c| c.id.clone()).collect()
}

fn write_clips(book_path: &str, bytes: Option<&[u8]>, deleted: Option<&[u8]>) -> bool {
    let Some(bytes) = bytes else {
        return true;
    };
    let target = clippings_path_for(book_path);
    if sys::write_file(&target, bytes) != 0 {
        return false;
    }
    if let Some(deleted) = deleted {
        let _ = sys::write_file(&format!("{target}.deleted"), deleted);
    }
    true
}

fn clean_cache_metadata(cache_dir: &str) {
    let Ok(entries) = sys::list_dir(cache_dir) else {
        return;
    };
    for entry in entries {
        if let Some(name) = entry.strip_suffix('/') {
            if name == "sections" {
                let path = format!("{cache_dir}/{name}");
                if let Ok(inner) = sys::list_dir(&path) {
                    for file in inner {
                        if !file.ends_with('/') {
                            sys::delete_file(&format!("{path}/{file}"));
                        }
                    }
                }
            }
        } else if entry != "progress.bin" {
            sys::delete_file(&format!("{cache_dir}/{entry}"));
        }
    }
}

/// After an EPUB has been written/replaced, seed or queue its reading
/// position. `book_path` must be the card's actual spelling (what CrossPoint
/// hashes), and `new_size` the written EPUB's byte length.
#[allow(clippy::too_many_arguments)]
pub fn seed_after_replace(
    book_path: &str,
    folder: &str,
    filename: &str,
    new_size: u32,
    old_cache: Option<String>,
    progress: Option<Vec<u8>>,
    clippings: Option<Vec<u8>>,
    clippings_deleted: Option<Vec<u8>>,
) -> RestoreOutcome {
    if progress.is_none() && clippings.is_none() {
        return RestoreOutcome::Nothing;
    }
    let hash = format!("{:08x}", std_hash32(book_path.as_bytes()));
    if progress.is_none() {
        write_clips(
            book_path,
            clippings.as_deref(),
            clippings_deleted.as_deref(),
        );
        return RestoreOutcome::Nothing;
    }
    let progress_bytes = progress.unwrap_or_default();
    let names = sys::list_dir("/.crosspoint").unwrap_or_default();
    let candidates = candidate_cache_dirs(&names, book_path, Some(new_size));
    let old_name = old_cache.as_deref().unwrap_or("");
    if let Some(dir) = candidates
        .iter()
        .find(|dir| dir.plain && dir.name == old_name)
    {
        let path = format!("/.crosspoint/{}/progress.bin", dir.name);
        if sys::write_file(&path, &progress_bytes) == 0 {
            write_clips(
                book_path,
                clippings.as_deref(),
                clippings_deleted.as_deref(),
            );
            return RestoreOutcome::PlainLegacy;
        }
    }
    if let Some(dir) = candidates
        .iter()
        .find(|dir| !dir.plain && dir.size == Some(new_size))
    {
        let cache_path = format!("/.crosspoint/{}", dir.name);
        clean_cache_metadata(&cache_path);
        let path = format!("{cache_path}/progress.bin");
        if sys::write_file(&path, &progress_bytes) == 0 {
            write_clips(
                book_path,
                clippings.as_deref(),
                clippings_deleted.as_deref(),
            );
            return RestoreOutcome::ExistingDir;
        }
    }
    save_pending(
        book_path,
        folder,
        filename,
        &hash,
        new_size,
        old_cache,
        &progress_bytes,
        clippings.as_deref(),
        clippings_deleted.as_deref(),
    )
}

#[allow(clippy::too_many_arguments)]
fn save_pending(
    book_path: &str,
    folder: &str,
    filename: &str,
    hash: &str,
    new_size: u32,
    old_cache: Option<String>,
    progress: &[u8],
    clippings: Option<&[u8]>,
    clippings_deleted: Option<&[u8]>,
) -> RestoreOutcome {
    let mut record = PendingRestore {
        book_path: book_path.to_string(),
        folder: folder.to_string(),
        filename: filename.to_string(),
        hash: hash.to_string(),
        new_size,
        old_cache: old_cache.unwrap_or_default(),
        progress: progress.to_vec(),
        has_clips: clippings.is_some(),
        has_clips_deleted: clippings_deleted.is_some(),
        sidecar_had_orig: false,
    };
    if let Some(bytes) = clippings {
        if sys::write_file(&record.clips_path(), bytes) != 0 {
            return RestoreOutcome::Pending;
        }
    }
    if let Some(bytes) = clippings_deleted {
        if sys::write_file(&record.clips_deleted_path(), bytes) != 0 {
            return RestoreOutcome::Pending;
        }
    }
    let sidecar = sidecar_path(book_path);
    let original = sys::read_file_capped(&sidecar, 4096).ok();
    if let Some(orig) = &original {
        if sys::write_file(&record.sidecar_backup_path(), orig) == 0 {
            record.sidecar_had_orig = true;
        }
    }
    let trimmed = original
        .as_ref()
        .map(|b| String::from_utf8_lossy(b).trim().to_string())
        .unwrap_or_default();
    let marker = if trimmed.starts_with('{') && trimmed.ends_with('}') {
        let inner = trimmed[1..trimmed.len() - 1]
            .trim()
            .trim_end_matches(',')
            .trim();
        if inner.is_empty() {
            format!("{{\"{RESTORE_KEY}\":\"1\"}}\n")
        } else {
            format!("{{{inner},\"{RESTORE_KEY}\":\"1\"}}\n")
        }
    } else {
        format!("{{\"{RESTORE_KEY}\":\"1\"}}\n")
    };
    let _ = sys::write_file(&sidecar, marker.as_bytes());
    let state = encode_record(&record);
    if sys::write_file(&record.state_path(), state.as_bytes()) != 0 {
        return RestoreOutcome::Pending;
    }
    RestoreOutcome::Pending
}

fn encode_record(record: &PendingRestore) -> String {
    let f = |value: &str| url_encode(value);
    format!(
        "WNOVELRESTORE1\npath\t{}\nfolder\t{}\nfilename\t{}\nhash\t{}\nnew_size\t{}\nold_cache\t{}\nprogress\t{}\nclips\t{}\nclips_deleted\t{}\nsidecar_had_orig\t{}\n",
        f(&record.book_path),
        f(&record.folder),
        f(&record.filename),
        record.hash,
        record.new_size,
        f(&record.old_cache),
        hex_encode(&record.progress),
        u8::from(record.has_clips),
        u8::from(record.has_clips_deleted),
        u8::from(record.sidecar_had_orig),
    )
}

fn decode_record(text: &str) -> Option<PendingRestore> {
    let mut lines = text.lines();
    if lines.next()? != "WNOVELRESTORE1" {
        return None;
    }
    let mut book_path = String::new();
    let mut folder = String::new();
    let mut filename = String::new();
    let mut hash = String::new();
    let mut new_size = 0u32;
    let mut old_cache = String::new();
    let mut progress = Vec::new();
    let mut has_clips = false;
    let mut has_clips_deleted = false;
    let mut sidecar_had_orig = false;
    for line in lines {
        let (key, value) = line.split_once('\t')?;
        let dec = || url_decode(value);
        match key {
            "path" => book_path = dec(),
            "folder" => folder = dec(),
            "filename" => filename = dec(),
            "hash" => hash = value.to_string(),
            "new_size" => new_size = value.parse().ok()?,
            "old_cache" => old_cache = dec(),
            "progress" => progress = hex_decode(value)?,
            "clips" => has_clips = value == "1",
            "clips_deleted" => has_clips_deleted = value == "1",
            "sidecar_had_orig" => sidecar_had_orig = value == "1",
            _ => {}
        }
    }
    if book_path.is_empty() || hash.is_empty() || filename.is_empty() {
        return None;
    }
    Some(PendingRestore {
        book_path,
        folder,
        filename,
        hash,
        new_size,
        old_cache,
        progress,
        has_clips,
        has_clips_deleted,
        sidecar_had_orig,
    })
}

pub fn load_pending() -> Vec<PendingRestore> {
    let dir = sys::app_dir();
    let mut out = Vec::new();
    for entry in sys::list_names(&dir) {
        if entry.starts_with("pending_") && entry.ends_with(".state") {
            if let Ok(bytes) = sys::read_file_capped(&format!("{dir}/{entry}"), 8192) {
                let text = String::from_utf8_lossy(&bytes);
                if let Some(record) = decode_record(&text) {
                    out.push(record);
                }
            }
        }
    }
    out
}

fn pending_for_hash(hash: &str) -> Option<PendingRestore> {
    load_pending().into_iter().find(|r| r.hash == hash)
}

fn cleanup_pending_files(hash: &str) {
    let prefix = sys::app_path(&format!("pending_{hash}"));
    for suffix in [".state", ".clips", ".clips.deleted", ".sidecar"] {
        sys::delete_file(&format!("{prefix}{suffix}"));
    }
}

fn restore_sidecar(record: &PendingRestore) {
    let sidecar = sidecar_path(&record.book_path);
    if record.sidecar_had_orig {
        if let Ok(bytes) = sys::read_file_capped(&record.sidecar_backup_path(), 4096) {
            let _ = sys::write_file(&sidecar, &bytes);
        }
    } else {
        sys::delete_file(&sidecar);
    }
}

fn discard_pending_record(record: &PendingRestore) {
    restore_sidecar(record);
    cleanup_pending_files(&record.hash);
}

pub fn discard_pending(book_path: &str) {
    let hash = std_hash32(book_path.as_bytes());
    if let Some(record) = pending_for_hash(&format!("{hash:08x}")) {
        discard_pending_record(&record);
    }
}

pub fn has_pending(book_path: &str) -> bool {
    let hash = format!("{:08x}", std_hash32(book_path.as_bytes()));
    pending_for_hash(&hash).is_some()
}

pub fn pending_count() -> usize {
    load_pending().len()
}

fn find_new_cache_dir(record: &PendingRestore) -> Option<String> {
    let names = sys::list_dir("/.crosspoint").ok()?;
    let candidates = candidate_cache_dirs(&names, &record.book_path, Some(record.new_size));
    for dir in candidates {
        if dir.name == record.old_cache || dir.plain {
            continue;
        }
        if dir.size == Some(record.new_size) || record.new_size == 0 {
            return Some(dir.name);
        }
    }
    None
}

fn write_pending_clips(record: &PendingRestore) {
    let side = &record.hash;
    let base = clippings_path_for(&record.book_path);
    if record.has_clips {
        if let Ok(bytes) =
            sys::read_file_capped(&sys::app_path(&format!("pending_{side}.clips")), 65536)
        {
            let _ = sys::write_file(&base, &bytes);
        }
    }
    if record.has_clips_deleted {
        if let Ok(bytes) = sys::read_file_capped(
            &sys::app_path(&format!("pending_{side}.clips.deleted")),
            16384,
        ) {
            let _ = sys::write_file(&format!("{base}.deleted"), &bytes);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Attempt {
    Restored,
    Waiting,
    Failed,
}

fn try_restore(record: &PendingRestore) -> Attempt {
    let Some(dir) = find_new_cache_dir(record) else {
        return Attempt::Waiting;
    };
    let cache_path = format!("/.crosspoint/{dir}");
    if !record.progress.is_empty() {
        let target = format!("{cache_path}/progress.bin");
        if sys::write_file(&target, &record.progress) != 0 {
            return Attempt::Failed;
        }
    }
    write_pending_clips(record);
    restore_sidecar(record);
    cleanup_pending_files(&record.hash);
    Attempt::Restored
}

pub struct StartupOutcome {
    pub reopen: Option<String>,
    pub notice: String,
}

fn event_book_paths(events: &str) -> Vec<String> {
    let mut paths = Vec::new();
    let mut rest = events;
    while let Some(pos) = rest.find("\"book\":\"") {
        let start = pos + "\"book\":\"".len();
        let tail = &rest[start..];
        if let Some(end) = tail.find('"') {
            let path = tail[..end].replace("\\/", "/");
            if !paths.iter().any(|p| *p == path) {
                paths.push(path);
            }
            rest = &tail[end + 1..];
        } else {
            break;
        }
    }
    paths
}

/// Run at app start: restore any pending records whose new cache dir exists,
/// consume the firmware event queue, and decide whether to reopen a book.
pub fn startup_restore() -> StartupOutcome {
    let events = sys::read_app_events();
    let event_paths = events.as_deref().map(event_book_paths).unwrap_or_default();
    let launched_by_event = !event_paths.is_empty();
    let records = load_pending();
    let mut restored: Vec<String> = Vec::new();
    let mut waiting: Vec<String> = Vec::new();
    for record in &records {
        match try_restore(record) {
            Attempt::Restored => restored.push(record.book_path.clone()),
            Attempt::Waiting | Attempt::Failed => waiting.push(record.filename.clone()),
        }
    }
    if launched_by_event {
        if !restored.is_empty() {
            let reopen = event_paths
                .iter()
                .find(|p| restored.iter().any(|r| r.eq_ignore_ascii_case(p)))
                .cloned()
                .unwrap_or_else(|| restored[0].clone());
            return StartupOutcome {
                reopen: Some(reopen),
                notice: String::new(),
            };
        }
        let notice = if let Some(name) = waiting.first() {
            format!("Position pending for {name}: open it once, then reopen Webnovels Reloaded.")
        } else {
            String::new()
        };
        return StartupOutcome {
            reopen: None,
            notice,
        };
    }
    let notice = if !restored.is_empty() {
        "Reading position restored — open the book to continue.".to_string()
    } else if let Some(name) = waiting.first() {
        if waiting.len() == 1 {
            format!(
                "Position pending for {name}: open it once in the reader, then reopen Webnovels Reloaded."
            )
        } else {
            format!(
                "Position pending for {} books: open each once, then reopen Webnovels Reloaded.",
                waiting.len()
            )
        }
    } else {
        String::new()
    };
    StartupOutcome {
        reopen: None,
        notice,
    }
}

pub fn restore_ready() -> (usize, usize) {
    let records = load_pending();
    let (mut restored, mut waiting) = (0usize, 0usize);
    for record in &records {
        match try_restore(record) {
            Attempt::Restored => restored += 1,
            Attempt::Waiting | Attempt::Failed => waiting += 1,
        }
    }
    (restored, waiting)
}

pub fn restore_book_if_ready(book_path: &str) -> bool {
    let hash = format!("{:08x}", std_hash32(book_path.as_bytes()));
    if let Some(record) = pending_for_hash(&hash) {
        if try_restore(&record) == Attempt::Restored {
            return true;
        }
    }
    false
}

#[allow(dead_code)]
pub fn cache_name_for(path: &str, size: u32, mtime: u32) -> String {
    cache_dir_name(path, size, mtime)
}
