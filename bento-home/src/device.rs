//! The device edge: every host call lives here. Everything else is pure and
//! unit-tested on the host. Reads are ranged and bounded; writes touch only
//! the plugin's own app folder (`settings.a`/`settings.b`, icon cache files,
//! and the versioned `stats.cache` incremental reading-log tally).

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::library::{RECENTS_BUFFER, SLOT_BYTES, fnv1a};
use dessen_data::reading::{
    LogLoad, LogParse, ReadingSummary, STATS_CACHE_BYTES, STATS_FINGERPRINT_BYTES, StatsCache,
    Tally, decode_stats_cache_into, encode_stats_cache, read_log_extend_into, read_log_parse_into,
};
use xpui_dessen::Device;
use xpui_dessen::system::{
    DSN_PWR_CHARGING, DSN_PWR_FULL, dsn_battery, dsn_book_cover, dsn_book_progress, dsn_clock,
    dsn_device, dsn_fs_app_dir, dsn_fs_list, dsn_fs_read_at, dsn_fs_write, dsn_image_convert,
    dsn_open_app, dsn_open_book, dsn_open_home, dsn_recents, dsn_text_input,
};

use crate::adapter::{self, CacheIo, HomeData};
use crate::discovery::{self, DeviceFacts, Discovery, DiscoveryFs};
use crate::icon::{self, IconImage};
use crate::layout;
use crate::settings::{
    self, LABEL_READ_BUFFER_BYTES, LabelRecord, READ_BUFFER_BYTES, Record, Slot,
};
use crate::text::Clock;

pub const LOG_PATH: &[u8] = b"/.crosspoint/reading_sessions.jsonl";
pub const ICON_BMP_CAP: usize = 2048;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    pub data: Vec<u8>,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatsLoad {
    Empty,
    Unavailable,
    Ready(ReadingSummary),
}

fn alloc_bytes(len: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    if out.try_reserve_exact(len).is_err() {
        return None;
    }
    out.resize(len, 0);
    Some(out)
}

fn app_path(suffix: &[u8], out: &mut [u8; 256]) -> Option<usize> {
    let n = dsn_fs_app_dir(&mut out[..255]);
    if n <= 0 {
        return None;
    }
    let n = (n as usize).min(out.len());
    let end = n.checked_add(suffix.len())?;
    if end > 255 {
        return None;
    }
    out[n..end].copy_from_slice(suffix);
    Some(end)
}

fn read_app_file(suffix: &[u8], out: &mut [u8]) -> i32 {
    let mut path = [0u8; 256];
    let Some(len) = app_path(suffix, &mut path) else {
        return -2;
    };
    dsn_fs_read_at(&path[..len], 0, out)
}

fn write_app_file(suffix: &[u8], data: &[u8]) -> bool {
    let mut path = [0u8; 256];
    let Some(len) = app_path(suffix, &mut path) else {
        return false;
    };
    dsn_fs_write(&path[..len], data) == 0
}

fn join_path(a: &str, b: &str) -> Option<String> {
    let len = a.len() + 1 + b.len();
    if len > 255 {
        return None;
    }
    let mut out = String::new();
    out.try_reserve_exact(len).ok()?;
    out.push_str(a);
    out.push('/');
    out.push_str(b);
    Some(out)
}

pub fn app_dir() -> Option<String> {
    let mut buf = [0u8; 256];
    let n = dsn_fs_app_dir(&mut buf[..255]);
    if n <= 0 {
        return None;
    }
    let len = (n as usize).min(buf.len());
    let mut out = String::new();
    out.try_reserve_exact(len).ok()?;
    out.push_str(core::str::from_utf8(&buf[..len]).ok()?);
    Some(out)
}

/// Reads `settings.a` and `settings.b`, returning the selected valid record
/// and the slot it came from (for A/B alternation).
pub fn load_settings() -> (Option<Record>, Option<Slot>) {
    let mut a = [0u8; READ_BUFFER_BYTES];
    let got_a = read_app_file(b"/settings.a", &mut a);
    let record_a = if got_a > 0 {
        settings::decode(&a[..(got_a as usize).min(a.len())])
    } else {
        None
    };
    let mut b = [0u8; READ_BUFFER_BYTES];
    let got_b = read_app_file(b"/settings.b", &mut b);
    let record_b = if got_b > 0 {
        settings::decode(&b[..(got_b as usize).min(b.len())])
    } else {
        None
    };
    match settings::select(record_a, record_b) {
        Some((slot, record)) => (Some(record), Some(slot)),
        None => (None, None),
    }
}

