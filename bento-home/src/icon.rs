//! Plugin icon cache naming and 1-bit BMP decoding into XPUI `Image` bytes
//! (clear bit = ink). No PNG/SVG decoding here: the firmware's
//! `dsn_image_convert` produces the cached BMP, and the app only parses that.

use alloc::string::String;
use alloc::vec::Vec;

pub const MAX_ICON_SIDE: i32 = 32;
/// Maximum stored/decoded icon bytes per entry (`ceil(32/8) * 32 = 128`,
/// with a small margin matching the 132 B budget claim).
pub const MAX_ICON_BYTES: usize = 132;

/// Stable cache filename for one plugin icon: FNV-1a-64 of
/// `folder NUL manifest.id NUL version NUL icon_name`, lowercase hex.
/// Falls back to `None` on allocation failure (caller uses the glyph).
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

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

/// A decoded icon bitmap in XPUI's buffer format (clear bit = ink).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconImage {
    pub data: Vec<u8>,
    pub width: i32,
    pub height: i32,
}

/// Parses an uncompressed 1-bit BMP (width/height <= 32, <= 132 B output, top-down or
/// bottom-up, either palette order) into a packed XPUI Image. The cached
/// bitmap is capped at 2 KiB by the caller.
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
    let height_i32 = height as i32;
    let top_down = raw_height < 0;
    let palette_off = 14 + dib_size;
    if palette_off + 8 > bytes.len() || palette_off + 8 > pixel_offset {
        return None;
    }
    // 1-bit palette: two BGRA entries; determine which index is paper/white.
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
        height: height_i32,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn make_bmp(width: i32, height: i32, top_down: bool, palette_one_white: bool) -> Vec<u8> {
        let stride = (width as usize).div_ceil(32) * 4;
        let rows = height.unsigned_abs() as usize;
        let mut out = alloc::vec![0u8; 62 + stride * rows];
        out[0] = b'B';
        out[1] = b'M';
        out[10..14].copy_from_slice(&62u32.to_le_bytes());
        out[14..18].copy_from_slice(&40u32.to_le_bytes());
        out[18..22].copy_from_slice(&width.to_le_bytes());
        let h = if top_down { -height } else { height };
        out[22..26].copy_from_slice(&h.to_le_bytes());
        out[26..28].copy_from_slice(&1u16.to_le_bytes());
        out[28..30].copy_from_slice(&1u16.to_le_bytes());
        out[30..34].copy_from_slice(&0u32.to_le_bytes());
        // Palette: entry 0 black, entry 1 white (or swapped).
        let one = if palette_one_white { 255u8 } else { 0u8 };
        let zero = 255 - one;
        out[54..58].copy_from_slice(&[zero, zero, zero, 0]);
        out[58..62].copy_from_slice(&[one, one, one, 0]);
        out
    }

    #[test]
    fn cache_names_are_stable_and_distinct() {
        let a = try_cache_name("library", "org.example.library", "0.4.0", "library.png").unwrap();
        assert_eq!(a.len(), 3 + 16 + 4);
        assert!(a.starts_with("ic-") && a.ends_with(".bmp"));
        assert_eq!(
            a,
            try_cache_name("library", "org.example.library", "0.4.0", "library.png").unwrap()
        );
        assert_ne!(
            a,
            try_cache_name("library", "org.example.library", "0.4.1", "library.png").unwrap()
        );
    }

    #[test]
    fn bmp_rejects_wide_tall_corrupt_and_truncated_icons() {
        // 32x32 is the largest accepted icon: exactly 128 B of pixels.
        let ok = make_bmp(32, 32, true, true);
        assert_eq!(decode_bmp(&ok).unwrap().data.len(), 128);
        // Wider/taller than 32 px, or wider 128x64 inputs, are rejected.
        assert!(decode_bmp(&make_bmp(33, 32, true, true)).is_none());
        assert!(decode_bmp(&make_bmp(32, 33, true, true)).is_none());
        assert!(decode_bmp(&make_bmp(64, 16, true, true)).is_none());
        assert!(decode_bmp(&make_bmp(16, 64, true, true)).is_none());
        assert!(decode_bmp(&make_bmp(128, 64, true, true)).is_none());
        // Truncated / corrupt headers and payloads.
        let mut truncated = make_bmp(8, 2, true, true);
        truncated.truncate(61);
        assert!(decode_bmp(&truncated).is_none());
        let mut short_pixels = make_bmp(8, 2, true, true);
        short_pixels.truncate(66);
        assert!(decode_bmp(&short_pixels).is_none());
        let mut bad_bpp = make_bmp(8, 2, true, true);
        bad_bpp[28] = 8;
        assert!(decode_bmp(&bad_bpp).is_none());
        let mut compressed = make_bmp(8, 2, true, true);
        compressed[30] = 1;
        assert!(decode_bmp(&compressed).is_none());
        let mut bad_palette = make_bmp(8, 2, true, true);
        bad_palette[10..14].copy_from_slice(&54u32.to_le_bytes());
        assert!(decode_bmp(&bad_palette).is_none());
        let mut min_height = make_bmp(8, 2, true, true);
        min_height[22..26].copy_from_slice(&i32::MIN.to_le_bytes());
        assert!(decode_bmp(&min_height).is_none());
        assert!(decode_bmp(b"BM not really").is_none());
        assert_eq!(MAX_ICON_BYTES, 132);
    }

    #[test]
    fn bmp_decode_palette_orders_and_row_order() {
        // 8x2 top-down, palette one=white: bit 1 is paper, bit 0 is ink.
        let mut bmp = make_bmp(8, 2, true, true);
        bmp[62] = 0b1000_0000; // top row: leftmost white, rest ink
        bmp[66] = 0b0000_0001; // bottom row: rightmost white, rest ink
        let img = decode_bmp(&bmp).unwrap();
        assert_eq!((img.width, img.height), (8, 2));
        assert_eq!(img.data[0], 0b1000_0000);
        assert_eq!(img.data[1], 0b0000_0001);
        // Swapped palette: bit 1 is ink, bit 0 is paper -> inverted.
        let mut swapped = make_bmp(8, 2, true, false);
        swapped[62] = 0b1000_0000;
        swapped[66] = 0b0000_0001;
        let img2 = decode_bmp(&swapped).unwrap();
        assert_eq!(img2.data[0], 0b0111_1111);
        // Bottom-up flips rows.
        let mut up = make_bmp(8, 2, false, true);
        up[62] = 0b1000_0000; // first file row is bottom
        let img3 = decode_bmp(&up).unwrap();
        assert_eq!(img3.data[1], 0b1000_0000);
    }
}
