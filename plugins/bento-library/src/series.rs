//! EPUB metadata extraction: read title, author and series fields directly
//! from an EPUB's OPF document through ranged reads, without a native library
//! index. Pure over [`ReadAt`], so the unit tests run on the host.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};

use crate::catalog::{MAX_FIELD_BYTES, MAX_INDEX_BYTES};

const BLOCK_BYTES: usize = 16 * 1024;
const MAX_ZIP_COMPRESSED: u32 = 32 * 1024;
const MAX_XML_OUTPUT: usize = 32 * 1024;

/// A ranged read over one file: up to `out.len()` bytes from `offset`, the
/// number of bytes read (0 at end of file), or a negative error.
pub trait ReadAt {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32;
}

impl<T: ReadAt + ?Sized> ReadAt for &T {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        (**self).read_at(offset, out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookMeta {
    pub title: String,
    pub author: String,
    pub series: String,
    pub series_index: String,
}

pub fn trim_ascii(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_ascii_whitespace())
}

pub(crate) fn clamp_utf8(text: &str, max: usize) -> &str {
    let bytes = text.as_bytes();
    if bytes.len() <= max {
        return text;
    }
    let mut end = max;
    while end > 0 && (bytes[end] & 0xC0) == 0x80 {
        end -= 1;
    }
    core::str::from_utf8(&bytes[..end]).unwrap_or("")
}

// ------------------------------------------------------------------ EPUB --

fn le_u16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn read_exact<R: ReadAt + ?Sized>(reader: &R, offset: u32, out: &mut [u8]) -> Result<(), ()> {
    if out.is_empty() {
        return Ok(());
    }
    let got = reader.read_at(offset, out);
    if got == out.len() as i32 {
        Ok(())
    } else {
        Err(())
    }
}

/// A small sequential window over a ranged file, so walking a ZIP central
/// directory costs chunks instead of one file open per field.
struct Window<'a, R: ReadAt + ?Sized> {
    reader: &'a R,
    file_size: u32,
    buf: &'a mut [u8],
    base: u32,
    len: u32,
}

impl<R: ReadAt + ?Sized> Window<'_, R> {
    fn fill(&mut self, at: u32) -> bool {
        if self.len != 0 && at >= self.base && at - self.base < self.len {
            return true;
        }
        if at >= self.file_size || self.buf.is_empty() {
            return false;
        }
        let want = (self.file_size - at).min(self.buf.len() as u32) as usize;
        let got = self.reader.read_at(at, &mut self.buf[..want]);
        if got != want as i32 {
            return false;
        }
        self.base = at;
        self.len = want as u32;
        true
    }

    fn copy(&mut self, at: u32, out: &mut [u8]) -> bool {
        if out.is_empty() {
            return true;
        }
        if u64::from(at) + out.len() as u64 > u64::from(self.file_size) {
            return false;
        }
        if out.len() > self.buf.len() {
            return read_exact(self.reader, at, out).is_ok();
        }
        if !self.fill(at) {
            return false;
        }
        let start = (at - self.base) as usize;
        if start + out.len() > self.len as usize {
            return read_exact(self.reader, at, out).is_ok();
        }
        out.copy_from_slice(&self.buf[start..start + out.len()]);
        true
    }
}

struct ZipEntry {
    flags: u16,
    method: u16,
    compressed_size: u32,
    local_offset: u32,
}

fn find_eocd_in(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 22 {
        return None;
    }
    for at in (0..=bytes.len() - 22).rev() {
        if bytes[at..at + 4] == [0x50, 0x4b, 0x05, 0x06]
            && at + 22 + usize::from(le_u16(&bytes[at + 20..at + 22])) == bytes.len()
        {
            return Some(at);
        }
    }
    None
}

fn find_eocd<R: ReadAt + ?Sized>(reader: &R, file_size: u32) -> Result<u32, ()> {
    if file_size < 22 {
        return Err(());
    }
    let tail = file_size.min(65_557);
    let search_start = file_size - tail;
    let mut buf = [0u8; 512];
    let mut chunk_end = file_size;
    while chunk_end > search_start {
        let chunk_start = chunk_end.saturating_sub(512).max(search_start);
        let len = (chunk_end - chunk_start) as usize;
        read_exact(reader, chunk_start, &mut buf[..len])?;
        if len >= 4 {
            for at in (0..=len - 4).rev() {
                if buf[at..at + 4] == [0x50, 0x4b, 0x05, 0x06] {
                    let pos = chunk_start + at as u32;
                    if u64::from(pos) + 22 <= u64::from(file_size) {
                        let mut eocd = [0u8; 22];
                        read_exact(reader, pos, &mut eocd)?;
                        let comment = u32::from(le_u16(&eocd[20..22]));
                        if u64::from(pos) + 22 + u64::from(comment) == u64::from(file_size) {
                            return Ok(pos);
                        }
                    }
                }
            }
        }
        if chunk_start == search_start {
            break;
        }
        chunk_end = chunk_start + 3;
    }
    Err(())
}

fn find_entry<R: ReadAt + ?Sized>(
    reader: &R,
    file_size: u32,
    cd_offset: u32,
    entries: u16,
    name: &[u8],
    scratch: &mut [u8],
) -> Result<Option<ZipEntry>, ()> {
    if u64::from(cd_offset) > u64::from(file_size) {
        return Err(());
    }
    let mut window = Window {
        reader,
        file_size,
        buf: scratch,
        base: 0,
        len: 0,
    };
    let mut pos = cd_offset;
    for _ in 0..entries {
        let mut header = [0u8; 46];
        if !window.copy(pos, &mut header) || le_u32(&header[0..4]) != 0x0201_4b50 {
            return Err(());
        }
        let name_len = le_u16(&header[28..30]) as usize;
        let extra_len = le_u16(&header[30..32]) as usize;
        let comment_len = le_u16(&header[32..34]) as usize;
        if name_len == name.len() && name_len <= 255 {
            let mut entry_name = [0u8; 255];
            if window.copy(pos + 46, &mut entry_name[..name_len]) && &entry_name[..name_len] == name
            {
                return Ok(Some(ZipEntry {
                    flags: le_u16(&header[8..10]),
                    method: le_u16(&header[10..12]),
                    compressed_size: le_u32(&header[20..24]),
                    local_offset: le_u32(&header[42..46]),
                }));
            }
        }
        pos = pos
            .checked_add(46 + name_len as u32 + extra_len as u32 + comment_len as u32)
            .ok_or(())?;
    }
    Ok(None)
}