/// Reads `labels.a` and `labels.b` (custom shortcut-label sidecar), returning
/// the higher-sequence valid record and its slot. A single fallible heap
/// buffer is reused for both reads so the startup stack stays small.
pub fn load_labels() -> (Option<LabelRecord>, Option<Slot>) {
    let Some(mut buf) = alloc_bytes(LABEL_READ_BUFFER_BYTES) else {
        return (None, None);
    };
    let got_a = read_app_file(b"/labels.a", &mut buf);
    let record_a = if got_a > 0 {
        settings::decode_labels(&buf[..(got_a as usize).min(buf.len())])
    } else {
        None
    };
    let got_b = read_app_file(b"/labels.b", &mut buf);
    let record_b = if got_b > 0 {
        settings::decode_labels(&buf[..(got_b as usize).min(buf.len())])
    } else {
        None
    };
    match settings::select_labels(record_a, record_b) {
        Some((slot, record)) => (Some(record), Some(slot)),
        None => (None, None),
    }
}

pub fn save_labels_slot(slot: Slot, data: &[u8]) -> bool {
    let name = slot.label_file_name().as_bytes();
    let mut suffix = [0u8; 16];
    if name.len() + 1 > suffix.len() {
        return false;
    }
    suffix[0] = b'/';
    suffix[1..1 + name.len()].copy_from_slice(name);
    write_app_file(&suffix[..1 + name.len()], data)
}

/// Runs the firmware's blocking on-screen keyboard with `prompt` and returns
/// the byte count written to `out` (or negative cancel/error).
pub fn ask_label_text(prompt: &[u8], out: &mut [u8]) -> i32 {
    #[cfg(feature = "inspect")]
    {
        let mut byte = [0u8; 1];
        if read_app_file(b"/.cancel-input", &mut byte) >= 0 {
            return -1;
        }
        if read_app_file(b"/.invalid-input", &mut byte) >= 0 {
            return -2;
        }
    }
    dsn_text_input(prompt, out)
}

pub fn save_settings_slot(slot: Slot, data: &[u8]) -> bool {
    let name = slot.file_name().as_bytes();
    let mut suffix = [0u8; 16];
    if name.len() + 1 > suffix.len() {
        return false;
    }
    suffix[0] = b'/';
    suffix[1..1 + name.len()].copy_from_slice(name);
    write_app_file(&suffix[..1 + name.len()], data)
}

pub fn device_facts() -> DeviceFacts {
    let device = Device::read();
    DeviceFacts {
        has_touch: device.has_touch,
        has_buttons: device.has_buttons,
        has_psram: device.has_psram,
    }
}

pub fn load_clock() -> Option<Clock> {
    let mut bytes = [0u8; 8];
    let ok = dsn_clock(&mut bytes) >= 0;
    Clock::from_bytes(&bytes, ok)
}

pub fn load_status(clock: Option<Clock>) -> crate::text::Status {
    let raw = dsn_battery();
    let battery = (raw >= 0).then(|| (raw & 0xff).min(100) as u8);
    let power = if raw >= 0 { (raw >> 8) & 0xff } else { 0 };
    // Native header draws the charging bolt while external power is connected
    // (including a full battery; CrossPoint's FULL power state).
    let charging = power == DSN_PWR_CHARGING || power == DSN_PWR_FULL;
    crate::text::Status {
        time: clock.map(|c| (c.hour, c.minute)),
        battery,
        charging,
    }
}

/// Top bezel inset of the app's safe area (panel pixels), so the shared
/// status bar lands on the native `HEADER_STATUS_TOP` row on a real device.
/// The desktop test double reports 0.
pub fn inset_top() -> i32 {
    let mut info = [0u8; 24];
    let filled = dsn_device(&mut info) as usize;
    if filled >= 10 {
        i32::from(u16::from_le_bytes([info[8], info[9]]))
    } else {
        0
    }
}

