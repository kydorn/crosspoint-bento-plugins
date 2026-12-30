//! Reading progress and clippings remapping for CrossPoint's EPUB cache.
//!
//! CrossPoint develop names a book's cache directory
//! `/.crosspoint/epub_<std::hash(path)>_<fileSize>_<packed FAT mtime>`, where
//! `std::hash<std::string>` on the 32-bit ESP32 is libstdc++'s MurmurHash2
//! with seed 0xc70f6907. Older firmware used only `epub_<hash>`.
//!
//! `progress.bin` is 4, 6 or 10 bytes: `u16 spineIndex, u16 pageNumber,
//! u16 pageCount, [u32 visibleTextOffset]` little-endian. Clippings live in
//! `/.crosspoint/clippings/epub_<hash>.bin` with layout v1-v4 (see
//! plugin.js). This module is pure and host-tested; the app reads/writes the
//! files and feature-detects the firmware's new calls.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

/// libstdc++ `std::hash<std::string>` on 32-bit targets (MurmurHash2,
/// seed 0xc70f6907), byte for byte.
pub fn std_hash32(s: &[u8]) -> u32 {
    const M: u32 = 0x5bd1_e995;
    let mut len = s.len();
    let mut h: u32 = 0xc70f_6907 ^ (len as u32);
    let mut i = 0usize;
    while len >= 4 {
        let mut k = u32::from_le_bytes([s[i], s[i + 1], s[i + 2], s[i + 3]]);
        k = k.wrapping_mul(M);
        k ^= k >> 24;
        k = k.wrapping_mul(M);
        h = h.wrapping_mul(M);
        h ^= k;
        i += 4;
        len -= 4;
    }
    match len {
        3 => {
            h ^= u32::from(s[i + 2]) << 16;
            h ^= u32::from(s[i + 1]) << 8;
            h ^= u32::from(s[i]);
            h = h.wrapping_mul(M);
        }
        2 => {
            h ^= u32::from(s[i + 1]) << 8;
            h ^= u32::from(s[i]);
            h = h.wrapping_mul(M);
        }
        1 => {
            h ^= u32::from(s[i]);
            h = h.wrapping_mul(M);
        }
        _ => {}
    }
    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^= h >> 15;
    h
}

/// The cache directory name prefix for a book path: `epub_<hash>`.
pub fn cache_prefix(book_path: &str) -> String {
    format!("epub_{}", std_hash32(book_path.as_bytes()))
}

/// The current CrossPoint cache identity name.
pub fn cache_dir_name(book_path: &str, size: u32, mtime: u32) -> String {
    format!("{}_{}_{}", cache_prefix(book_path), size, mtime)
}