fn read_zip_entry<R: ReadAt + ?Sized>(
    reader: &R,
    file_size: u32,
    entry: &ZipEntry,
    compressed: &mut Vec<u8>,
    out: &mut Vec<u8>,
) -> Result<(), ()> {
    if entry.flags & 1 != 0 || entry.compressed_size > MAX_ZIP_COMPRESSED {
        return Err(());
    }
    let mut local = [0u8; 30];
    read_exact(reader, entry.local_offset, &mut local)?;
    if le_u32(&local[0..4]) != 0x0403_4b50 {
        return Err(());
    }
    let name_len = u32::from(le_u16(&local[26..28]));
    let extra_len = u32::from(le_u16(&local[28..30]));
    let data_at = entry
        .local_offset
        .checked_add(30)
        .and_then(|v| v.checked_add(name_len))
        .and_then(|v| v.checked_add(extra_len))
        .ok_or(())?;
    let size = entry.compressed_size;
    if u64::from(data_at) + u64::from(size) > u64::from(file_size) {
        return Err(());
    }
    compressed.clear();
    compressed.resize(size as usize, 0);
    read_exact(reader, data_at, compressed)?;
    match entry.method {
        0 => {
            if compressed.len() > MAX_XML_OUTPUT {
                return Err(());
            }
            out.clear();
            out.extend_from_slice(compressed);
            Ok(())
        }
        8 => inflate_bounded(compressed, MAX_XML_OUTPUT, out),
        _ => Err(()),
    }
}

/// Inflates raw deflate into `out`, reusing its capacity when it is already
/// `max` bytes instead of holding a second 32 KiB XML buffer alive. Unlike
/// `decompress_to_vec_with_limit`, growth does not double the capacity past
/// the cap (which attempted a ~58 KB allocation for a large OPF and exhausted
/// a 120 KiB app heap).
fn inflate_bounded(input: &[u8], max: usize, out: &mut Vec<u8>) -> Result<(), ()> {
    out.clear();
    if out.try_reserve_exact(max).is_err() {
        return Err(());
    }
    out.resize(max, 0);
    let mut decomp = Box::<DecompressorOxide>::default();
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let mut input = input;
    let mut out_pos = 0usize;
    loop {
        let (status, consumed, written) =
            decompress(&mut decomp, input, out.as_mut_slice(), out_pos, flags);
        out_pos += written;
        match status {
            TINFLStatus::Done => {
                out.truncate(out_pos);
                return Ok(());
            }
            TINFLStatus::HasMoreOutput => {
                if out_pos >= max || consumed > input.len() {
                    out.truncate(out_pos);
                    return Ok(());
                }
                if consumed == 0 && written == 0 {
                    out.clear();
                    return Err(());
                }
                input = &input[consumed..];
            }
            _ => {
                out.clear();
                return Err(());
            }
        }
    }
}

// ------------------------------------------------------------------- XML --

fn push_str_clamped(out: &mut String, text: &str, max: usize) {
    let room = max.saturating_sub(out.len());
    if room == 0 {
        return;
    }
    let piece = clamp_utf8(text, room);
    if !piece.is_empty() {
        out.push_str(piece);
    }
}

fn push_char_clamped(out: &mut String, ch: char, max: usize) {
    if out.len() + ch.len_utf8() <= max {
        out.push(ch);
    }
}

fn clamp_string(mut text: String, max: usize) -> String {
    if text.len() > max {
        let len = clamp_utf8(&text, max).len();
        text.truncate(len);
    }
    text
}

fn decode_entities(raw: &[u8], max: usize) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < raw.len() && out.len() < max {
        if raw[i] != b'&' {
            let start = i;
            while i < raw.len() && raw[i] != b'&' {
                i += 1;
            }
            let chunk = String::from_utf8_lossy(&raw[start..i]);
            push_str_clamped(&mut out, &chunk, max);
            continue;
        }
        let mut j = i + 1;
        while j < raw.len() && j - i <= 12 && raw[j] != b';' {
            j += 1;
        }
        if j >= raw.len() || raw[j] != b';' {
            push_char_clamped(&mut out, '&', max);
            i += 1;
            continue;
        }
        let name = &raw[i + 1..j];
        let replacement = match name {
            b"amp" => Some('&'),
            b"lt" => Some('<'),
            b"gt" => Some('>'),
            b"quot" => Some('"'),
            b"apos" => Some('\''),
            _ if name.starts_with(b"#x") || name.starts_with(b"#X") => {
                core::str::from_utf8(&name[2..])
                    .ok()
                    .and_then(|s| u32::from_str_radix(s, 16).ok())
                    .and_then(char::from_u32)
            }
            _ if name.starts_with(b"#") => core::str::from_utf8(&name[1..])
                .ok()
                .and_then(|s| s.parse::<u32>().ok())
                .and_then(char::from_u32),
            _ => None,
        };
        if let Some(ch) = replacement {
            push_char_clamped(&mut out, ch, max);
        } else {
            for &b in name {
                push_char_clamped(&mut out, b as char, max);
                if out.len() >= max {
                    break;
                }
            }
        }
        i = j + 1;
    }
    out
}