/// Inspect-build-only startup hold: `<app>/.stage-hold` stops the startup
/// stages after LoadCore so a walk can verify the partial/loading Home frame
/// and its control reports. Shipped builds compile this out.
#[cfg(feature = "inspect")]
pub fn stage_hold_requested() -> bool {
    let mut byte = [0u8; 1];
    read_app_file(b"/.stage-hold", &mut byte) >= 0
}

/// Inspect-build-only startup hold before LoadCore: `<app>/.boot-hold` keeps
/// the neutral skeleton frame for the skeleton golden/walk. Shipped builds
/// compile this out.
#[cfg(feature = "inspect")]
pub fn boot_hold_requested() -> bool {
    let mut byte = [0u8; 1];
    read_app_file(b"/.boot-hold", &mut byte) >= 0
}

/// The plugin discovery storage over real system calls.
pub struct SystemDiscovery;

impl DiscoveryFs for SystemDiscovery {
    fn list_dir(&mut self, dir: &str, out: &mut [u8]) -> i32 {
        dsn_fs_list(dir.as_bytes(), out)
    }
    fn read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32 {
        dsn_fs_read_at(path.as_bytes(), offset, out)
    }
    fn app_dir(&mut self) -> Option<String> {
        app_dir()
    }
}

pub fn discover_plugins() -> Discovery {
    let facts = device_facts();
    let mut fs = SystemDiscovery;
    discovery::discover(&mut fs, facts)
}

/// The Library cache storage for one discovered Library folder.
pub struct SystemCache<'a> {
    pub library_dir: &'a str,
}

impl CacheIo for SystemCache<'_> {
    fn read_at(&mut self, rel: &str, offset: u32, out: &mut [u8]) -> i32 {
        let Some(path) = join_path(self.library_dir, rel) else {
            return -2;
        };
        dsn_fs_read_at(path.as_bytes(), offset, out)
    }
    fn probe_file(&mut self, path: &str) -> bool {
        let mut byte = [0u8; 1];
        dsn_fs_read_at(path.as_bytes(), 0, &mut byte) >= 0
    }
    fn book_progress(&mut self, path: &str) -> i32 {
        dsn_book_progress(path.as_bytes())
    }
    fn load_recents(&mut self, out: &mut [u8]) -> i32 {
        dsn_recents(out)
    }
}

pub fn load_dashboard(library_dir: Option<&str>) -> HomeData {
    match library_dir {
        Some(dir) => {
            let mut io = SystemCache { library_dir: dir };
            adapter::load_home_data(&mut io, true)
        }
        None => {
            let mut io = SystemCache { library_dir: "" };
            adapter::load_home_data(&mut io, false)
        }
    }
}

const STATS_CACHE_PATH: &[u8] = b"/stats.cache";

fn stats_from_load(load: LogLoad) -> StatsLoad {
    match load {
        LogLoad::Empty => StatsLoad::Empty,
        LogLoad::Unavailable => StatsLoad::Unavailable,
        LogLoad::Ready(summary) => StatsLoad::Ready(summary),
    }
}

fn log_fingerprint(offset: u32, out: &mut [u8; STATS_FINGERPRINT_BYTES]) -> Option<u64> {
    let got = dsn_fs_read_at(LOG_PATH, offset, out);
    if got != STATS_FINGERPRINT_BYTES as i32 {
        return None;
    }
    Some(fnv1a(out))
}

fn write_stats_cache(cache: &StatsCache, tally: &Tally) {
    let Some(mut out) = alloc_bytes(STATS_CACHE_BYTES) else {
        return;
    };
    if encode_stats_cache(cache, tally, &mut out) {
        let _ = write_app_file(STATS_CACHE_PATH, &out);
    }
}

