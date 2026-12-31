//! Device calls and small filesystem/network helpers for Webnovels Reloaded.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::json::Source;
use crate::zip::ReadAt;
use xpui_dessen::{Error, http, system};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    Cancelled,
    Denied,
    NoWifi,
    TooBig,
    Io(String),
    Invalid,
    Unavailable,
}

impl Fail {
    pub fn from_code(code: i32) -> Fail {
        match code {
            -1 => Fail::Invalid,
            -2 => Fail::Io(format!("card or network error ({code})")),
            -3 => Fail::TooBig,
            -4 => Fail::Unavailable,
            -5 => Fail::Denied,
            -6 => Fail::Cancelled,
            other => Fail::Io(format!("error {other}")),
        }
    }

    pub fn from_sdk(error: Error) -> Fail {
        match error {
            Error::Cancelled => Fail::Cancelled,
            Error::Denied => Fail::Denied,
            Error::TooBig => Fail::TooBig,
            Error::Invalid => Fail::Invalid,
            Error::Unavailable => Fail::NoWifi,
            Error::Io | Error::Format | Error::Other(_) => {
                Fail::Io("network request failed".into())
            }
        }
    }

    pub fn message(&self) -> String {
        match self {
            Fail::Cancelled => "Cancelled".into(),
            Fail::Denied => "The server refused the request (HTTP 401/403)".into(),
            Fail::NoWifi => "No Wi-Fi: join a network in the reader's settings".into(),
            Fail::TooBig => "The answer was too large for the reader".into(),
            Fail::Io(what) => format!("Request failed ({what})"),
            Fail::Invalid => "Invalid request or path".into(),
            Fail::Unavailable => "This reader does not offer that service".into(),
        }
    }
}

pub fn app_dir() -> String {
    let mut buf = [0u8; 256];
    let len = system::dsn_fs_app_dir(&mut buf);
    if len > 0 {
        let len = (len as usize).min(buf.len());
        let text = String::from_utf8_lossy(&buf[..len]).into_owned();
        text.trim_end_matches('/').to_string()
    } else {
        "/plugins/webnovel-reloaded".to_string()
    }
}

pub fn app_path(name: &str) -> String {
    format!("{}/{}", app_dir(), name)
}

pub fn join_path(folder: &str, filename: &str) -> String {
    if folder.is_empty() || folder == "/" {
        format!("/{filename}")
    } else if folder.ends_with('/') {
        format!("{folder}{filename}")
    } else {
        format!("{folder}/{filename}")
    }
}

pub fn fs_read_at(path: &str, offset: u32, out: &mut [u8]) -> i32 {
    system::dsn_fs_read_at(path.as_bytes(), offset, out)
}

/// A file on the SD card as a random-access source for ZIP/JSON readers.
#[derive(Clone)]
pub struct FileSource {
    pub path: Vec<u8>,
}

impl FileSource {
    pub fn new(path: &str) -> FileSource {
        FileSource {
            path: path.as_bytes().to_vec(),
        }
    }
}

impl ReadAt for FileSource {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> Option<usize> {
        let read = system::dsn_fs_read_at(&self.path, offset, out);
        usize::try_from(read).ok()
    }
}

impl Source for &FileSource {
    fn read_at(&mut self, offset: u32, out: &mut [u8]) -> Option<usize> {
        let read = system::dsn_fs_read_at(&self.path, offset, out);
        usize::try_from(read).ok()
    }
}

pub fn read_file_capped(path: &str, max: usize) -> Result<Vec<u8>, i32> {
    let mut out = Vec::new();
    let mut offset = 0u32;
    let mut buf = vec![0u8; 32 * 1024];
    loop {
        let read = fs_read_at(path, offset, &mut buf);
        if read < 0 {
            return Err(read);
        }
        if read == 0 {
            break;
        }
        let read = read as usize;
        if out.len() + read > max {
            return Err(-3);
        }
        out.extend_from_slice(&buf[..read]);
        offset = offset.saturating_add(read as u32);
    }
    Ok(out)
}

pub fn file_exists(path: &str) -> bool {
    let mut byte = [0u8; 1];
    fs_read_at(path, 0, &mut byte) >= 0
}

