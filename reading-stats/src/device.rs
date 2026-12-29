//! The device edge: every host call lives here. Everything else is pure and
//! unit-tested on the host. Reads the reading log ranged; the only write is
//! the plugin's own app-folder `stats.cache` incremental tally.

use dessen_data::reading::{LogLoad, load_stats_with_cache};
use dessen_ui::status::Status;
use dessen_ui::text::Clock;
use xpui_dessen::system::{
    DSN_PWR_CHARGING, DSN_PWR_FULL, dsn_battery, dsn_clock, dsn_device, dsn_fs_app_dir,
    dsn_fs_read_at, dsn_fs_write,
};

pub const LOG_PATH: &[u8] = b"/.crosspoint/reading_sessions.jsonl";
const STATS_CACHE_PATH: &[u8] = b"/stats.cache";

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

pub fn load_clock() -> Option<Clock> {
    #[cfg(feature = "inspect")]
    if test_marker(b"/.no-clock") {
        return None;
    }
    let mut bytes = [0u8; 8];
    let ok = dsn_clock(&mut bytes) >= 0;
    Clock::from_bytes(&bytes, ok)
}

pub fn load_status(clock: Option<Clock>) -> Status {
    let raw = dsn_battery();
    let power = if raw >= 0 { (raw >> 8) & 0xff } else { 0 };
    // Native header draws the charging bolt while external power is connected
    // (including a full battery; CrossPoint's FULL power state).
    let charging = power == DSN_PWR_CHARGING || power == DSN_PWR_FULL;
    Status::from_device(clock, raw, charging)
}

/// Top bezel inset of the app's safe area (panel pixels), so the shared
/// status bar lands on the native `HEADER_STATUS_TOP` row on a real device.
pub fn inset_top() -> i32 {
    let mut info = [0u8; 24];
    let filled = dsn_device(&mut info) as usize;
    if filled >= 10 {
        i32::from(u16::from_le_bytes([info[8], info[9]]))
    } else {
        0
    }
}

/// Streams the reading log through the shared dessen-data incremental
/// BTS1 v2 cache; the device edge only supplies the ranged log read and
/// app-folder cache read/write callbacks.
pub fn load_stats(today: Option<i32>) -> LogLoad {
    load_stats_with_cache(
        |offset, out| dsn_fs_read_at(LOG_PATH, offset, out),
        |out| read_app_file(STATS_CACHE_PATH, out),
        |data| write_app_file(STATS_CACHE_PATH, data),
        today,
    )
}

fn test_marker(name: &[u8]) -> bool {
    #[cfg(feature = "inspect")]
    {
        let mut byte = [0u8; 1];
        read_app_file(name, &mut byte) >= 0
    }
    #[cfg(not(feature = "inspect"))]
    {
        let _ = name;
        false
    }
}

/// Inspect-build-only loading hold: `<app>/.loading-hold` keeps the initial
/// loading frame for its screen walk. Shipped builds compile this out.
pub fn loading_hold_requested() -> bool {
    test_marker(b"/.loading-hold")
}