fn local_name(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn eq_ignore_ascii(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

const MAX_ATTR_BYTES: usize = 2048;

fn bounded(raw: &[u8]) -> &[u8] {
    &raw[..raw.len().min(MAX_ATTR_BYTES)]
}

struct Tag<'a> {
    local: &'a str,
    attrs: Vec<(&'a str, &'a [u8])>,
    closing: bool,
    self_closing: bool,
}

impl<'a> Tag<'a> {
    fn raw_attr(&self, name: &str) -> Option<&'a [u8]> {
        self.attrs
            .iter()
            .find(|(key, _)| eq_ignore_ascii(key, name))
            .map(|(_, value)| *value)
    }

    fn attr(&self, name: &str) -> Option<String> {
        self.raw_attr(name)
            .map(|raw| decode_entities(bounded(raw), MAX_FIELD_BYTES))
    }
}

/// Minimal XML tag walker over an in-memory document: enough for
/// `container.xml` and OPF metadata, tolerant of comments, processing
/// instructions and namespace prefixes. Attribute values stay as slices of
/// the document; only the few fields actually needed are entity-decoded, and
/// only up to a bounded length, so a huge metadata attribute cannot exhaust
/// the app's heap.
struct Xml<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Xml<'a> {
    fn new(bytes: &'a [u8]) -> Xml<'a> {
        Xml { bytes, pos: 0 }
    }

    fn next_tag(&mut self) -> Option<Tag<'a>> {
        loop {
            let start = self.bytes[self.pos..].iter().position(|&b| b == b'<')? + self.pos;
            self.pos = start + 1;
            if self.bytes.get(self.pos) == Some(&b'!') {
                if self.bytes[self.pos..].starts_with(b"!--") {
                    let end = self.bytes[self.pos + 3..]
                        .windows(3)
                        .position(|w| w == b"-->")
                        .map(|p| self.pos + 3 + p + 3)?;
                    self.pos = end;
                } else {
                    let end = self.bytes[self.pos..]
                        .iter()
                        .position(|&b| b == b'>')
                        .map(|p| self.pos + p)?;
                    self.pos = end + 1;
                }
                continue;
            }
            if self.bytes.get(self.pos) == Some(&b'?') {
                let end = self.bytes[self.pos..]
                    .windows(2)
                    .position(|w| w == b"?>")
                    .map(|p| self.pos + p + 2)?;
                self.pos = end;
                continue;
            }
            let mut quote = 0u8;
            let mut end = self.pos;
            while end < self.bytes.len() {
                let b = self.bytes[end];
                if quote != 0 {
                    if b == quote {
                        quote = 0;
                    }
                } else if b == b'"' || b == b'\'' {
                    quote = b;
                } else if b == b'>' {
                    break;
                }
                end += 1;
            }
            if end >= self.bytes.len() {
                return None;
            }
            let raw = &self.bytes[self.pos..end];
            self.pos = end + 1;
            let raw = raw.trim_ascii();
            let (raw, closing) = if let Some(rest) = raw.strip_prefix(b"/") {
                (rest, true)
            } else {
                (raw, false)
            };
            let (raw, self_closing) = if !closing {
                if let Some(rest) = raw.strip_suffix(b"/") {
                    (rest, true)
                } else {
                    (raw, false)
                }
            } else {
                (raw, false)
            };
            if closing {
                let name = core::str::from_utf8(raw).ok()?.trim();
                return Some(Tag {
                    local: local_name(name),
                    attrs: Vec::new(),
                    closing: true,
                    self_closing: false,
                });
            }
            let name_end = raw
                .iter()
                .position(|b| b.is_ascii_whitespace())
                .unwrap_or(raw.len());
            let name = core::str::from_utf8(&raw[..name_end]).ok()?;
            let mut attrs: Vec<(&'a str, &'a [u8])> = Vec::new();
            let mut rest = &raw[name_end..];
            loop {
                while rest.first().is_some_and(|b| b.is_ascii_whitespace()) {
                    rest = &rest[1..];
                }
                if rest.is_empty() {
                    break;
                }
                let Some(eq) = rest.iter().position(|&b| b == b'=') else {
                    break;
                };
                let attr_name = core::str::from_utf8(rest[..eq].trim_ascii()).ok()?;
                rest = &rest[eq + 1..];
                while rest.first().is_some_and(|b| b.is_ascii_whitespace()) {
                    rest = &rest[1..];
                }
                let quote = *rest.first()?;
                if quote != b'"' && quote != b'\'' {
                    break;
                }
                rest = &rest[1..];
                let Some(close) = rest.iter().position(|&b| b == quote) else {
                    break;
                };
                attrs.push((local_name(attr_name), &rest[..close]));
                rest = &rest[close + 1..];
            }
            return Some(Tag {
                local: local_name(name),
                attrs,
                closing: false,
                self_closing,
            });
        }
    }

    fn text_until_close(&mut self) -> Option<String> {
        let rest = &self.bytes[self.pos..];
        let lt = rest.iter().position(|&b| b == b'<')?;
        let raw = bounded(&rest[..lt]).trim_ascii();
        let close = &rest[lt..];
        let gt = close.iter().position(|&b| b == b'>')?;
        self.pos += lt + gt + 1;
        Some(decode_entities(raw, MAX_FIELD_BYTES))
    }
}

fn parse_container(xml: &[u8]) -> Option<String> {
    let mut parser = Xml::new(xml);
    while let Some(tag) = parser.next_tag() {
        if !tag.closing
            && eq_ignore_ascii(tag.local, "rootfile")
            && let Some(path) = tag.attr("full-path")
        {
            let path = trim_ascii(&path);
            if !path.is_empty() {
                return Some(String::from(path));
            }
        }
    }
    None
}

struct Collection {
    id: String,
    title: String,
    is_series: bool,
    index: Option<i32>,
}

const VOLUME_SCALE: i32 = 1000;