pub fn read_file_text(path: &str, max: usize) -> Option<String> {
    let bytes = read_file_capped(path, max).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// File size without a stat call: probe with read_at (binary search).
pub fn file_size(path: &str) -> Option<u32> {
    let mut byte = [0u8; 1];
    let first = fs_read_at(path, 0, &mut byte);
    if first < 0 {
        return None;
    }
    if first == 0 {
        return Some(0);
    }
    let max: u32 = 64 * 1024 * 1024;
    let (mut lo, mut hi) = (1u32, max);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let mut probe = [0u8; 1];
        if fs_read_at(path, mid, &mut probe) == 1 {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Some(lo)
}

pub fn write_file(path: &str, data: &[u8]) -> i32 {
    system::dsn_fs_write(path.as_bytes(), data)
}

pub fn delete_file(path: &str) {
    let _ = system::dsn_fs_delete(path.as_bytes());
}

/// Entries of a directory as fs_list returns them: directories end with '/'.
pub fn list_dir(path: &str) -> Result<Vec<String>, i32> {
    for cap in [4096usize, 16384, 65536] {
        let mut buf = vec![0u8; cap];
        let read = system::dsn_fs_list(path.as_bytes(), &mut buf);
        if read >= 0 {
            let text = String::from_utf8_lossy(&buf[..read as usize]);
            let mut out = Vec::new();
            for line in text.lines() {
                if !line.is_empty() {
                    out.push(line.to_string());
                }
            }
            return Ok(out);
        }
        if read != -3 {
            return Err(read);
        }
    }
    Err(-3)
}

pub fn list_names(path: &str) -> Vec<String> {
    list_dir(path).unwrap_or_default()
}

/// Resolve a stored folder/file path to the card's actual spelling, as
/// CrossPoint hashes the path from its directory walk.
pub fn resolve_book_path(folder: &str, filename: &str) -> String {
    let dir = if folder.is_empty() { "/" } else { folder };
    let actual_dir = {
        let mut actual = dir.to_string();
        if dir != "/" {
            let parent = dir
                .rsplit_once('/')
                .map_or("/", |(p, _)| if p.is_empty() { "/" } else { p });
            let want = dir.rsplit_once('/').map_or(dir, |(_, n)| n);
            for entry in list_names(parent) {
                if let Some(name) = entry.strip_suffix('/') {
                    if name.eq_ignore_ascii_case(want) {
                        actual = join_path(parent, name);
                        break;
                    }
                }
            }
        }
        actual
    };
    for entry in list_names(&actual_dir) {
        if entry.ends_with('/') {
            continue;
        }
        if entry.eq_ignore_ascii_case(filename) {
            return join_path(&actual_dir, &entry);
        }
    }
    join_path(&actual_dir, filename)
}

static JOINED: AtomicBool = AtomicBool::new(false);

/// Hands XPUI's owed frame to the panel before local blocking work starts.
/// The wrapped Wi-Fi call flushes first and answers at once when Wi-Fi is up.
pub fn present_progress() {
    let _ = xpui_dessen::system::dsn_wifi_connect();
}

pub fn connect_wifi() -> Result<(), Fail> {
    if JOINED.load(Ordering::Relaxed) {
        return Ok(());
    }
    let answer = system::dsn_wifi_connect();
    if answer >= 0 {
        JOINED.store(true, Ordering::Relaxed);
        Ok(())
    } else {
        Err(match answer {
            -4 => Fail::NoWifi,
            -6 => Fail::Cancelled,
            other => Fail::from_code(other),
        })
    }
}

/// Fetch `url` straight to `dest` (relative to the app folder; the caller
/// shows a popup first). Back/Home cancel with `Fail::Cancelled`.
pub fn fetch_to_sd(url: &str, dest: &str, headers: &[(&str, &str)]) -> Result<u32, Fail> {
    if url.len() > 1000 {
        return Err(Fail::Invalid);
    }
    let mut request = http::Request::get(url);
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let path = app_path(dest);
    xpui::host::set_network_activity(true);
    let answer = request.save_to(path.as_bytes());
    xpui::host::set_network_activity(false);
    answer.map_err(Fail::from_sdk)
}

pub fn open_book(path: &str) {
    let _ = system::dsn_open_book(path.as_bytes());
}

pub fn now_iso() -> String {
    let secs = system::dsn_time();
    if secs < 1_000_000_000 {
        return "2026-01-01T00:00:00Z".to_string();
    }
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, month, day, hour, minute, second
    )
}

pub fn write_device_json() {
    let path = app_path("device.json");
    if !file_exists(&path) {
        let _ = write_file(&path, crate::progress_restore::DEVICE_JSON.as_bytes());
    }
}

pub fn app_events_path() -> String {
    app_path("app-events.jsonl")
}

pub fn read_app_events() -> Option<String> {
    let path = app_events_path();
    let bytes = read_file_capped(&path, 8192).ok()?;
    delete_file(&path);
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// CRC32 of a file on the card, read in chunks.
pub fn file_crc32(path: &str, size: u32) -> Option<u32> {
    let mut crc = crate::zip::Crc32::new();
    let mut offset = 0u32;
    let mut buf = [0u8; 4096];
    while offset < size {
        let want = ((size - offset) as usize).min(buf.len());
        let read = fs_read_at(path, offset, &mut buf[..want]);
        if read <= 0 {
            return None;
        }
        let read = read as usize;
        crc.update(&buf[..read]);
        offset += read as u32;
    }
    Some(crc.finish())
}