/// Tries the own-app-folder incremental tally cache: a valid record is
/// revalidated against the log's prefix, tail and cached offset (no mtime),
/// then only bytes appended after that offset are parsed. Any missing,
/// corrupt, truncated, mismatched, clock/today-changed or read-error case
/// returns `None` so the caller does a full stream parse.
fn cached_stats(today: Option<i32>, tally: &mut Tally) -> Option<StatsLoad> {
    let mut buf = alloc_bytes(STATS_CACHE_BYTES + 1)?;
    if read_app_file(STATS_CACHE_PATH, &mut buf) != STATS_CACHE_BYTES as i32 {
        return None;
    }
    let cache = decode_stats_cache_into(&buf[..STATS_CACHE_BYTES], today, tally)?;
    if cache.consumed < STATS_FINGERPRINT_BYTES as u32 {
        return None;
    }
    let mut head = [0u8; STATS_FINGERPRINT_BYTES];
    if log_fingerprint(0, &mut head) != Some(cache.prefix_hash) {
        return None;
    }
    let mut tail = [0u8; STATS_FINGERPRINT_BYTES];
    let tail_off = cache.consumed - STATS_FINGERPRINT_BYTES as u32;
    if log_fingerprint(tail_off, &mut tail) != Some(cache.tail_hash) {
        return None;
    }
    let parsed = read_log_extend_into(
        &mut |offset, out| dsn_fs_read_at(LOG_PATH, offset, out),
        cache.consumed,
        tally,
    )?;
    if parsed.consumed != cache.consumed && parsed.consumed >= STATS_FINGERPRINT_BYTES as u32 {
        let mut new_tail = [0u8; STATS_FINGERPRINT_BYTES];
        let new_tail_off = parsed.consumed - STATS_FINGERPRINT_BYTES as u32;
        if let Some(tail_hash) = log_fingerprint(new_tail_off, &mut new_tail) {
            let updated = StatsCache {
                today,
                consumed: parsed.consumed,
                prefix_hash: cache.prefix_hash,
                tail_hash,
            };
            write_stats_cache(&updated, tally);
        }
    }
    Some(stats_from_load(parsed.load))
}

/// Streams the reading log in 2 KiB chunks, classifying first-read and
/// mid-stream errors per the spec; a valid incremental cache avoids reparsing
/// unchanged or already-counted log bytes.
pub fn load_stats(today: Option<i32>) -> StatsLoad {
    let mut tally = Tally::new(today);
    if let Some(load) = cached_stats(today, &mut tally) {
        return load;
    }
    let parsed: LogParse = read_log_parse_into(
        &mut |offset, out| dsn_fs_read_at(LOG_PATH, offset, out),
        today,
        &mut tally,
    );
    let consumed = parsed.consumed;
    if consumed >= STATS_FINGERPRINT_BYTES as u32 {
        let mut head = [0u8; STATS_FINGERPRINT_BYTES];
        let mut tail = [0u8; STATS_FINGERPRINT_BYTES];
        let tail_off = consumed - STATS_FINGERPRINT_BYTES as u32;
        if let (Some(prefix_hash), Some(tail_hash)) = (
            log_fingerprint(0, &mut head),
            log_fingerprint(tail_off, &mut tail),
        ) {
            let cache = StatsCache {
                today,
                consumed,
                prefix_hash,
                tail_hash,
            };
            write_stats_cache(&cache, &tally);
        }
    }
    stats_from_load(parsed.load)
}

/// Loads the current book's cover at `height` (132 hero, 96 stats/preview)
/// through the firmware pipeline, fallibly allocated and inverted to XPUI's
/// clear-bit-is-ink layout.
pub fn load_cover(path: &str, height: i32) -> Option<Cover> {
    if !(16..=512).contains(&height) {
        return None;
    }
    let cap = layout::cover_buffer_cap(height);
    let mut data = alloc_bytes(cap)?;
    let got = dsn_book_cover(path.as_bytes(), height, &mut data);
    let len = usize::try_from(got).ok()?;
    if len < 4 || len > data.len() {
        return None;
    }
    let width = i32::from(u16::from_le_bytes([data[0], data[1]]));
    let tall = i32::from(u16::from_le_bytes([data[2], data[3]]));
    if width <= 0 || tall <= 0 {
        return None;
    }
    let rows = (width as usize).div_ceil(8).checked_mul(tall as usize)?;
    if 4 + rows > len {
        return None;
    }
    data.copy_within(4..4 + rows, 0);
    data.truncate(rows);
    for byte in &mut data {
        *byte = !*byte;
    }
    Some(Cover {
        data,
        width,
        height: tall,
    })
}

fn app_child_path(name: &str, out: &mut [u8; 256]) -> Option<usize> {
    let mut suffix = [0u8; 128];
    let len = name.len().checked_add(1)?;
    if len > suffix.len() {
        return None;
    }
    suffix[0] = b'/';
    suffix[1..len].copy_from_slice(name.as_bytes());
    app_path(&suffix[..len], out)
}

