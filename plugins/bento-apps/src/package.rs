//! Bounded ZIP32 package verification/extraction for Bento updates.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use dessen_data::json::stream::ReadAt;
use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};

use crate::manifest;

pub const MAX_ARCHIVE_BYTES: usize = 512 * 1024;
pub const MAX_PACKAGE_ENTRIES: usize = 32;
pub const MAX_PACKAGE_FILE_BYTES: usize = 384 * 1024;
pub const MAX_PACKAGE_TOTAL_BYTES: usize = 1024 * 1024;
pub const MAX_ZIP_NAME_BYTES: usize = 160;
pub const MAX_PACKAGE_FILE_NAME: usize = 64;
pub const MAX_MANIFEST_BYTES: usize = 8192;
pub const INFLATE_INPUT_CHUNK: usize = 4096;

const SIG_LOCAL: [u8; 4] = [b'P', b'K', 3, 4];
const SIG_CENTRAL: [u8; 4] = [b'P', b'K', 1, 2];
const SIG_EOCD: [u8; 4] = [b'P', b'K', 5, 6];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageError {
    Io,
    Malformed,
    Unsupported,
    TooLarge,
    Memory,
    Verify,
}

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

fn read_exact(source: &dyn ReadAt, offset: u32, out: &mut [u8]) -> Result<(), PackageError> {
    let mut done = 0usize;
    while done < out.len() {
        let at = offset
            .checked_add(done as u32)
            .ok_or(PackageError::Malformed)?;
        let n = source.read_at(at, &mut out[done..]);
        if n <= 0 {
            return Err(PackageError::Io);
        }
        done += (n as usize).min(out.len() - done);
    }
    Ok(())
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[derive(Clone, Debug)]
struct ZipEntry {
    name: String,
    flags: u16,
    method: u16,
    crc: u32,
    comp_size: u32,
    uncomp_size: u32,
    local_offset: u32,
    data_offset: u32,
}

#[derive(Clone, Debug)]
pub struct ZipArchive {
    entries: Vec<ZipEntry>,
}

#[derive(Clone, Debug)]
pub struct VerifiedFile {
    pub name: String,
    pub method: u16,
    pub crc: u32,
    pub comp_size: u32,
    pub uncomp_size: u32,
    pub data_offset: u32,
}

#[derive(Clone, Debug)]
pub struct VerifiedPackage {
    pub files: Vec<VerifiedFile>,
}

/// Existing target `config.json` is preserve-only; every other allowlisted
/// package file is written.
pub fn should_write_target_file(name: &str, target_config_exists: bool) -> bool {
    !(name == "config.json" && target_config_exists)
}

impl VerifiedPackage {
    /// Files in target-write order: non-manifest entries alphabetically, then
    /// manifest.json last.
    pub fn write_order(&self) -> Vec<&VerifiedFile> {
        let mut out: Vec<&VerifiedFile> = self
            .files
            .iter()
            .filter(|f| f.name != "manifest.json")
            .collect();
        out.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
        if let Some(manifest) = self.files.iter().find(|f| f.name == "manifest.json") {
            out.push(manifest);
        }
        out
    }
}

fn find_eocd(source: &dyn ReadAt, file_size: u32) -> Result<(u32, u32, u32, usize), PackageError> {
    if file_size < 22 || file_size as usize > MAX_ARCHIVE_BYTES {
        return Err(if file_size as usize > MAX_ARCHIVE_BYTES {
            PackageError::TooLarge
        } else {
            PackageError::Malformed
        });
    }
    let min_start = file_size.saturating_sub(65_557);
    let mut from = file_size;
    let mut buf = [0u8; 544];
    while from > min_start {
        let start = from.saturating_sub(512).max(min_start);
        let len = ((file_size - start) as usize).min(buf.len());
        read_exact(source, start, &mut buf[..len])?;
        if len >= 22 {
            let mut i = len - 22;
            loop {
                if buf[i..i + 4] == SIG_EOCD {
                    let abs = start + i as u32;
                    let comment_len = u16_at(&buf, i + 20) as u32;
                    if abs.checked_add(22).and_then(|v| v.checked_add(comment_len))
                        == Some(file_size)
                    {
                        let disk = u16_at(&buf, i + 4);
                        let cd_disk = u16_at(&buf, i + 6);
                        let entries_disk = u16_at(&buf, i + 8) as u32;
                        let entries_total = u16_at(&buf, i + 10) as u32;
                        let cd_size = u32_at(&buf, i + 12);
                        let cd_offset = u32_at(&buf, i + 16);
                        if disk != 0
                            || cd_disk != 0
                            || entries_disk != entries_total
                            || entries_total == 0xFFFF
                            || cd_size == 0xFFFF_FFFF
                            || cd_offset == 0xFFFF_FFFF
                            || entries_total == 0
                            || entries_total as usize > MAX_PACKAGE_ENTRIES
                        {
                            return Err(PackageError::Malformed);
                        }
                        if cd_size == 0
                            || cd_offset
                                .checked_add(cd_size)
                                .map_or(true, |end| end > abs || end > file_size)
                        {
                            return Err(PackageError::Malformed);
                        }
                        return Ok((cd_offset, cd_size, abs, entries_total as usize));
                    }
                }
                if i == 0 {
                    break;
                }
                i -= 1;
            }
        }
        if start == min_start {
            break;
        }
        from = start;
    }
    Err(PackageError::Malformed)
}

pub fn open_zip(source: &dyn ReadAt, file_size: u32) -> Result<ZipArchive, PackageError> {
    let (cd_offset, cd_size, eocd_pos, count) = find_eocd(source, file_size)?;
    let cd_end = cd_offset
        .checked_add(cd_size)
        .ok_or(PackageError::Malformed)?;
    if cd_end > eocd_pos || cd_end > file_size {
        return Err(PackageError::Malformed);
    }
    let mut entries: Vec<ZipEntry> = Vec::new();
    if entries.try_reserve_exact(count).is_err() {
        return Err(PackageError::Memory);
    }
    let mut at = cd_offset;
    for _ in 0..count {
        if at.checked_add(46).map_or(true, |end| end > cd_end) {
            return Err(PackageError::Malformed);
        }
        let mut head = [0u8; 46];
        read_exact(source, at, &mut head)?;
        if head[0..4] != SIG_CENTRAL {
            return Err(PackageError::Malformed);
        }
        let flags = u16_at(&head, 8);
        let method = u16_at(&head, 10);
        let crc = u32_at(&head, 16);
        let comp_size = u32_at(&head, 20);
        let uncomp_size = u32_at(&head, 24);
        let nlen = u16_at(&head, 28) as usize;
        let elen = u16_at(&head, 30) as usize;
        let clen = u16_at(&head, 32) as usize;
        let disk_start = u16_at(&head, 34);
        let local_offset = u32_at(&head, 42);
        if flags & 1 != 0
            || !matches!(method, 0 | 8)
            || disk_start != 0
            || nlen == 0
            || nlen > MAX_ZIP_NAME_BYTES
            || comp_size == 0xFFFF_FFFF
            || uncomp_size == 0xFFFF_FFFF
            || local_offset == 0xFFFF_FFFF
        {
            return Err(PackageError::Malformed);
        }
        if method == 0 && comp_size != uncomp_size {
            return Err(PackageError::Malformed);
        }
        let name_end = at
            .checked_add(46)
            .and_then(|v| v.checked_add(nlen as u32))
            .ok_or(PackageError::Malformed)?;
        if name_end > cd_end {
            return Err(PackageError::Malformed);
        }
        let mut name_bytes: Vec<u8> = Vec::new();
        if name_bytes.try_reserve_exact(nlen).is_err() {
            return Err(PackageError::Memory);
        }
        name_bytes.resize(nlen, 0);
        read_exact(source, at + 46, &mut name_bytes)?;
        let name = core::str::from_utf8(&name_bytes)
            .map_err(|_| PackageError::Malformed)?
            .to_string();
        at = name_end
            .checked_add(elen as u32)
            .and_then(|v| v.checked_add(clen as u32))
            .ok_or(PackageError::Malformed)?;
        if at > cd_end {
            return Err(PackageError::Malformed);
        }
        entries.push(ZipEntry {
            name,
            flags,
            method,
            crc,
            comp_size,
            uncomp_size,
            local_offset,
            data_offset: 0,
        });
    }
    if at != cd_end {
        return Err(PackageError::Malformed);
    }
    // Validate local headers, names, data bounds and overlaps.
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for entry in entries.iter_mut() {
        if entry
            .local_offset
            .checked_add(30)
            .map_or(true, |end| end > cd_offset || end > file_size)
        {
            return Err(PackageError::Malformed);
        }
        let mut local = [0u8; 30];
        read_exact(source, entry.local_offset, &mut local)?;
        if local[0..4] != SIG_LOCAL {
            return Err(PackageError::Malformed);
        }
        let local_flags = u16_at(&local, 6);
        let local_method = u16_at(&local, 8);
        let lnlen = u16_at(&local, 26) as usize;
        let lelen = u16_at(&local, 28) as usize;
        if local_flags & 1 != 0 || local_method != entry.method || lnlen != entry.name.len() {
            return Err(PackageError::Malformed);
        }
        let mut local_name: Vec<u8> = Vec::new();
        if local_name.try_reserve_exact(lnlen).is_err() {
            return Err(PackageError::Memory);
        }
        local_name.resize(lnlen, 0);
        if lnlen > 0 {
            read_exact(source, entry.local_offset + 30, &mut local_name)?;
        }
        if local_name.as_slice() != entry.name.as_bytes() {
            return Err(PackageError::Malformed);
        }
        let data_offset = entry
            .local_offset
            .checked_add(30)
            .and_then(|v| v.checked_add(lnlen as u32))
            .and_then(|v| v.checked_add(lelen as u32))
            .ok_or(PackageError::Malformed)?;
        let data_end = data_offset
            .checked_add(entry.comp_size)
            .ok_or(PackageError::Malformed)?;
        if data_end > cd_offset || data_end > file_size {
            return Err(PackageError::Malformed);
        }
        entry.data_offset = data_offset;
        if entry.comp_size > 0 {
            if entry.comp_size as usize > MAX_ARCHIVE_BYTES {
                return Err(PackageError::TooLarge);
            }
            ranges.push((data_offset, data_end));
        }
    }
    ranges.sort_by_key(|r| r.0);
    for pair in ranges.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err(PackageError::Malformed);
        }
    }
    Ok(ZipArchive { entries })
}

