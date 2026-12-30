//! Minimal ZIP32 writer/reader with stored (method 0) entries only, plus
//! IEEE CRC32. Works over a `ZipSink` (in-memory buffer on merged-develop
//! firmware, or streaming `fs_write_at` on firmware with the appended calls)
//! and a `ReadAt` source (a slice for tests, the SD card for old EPUBs).

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::error::Error;

const SIG_LOCAL: [u8; 4] = [b'P', b'K', 3, 4];
const SIG_CENTRAL: [u8; 4] = [b'P', b'K', 1, 2];
const SIG_EOCD: [u8; 4] = [b'P', b'K', 5, 6];
// Fixed DOS date 2026-01-01, time 00:00:00 (same as the Lua InkApp writer).
const DOS_DATE: u16 = 0x5C21;
const DOS_TIME: u16 = 0;

const fn make_crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = make_crc_table();

/// Incremental IEEE 802.3 CRC32.
#[derive(Clone, Copy)]
pub struct Crc32 {
    state: u32,
}

impl Default for Crc32 {
    fn default() -> Self {
        Self::new()
    }
}

impl Crc32 {
    pub const fn new() -> Crc32 {
        Crc32 { state: 0xFFFF_FFFF }
    }

    pub fn update(&mut self, data: &[u8]) {
        let mut c = self.state;
        for &byte in data {
            c = CRC_TABLE[((c ^ u32::from(byte)) & 0xFF) as usize] ^ (c >> 8);
        }
        self.state = c;
    }

    pub fn finish(self) -> u32 {
        !self.state
    }
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = Crc32::new();
    crc.update(data);
    crc.finish()
}

/// Where the ZIP writer's bytes go. In-memory on current firmware; a file
/// sink using `fs_write_at` once the firmware patch is present.
pub trait ZipSink {
    fn write(&mut self, bytes: &[u8]) -> Result<(), Error>;
    fn position(&self) -> usize;
    /// Maximum total bytes this sink accepts (None = SD limited).
    fn limit(&self) -> Option<usize>;
}

/// A bounded in-memory buffer; reserves its whole limit up front so a build
/// either fits or reports a clear too-large/memory error without panicking.
pub struct MemorySink {
    buf: Vec<u8>,
    limit: usize,
}

impl MemorySink {
    pub fn new(limit: usize) -> Result<MemorySink, Error> {
        let mut buf = Vec::new();
        buf.try_reserve_exact(limit).map_err(|_| Error::Memory)?;
        // The whole reservation is live memory for the build. Touch it so a
        // memory tool that counts written bytes sees the block we allocated,
        // not only the few KB a small fixture EPUB writes into it.
        buf.resize(limit, 0);
        core::hint::black_box(buf.as_mut_slice());
        buf.clear();
        Ok(MemorySink { buf, limit })
    }

    pub fn buffer(self) -> Vec<u8> {
        self.buf
    }
}