/// Clippings file name for a book path.
pub fn clippings_name(book_path: &str) -> String {
    format!("epub_{}.bin", std_hash32(book_path.as_bytes()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheDir {
    pub name: String,
    pub plain: bool,
    pub hash: String,
    pub size: Option<u32>,
    pub stamp: Option<u32>,
}

impl CacheDir {
    pub fn parse(name: &str) -> Option<CacheDir> {
        let name = name.trim_end_matches('/');
        let rest = name.strip_prefix("epub_")?;
        let mut parts = rest.split('_');
        let hash = parts.next()?.to_string();
        if hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let size = parts.next().map(|p| p.parse::<u32>().ok());
        let stamp = parts.next().map(|p| p.parse::<u32>().ok());
        // Accept plain (no suffix), or hash_size_stamp; reject malformed ones.
        if parts.next().is_some() {
            return None;
        }
        match (size, stamp) {
            (None, None) => Some(CacheDir {
                name: name.to_string(),
                plain: true,
                hash,
                size: None,
                stamp: None,
            }),
            (Some(Some(size)), Some(Some(stamp))) => Some(CacheDir {
                name: name.to_string(),
                plain: false,
                hash,
                size: Some(size),
                stamp: Some(stamp),
            }),
            _ => None,
        }
    }
}

/// All cache dirs for `book_path`'s hash among `names` (from fs_list of
/// `/.crosspoint`, with or without trailing `/`), most useful first:
/// old size match, then plain legacy, then the rest.
pub fn candidate_cache_dirs(
    names: &[String],
    book_path: &str,
    old_size: Option<u32>,
) -> Vec<CacheDir> {
    let prefix = cache_prefix(book_path);
    let mut found: Vec<CacheDir> = names
        .iter()
        .filter_map(|name| CacheDir::parse(name))
        .filter(|dir| dir.hash == prefix["epub_".len()..])
        .collect();
    found.sort_by_key(|dir| {
        let size_match = u8::from(dir.size.is_some() && dir.size == old_size);
        let plain = u8::from(dir.plain);
        let stamp = dir.stamp.unwrap_or(0);
        // Sort descending on size_match/plain/stamp via reverse tuple.
        (
            core::cmp::Reverse(size_match),
            core::cmp::Reverse(plain),
            core::cmp::Reverse(stamp),
        )
    });
    found
}

/// Validate and parse a progress file. Returns the spine index, page,
/// optional total pages and optional visible text offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub spine: u16,
    pub page: u16,
    pub total_pages: Option<u16>,
    pub text_offset: Option<u32>,
    pub len: usize,
}

impl Progress {
    pub fn parse(bytes: &[u8]) -> Option<Progress> {
        if !matches!(bytes.len(), 4 | 6 | 10) {
            return None;
        }
        let spine = u16::from_le_bytes([bytes[0], bytes[1]]);
        let page = u16::from_le_bytes([bytes[2], bytes[3]]);
        let total_pages = if bytes.len() >= 6 {
            Some(u16::from_le_bytes([bytes[4], bytes[5]]))
        } else {
            None
        };
        let text_offset = if bytes.len() == 10 {
            Some(u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]))
        } else {
            None
        };
        Some(Progress {
            spine,
            page,
            total_pages,
            text_offset,
            len: bytes.len(),
        })
    }

    /// The bytes as read, with the spine index replaced by `map(self.spine)`.
    pub fn remapped(&self, bytes: &[u8], map: &dyn Fn(u16) -> u16) -> Option<Vec<u8>> {
        if bytes.len() != self.len || !matches!(bytes.len(), 4 | 6 | 10) {
            return None;
        }
        let mut out = bytes.to_vec();
        let spine = map(self.spine);
        out[0..2].copy_from_slice(&spine.to_le_bytes());
        Some(out)
    }
}

/// Which spine entries a book has: an optional cover slot, `#title`, then
/// chapter ids in order. Our EPUBs put the cover in the manifest, not the
/// spine, so `cover_in_spine` is normally false.
pub fn spine_of(cover_in_spine: bool, chapter_ids: &[&str]) -> Vec<String> {
    let mut spine = Vec::with_capacity(chapter_ids.len() + 2);
    if cover_in_spine {
        spine.push("#cover".to_string());
    }
    spine.push("#title".to_string());
    spine.extend(chapter_ids.iter().map(|id| (*id).to_string()));
    spine
}

/// Map an old spine index to the new spine by chapter identity: a chapter
/// that still exists keeps its new position (even if chapters were inserted
/// or a cover slot changed); otherwise clamp to the last new entry, like the
/// CrossPoint browser plugin does.
pub fn spine_map(old_spine: &[String], new_spine: &[String]) -> Vec<u16> {
    if new_spine.is_empty() {
        return vec![0; old_spine.len()];
    }
    old_spine
        .iter()
        .enumerate()
        .map(|(index, id)| {
            if let Some(found) = new_spine.iter().position(|entry| entry == id) {
                found as u16
            } else {
                (index.min(new_spine.len() - 1)) as u16
            }
        })
        .collect()
}

pub fn map_spine(index: u16, map: &[u16]) -> u16 {
    map.get(usize::from(index)).copied().unwrap_or(index)
}

