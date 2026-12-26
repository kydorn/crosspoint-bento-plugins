//! The device edge: app-local paths (`config.json`, the metadata cache),
//! network fetches, Wi-Fi, the folder listing and the keyboard. Every host
//! call lives here; the pure modules stay testable on the computer.

use xpui_dessen::system::{
    DSN_ERR_TOO_BIG, dsn_fetch_to_sd, dsn_fs_app_dir, dsn_fs_list, dsn_fs_read_at, dsn_fs_write,
    dsn_text_input, dsn_wifi_connect,
};

use crate::json::ReadAt;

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