impl ZipSink for MemorySink {
    fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if self.buf.len().saturating_add(bytes.len()) > self.limit {
            return Err(Error::TooLarge);
        }
        self.buf.extend_from_slice(bytes);
        Ok(())
    }

    fn position(&self) -> usize {
        self.buf.len()
    }

    fn limit(&self) -> Option<usize> {
        Some(self.limit)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub method: u16,
    pub crc: u32,
    pub comp_size: u32,
    pub uncomp_size: u32,
    pub local_offset: u32,
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn local_header(name: &str, method: u16, crc: u32, comp_size: u32, uncomp_size: u32) -> Vec<u8> {
    let mut h = Vec::with_capacity(30 + name.len());
    h.extend_from_slice(&SIG_LOCAL);
    push_u16(&mut h, 20);
    push_u16(&mut h, 0);
    push_u16(&mut h, method);
    push_u16(&mut h, DOS_TIME);
    push_u16(&mut h, DOS_DATE);
    push_u32(&mut h, crc);
    push_u32(&mut h, comp_size);
    push_u32(&mut h, uncomp_size);
    push_u16(&mut h, name.len() as u16);
    push_u16(&mut h, 0);
    h.extend_from_slice(name.as_bytes());
    h
}

fn central_header(entry: &StoredEntry) -> Vec<u8> {
    let mut h = Vec::with_capacity(46 + entry.name.len());
    h.extend_from_slice(&SIG_CENTRAL);
    push_u16(&mut h, 20);
    push_u16(&mut h, 20);
    push_u16(&mut h, 0);
    push_u16(&mut h, entry.method);
    push_u16(&mut h, DOS_TIME);
    push_u16(&mut h, DOS_DATE);
    push_u32(&mut h, entry.crc);
    push_u32(&mut h, entry.comp_size);
    push_u32(&mut h, entry.uncomp_size);
    push_u16(&mut h, entry.name.len() as u16);
    push_u16(&mut h, 0);
    push_u16(&mut h, 0);
    push_u16(&mut h, 0);
    push_u16(&mut h, 0);
    push_u32(&mut h, 0);
    push_u32(&mut h, entry.offset);
    h.extend_from_slice(entry.name.as_bytes());
    h
}

struct StoredEntry {
    name: String,
    method: u16,
    crc: u32,
    comp_size: u32,
    uncomp_size: u32,
    offset: u32,
}

/// ZIP writer over any sink: stored (method 0) and deflated (method 8)
/// entries with known CRC/sizes in the local header, so no seeking is needed.
pub struct StoredZip<'sink> {
    sink: &'sink mut dyn ZipSink,
    entries: Vec<StoredEntry>,
    names: Vec<String>,
    position: usize,
}

