//! The device edge: app-local paths (`config.json`, the metadata cache),
//! network fetches, Wi-Fi, the folder listing and the keyboard. Every host
//! call lives here; the pure modules stay testable on the computer.

use xpui_dessen::system::{
    DSN_ERR_TOO_BIG, DSN_PWR_CHARGING, DSN_PWR_FULL, dsn_backlight, dsn_backlight_get, dsn_battery,
    dsn_clock, dsn_device, dsn_fetch_to_sd, dsn_fs_app_dir, dsn_fs_list, dsn_fs_read_at,
    dsn_fs_write, dsn_text_input, dsn_wifi_connect,
};

use dessen_data::json::stream::ReadAt;
use dessen_ui::status::Status;
use dessen_ui::text::Clock;

use crate::config::Hardware;

const CONFIG_NAME: &[u8] = b"/config.json";
const CACHE_NAME: &[u8] = b"/cache-meta.json";

fn app_path(name: &[u8], buf: &mut [u8; 256]) -> Option<usize> {
    let n = dsn_fs_app_dir(&mut buf[..255]);
    if n <= 0 {
        return None;
    }
    let n = n as usize;
    if n + name.len() > buf.len() {
        return None;
    }
    buf[n..n + name.len()].copy_from_slice(name);
    Some(n + name.len())
}

/// Fills `buf` with `<app folder>/cache-meta.json`, for one metadata fetch
/// at a time.
pub fn cache_path(buf: &mut [u8; 256]) -> Option<usize> {
    app_path(CACHE_NAME, buf)
}

/// Reads `<app folder>/config.json` (0 when missing or unreadable).
pub fn load_config(out: &mut [u8]) -> i32 {
    let mut path = [0u8; 256];
    let Some(len) = app_path(CONFIG_NAME, &mut path) else {
        return 0;
    };
    let got = dsn_fs_read_at(&path[..len], 0, out);
    if got < 0 { 0 } else { got }
}

pub fn save_config(data: &[u8]) -> bool {
    let mut path = [0u8; 256];
    let Some(len) = app_path(CONFIG_NAME, &mut path) else {
        return false;
    };
    dsn_fs_write(&path[..len], data) == 0
}

/// Reads the cached metadata file through ranged reads.
pub struct FileReader<'a> {
    pub path: &'a [u8],
}

impl ReadAt for FileReader<'_> {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        dsn_fs_read_at(self.path, offset, out)
    }
}

fn put(out: &mut [u8], at: &mut usize, part: &[u8]) -> bool {
    let Some(place) = out.get_mut(*at..*at + part.len()) else {
        return false;
    };
    place.copy_from_slice(part);
    *at += part.len();
    true
}

/// Fetches `url` straight to `dest` with `dsn_fetch_to_sd`, returning its
/// byte count or negative dessen error.
pub fn fetch_to_sd(url: &str, dest: &[u8]) -> i32 {
    let mut request = [0u8; 160];
    let mut len = 0usize;
    if !put(&mut request, &mut len, b"GET ")
        || !put(&mut request, &mut len, url.as_bytes())
        || !put(&mut request, &mut len, b"\n")
    {
        return DSN_ERR_TOO_BIG;
    }
    dsn_fetch_to_sd(&request[..len], dest)
}

pub fn wifi_connect() -> i32 {
    dsn_wifi_connect()
}

/// Whether `path` is an existing folder; root always exists and a folder
/// with too many entries to list still counts as existing.
pub fn folder_exists(path: &str) -> bool {
    if path == "/" {
        return true;
    }
    let mut entries = [0u8; 32];
    let n = dsn_fs_list(path.as_bytes(), &mut entries);
    n >= 0 || n == DSN_ERR_TOO_BIG
}

pub fn ask_text(prompt: &[u8], out: &mut [u8]) -> i32 {
    dsn_text_input(prompt, out)
}

/// Whether the frontlight has a warm/cool pair: `None` when the board has no
/// frontlight. On a single-channel light the warm setting is ignored, so
/// reading back a changed warmth tells the two apart when the stored value is
/// zero; the original value is restored right away.
fn frontlight_channels() -> Option<bool> {
    let code = dsn_backlight_get();
    if code < 0 {
        return None;
    }
    let warm = i32::from((code >> 8) as u8);
    if warm != 0 {
        return Some(true);
    }
    if dsn_backlight(-1, 100) < 0 {
        return Some(false);
    }
    let dual = dsn_backlight_get() >= 256;
    let _ = dsn_backlight(-1, warm);
    Some(dual)
}

/// Reads the device clock once at screen creation for the shared status line.
pub fn load_clock() -> Option<Clock> {
    let mut bytes = [0u8; 8];
    let ok = dsn_clock(&mut bytes) >= 0;
    Clock::from_bytes(&bytes, ok)
}

/// Builds the shared status line from the device clock and battery.
pub fn load_status(clock: Option<Clock>) -> Status {
    let raw = dsn_battery();
    let power = if raw >= 0 { (raw >> 8) & 0xff } else { 0 };
    let charging = power == DSN_PWR_CHARGING || power == DSN_PWR_FULL;
    Status::from_device(clock, raw, charging)
}

/// Top bezel inset of the app's safe area, so the shared status strip lands
/// on the native header row on a real device.
pub fn inset_top() -> i32 {
    let mut info = [0u8; 24];
    let filled = dsn_device(&mut info) as usize;
    if filled >= 10 {
        i32::from(u16::from_le_bytes([info[8], info[9]]))
    } else {
        0
    }
}

/// Reads the device facts used for automatic model detection.
pub fn hardware() -> Hardware {
    let mut info = [0u8; 24];
    let filled = dsn_device(&mut info) as usize;
    let field = |offset: usize| -> u16 {
        if filled >= offset + 2 {
            u16::from_le_bytes([info[offset], info[offset + 1]])
        } else {
            0
        }
    };
    let flag = |offset: usize| filled > offset && info[offset] != 0;
    Hardware {
        panel_width: field(4),
        panel_height: field(6),
        inset_top: field(8),
        inset_right: field(10),
        inset_bottom: field(12),
        inset_left: field(14),
        orientation: if filled > 20 { info[20] } else { 0 },
        has_touch: flag(18),
        has_psram: flag(21),
        frontlight: frontlight_channels(),
    }
}
