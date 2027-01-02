//! Device edge: every dsn_* call lives here. Pure modules stay host-testable.

use alloc::string::String;
use alloc::vec::Vec;
#[cfg(feature = "inspect")]
use core::sync::atomic::{AtomicBool, Ordering};

use dessen_data::json::stream::ReadAt;
use dessen_ui::status::Status;
use dessen_ui::text::Clock;
use xpui_dessen::system::{
    DSN_ERR_INVALID, DSN_ERR_TOO_BIG, DSN_PWR_CHARGING, DSN_PWR_FULL, dsn_battery, dsn_clock,
    dsn_device, dsn_fetch_to_sd, dsn_fs_app_dir, dsn_fs_delete, dsn_fs_list, dsn_fs_read_at,
    dsn_fs_write, dsn_image_convert, dsn_net_request, dsn_open_app, dsn_time, dsn_wifi_connect,
};

use crate::backup::BackupIo;
use crate::discovery::DiscoveryFs;
use crate::icon::{self, IconImage, MAX_ICON_BMP_BYTES};
use crate::manifest::ROOTS;
use crate::releases::RELEASES_BUF_CAP;

pub const APP_DIR_FALLBACK: &str = "/plugins/bento-apps";
pub const UPDATE_ZIP: &str = "_update.zip";
pub const META_TMP: &str = "meta.tmp";
pub const CACHE_A: &str = "apps-cache.a";
pub const CACHE_B: &str = "apps-cache.b";

const RELEASES_REQUEST: &[u8] = b"GET https://api.github.com/repos/kydorn/crosspoint-bento-plugins/releases?per_page=100\nAccept:application/vnd.github+json\nUser-Agent:Bento-Apps\nX-GitHub-Api-Version:2022-11-28\n";

#[cfg(feature = "inspect")]
static NO_WIFI_CONSUMED: AtomicBool = AtomicBool::new(false);

pub fn join_path(dir: &str, name: &str) -> String {
    let mut out = String::new();
    if dir.is_empty() || dir == "/" {
        out.push('/');
        out.push_str(name);
    } else {
        out.push_str(dir.trim_end_matches('/'));
        out.push('/');
        out.push_str(name);
    }
    out
}

fn trim_slash(dir: &str) -> String {
    let mut s = String::from(dir);
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

fn valid_dir(dir: &str) -> bool {
    dir.starts_with('/')
        && dir.len() <= 200
        && dir != "/"
        && !dir.ends_with('/')
        && !dir.bytes().any(|b| b < 0x20 || b == 0x7f)
        && !dir[1..]
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
}

/// Raw app folder from dsn_fs_app_dir (trimmed slash) when valid.
pub fn raw_app_dir() -> Option<String> {
    let mut buf = [0u8; 256];
    let n = dsn_fs_app_dir(&mut buf);
    if n <= 0 {
        return None;
    }
    let n = (n as usize).min(buf.len());
    let text = core::str::from_utf8(&buf[..n]).ok()?;
    let dir = trim_slash(text.trim());
    valid_dir(&dir).then_some(dir)
}

pub fn app_child(app_dir: &str, name: &str) -> String {
    join_path(app_dir, name)
}

/// Resolves Bento Apps' own folder, falling back to the conventional roots
/// for a `bento-apps` folder or matching manifest id.
pub fn resolve_app_dir() -> Option<String> {
    if let Some(dir) = raw_app_dir() {
        return Some(dir);
    }
    for root in ROOTS {
        let Some(names) = list_dir_names(root) else {
            continue;
        };
        for name in names {
            let Some(folder) = name.strip_suffix('/') else {
                continue;
            };
            if folder.is_empty() || folder.starts_with('.') {
                continue;
            }
            let dir = join_path(root, folder);
            if folder == "bento-apps" {
                return Some(dir);
            }
            let manifest_path = join_path(&dir, "manifest.json");
            if let Ok(bytes) = read_file_capped(&manifest_path, 8192) {
                if let Some(m) = crate::manifest::parse_manifest(&bytes, folder) {
                    if m.id == "org.example.bento-apps" {
                        return Some(dir);
                    }
                }
            }
        }
    }
    None
}

pub fn read_at_path(path: &str, offset: u32, out: &mut [u8]) -> i32 {
    dsn_fs_read_at(path.as_bytes(), offset, out)
}

pub fn file_exists(path: &str) -> bool {
    let mut byte = [0u8; 1];
    read_at_path(path, 0, &mut byte) >= 0
}

pub fn write_file(path: &str, data: &[u8]) -> bool {
    dsn_fs_write(path.as_bytes(), data) == 0
}

pub fn delete_raw(path: &str) -> bool {
    dsn_fs_delete(path.as_bytes()) == 0
}

pub fn read_file_capped(path: &str, max: usize) -> Result<Vec<u8>, i32> {
    let mut out: Vec<u8> = Vec::new();
    if out.try_reserve_exact(max.min(4096)).is_err() {
        return Err(-1);
    }
    let mut offset = 0u32;
    let mut buf = [0u8; 4096];
    loop {
        let n = read_at_path(path, offset, &mut buf);
        if n < 0 {
            return Err(n);
        }
        if n == 0 {
            return Ok(out);
        }
        let n = (n as usize).min(buf.len());
        if out.len() + n > max {
            return Err(-3);
        }
        if out.capacity() < out.len() + n && out.try_reserve(n).is_err() {
            return Err(-1);
        }
        out.extend_from_slice(&buf[..n]);
        offset = offset.saturating_add(n as u32);
    }
}

pub fn list_dir_names(path: &str) -> Option<Vec<String>> {
    let mut size = 16 * 1024usize;
    loop {
        let mut buf: Vec<u8> = Vec::new();
        if buf.try_reserve_exact(size).is_err() {
            return None;
        }
        buf.resize(size, 0);
        let n = dsn_fs_list(path.as_bytes(), &mut buf);
        if n >= 0 {
            let n = (n as usize).min(buf.len());
            let text = core::str::from_utf8(&buf[..n]).ok()?;
            let mut out = Vec::new();
            for line in text.lines() {
                if !line.is_empty() && out.try_reserve(1).is_ok() {
                    out.push(String::from(line));
                }
            }
            return Some(out);
        }
        if n == -3 && size < 32 * 1024 {
            size = 32 * 1024;
            continue;
        }
        return None;
    }
}

pub struct FileSource {
    pub path: String,
}

impl ReadAt for FileSource {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        read_at_path(&self.path, offset, out)
    }
}