impl<'sink> StoredZip<'sink> {
    pub fn new(sink: &'sink mut dyn ZipSink) -> StoredZip<'sink> {
        StoredZip {
            position: sink.position(),
            sink,
            entries: Vec::new(),
            names: Vec::new(),
        }
    }

    pub fn has_entry(&self, name: &str) -> bool {
        self.names.iter().any(|n| n == name)
    }

    /// Add an uncompressed (stored) entry from bytes known in memory.
    pub fn add_bytes(&mut self, name: &str, data: &[u8]) -> Result<(), Error> {
        let crc = crc32(data);
        self.add_known_slice(name, data.len() as u32, crc, data)
    }

    /// Add a stored entry from a `read_at(offset, out)` source whose size and
    /// CRC are already known (old EPUB entries, or a checked temp file).
    pub fn add_known(
        &mut self,
        name: &str,
        size: u32,
        crc: u32,
        read_at: &mut dyn FnMut(u32, &mut [u8]) -> Option<usize>,
    ) -> Result<(), Error> {
        self.add_entry_known(name, 0, crc, size, size, read_at)
    }

    fn add_entry_known(
        &mut self,
        name: &str,
        method: u16,
        crc: u32,
        comp_size: u32,
        uncomp_size: u32,
        read_at: &mut dyn FnMut(u32, &mut [u8]) -> Option<usize>,
    ) -> Result<(), Error> {
        if self.has_entry(name) {
            return Err(Error::Malformed);
        }
        if method == 0 && comp_size != uncomp_size {
            return Err(Error::Malformed);
        }
        let header = local_header(name, method, crc, comp_size, uncomp_size);
        if let Some(limit) = self.sink.limit() {
            if self
                .position
                .saturating_add(header.len())
                .saturating_add(comp_size as usize)
                > limit
            {
                return Err(Error::TooLarge);
            }
        }
        let start = self.position as u32;
        self.sink.write(&header)?;
        self.position += header.len();
        let mut buf = [0u8; 4096];
        let mut done = 0u32;
        while done < comp_size {
            let want = usize::try_from(comp_size - done)
                .unwrap_or(buf.len())
                .min(buf.len());
            let read = match read_at(done, &mut buf[..want]) {
                Some(0) | None => return Err(Error::Storage),
                Some(count) if count > want => return Err(Error::Malformed),
                Some(count) => count,
            };
            self.sink.write(&buf[..read])?;
            self.position += read;
            done += read as u32;
        }
        self.entries.push(StoredEntry {
            name: name.to_string(),
            method,
            crc,
            comp_size,
            uncomp_size,
            offset: start,
        });
        self.names.push(name.to_string());
        Ok(())
    }

    /// Add an entry from a slice source convenience.
    pub fn add_known_slice(
        &mut self,
        name: &str,
        size: u32,
        crc: u32,
        data: &[u8],
    ) -> Result<(), Error> {
        self.add_entry_known(name, 0, crc, size, size, &mut |at, out| {
            let start = at as usize;
            if start >= data.len() {
                return Some(0);
            }
            let count = out.len().min(data.len() - start);
            out[..count].copy_from_slice(&data[start..start + count]);
            Some(count)
        })
    }

    /// Write the central directory and end-of-central-directory record.
    pub fn finish(mut self) -> Result<(), Error> {
        let cd_start = self.position;
        let mut cd = Vec::new();
        for entry in &self.entries {
            cd.extend_from_slice(&central_header(entry));
        }
        if let Some(limit) = self.sink.limit() {
            if self.position.saturating_add(cd.len()).saturating_add(22) > limit {
                return Err(Error::TooLarge);
            }
        }
        self.sink.write(&cd)?;
        self.position += cd.len();
        if self.entries.len() > u16::MAX as usize {
            return Err(Error::TooLarge);
        }
        let mut eocd = Vec::with_capacity(22);
        eocd.extend_from_slice(&SIG_EOCD);
        push_u16(&mut eocd, 0);
        push_u16(&mut eocd, 0);
        push_u16(&mut eocd, self.entries.len() as u16);
        push_u16(&mut eocd, self.entries.len() as u16);
        push_u32(&mut eocd, cd.len() as u32);
        push_u32(&mut eocd, cd_start as u32);
        push_u16(&mut eocd, 0);
        self.sink.write(&eocd)?;
        self.position += eocd.len();
        Ok(())
    }
}

/// A random-access byte source: the SD card for old EPUBs, a slice for tests.
pub trait ReadAt {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> Option<usize>;
}

impl ReadAt for [u8] {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> Option<usize> {
        let start = offset as usize;
        if start >= self.len() {
            return Some(0);
        }
        let count = out.len().min(self.len() - start);
        out[..count].copy_from_slice(&self[start..start + count]);
        Some(count)
    }
}

impl ReadAt for &[u8] {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> Option<usize> {
        (*self).read_at(offset, out)
    }
}

fn read_exact<R: ReadAt>(source: &R, offset: u32, out: &mut [u8]) -> Result<(), Error> {
    let mut done = 0usize;
    while done < out.len() {
        let at = offset.checked_add(done as u32).ok_or(Error::Malformed)?;
        match source.read_at(at, &mut out[done..]) {
            Some(0) | None => return Err(Error::Storage),
            Some(count) => {
                if count > out.len() - done {
                    return Err(Error::Malformed);
                }
                done += count;
            }
        }
    }
    Ok(())
}

fn read_whole<R: ReadAt>(source: &R, offset: u32, len: usize) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    out.try_reserve_exact(len).map_err(|_| Error::Memory)?;
    out.resize(len, 0);
    read_exact(source, offset, &mut out)?;
    Ok(out)
}

/// A parsed ZIP archive's central directory. Entries are read by name or
/// copied directly to a writer without loading a whole book.
pub struct ZipArchive<R> {
    source: R,
    pub size: u32,
    pub entries: Vec<Entry>,
}