fn inflate_entry(
    source: &dyn ReadAt,
    method: u16,
    comp_size: u32,
    uncomp_size: u32,
    data_offset: u32,
) -> Result<Vec<u8>, PackageError> {
    if uncomp_size as usize > MAX_PACKAGE_FILE_BYTES || comp_size as usize > MAX_ARCHIVE_BYTES {
        return Err(PackageError::TooLarge);
    }
    if method == 0 {
        if comp_size != uncomp_size {
            return Err(PackageError::Malformed);
        }
        let mut out: Vec<u8> = Vec::new();
        if out.try_reserve_exact(uncomp_size as usize).is_err() {
            return Err(PackageError::Memory);
        }
        out.resize(uncomp_size as usize, 0);
        if !out.is_empty() {
            read_exact(source, data_offset, &mut out)?;
        }
        return Ok(out);
    }
    if method != 8 {
        return Err(PackageError::Unsupported);
    }
    let out_cap = (uncomp_size as usize).max(1);
    let mut out: Vec<u8> = Vec::new();
    if out.try_reserve_exact(out_cap).is_err() {
        return Err(PackageError::Memory);
    }
    out.resize(out_cap, 0);
    let mut decomp = Box::<DecompressorOxide>::default();
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let mut input_buf = [0u8; INFLATE_INPUT_CHUNK];
    let mut in_pos = 0usize;
    let mut in_len = 0usize;
    let mut loaded = 0u32;
    let mut consumed_total = 0u32;
    let mut out_pos = 0usize;
    loop {
        if in_pos == in_len && loaded < comp_size {
            let want = ((comp_size - loaded) as usize).min(input_buf.len());
            read_exact(source, data_offset + loaded, &mut input_buf[..want])?;
            loaded += want as u32;
            in_len = want;
            in_pos = 0;
        }
        let more = loaded < comp_size;
        let call_flags = if more {
            flags | inflate_flags::TINFL_FLAG_HAS_MORE_INPUT
        } else {
            flags
        };
        let (status, consumed, written) = decompress(
            &mut decomp,
            &input_buf[in_pos..in_len],
            &mut out,
            out_pos,
            call_flags,
        );
        if consumed > in_len - in_pos || written > out.len() - out_pos {
            return Err(PackageError::Malformed);
        }
        in_pos += consumed;
        consumed_total = consumed_total
            .checked_add(consumed as u32)
            .ok_or(PackageError::Malformed)?;
        out_pos += written;
        match status {
            TINFLStatus::Done => {
                if out_pos != uncomp_size as usize || consumed_total != comp_size {
                    return Err(PackageError::Malformed);
                }
                out.truncate(out_pos);
                return Ok(out);
            }
            TINFLStatus::NeedsMoreInput => {
                if !more && in_pos == in_len {
                    return Err(PackageError::Malformed);
                }
            }
            TINFLStatus::HasMoreOutput => return Err(PackageError::TooLarge),
            _ => return Err(PackageError::Malformed),
        }
        if consumed == 0 && written == 0 {
            if in_pos == in_len && more {
                continue;
            }
            return Err(PackageError::Malformed);
        }
    }
}