pub struct DeviceFs;

impl DiscoveryFs for DeviceFs {
    fn list_dir(&mut self, dir: &str, out: &mut [u8]) -> i32 {
        dsn_fs_list(dir.as_bytes(), out)
    }
    fn read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32 {
        read_at_path(path, offset, out)
    }
    fn app_dir(&mut self) -> Option<String> {
        raw_app_dir()
    }
}

pub struct DeviceIo;

impl BackupIo for DeviceIo {
    fn read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32 {
        read_at_path(path, offset, out)
    }
    fn write(&mut self, path: &str, data: &[u8]) -> bool {
        write_file(path, data)
    }
    fn delete(&mut self, path: &str) -> bool {
        #[cfg(feature = "inspect")]
        if fail_delete_marker(path) {
            return false;
        }
        delete_raw(path)
    }
    fn list(&mut self, dir: &str) -> Option<Vec<String>> {
        #[cfg(feature = "inspect")]
        if marker_exists(".fail-list") {
            return None;
        }
        list_dir_names(dir)
    }
}

pub fn load_clock() -> Option<Clock> {
    let mut bytes = [0u8; 8];
    let ok = dsn_clock(&mut bytes) >= 0;
    Clock::from_bytes(&bytes, ok)
}

pub fn load_status(clock: Option<Clock>) -> Status {
    let raw = dsn_battery();
    let power = if raw >= 0 { (raw >> 8) & 0xff } else { 0 };
    let charging = power == DSN_PWR_CHARGING || power == DSN_PWR_FULL;
    Status::from_device(clock, raw, charging)
}

pub fn inset_top() -> i32 {
    let mut info = [0u8; 24];
    let filled = dsn_device(&mut info) as usize;
    if filled >= 10 {
        i32::from(u16::from_le_bytes([info[8], info[9]]))
    } else {
        0
    }
}

pub fn now_unix() -> u32 {
    dsn_time()
}

pub fn connect_wifi() -> i32 {
    #[cfg(feature = "inspect")]
    if !NO_WIFI_CONSUMED.load(Ordering::Relaxed) && marker_exists(".no-wifi") {
        NO_WIFI_CONSUMED.store(true, Ordering::Relaxed);
        return -4;
    }
    dsn_wifi_connect()
}

pub fn net_releases(buf: &mut [u8]) -> i32 {
    let _ = RELEASES_BUF_CAP;
    dsn_net_request(RELEASES_REQUEST, &[], buf)
}