impl<R: ReadAt> ZipArchive<R> {
    pub fn open(source: R, size: u32) -> Result<ZipArchive<R>, Error> {
        if size < 22 {
            return Err(Error::Malformed);
        }
        let tail_len = size.min(65536);
        let tail = read_whole(&source, size - tail_len, tail_len as usize)?;
        let mut found = None;
        let mut at = 0usize;
        while at + 22 <= tail.len() {
            if tail[at..].starts_with(&SIG_EOCD) {
                found = Some(at);
                if at + 22 >= tail.len() {
                    break;
                }
            }
            at += 1;
        }
        let found = found.ok_or(Error::Malformed)?;
        let total = u16::from_le_bytes([tail[found + 10], tail[found + 11]]) as usize;
        let cd_size = u32::from_le_bytes([
            tail[found + 12],
            tail[found + 13],
            tail[found + 14],
            tail[found + 15],
        ]);
        let cd_offset = u32::from_le_bytes([
            tail[found + 16],
            tail[found + 17],
            tail[found + 18],
            tail[found + 19],
        ]);
        if total == 0 || cd_size == 0 {
            return Err(Error::Malformed);
        }
        if cd_size > 4 * 1024 * 1024 {
            return Err(Error::TooLarge);
        }
        let cd = read_whole(&source, cd_offset, cd_size as usize)?;
        let mut entries = Vec::with_capacity(total);
        let mut p = 0usize;
        for _ in 0..total {
            if p + 46 > cd.len() || cd[p..].get(..4) != Some(&SIG_CENTRAL[..]) {
                return Err(Error::Malformed);
            }
            let method = u16::from_le_bytes([cd[p + 10], cd[p + 11]]);
            let crc = u32::from_le_bytes([cd[p + 16], cd[p + 17], cd[p + 18], cd[p + 19]]);
            let comp_size = u32::from_le_bytes([cd[p + 20], cd[p + 21], cd[p + 22], cd[p + 23]]);
            let uncomp_size = u32::from_le_bytes([cd[p + 24], cd[p + 25], cd[p + 26], cd[p + 27]]);
            let nlen = u16::from_le_bytes([cd[p + 28], cd[p + 29]]) as usize;
            let elen = u16::from_le_bytes([cd[p + 30], cd[p + 31]]) as usize;
            let clen = u16::from_le_bytes([cd[p + 32], cd[p + 33]]) as usize;
            let local_offset = u32::from_le_bytes([cd[p + 42], cd[p + 43], cd[p + 44], cd[p + 45]]);
            let name_end = p + 46 + nlen;
            if name_end > cd.len() {
                return Err(Error::Malformed);
            }
            let name = String::from_utf8_lossy(&cd[p + 46..name_end]).into_owned();
            entries.push(Entry {
                name,
                method,
                crc,
                comp_size,
                uncomp_size,
                local_offset,
            });
            p = name_end
                .checked_add(elen)
                .and_then(|v| v.checked_add(clen))
                .ok_or(Error::Malformed)?;
            if p > cd.len() {
                return Err(Error::Malformed);
            }
        }
        Ok(ZipArchive {
            source,
            size,
            entries,
        })
    }