fn read_app_child(name: &str, out: &mut [u8]) -> i32 {
    let mut suffix = [0u8; 128];
    let Some(len) = name.len().checked_add(1) else {
        return -2;
    };
    if len > suffix.len() {
        return -2;
    }
    suffix[0] = b'/';
    suffix[1..len].copy_from_slice(name.as_bytes());
    read_app_file(&suffix[..len], out)
}

pub fn load_cached_icon(cache_name: &str) -> Option<IconImage> {
    let mut buf = [0u8; ICON_BMP_CAP];
    let got = read_app_child(cache_name, &mut buf);
    if got <= 0 {
        return None;
    }
    icon::decode_bmp(&buf[..(got as usize).min(buf.len())])
}

/// Converts a plugin manifest icon to the app-folder 1-bit BMP cache at 32 px
/// height, then reads it back as an XPUI Image. One blocking call; failures
/// leave the fallback glyph.
pub fn prepare_icon(src: &str, cache_name: &str) -> Option<IconImage> {
    let mut dest = [0u8; 256];
    let len = app_child_path(cache_name, &mut dest)?;
    // dsn_image_convert replaces the cache on success and removes any stale
    // destination on failure; either way the fallback glyph stays on None.
    if dsn_image_convert(src.as_bytes(), &dest[..len], 32) != 0 {
        return None;
    }
    load_cached_icon(cache_name)
}

pub fn open_home(dest: u8) -> i32 {
    dsn_open_home(i32::from(dest))
}

pub fn open_app_dir(dir: &str) -> i32 {
    let Some(path) = join_path(dir, "app.bin") else {
        return -1;
    };
    dsn_open_app(path.as_bytes())
}

pub fn open_book_path(path: &str) -> i32 {
    dsn_open_book(path.as_bytes())
}

/// Inspect-build-only deterministic probe-failure marker: a line in
/// `<app>/.launch-fail` naming an entry id or a book path makes the pre-launch
/// probe fail for that target. Shipped builds compile this to `false`; the
/// fixture exercises the inline notice in screen tests and the real
/// removal-between-load-and-tap is emulator/hardware QA.
fn launch_fail_marker(target: &str) -> bool {
    #[cfg(feature = "inspect")]
    {
        let mut buf = [0u8; 256];
        let got = read_app_file(b"/.launch-fail", &mut buf);
        if got > 0 {
            let text = &buf[..(got as usize).min(buf.len())];
            for line in text.split(|&byte| byte == b'\n' || byte == b'\r') {
                if line == target.as_bytes() {
                    return true;
                }
            }
        }
    }
    let _ = target;
    false
}

/// Pre-launch validation for a book/shelf target: readable file probe.
pub fn probe_book_launch(path: &str) -> bool {
    if launch_fail_marker(path) {
        return false;
    }
    let mut byte = [0u8; 1];
    dsn_fs_read_at(path.as_bytes(), 0, &mut byte) >= 0
}

/// Pre-launch validation for a plugin app: re-runs the bounded DSN1 check on
/// `<dir>/app.bin`; `id` is used only by the inspect test marker.
pub fn probe_plugin_launch(dir: &str, id: &str) -> bool {
    if launch_fail_marker(id) {
        return false;
    }
    let Some(path) = join_path(dir, "app.bin") else {
        return false;
    };
    let facts = device_facts();
    let mut read = |offset: u32, out: &mut [u8]| dsn_fs_read_at(path.as_bytes(), offset, out);
    discovery::validate_dsn1_read(&mut read, facts)
}

/// Pre-launch validation for a device.json catalog shortcut: re-parses the
/// folder's bounded `device.json` (catalog with non-empty `browse.url`);
/// `id` is used only by the inspect test marker.
pub fn probe_catalog_launch(dir: &str, id: &str) -> bool {
    if launch_fail_marker(id) {
        return false;
    }
    let Some(path) = join_path(dir, "device.json") else {
        return false;
    };
    let mut fs = SystemDiscovery;
    discovery::validate_device_catalog_file(&mut fs, &path)
}

/// Kept for the crate's documented slot size; ensures the constant is used in
/// a device-side assertion path so a future format change is noticed.
const _: () = assert!(SLOT_BYTES == 1600);
const _: () = assert!(RECENTS_BUFFER == 10 * 1024 + 512);