pub fn extract_verified_file(
    source: &dyn ReadAt,
    file: &VerifiedFile,
) -> Result<Vec<u8>, PackageError> {
    let data = inflate_entry(
        source,
        file.method,
        file.comp_size,
        file.uncomp_size,
        file.data_offset,
    )?;
    if data.len() != file.uncomp_size as usize || crc32(&data) != file.crc {
        return Err(PackageError::Verify);
    }
    Ok(data)
}

fn normalize_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let trimmed = lower.trim_end_matches(['.', ' ']);
    String::from(trimmed)
}

fn parse_file_role(app: &str, entry: &ZipEntry) -> Result<Option<String>, PackageError> {
    if entry.name.ends_with('/') {
        let dir_name = String::from(app) + "/";
        if entry.name == dir_name
            && entry.method == 0
            && entry.uncomp_size == 0
            && entry.comp_size == 0
            && entry.crc == 0
        {
            return Ok(None);
        }
        return Err(PackageError::Verify);
    }
    let Some((top, file)) = entry.name.split_once('/') else {
        return Err(PackageError::Verify);
    };
    if top != app
        || file.contains('/')
        || file.contains('\\')
        || file.is_empty()
        || file.len() > MAX_PACKAGE_FILE_NAME
    {
        return Err(PackageError::Verify);
    }
    if file == "." || file == ".." || file.starts_with('.') {
        return Err(PackageError::Verify);
    }
    if !file
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(PackageError::Verify);
    }
    let _ = entry.flags;
    Ok(Some(String::from(file)))
}

