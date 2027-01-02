//! 56 px icon cache naming and 1-bit BMP decoding into XPUI `Image` bytes
//! (clear bit = ink). The firmware's `dsn_image_convert` produces the cached
//! BMP; this module only names and parses it.

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::hash::fnv1a_update;

pub const ICON_PX: i32 = 56;
pub const MAX_ICON_SIDE: i32 = 56;
/// Max decoded bytes for a 56×56 1-bit icon: ceil(56/8)*56 = 392.
pub const MAX_ICON_BYTES: usize = 392;
pub const MAX_ICON_RAW_BYTES: usize = 64 * 1024;
pub const MAX_ICON_BMP_BYTES: usize = 2048;

/// `ic-<16hex>.bmp`, FNV-1a-64 of `folder NUL id NUL version NUL icon_name`.
pub fn try_cache_name(folder: &str, id: &str, version: &str, icon: &str) -> Option<String> {
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for (index, part) in [folder, id, version, icon].iter().enumerate() {
        if index > 0 {
            hash = fnv1a_update(hash, &[0]);
        }
        hash = fnv1a_update(hash, part.as_bytes());
    }
    let mut out = String::new();
    out.try_reserve_exact(23).ok()?;
    out.push_str("ic-");
    for shift in (0..16).rev() {
        let nibble = ((hash >> (shift * 4)) & 0xf) as u8;
        out.push(char::from(if nibble < 10 {
            b'0' + nibble
        } else {
            b'a' + (nibble - 10)
        }));
    }
    out.push_str(".bmp");
    Some(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconImage {
    pub data: Vec<u8>,
    pub width: i32,
    pub height: i32,
}

/// Parses an uncompressed 1-bit BMP (max side 56, top-down or bottom-up,
/// either palette order) into a packed XPUI Image.
pub fn decode_bmp(bytes: &[u8]) -> Option<IconImage> {
    if bytes.len() < 62 || &bytes[0..2] != b"BM" {
        return None;
    }
    let pixel_offset = read_u32(bytes, 10)? as usize;
    let dib_size = read_u32(bytes, 14)? as usize;
    if dib_size < 40 || 14 + dib_size > bytes.len() {
        return None;
    }
    let width = read_i32(bytes, 18)?;
    let raw_height = read_i32(bytes, 22)?;
    if !(1..=MAX_ICON_SIDE).contains(&width)
        || raw_height == 0
        || raw_height.unsigned_abs() > MAX_ICON_SIDE as u32
    {
        return None;
    }
    if read_u16(bytes, 26)? != 1 || read_u16(bytes, 28)? != 1 {
        return None;
    }
    if read_u32(bytes, 30)? != 0 {
        return None;
    }
    let height = raw_height.unsigned_abs() as usize;
    let top_down = raw_height < 0;
    let palette_off = 14 + dib_size;
    if palette_off + 8 > bytes.len() || palette_off + 8 > pixel_offset {
        return None;
    }
    let entry_one = &bytes[palette_off + 4..palette_off + 8];
    let one_is_white =
        (u16::from(entry_one[0]) + u16::from(entry_one[1]) + u16::from(entry_one[2])) > 3 * 127;
    let stride = (width as usize).div_ceil(32) * 4;
    let total = stride.checked_mul(height)?;
    if pixel_offset.checked_add(total)? > bytes.len() {
        return None;
    }
    let out_stride = (width as usize).div_ceil(8);
    let out_len = out_stride.checked_mul(height)?;
    if out_len > MAX_ICON_BYTES {
        return None;
    }
    let mut data: Vec<u8> = Vec::new();
    if data.try_reserve_exact(out_len).is_err() {
        return None;
    }
    data.resize(out_len, 0xff);
    for y in 0..height {
        let source_row = if top_down { y } else { height - 1 - y };
        let src =
            &bytes[pixel_offset + source_row * stride..pixel_offset + (source_row + 1) * stride];
        let dst = &mut data[y * out_stride..(y + 1) * out_stride];
        for x in 0..width as usize {
            let bit = (src[x / 8] >> (7 - (x % 8))) & 1;
            let is_white = (bit == 1) == one_is_white;
            if is_white {
                dst[x / 8] |= 1 << (7 - (x % 8));
            } else {
                dst[x / 8] &= !(1 << (7 - (x % 8)));
            }
        }
    }
    Some(IconImage {
        data,
        width,
        height: height as i32,
    })
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let slice = bytes.get(at..at + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let slice = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32(bytes: &[u8], at: usize) -> Option<i32> {
    let slice = bytes.get(at..at + 4)?;
    Some(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Extension used for the raw icon temp file, from a validated icon name.
pub fn source_extension(icon_name: &str) -> Option<&'static str> {
    let lower = icon_name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        Some("png")
    } else if lower.ends_with(".jpg") {
        Some("jpg")
    } else if lower.ends_with(".jpeg") {
        Some("jpeg")
    } else {
        None
    }
}

pub fn raw_icon_name(icon_name: &str) -> Option<String> {
    let ext = source_extension(icon_name)?;
    let mut out = String::from("rawicon.");
    out.push_str(ext);
    Some(out)
}
