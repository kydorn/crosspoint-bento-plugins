//! The device edge: SD card reads for the index, the app-local settings file,
//! the firmware keyboard and opening a book. Every host call lives here, so
//! nothing in `index.rs`, `text.rs`, `config.rs` or the view logic depends on
//! a particular dessen ABI version.

use xpui_dessen::system::{
    dsn_fs_app_dir, dsn_fs_read_at, dsn_fs_write, dsn_open_book, dsn_recents, dsn_text_input,
};

use crate::index::{Index, ReadAt};

pub const INDEX_PATH: &[u8] = b"/.crosspoint/library.idx";
const SETTINGS_NAME: &[u8] = b"/settings";

/// Reads ranges of `/.crosspoint/library.idx` through `dsn_fs_read_at`.
pub struct DeviceReader;

impl ReadAt for DeviceReader {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        dsn_fs_read_at(INDEX_PATH, offset, out)
    }
}

pub type DeviceIndex = Index<DeviceReader>;

fn settings_path(buf: &mut [u8; 256]) -> Option<usize> {
    let n = dsn_fs_app_dir(&mut buf[..255]);
    if n <= 0 {
        return None;
    }
    let n = n as usize;
    if n + SETTINGS_NAME.len() > buf.len() {
        return None;
    }
    buf[n..n + SETTINGS_NAME.len()].copy_from_slice(SETTINGS_NAME);
    Some(n + SETTINGS_NAME.len())
}

/// The app-local settings (`<app folder>/settings`), or 0 when missing.
pub fn load_config(out: &mut [u8]) -> i32 {
    let mut path = [0u8; 256];
    let Some(len) = settings_path(&mut path) else {
        return 0;
    };
    let got = dsn_fs_read_at(&path[..len], 0, out);
    if got < 0 { 0 } else { got }
}

/// Writes the settings file; false when the card refused it.
pub fn save_config(data: &[u8]) -> bool {
    let mut path = [0u8; 256];
    let Some(len) = settings_path(&mut path) else {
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