    pub fn source(&self) -> &R {
        &self.source
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    pub fn data_offset(&self, entry: &Entry) -> Result<u32, Error> {
        let mut header = [0u8; 30];
        read_exact(&self.source, entry.local_offset, &mut header)?;
        if header[..4] != SIG_LOCAL {
            return Err(Error::Malformed);
        }
        let nlen = u16::from_le_bytes([header[26], header[27]]) as u32;
        let elen = u16::from_le_bytes([header[28], header[29]]) as u32;
        entry
            .local_offset
            .checked_add(30)
            .and_then(|v| v.checked_add(nlen))
            .and_then(|v| v.checked_add(elen))
            .ok_or(Error::Malformed)
    }

    pub fn read_entry(&self, entry: &Entry) -> Result<Vec<u8>, Error> {
        let offset = self.data_offset(entry)?;
        let data = match entry.method {
            0 => {
                if entry.uncomp_size != entry.comp_size {
                    return Err(Error::Malformed);
                }
                read_whole(&self.source, offset, entry.uncomp_size as usize)?
            }
            8 => {
                let comp = read_whole(&self.source, offset, entry.comp_size as usize)?;
                let out = miniz_oxide::inflate::decompress_to_vec_with_limit(
                    &comp,
                    entry.uncomp_size as usize,
                )
                .map_err(|_| Error::Malformed)?;
                if out.len() != entry.uncomp_size as usize {
                    return Err(Error::Malformed);
                }
                out
            }
            _ => return Err(Error::Unsupported),
        };
        if crc32(&data) != entry.crc {
            return Err(Error::Malformed);
        }
        Ok(data)
    }

    pub fn read_entry_string(&self, name: &str) -> Result<String, Error> {
        let entry = self.entry(name).ok_or(Error::NotFound)?;
        let data = self.read_entry(entry)?;
        Ok(String::from_utf8_lossy(&data).into_owned())
    }

    /// Copy an entry (stored or deflated) to a ZIP writer without decoding,
    /// optionally under a new name.
    pub fn copy_entry(
        &self,
        entry: &Entry,
        zip: &mut StoredZip<'_>,
        new_name: Option<&str>,
    ) -> Result<(), Error> {
        if !matches!(entry.method, 0 | 8) {
            return Err(Error::Unsupported);
        }
        if entry.method == 0 && entry.uncomp_size != entry.comp_size {
            return Err(Error::Malformed);
        }
        let offset = self.data_offset(entry)?;
        let source = &self.source;
        let name = new_name.unwrap_or(&entry.name);
        zip.add_entry_known(
            name,
            entry.method,
            entry.crc,
            entry.comp_size,
            entry.uncomp_size,
            &mut |at, out| {
                let pos = offset.checked_add(at)?;
                source.read_at(pos, out)
            },
        )
    }
}

/// Read a whole byte range into a Vec; used by the archive reader and tests.
pub fn zip_crc_of_slice(data: &[u8]) -> u32 {
    crc32(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_vectors() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        let mut c = Crc32::new();
        c.update(b"1234");
        c.update(b"56789");
        assert_eq!(c.finish(), 0xCBF4_3926);
        assert_eq!(crc32(b"hello world"), 0x0D4A_1185);
    }

    #[test]
    fn stored_zip_roundtrip_and_copy() {
        let mut sink = MemorySink::new(4 * 1024 * 1024).unwrap();
        {
            let mut zip = StoredZip::new(&mut sink);
            zip.add_bytes("mimetype", b"application/epub+zip").unwrap();
            zip.add_bytes("small.txt", b"hello world").unwrap();
            let big: Vec<u8> = core::iter::repeat_n(b'A', 120_000).collect();
            zip.add_bytes("big.bin", &big).unwrap();
            zip.finish().unwrap();
        }
        let bytes = sink.buffer();
        assert_eq!(&bytes[..4], &SIG_LOCAL);
        assert_eq!(&bytes[30..38], b"mimetype");
        let archive = ZipArchive::open(bytes.as_slice(), bytes.len() as u32).unwrap();
        assert_eq!(archive.entries.len(), 3);
        assert_eq!(archive.entries[0].name, "mimetype");
        assert_eq!(archive.entries[0].method, 0);
        assert_eq!(
            archive.read_entry_string("mimetype").unwrap(),
            "application/epub+zip"
        );
        assert_eq!(
            archive.read_entry_string("small.txt").unwrap(),
            "hello world"
        );
        let big_entry = archive.entry("big.bin").unwrap();
        assert_eq!(big_entry.uncomp_size, 120_000);
        assert_eq!(
            big_entry.crc,
            crc32(&core::iter::repeat_n(b'A', 120_000).collect::<Vec<_>>())
        );
        // Copy big.bin to a new archive and verify bytes.
        let mut sink2 = MemorySink::new(4 * 1024 * 1024).unwrap();
        {
            let mut zip2 = StoredZip::new(&mut sink2);
            archive
                .copy_entry(big_entry, &mut zip2, Some("copy.bin"))
                .unwrap();
            zip2.finish().unwrap();
        }
        let bytes2 = sink2.buffer();
        let archive2 = ZipArchive::open(bytes2.as_slice(), bytes2.len() as u32).unwrap();
        let copied = archive2
            .read_entry(archive2.entry("copy.bin").unwrap())
            .unwrap();
        assert_eq!(copied.len(), 120_000);
        assert!(copied.iter().all(|b| *b == b'A'));
    }

    #[test]
    fn too_large_is_reported() {
        let mut sink = MemorySink::new(128).unwrap();
        let mut zip = StoredZip::new(&mut sink);
        let data = [b'x'; 200];
        assert_eq!(zip.add_bytes("big", &data), Err(Error::TooLarge));
    }
}