/// Parses a series volume as fixed-point thousandths, avoiding core's float
/// parser (its dec2flt tables are ~15 KB of rodata/code we do not need).
pub(crate) fn parse_series_index(text: &str) -> Option<i32> {
    let text = trim_ascii(text);
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut i = 0;
    let neg = bytes[0] == b'-';
    if bytes[0] == b'-' || bytes[0] == b'+' {
        i += 1;
    }
    let mut whole: i32 = 0;
    let mut any = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        whole = whole
            .checked_mul(10)?
            .checked_add(i32::from(bytes[i] - b'0'))?;
        if whole > 1_000_000 {
            return None;
        }
        any = true;
        i += 1;
    }
    let mut frac: i32 = 0;
    let mut frac_digits = 0;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            if frac_digits < 3 {
                frac = frac * 10 + i32::from(bytes[i] - b'0');
                frac_digits += 1;
            }
            any = true;
            i += 1;
        }
        while frac_digits < 3 {
            frac *= 10;
            frac_digits += 1;
        }
    }
    if i != bytes.len() || !any {
        return None;
    }
    let scaled = whole.checked_mul(VOLUME_SCALE)?.checked_add(frac)?;
    if neg {
        scaled.checked_neg()
    } else {
        Some(scaled)
    }
}

fn push_digits(out: &mut String, mut n: u32) {
    let mut digits = [0u8; 10];
    let mut len = 0;
    if n == 0 {
        out.push('0');
        return;
    }
    while n > 0 {
        digits[len] = b'0' + (n % 10) as u8;
        n /= 10;
        len += 1;
    }
    while len > 0 {
        len -= 1;
        out.push(digits[len] as char);
    }
}

fn format_index(value: i32) -> String {
    let neg = value < 0;
    let abs = if neg { (-value) as u32 } else { value as u32 };
    let whole = abs / 1000;
    let frac = abs % 1000;
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    push_digits(&mut out, whole);
    if frac != 0 {
        out.push('.');
        let mut digits = [b'0'; 3];
        let mut n = frac;
        for i in (0..3).rev() {
            digits[i] = b'0' + (n % 10) as u8;
            n /= 10;
        }
        let mut end = 3;
        while end > 0 && digits[end - 1] == b'0' {
            end -= 1;
        }
        for &digit in &digits[..end] {
            out.push(digit as char);
        }
    }
    out
}

fn clamped_index(index: Option<i32>) -> String {
    let text = index.map(format_index).unwrap_or_default();
    clamp_string(text, MAX_INDEX_BYTES)
}

