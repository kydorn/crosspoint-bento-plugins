//! Device edge for the UI: clock, battery, safe-area inset and EPUB cover
//! decoding through the firmware's `dsn_book_cover` call.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use dessen_ui::status::Status;
use dessen_ui::text::Clock;
use xpui_dessen::system::{
    DSN_PWR_CHARGING, DSN_PWR_FULL, dsn_battery, dsn_book_cover, dsn_clock, dsn_device,
};

pub const COVER_HEADER: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cover {
    pub data: Vec<u8>,
    pub width: i32,
    pub height: i32,
}

/// Decodes `dsn_book_cover`'s answer: `{u16 w, u16 h}` then packed
/// MSB-first rows (a set bit is ink). XPUI expects a clear bit for ink.
pub fn decode_cover(mut data: Vec<u8>, len: usize) -> Option<Cover> {
    let len = len.min(data.len());
    if len < COVER_HEADER {
        return None;
    }
    let width = i32::from(u16::from_le_bytes([data[0], data[1]]));
    let height = i32::from(u16::from_le_bytes([data[2], data[3]]));
    if width <= 0 || height <= 0 {
        return None;
    }
    let rows = (width as usize).div_ceil(8).checked_mul(height as usize)?;
    if rows == 0 || COVER_HEADER + rows > len {
        return None;
    }
    data.copy_within(COVER_HEADER..COVER_HEADER + rows, 0);
    data.truncate(rows);
    for byte in &mut data {
        *byte = !*byte;
    }
    Some(Cover {
        data,
        width,
        height,
    })
}

/// Decode a book's cover from its EPUB at `height` pixels.
pub fn load_cover(path: &str, height: i32) -> Option<Cover> {
    if !(16..=512).contains(&height) {
        return None;
    }
    let tall = height as usize;
    let wide = tall * 3 / 4;
    let cap = COVER_HEADER + wide.div_ceil(8) * tall;
    let mut data: Vec<u8> = Vec::new();
    if data.try_reserve_exact(cap).is_err() {
        return None;
    }
    data.resize(cap, 0);
    let got = dsn_book_cover(path.as_bytes(), height, &mut data);
    let len = usize::try_from(got).ok()?;
    decode_cover(data, len)
}

fn decode_cached_cover(bytes: &[u8]) -> Option<Option<Cover>> {
    if bytes.len() < COVER_HEADER {
        return None;
    }
    let width = i32::from(u16::from_le_bytes([bytes[0], bytes[1]]));
    let height = i32::from(u16::from_le_bytes([bytes[2], bytes[3]]));
    if width == 0 || height == 0 {
        return Some(None);
    }
    let rows = (width as usize).div_ceil(8).checked_mul(height as usize)?;
    if rows == 0 || COVER_HEADER + rows != bytes.len() {
        return None;
    }
    Some(Some(Cover {
        data: bytes[COVER_HEADER..].to_vec(),
        width,
        height,
    }))
}

/// Load a cover from the app-folder cache keyed by book path, EPUB size and
/// requested height, generating it with `dsn_book_cover` on a miss. The
/// firmware decodes the EPUB cover JPEG on every call, so caching keeps the
/// next launch from repeating that work per book.
pub fn load_cover_cached(path: &str, height: i32, stamp: u32) -> Option<Cover> {
    if !(16..=512).contains(&height) {
        return None;
    }
    let key = crate::urls::fnv1a(&format!("{path}|{stamp}|{height}"));
    let cache = crate::sys::app_path(&format!("cover_{key}.bin"));
    let tall = height as usize;
    let wide = tall * 3 / 4;
    let cap = COVER_HEADER + wide.div_ceil(8) * tall;
    if let Ok(bytes) = crate::sys::read_file_capped(&cache, cap + 4)
        && let Some(hit) = decode_cached_cover(&bytes)
    {
        return hit;
    }
    let cover = load_cover(path, height);
    let blob = if let Some(cover) = &cover {
        let mut blob = Vec::with_capacity(COVER_HEADER + cover.data.len());
        blob.extend_from_slice(&(cover.width as u16).to_le_bytes());
        blob.extend_from_slice(&(cover.height as u16).to_le_bytes());
        blob.extend_from_slice(&cover.data);
        blob
    } else {
        vec![0u8; COVER_HEADER]
    };
    let _ = crate::sys::write_file(&cache, &blob);
    cover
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