fn allowed_name(file: &str, icon_name: &str) -> bool {
    file == "manifest.json"
        || file == "app.bin"
        || file == icon_name
        || file == "README.md"
        || file == "device.json"
        || file == "plugin.js"
        || file == "config.json"
}

/// Opens, validates and verifies a release package without touching any target
/// plugin file. Title/icon comparisons use authoritative metadata only.
pub fn verify_package(
    source: &dyn ReadAt,
    file_size: u32,
    app: &str,
    version: &str,
    expected_title: Option<&str>,
    expected_icon: Option<&str>,
) -> Result<VerifiedPackage, PackageError> {
    let archive = open_zip(source, file_size)?;
    let mut names: Vec<Option<String>> = Vec::new();
    if names.try_reserve_exact(archive.entries.len()).is_err() {
        return Err(PackageError::Memory);
    }
    let mut normalized_seen: Vec<String> = Vec::new();
    let mut manifest_index: Option<usize> = None;
    let mut app_bin_index: Option<usize> = None;
    let mut file_names: Vec<String> = Vec::new();
    for (index, entry) in archive.entries.iter().enumerate() {
        let role = parse_file_role(app, entry)?;
        if let Some(file) = role {
            let norm = normalize_name(&file);
            if normalized_seen.iter().any(|n| n == &norm) {
                return Err(PackageError::Verify);
            }
            normalized_seen.push(norm);
            if file == "manifest.json" {
                if manifest_index.is_some() {
                    return Err(PackageError::Verify);
                }
                manifest_index = Some(index);
            }
            if file == "app.bin" {
                app_bin_index = Some(index);
            }
            file_names.push(file);
            names.push(Some(file_names.last().unwrap().clone()));
        } else {
            names.push(None);
        }
    }
    let manifest_index = manifest_index.ok_or(PackageError::Verify)?;
    let app_bin_index = app_bin_index.ok_or(PackageError::Verify)?;
    let manifest_entry = &archive.entries[manifest_index];
    if manifest_entry.uncomp_size as usize > MAX_MANIFEST_BYTES {
        return Err(PackageError::TooLarge);
    }
    let manifest_bytes = inflate_entry(
        source,
        manifest_entry.method,
        manifest_entry.comp_size,
        manifest_entry.uncomp_size,
        manifest_entry.data_offset,
    )?;
    if crc32(&manifest_bytes) != manifest_entry.crc {
        return Err(PackageError::Verify);
    }
    let manifest = manifest::parse_manifest(&manifest_bytes, "").ok_or(PackageError::Verify)?;
    if manifest.title.is_empty()
        || !manifest::package_id_matches(app, &manifest.id)
        || manifest.version != version
        || !manifest::valid_icon_name(&manifest.icon)
    {
        return Err(PackageError::Verify);
    }
    if let Some(expected) = expected_title {
        let a = manifest::sanitize_trimmed(&manifest.title, manifest::MAX_TITLE_BYTES);
        let b = manifest::sanitize_trimmed(expected, manifest::MAX_TITLE_BYTES);
        if a != b {
            return Err(PackageError::Verify);
        }
    }
    if let Some(expected) = expected_icon {
        if manifest.icon != expected {
            return Err(PackageError::Verify);
        }
    }
    let mut total_uncomp: usize = 0;
    for (index, entry) in archive.entries.iter().enumerate() {
        let Some(name) = names.get(index).and_then(|n| n.as_deref()) else {
            continue;
        };
        if !allowed_name(name, &manifest.icon) {
            return Err(PackageError::Verify);
        }
        if entry.uncomp_size as usize > MAX_PACKAGE_FILE_BYTES {
            return Err(PackageError::TooLarge);
        }
        total_uncomp = total_uncomp
            .checked_add(entry.uncomp_size as usize)
            .ok_or(PackageError::TooLarge)?;
        if total_uncomp > MAX_PACKAGE_TOTAL_BYTES {
            return Err(PackageError::TooLarge);
        }
        if name == "manifest.json" {
            continue;
        }
        let data = inflate_entry(
            source,
            entry.method,
            entry.comp_size,
            entry.uncomp_size,
            entry.data_offset,
        )?;
        if data.len() != entry.uncomp_size as usize || crc32(&data) != entry.crc {
            return Err(PackageError::Verify);
        }
        if index == app_bin_index && !manifest::validate_dsn1_slice(&data) {
            return Err(PackageError::Verify);
        }
    }
    let mut files: Vec<VerifiedFile> = Vec::new();
    if files.try_reserve_exact(archive.entries.len()).is_err() {
        return Err(PackageError::Memory);
    }
    for (index, entry) in archive.entries.iter().enumerate() {
        let Some(name) = names.get(index).and_then(|n| n.as_ref()) else {
            continue;
        };
        files.push(VerifiedFile {
            name: name.clone(),
            method: entry.method,
            crc: entry.crc,
            comp_size: entry.comp_size,
            uncomp_size: entry.uncomp_size,
            data_offset: entry.data_offset,
        });
    }
    Ok(VerifiedPackage { files })
}