/// Remap all highlight records' spine index; returns a copy. Layout from
/// CrossPoint's ClippingStore (plugin.js `remapClippings`):
/// u8 version, u16 count LE, three (u32 len LE + bytes) header strings;
/// each record: u16 spineIndex, 7 x u16, u32 time, [v>=3] u32 layout,
/// [v>=4] u32,u32,u64,u8,char[65], char[48] chapter title, then text length
/// (v1: u32, else u16) + text.
pub fn remap_clippings(bytes: &[u8], map: &[u16]) -> Result<Vec<u8>, &'static str> {
    if bytes.len() < 3 {
        return Err("highlights file is truncated");
    }
    let version = bytes[0];
    if !(1..=4).contains(&version) {
        return Err("unknown highlights format");
    }
    let count = u16::from_le_bytes([bytes[1], bytes[2]]);
    let mut o = 3usize;
    for _ in 0..3 {
        if o + 4 > bytes.len() {
            return Err("highlights file is truncated");
        }
        let len = u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]) as usize;
        o = o
            .checked_add(4)
            .and_then(|v| v.checked_add(len))
            .filter(|v| *v <= bytes.len())
            .ok_or("highlights file is truncated")?;
    }
    let mut out = bytes.to_vec();
    for _ in 0..count {
        if o + 2 > bytes.len() {
            return Err("highlights file is truncated");
        }
        let old = u16::from_le_bytes([bytes[o], bytes[o + 1]]);
        let new = map_spine(old, map);
        out[o..o + 2].copy_from_slice(&new.to_le_bytes());
        let mut step =
            20usize + if version >= 3 { 4 } else { 0 } + if version >= 4 { 82 } else { 0 } + 48;
        o = o
            .checked_add(step)
            .filter(|v| *v <= bytes.len())
            .ok_or("highlights file is truncated")?;
        if version == 1 {
            if o + 4 > bytes.len() {
                return Err("highlights file is truncated");
            }
            let len =
                u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]) as usize;
            step = 4 + len;
        } else {
            if o + 2 > bytes.len() {
                return Err("highlights file is truncated");
            }
            let len = u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
            step = 2 + len;
        }
        o = o
            .checked_add(step)
            .filter(|v| *v <= bytes.len())
            .ok_or("highlights file is truncated")?;
    }
    Ok(out)
}

/// Whether `bytes` are a valid progress file length (4, 6, or 10).
pub fn valid_progress_len(len: usize) -> bool {
    matches!(len, 4 | 6 | 10)
}

/// Encode a progress record for tests/pending storage.
pub fn progress_bytes(spine: u16, page: u16, total: Option<u16>, offset: Option<u32>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&spine.to_le_bytes());
    out.extend_from_slice(&page.to_le_bytes());
    if let Some(total) = total {
        out.extend_from_slice(&total.to_le_bytes());
    }
    if let Some(offset) = offset {
        if out.len() == 6 {
            out.extend_from_slice(&offset.to_le_bytes());
        }
    }
    out
}

/// Hex helpers for the pending-restore JSON record.
pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[usize::from(byte >> 4)] as char);
        out.push(HEX[usize::from(byte & 15)] as char);
    }
    out
}