/// Raw metadata/icon/asset fetch with no User-Agent header (firmware default).
pub fn fetch_to_sd_url(url: &str, dest_path: &str) -> i32 {
    if url.len() > 1000 || dest_path.len() > 255 || url.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return DSN_ERR_INVALID;
    }
    let mut req = [0u8; 1024];
    let need = 4 + url.len() + 1;
    if need > req.len() {
        return DSN_ERR_TOO_BIG;
    }
    req[..4].copy_from_slice(b"GET ");
    req[4..4 + url.len()].copy_from_slice(url.as_bytes());
    req[4 + url.len()] = b'\n';
    dsn_fetch_to_sd(&req[..need], dest_path.as_bytes())
}

pub fn image_convert(src: &str, dest: &str, height: i32) -> bool {
    dsn_image_convert(src.as_bytes(), dest.as_bytes(), height) == 0
}

/// Opens an installed plugin app by `<dir>/app.bin` (system leaves Bento
/// Apps and launches the target on success).
pub fn open_app_dir(dir: &str) -> i32 {
    #[cfg(feature = "inspect")]
    if marker_exists(".fail-open") {
        return -1;
    }
    if !valid_dir(dir) {
        return -1;
    }
    let path = join_path(dir, "app.bin");
    if path.len() > 255 {
        return -1;
    }
    let mut probe = [0u8; 1];
    if read_at_path(&path, 0, &mut probe) < 0 {
        return -1;
    }
    dsn_open_app(path.as_bytes())
}

pub fn load_cached_icon(app_dir: &str, cache_name: &str) -> Option<IconImage> {
    if cache_name.is_empty() || cache_name.len() > 40 {
        return None;
    }
    let path = app_child(app_dir, cache_name);
    let bytes = read_file_capped(&path, MAX_ICON_BMP_BYTES).ok()?;
    icon::decode_bmp(&bytes)
}

pub fn prepare_icon(src: &str, app_dir: &str, cache_name: &str) -> Option<IconImage> {
    if cache_name.is_empty() || cache_name.len() > 40 {
        return None;
    }
    let dest = app_child(app_dir, cache_name);
    if !image_convert(src, &dest, icon::ICON_PX) {
        return None;
    }
    load_cached_icon(app_dir, cache_name)
}

#[cfg(feature = "inspect")]
fn marker_exists(name: &str) -> bool {
    let Some(dir) = raw_app_dir() else {
        return false;
    };
    file_exists(&app_child(&dir, name))
}

#[cfg(feature = "inspect")]
pub fn loading_hold() -> bool {
    marker_exists(".loading-hold")
}
#[cfg(not(feature = "inspect"))]
pub fn loading_hold() -> bool {
    false
}
#[cfg(feature = "inspect")]
pub fn hold_boot() -> bool {
    marker_exists(".hold-boot")
}
#[cfg(not(feature = "inspect"))]
pub fn hold_boot() -> bool {
    false
}
#[cfg(feature = "inspect")]
pub fn hold_check_connecting() -> bool {
    marker_exists(".hold-check-connecting")
}
#[cfg(not(feature = "inspect"))]
pub fn hold_check_connecting() -> bool {
    false
}
#[cfg(feature = "inspect")]
pub fn hold_check_github() -> bool {
    marker_exists(".hold-check-github")
}
#[cfg(not(feature = "inspect"))]
pub fn hold_check_github() -> bool {
    false
}
#[cfg(feature = "inspect")]
pub fn no_location() -> bool {
    marker_exists(".no-location")
}
#[cfg(not(feature = "inspect"))]
pub fn no_location() -> bool {
    false
}
#[cfg(feature = "inspect")]
pub fn hold_write() -> bool {
    marker_exists(".hold-write")
}
#[cfg(not(feature = "inspect"))]
pub fn hold_write() -> bool {
    false
}
#[cfg(feature = "inspect")]
pub fn fail_write() -> bool {
    marker_exists(".fail-write")
}
#[cfg(not(feature = "inspect"))]
pub fn fail_write() -> bool {
    false
}

#[cfg(feature = "inspect")]
fn fail_delete_marker(path: &str) -> bool {
    let Some(dir) = raw_app_dir() else {
        return false;
    };
    let Ok(bytes) = read_file_capped(&app_child(&dir, ".fail-delete"), 1024) else {
        return false;
    };
    let Ok(text) = core::str::from_utf8(&bytes) else {
        return false;
    };
    let leaf = path.rsplit('/').next().unwrap_or(path);
    text.lines().any(|line| {
        let line = line.trim();
        !line.is_empty() && (line == leaf || line == path)
    })
}

pub fn remove_present(path: &str) -> bool {
    crate::backup::remove_present(&mut DeviceIo, path)
}