fn parse_opf_metadata(xml: &[u8]) -> Option<BookMeta> {
    let mut parser = Xml::new(xml);
    let mut in_metadata = false;
    let mut title = String::new();
    let mut author = String::new();
    let mut calibre_series = String::new();
    let mut calibre_index: Option<i32> = None;
    let mut collections: Vec<Collection> = Vec::new();
    while let Some(tag) = parser.next_tag() {
        if eq_ignore_ascii(tag.local, "metadata") {
            if tag.closing {
                break;
            }
            in_metadata = true;
            continue;
        }
        if !in_metadata || tag.closing {
            continue;
        }
        if eq_ignore_ascii(tag.local, "title") {
            if !tag.self_closing
                && title.is_empty()
                && let Some(value) = parser.text_until_close()
            {
                title = clamp_string(String::from(trim_ascii(&value)), MAX_FIELD_BYTES);
            }
            continue;
        }
        if eq_ignore_ascii(tag.local, "creator") {
            if !tag.self_closing
                && let Some(value) = parser.text_until_close()
            {
                let value = trim_ascii(&value);
                if !value.is_empty() {
                    if author.is_empty() {
                        push_str_clamped(&mut author, value, MAX_FIELD_BYTES);
                    } else {
                        let room = MAX_FIELD_BYTES.saturating_sub(author.len());
                        if room > 2 && !clamp_utf8(value, room - 2).is_empty() {
                            author.push_str(", ");
                            push_str_clamped(&mut author, value, MAX_FIELD_BYTES);
                        }
                    }
                }
            }
            continue;
        }
        if !tag.closing && eq_ignore_ascii(tag.local, "meta") {
            let meta_name = tag.attr("name").unwrap_or_default();
            if eq_ignore_ascii(&meta_name, "calibre:series") && calibre_series.is_empty() {
                if let Some(content) = tag.attr("content") {
                    calibre_series =
                        clamp_string(String::from(trim_ascii(&content)), MAX_FIELD_BYTES);
                }
            } else if eq_ignore_ascii(&meta_name, "calibre:series_index")
                && calibre_index.is_none()
                && let Some(content) = tag.attr("content")
            {
                calibre_index = parse_series_index(trim_ascii(&content));
            }
            let property = tag.attr("property").unwrap_or_default();
            let collection_property = eq_ignore_ascii(&property, "belongs-to-collection")
                || eq_ignore_ascii(&property, "collection-type")
                || eq_ignore_ascii(&property, "group-position");
            if collection_property && !tag.self_closing {
                let value = parser
                    .text_until_close()
                    .map(|text| clamp_string(String::from(trim_ascii(&text)), MAX_FIELD_BYTES))
                    .unwrap_or_default();
                if eq_ignore_ascii(&property, "belongs-to-collection") {
                    let id = tag.attr("id").unwrap_or_default();
                    if !id.is_empty() {
                        if let Some(collection) = collections.iter_mut().find(|c| c.id == id) {
                            collection.title = value;
                        } else if collections.len() < 8 {
                            collections.push(Collection {
                                id,
                                title: value,
                                is_series: false,
                                index: None,
                            });
                        }
                    }
                } else {
                    let refines = tag.attr("refines").unwrap_or_default();
                    let target = refines.strip_prefix('#').unwrap_or(&refines);
                    if eq_ignore_ascii(&property, "collection-type") {
                        let is_series = eq_ignore_ascii(&value, "series");
                        if let Some(collection) = collections.iter_mut().find(|c| c.id == target) {
                            collection.is_series = is_series;
                        } else if !target.is_empty() && collections.len() < 8 {
                            collections.push(Collection {
                                id: String::from(target),
                                title: String::new(),
                                is_series,
                                index: None,
                            });
                        }
                    } else {
                        let index = parse_series_index(&value);
                        if let Some(collection) = collections.iter_mut().find(|c| c.id == target) {
                            collection.index = index;
                        } else if !target.is_empty() && collections.len() < 8 {
                            collections.push(Collection {
                                id: String::from(target),
                                title: String::new(),
                                is_series: false,
                                index,
                            });
                        }
                    }
                }
            }
        }
    }
    let mut series = String::new();
    let mut series_index = String::new();
    if !calibre_series.is_empty() {
        series = clamp_string(calibre_series, MAX_FIELD_BYTES);
        series_index = clamped_index(calibre_index);
    } else {
        for collection in collections {
            if collection.is_series && !collection.title.is_empty() {
                series = clamp_string(collection.title, MAX_FIELD_BYTES);
                series_index = clamped_index(collection.index);
                break;
            }
        }
    }
    Some(BookMeta {
        title,
        author,
        series,
        series_index,
    })
}
#[allow(clippy::result_unit_err)]
fn probe_size_and_eocd<R: ReadAt + ?Sized>(
    reader: &R,
    block: &mut [u8],
) -> Result<(u32, u16, u32), ()> {
    debug_assert_eq!(block.len(), BLOCK_BYTES);
    let first = reader.read_at(0, block);
    if first < 0 {
        return Err(());
    }
    let got = first as usize;
    if got > BLOCK_BYTES {
        return Err(());
    }
    let file_size;
    let tail_len;
    if got < BLOCK_BYTES {
        file_size = got as u32;
        tail_len = got;
    } else {
        let mut byte = [0u8; 1];
        let more = reader.read_at(BLOCK_BYTES as u32, &mut byte);
        if more < 0 {
            return Err(());
        }
        if more == 0 {
            file_size = BLOCK_BYTES as u32;
            tail_len = BLOCK_BYTES;
        } else {
            let block_size = BLOCK_BYTES as u32;
            let mut low = block_size;
            let mut high = low.checked_mul(2).ok_or(())?;
            loop {
                let probe = reader.read_at(high, &mut byte);
                if probe < 0 {
                    return Err(());
                }
                if probe == 0 {
                    break;
                }
                low = high;
                high = high.checked_mul(2).ok_or(())?;
            }
            while high - low > block_size {
                let steps = (high - low) / block_size;
                let mid = low + (steps / 2) * block_size;
                let probe = reader.read_at(mid, &mut byte);
                if probe < 0 {
                    return Err(());
                }
                if probe > 0 {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            let probe = reader.read_at(low, block);
            if probe <= 0 {
                return Err(());
            }
            let tail = probe as usize;
            if tail > BLOCK_BYTES {
                return Err(());
            }
            tail_len = tail;
            file_size = low.checked_add(tail as u32).ok_or(())?;
        }
    }
    if file_size < 22 {
        return Err(());
    }
    if let Some(at) = find_eocd_in(&block[..tail_len]) {
        let eocd = &block[at..at + 22];
        let entries = le_u16(&eocd[10..12]);
        let cd_offset = le_u32(&eocd[16..20]);
        return Ok((file_size, entries, cd_offset));
    }
    // Comments longer than the 16 KiB tail, or an EOCD split across a block
    // boundary, fall back to the backward chunked search over the whole file.
    let eocd_offset = find_eocd(reader, file_size)?;
    let mut eocd = [0u8; 22];
    read_exact(reader, eocd_offset, &mut eocd)?;
    let entries = le_u16(&eocd[10..12]);
    let cd_offset = le_u32(&eocd[16..20]);
    Ok((file_size, entries, cd_offset))
}

/// Compares the file behind `reader` with `cached_size` using ranged reads at
/// and just before the old end: `Some(true)` when it grew or shrank,
/// `Some(false)` when it still has that size, `None` when the file cannot be
/// read (for example deleted or an I/O error).
pub fn file_size_changed<R: ReadAt + ?Sized>(reader: &R, cached_size: u32) -> Option<bool> {
    let mut tail = [0u8; 2];
    let offset = cached_size.saturating_sub(1);
    let got = reader.read_at(offset, &mut tail);
    if got < 0 {
        return None;
    }
    if cached_size == 0 {
        return Some(got > 0);
    }
    // One byte at the old last offset means the size is unchanged; zero
    // means it shrank; two means it grew.
    Some(got != 1)
}

/// Whether the file behind `reader` still has exactly `cached_size` bytes.
/// Unreadable files count as changed for explicit Refresh.
pub fn file_size_matches<R: ReadAt + ?Sized>(reader: &R, cached_size: u32) -> bool {
    file_size_changed(reader, cached_size) == Some(false)
}

/// Reads a standalone OPF (for example a Calibre/BookOrbit `metadata.opf`
/// sidecar beside an EPUB), bounded by the same XML output cap as an OPF
/// inside a ZIP. Returns `None` when the file is empty or unreadable.
pub fn extract_opf_metadata<R: ReadAt + ?Sized>(reader: &R) -> Option<BookMeta> {
    let mut xml: Vec<u8> = Vec::new();
    if xml.try_reserve_exact(MAX_XML_OUTPUT).is_err() {
        return None;
    }
    xml.resize(MAX_XML_OUTPUT, 0);
    let first = reader.read_at(0, &mut xml);
    if first <= 0 {
        return None;
    }
    let mut len = (first as usize).min(MAX_XML_OUTPUT);
    while len < MAX_XML_OUTPUT {
        let more = reader.read_at(len as u32, &mut xml[len..]);
        if more <= 0 {
            break;
        }
        len += (more as usize).min(MAX_XML_OUTPUT - len);
    }
    xml.truncate(len);
    parse_opf_metadata(&xml)
}

#[allow(clippy::result_unit_err)]
pub fn extract_epub_metadata<R: ReadAt + ?Sized>(reader: &R) -> Result<(BookMeta, u32), ()> {
    let mut block = Vec::new();
    if block.try_reserve_exact(BLOCK_BYTES).is_err() {
        return Err(());
    }
    block.resize(BLOCK_BYTES, 0);
    let (file_size, entries, cd_offset) = probe_size_and_eocd(reader, &mut block)?;
    if cd_offset == u32::MAX || entries == 0 {
        return Err(());
    }
    let mut compressed = block;
    compressed.clear();
    if compressed
        .try_reserve_exact(MAX_ZIP_COMPRESSED as usize)
        .is_err()
    {
        return Err(());
    }
    let mut scratch = Vec::new();
    if scratch.try_reserve_exact(2048).is_err() {
        return Err(());
    }
    scratch.resize(2048, 0);
    let container = find_entry(
        reader,
        file_size,
        cd_offset,
        entries,
        b"META-INF/container.xml",
        &mut scratch,
    )?
    .ok_or(())?;
    let mut xml: Vec<u8> = Vec::new();
    read_zip_entry(reader, file_size, &container, &mut compressed, &mut xml)?;
    let opf_path = parse_container(&xml).ok_or(())?;
    let opf = find_entry(
        reader,
        file_size,
        cd_offset,
        entries,
        opf_path.as_bytes(),
        &mut scratch,
    )?
    .ok_or(())?;
    xml.clear();
    read_zip_entry(reader, file_size, &opf, &mut compressed, &mut xml)?;
    Ok((parse_opf_metadata(&xml).unwrap_or_default(), file_size))
}
#[cfg(test)]
mod tests {
    use super::*;

    struct Slice<'a>(&'a [u8]);
    impl ReadAt for Slice<'_> {
        fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
            let start = offset as usize;
            if start >= self.0.len() {
                return 0;
            }
            let n = out.len().min(self.0.len() - start);
            out[..n].copy_from_slice(&self.0[start..start + n]);
            n as i32
        }
    }

    #[test]
    fn file_size_probe_checks_both_edges_of_the_cached_length() {
        let data = b"0123456789";
        let slice = Slice(data);
        struct Counted<'a>(&'a Slice<'a>, core::cell::Cell<usize>);
        impl ReadAt for Counted<'_> {
            fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
                self.1.set(self.1.get() + 1);
                self.0.read_at(offset, out)
            }
        }
        let counted = Counted(&slice, core::cell::Cell::new(0));
        assert!(file_size_matches(&counted, 10));
        assert_eq!(counted.1.get(), 1);
        assert!(file_size_matches(&slice, 10));
        assert!(!file_size_matches(&slice, 9));
        assert!(!file_size_matches(&slice, 11));
        assert!(file_size_matches(&Slice(b""), 0));
        assert!(!file_size_matches(&Slice(b"x"), 0));
        assert_eq!(file_size_changed(&slice, 10), Some(false));
        assert_eq!(file_size_changed(&slice, 9), Some(true));
        assert_eq!(file_size_changed(&slice, 11), Some(true));
        struct Failing;
        impl ReadAt for Failing {
            fn read_at(&self, _: u32, _: &mut [u8]) -> i32 {
                -2
            }
        }
        assert_eq!(file_size_changed(&Failing, 10), None);
        assert!(!file_size_matches(&Failing, 10));
    }

    #[test]
    fn opf_metadata_ignores_huge_attributes_and_reads_collections_in_any_order() {
        let huge = "x".repeat(60_000);
        let xml = format!(
            "<package><metadata>\
             <meta name=\"calibre:user_metadata:#x\" content=\"{huge}\"/>\
             <dc:title>  Lantern Coast  </dc:title>\
             <dc:creator>Rowan Hale</dc:creator>\
             <meta property=\"collection-type\" refines=\"#c\">series</meta>\
             <meta property=\"group-position\" refines=\"#c\">2.5</meta>\
             <meta property=\"belongs-to-collection\" id=\"c\">The Expanse</meta>\
             </metadata></package>"
        );
        let meta = parse_opf_metadata(xml.as_bytes()).unwrap();
        assert_eq!(meta.title, "Lantern Coast");
        assert_eq!(meta.author, "Rowan Hale");
        assert_eq!(meta.series, "The Expanse");
        assert_eq!(meta.series_index, "2.5");
        let xml = format!(
            "<package><metadata>\
             <meta name=\"calibre:user_metadata:#pages\" content=\"{huge}\"/>\
             <meta name=\"calibre:series\" content=\"Lantern Coast\"/>\
             <meta name=\"calibre:series_index\" content=\"3.5\"/>\
             </metadata></package>"
        );
        let meta = parse_opf_metadata(xml.as_bytes()).unwrap();
        assert_eq!(meta.series, "Lantern Coast");
        assert_eq!(meta.series_index, "3.5");
    }

    #[test]
    fn inflate_bounded_caps_large_opf_payload() {
        let mut payload = Vec::new();
        for i in 0..2000 {
            payload.extend_from_slice(
                format!("<dc:source id=\"s{i}\">https://example.com/{i}</dc:source>").as_bytes(),
            );
        }
        assert!(payload.len() > MAX_XML_OUTPUT);
        let compressed = miniz_oxide::deflate::compress_to_vec(&payload, 6);
        let mut out = Vec::new();
        if out.try_reserve_exact(MAX_XML_OUTPUT).is_ok() {
            out.resize(MAX_XML_OUTPUT, 0);
        }
        let ptr = out.as_ptr();
        inflate_bounded(&compressed, MAX_XML_OUTPUT, &mut out).unwrap();
        assert_eq!(out.len(), MAX_XML_OUTPUT);
        assert_eq!(out.as_ptr(), ptr, "reused existing XML buffer");
        let mut small = Vec::new();
        let compressed = miniz_oxide::deflate::compress_to_vec(b"<metadata/>", 6);
        inflate_bounded(&compressed, MAX_XML_OUTPUT, &mut small).unwrap();
        assert_eq!(small, b"<metadata/>");
    }

    #[test]
    fn opf_metadata_handles_self_closing_fields_and_clamps_bounded_fields() {
        let xml = b"<package><metadata>\
            <dc:title/><dc:creator>Rowan Hale</dc:creator><dc:title>Second</dc:title>\
            <dc:creator/>\
            </metadata></package>";
        let meta = parse_opf_metadata(xml).unwrap();
        assert_eq!(meta.title, "Second");
        assert_eq!(meta.author, "Rowan Hale");
        let xml = b"<package><metadata>\
            <dc:title>Kept</dc:title><dc:creator/><dc:creator>Nell Okoro</dc:creator>\
            </metadata></package>";
        let meta = parse_opf_metadata(xml).unwrap();
        assert_eq!(meta.title, "Kept");
        assert_eq!(meta.author, "Nell Okoro");

        let long = "\u{00E9}".repeat(300);
        let mut xml = format!("<package><metadata><dc:title>{long}</dc:title>");
        for i in 0..40 {
            xml.push_str(&format!("<dc:creator>Author {i}</dc:creator>"));
        }
        xml.push_str(&format!(
            "<meta name=\"calibre:series\" content=\"{long}\"/>\
             <meta name=\"calibre:series_index\" content=\"123456789012345678901234567890\"/>\
             </metadata></package>"
        ));
        let meta = parse_opf_metadata(xml.as_bytes()).unwrap();
        assert!(meta.title.len() <= MAX_FIELD_BYTES);
        assert!(!meta.title.is_empty());
        assert!(meta.author.len() <= MAX_FIELD_BYTES);
        assert!(meta.author.contains("Author 0"));
        assert!(meta.series.len() <= MAX_FIELD_BYTES);
        assert!(meta.series_index.len() <= MAX_INDEX_BYTES);
    }

    #[test]
    fn standalone_opf_reads_series_from_a_sidecar() {
        let xml = b"<package><metadata>\
            <dc:title>Sorcerer</dc:title>\
            <dc:creator>Peter J. Lee</dc:creator>\
            <meta name=\"calibre:series\" content=\"Dear Spellbook\"/>\
            <meta name=\"calibre:series_index\" content=\"1\"/>\
            </metadata></package>";
        let meta = extract_opf_metadata(&Slice(xml)).unwrap();
        assert_eq!(meta.title, "Sorcerer");
        assert_eq!(meta.author, "Peter J. Lee");
        assert_eq!(meta.series, "Dear Spellbook");
        assert_eq!(meta.series_index, "1");
        assert!(extract_opf_metadata(&Slice(b"")).is_none());
        assert!(extract_opf_metadata(&Slice(b"not xml")).is_some());
    }

    #[test]
    fn malformed_epub_fails_and_empty_metadata_is_default() {
        let bytes = b"not a zip file at all";
        assert_eq!(extract_epub_metadata(&Slice(bytes)), Err(()));
        let xml = b"<package><metadata></metadata></package>";
        assert_eq!(parse_opf_metadata(xml), Some(BookMeta::default()));
    }

    fn stored_entry(out: &mut Vec<u8>, name: &[u8], data: &[u8]) -> u32 {
        let offset = out.len() as u32;
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        offset
    }

    fn central_entry(out: &mut Vec<u8>, name: &[u8], data: &[u8], offset: u32) {
        out.extend_from_slice(b"PK\x01\x02");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        out.extend_from_slice(name);
    }

    fn minimal_epub(prefix_len: usize, comment_len: usize) -> Vec<u8> {
        let container: &[u8] = b"<container><rootfiles><rootfile full-path=\"OEBPS/content.opf\"/></rootfiles></container>";
        let opf: &[u8] = b"<package><metadata><dc:title>Probe Book</dc:title><dc:creator>Rowan Hale</dc:creator></metadata></package>";
        let entries: [(&[u8], &[u8]); 2] = [
            (b"META-INF/container.xml", container),
            (b"OEBPS/content.opf", opf),
        ];
        let mut out = alloc::vec![0u8; prefix_len];
        let mut offsets = [0u32; 2];
        for (i, (name, data)) in entries.iter().enumerate() {
            offsets[i] = stored_entry(&mut out, name, data);
        }
        let cd_offset = out.len() as u32;
        for (i, (name, data)) in entries.iter().enumerate() {
            central_entry(&mut out, name, data, offsets[i]);
        }
        let cd_size = out.len() as u32 - cd_offset;
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&(comment_len as u16).to_le_bytes());
        out.resize(out.len() + comment_len, b'#');
        out
    }

    #[test]
    fn epub_size_probe_handles_boundaries_comments_and_corrupt_files() {
        let base = minimal_epub(0, 0);
        let (meta, size) = extract_epub_metadata(&Slice(&base)).unwrap();
        assert_eq!(size as usize, base.len());
        assert_eq!(meta.title, "Probe Book");
        assert_eq!(meta.author, "Rowan Hale");

        for target in [16 * 1024usize, 32 * 1024] {
            let bytes = minimal_epub(target - base.len(), 0);
            assert_eq!(bytes.len(), target);
            let (meta, size) = extract_epub_metadata(&Slice(&bytes)).unwrap();
            assert_eq!(size as usize, target);
            assert_eq!(meta.title, "Probe Book");
        }

        let target = 32 * 1024 + 5;
        let bytes = minimal_epub(target - base.len(), 0);
        assert_eq!(bytes.len(), target);
        let (meta, size) = extract_epub_metadata(&Slice(&bytes)).unwrap();
        assert_eq!(size as usize, target);
        assert_eq!(meta.title, "Probe Book");

        let bytes = minimal_epub(0, 20_000);
        assert!(bytes.len() > 16 * 1024);
        let (meta, size) = extract_epub_metadata(&Slice(&bytes)).unwrap();
        assert_eq!(size as usize, bytes.len());
        assert_eq!(meta.title, "Probe Book");

        let mut bytes = minimal_epub(0, 40);
        let eocd_at = bytes.len() - 40 - 22;
        let mut comment = [b'#'; 40];
        comment[..4].copy_from_slice(b"PK\x05\x06");
        comment[20..22].copy_from_slice(&0u16.to_le_bytes());
        bytes[eocd_at + 22..].copy_from_slice(&comment);
        let (meta, size) = extract_epub_metadata(&Slice(&bytes)).unwrap();
        assert_eq!(size as usize, bytes.len());
        assert_eq!(meta.title, "Probe Book");

        for bad in [
            b"".as_slice(),
            b"PK\x05\x06".as_slice(),
            b"not a zip file at all".as_slice(),
        ] {
            assert_eq!(extract_epub_metadata(&Slice(bad)), Err(()));
        }
        let mut truncated = base.clone();
        truncated.truncate(truncated.len() - 3);
        assert_eq!(extract_epub_metadata(&Slice(&truncated)), Err(()));
        let mut cut = base.clone();
        cut.truncate(base.len() / 2);
        assert_eq!(extract_epub_metadata(&Slice(&cut)), Err(()));
    }

    #[allow(clippy::type_complexity)]
    fn zip_epub(opf: &[u8], deflate: bool) -> Vec<u8> {
        let container: &[u8] =
            b"<container><rootfiles><rootfile full-path=\"content.opf\"/></rootfiles></container>";
        let body: Vec<u8> = if deflate {
            miniz_oxide::deflate::compress_to_vec(opf, 6)
        } else {
            opf.to_vec()
        };
        let method: u16 = if deflate { 8 } else { 0 };
        let mut out = Vec::new();
        let mut offsets = [0u32; 2];
        let entries: [(&[u8], &[u8], u32, u32, u16); 2] = [
            (
                b"META-INF/container.xml",
                container,
                container.len() as u32,
                container.len() as u32,
                0,
            ),
            (
                b"content.opf",
                &body,
                opf.len() as u32,
                body.len() as u32,
                method,
            ),
        ];
        for (i, (name, data, plain, compressed, method)) in entries.iter().enumerate() {
            offsets[i] = out.len() as u32;
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&compressed.to_le_bytes());
            out.extend_from_slice(&plain.to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name);
            out.extend_from_slice(data);
        }
        let cd_offset = out.len() as u32;
        for (i, (name, _data, plain, compressed, method)) in entries.iter().enumerate() {
            out.extend_from_slice(b"PK\x01\x02");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&compressed.to_le_bytes());
            out.extend_from_slice(&plain.to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&offsets[i].to_le_bytes());
            out.extend_from_slice(name);
        }
        let cd_size = out.len() as u32 - cd_offset;
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn big_opf(extra: usize) -> Vec<u8> {
        let mut opf = b"<package><metadata>\
            <dc:title>Large OPF Book</dc:title>\
            <dc:creator>Rowan Hale</dc:creator>\
            <meta name=\"calibre:series\" content=\"Large Series\"/>\
            <meta name=\"calibre:series_index\" content=\"2\"/>"
            .to_vec();
        opf.extend_from_slice(b"<!-- ");
        let mut state = 0x1234_5678u32;
        while opf.len() < extra {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            for shift in (0..8).step_by(2) {
                opf.push(b'a' + ((state >> shift) & 0x0f) as u8);
            }
        }
        opf.extend_from_slice(b" --></metadata></package>");
        opf
    }

    #[test]
    fn large_opf_entries_read_metadata_within_the_32k_output_cap() {
        let stored_opf = big_opf(24 * 1024);
        let stored = zip_epub(&stored_opf, false);
        let (meta, size) = extract_epub_metadata(&Slice(&stored)).unwrap();
        assert_eq!(size as usize, stored.len());
        assert_eq!(meta.title, "Large OPF Book");
        assert_eq!(meta.author, "Rowan Hale");
        assert_eq!(meta.series, "Large Series");
        assert_eq!(meta.series_index, "2");

        let deflated_opf = big_opf(48 * 1024);
        let compressed = miniz_oxide::deflate::compress_to_vec(&deflated_opf, 6);
        assert!(compressed.len() > 16 * 1024 && compressed.len() <= 32 * 1024);
        let deflated = zip_epub(&deflated_opf, true);
        let (meta, _) = extract_epub_metadata(&Slice(&deflated)).unwrap();
        assert_eq!(meta.title, "Large OPF Book");
        assert_eq!(meta.series, "Large Series");
    }

    #[test]
    fn extracts_title_author_and_series_from_fixture_epubs() {
        let root = format!(
            "{}/../../tests/fixtures/v2-series",
            env!("CARGO_MANIFEST_DIR")
        );
        let path = format!("{root}/Series/driftwood-map.epub");
        let bytes = std::fs::read(&path).unwrap();
        let (meta, size) = extract_epub_metadata(&Slice(&bytes)).unwrap();
        assert_eq!(size as usize, bytes.len());
        assert_eq!(meta.title, "Driftwood Map");
        assert_eq!(meta.author, "Rowan Hale");
        assert_eq!(meta.series, "Lantern Coast");
        assert_eq!(meta.series_index, "0.1");
        let path = format!("{root}/Series/the-glass-tide.epub");
        let bytes = std::fs::read(&path).unwrap();
        let (meta, size) = extract_epub_metadata(&Slice(&bytes)).unwrap();
        assert_eq!(size as usize, bytes.len());
        assert_eq!(meta.series, "Lantern Coast");
        assert_eq!(meta.series_index, "3");
        let path = format!("{root}/night-orchard.epub");
        let bytes = std::fs::read(&path).unwrap();
        let (meta, size) = extract_epub_metadata(&Slice(&bytes)).unwrap();
        assert_eq!(size as usize, bytes.len());
        assert_eq!(meta.title, "Night Orchard");
        assert_eq!(meta.author, "Nell Okoro");
        assert_eq!(meta.series, "");
    }
}