pub fn hex_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let val = |b: u8| -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        out.push((val(pair[0])? << 4) | val(pair[1])?);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn std_hash_matches_crosspoint() {
        assert_eq!(std_hash32(b"/Books/test.epub"), 16191245);
        assert_eq!(
            cache_dir_name("/Books/test.epub", 2675, 1570376068),
            "epub_16191245_2675_1570376068"
        );
        assert_eq!(cache_prefix("/Books/test.epub"), "epub_16191245");
        assert_eq!(clippings_name("/Books/test.epub"), "epub_16191245.bin");
    }

    #[test]
    fn cache_dir_parsing_and_choice() {
        let plain = CacheDir::parse("epub_16191245").unwrap();
        assert!(plain.plain && plain.size.is_none());
        let named = CacheDir::parse("epub_16191245_2675_1570376068").unwrap();
        assert!(!named.plain);
        assert_eq!(named.size, Some(2675));
        assert_eq!(named.stamp, Some(1570376068));
        assert!(CacheDir::parse("epub_abc").is_none());
        assert!(CacheDir::parse("other").is_none());
        let names: Vec<String> = [
            "epub_16191245_2335_1570376068/",
            "epub_16191245_2675_1570376068/",
            "epub_16191245/",
            "epub_999/",
            "clippings/",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let dirs = candidate_cache_dirs(&names, "/Books/test.epub", Some(2335));
        assert_eq!(dirs.len(), 3);
        assert_eq!(dirs[0].size, Some(2335));
        assert!(dirs[1].plain);
        let dirs = candidate_cache_dirs(&names, "/Books/test.epub", None);
        assert_eq!(dirs.len(), 3);
        assert!(dirs[0].plain);
    }

    #[test]
    fn progress_parse_and_remap() {
        let bytes = [1, 0, 3, 0, 8, 0, 0x78, 0x56, 0x34, 0x12];
        let p = Progress::parse(&bytes).unwrap();
        assert_eq!(p.spine, 1);
        assert_eq!(p.page, 3);
        assert_eq!(p.total_pages, Some(8));
        assert_eq!(p.text_offset, Some(0x1234_5678));
        let out = p.remapped(&bytes, &|i| i + 2).unwrap();
        assert_eq!(out[0], 3);
        assert_eq!(out[1], 0);
        assert_eq!(&out[2..], &bytes[2..]);
        assert!(Progress::parse(&[0; 5]).is_none());
        assert!(Progress::parse(&[0; 4]).is_some());
        assert!(Progress::parse(&[0; 6]).is_some());
        assert_eq!(progress_bytes(1, 3, Some(8), None).len(), 6);
        assert_eq!(progress_bytes(1, 3, Some(8), Some(7)).len(), 10);
        assert!(valid_progress_len(10) && !valid_progress_len(8));
    }

    #[test]
    fn spine_mapping_by_chapter_id() {
        let old = spine_of(false, &["101", "102", "103"]);
        assert_eq!(old, vec!["#title", "101", "102", "103"]);
        let new = spine_of(false, &["103", "101", "102", "104"]);
        let map = spine_map(&old, &new);
        assert_eq!(map, vec![0, 2, 3, 1]); // title stays 0; 101->2, 102->3, 103->1
        assert_eq!(map_spine(3, &map), 1);
        assert_eq!(map_spine(99, &map), 99);
        // A cover inserted ahead shifts every index.
        let with_cover = spine_of(true, &["101", "102", "103"]);
        let map2 = spine_map(&old, &with_cover);
        assert_eq!(map2, vec![1, 2, 3, 4]);
        // Removed chapter clamps to the last entry.
        let short = spine_of(false, &["101"]);
        let map3 = spine_map(&old, &short);
        assert_eq!(map3, vec![0, 1, 1, 1]);
    }

    fn clip_v2() -> Vec<u8> {
        let mut b = Vec::new();
        b.push(2u8); // version
        b.extend_from_slice(&1u16.to_le_bytes()); // count
        for text in ["title", "author", "file"] {
            b.extend_from_slice(&(text.len() as u32).to_le_bytes());
            b.extend_from_slice(text.as_bytes());
        }
        // record: spine=1, 7 u16, time, chapter title[48], text len u16 + text
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&[0u8; 14]);
        b.extend_from_slice(&12345u32.to_le_bytes());
        let mut chapter = [0u8; 48];
        chapter[..4].copy_from_slice(b"Ch 1");
        b.extend_from_slice(&chapter);
        let text = b"hello";
        b.extend_from_slice(&(text.len() as u16).to_le_bytes());
        b.extend_from_slice(text);
        b
    }

    #[test]
    fn clipping_remap_layout() {
        let bytes = clip_v2();
        let out = remap_clippings(&bytes, &[0, 5, 1]).unwrap();
        assert_eq!(out.len(), bytes.len());
        let header_len = 1 + 2 + (4 + 5) + (4 + 6) + (4 + 4);
        assert_eq!(
            u16::from_le_bytes([out[header_len], out[header_len + 1]]),
            5
        );
        assert_eq!(&out[..header_len], &bytes[..header_len]);
        assert_eq!(&out[header_len + 2..], &bytes[header_len + 2..]);
        assert!(remap_clippings(&bytes[..bytes.len() - 2], &[0]).is_err());
        let mut bad = bytes.clone();
        bad[0] = 9;
        assert!(remap_clippings(&bad, &[0]).is_err());
    }

    #[test]
    fn hex_roundtrip() {
        let bytes = [0u8, 1, 15, 16, 255];
        assert_eq!(hex_encode(&bytes), "00010f10ff");
        assert_eq!(hex_decode("00010f10ff"), Some(bytes.to_vec()));
        assert_eq!(hex_decode("0"), None);
        assert_eq!(hex_decode("zz"), None);
    }
}
