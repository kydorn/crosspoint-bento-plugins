//! Versioned, bounded startup snapshot cache for Bento Home's painted core:
//! plugin discovery (only fields entries/launch use), dashboard/current/shelves
//! from the Library CAT3 adapter + firmware recents, and the pulse-strip stats
//! fields. The snapshot is a self-correcting first-frame cache: fresh sources
//! are loaded after the cached frame and replace it if any painted core data
//! differs. Pure encode/decode only; the device edge does one bounded file read
//! and write in the app folder.

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::library::fnv1a;

use crate::adapter::{CurrentBook, HomeData, ShelfRow, Shelves};
use crate::discovery::{Discovery, MAX_PLUGIN_CANDIDATES, PluginCandidate, PluginKind};

pub const MAGIC: &[u8; 4] = b"BHCS";
pub const VERSION: u8 = 1;
pub const HEADER_BYTES: usize = 7;
pub const FOOTER_BYTES: usize = 8;
/// Hard cap for the encoded snapshot file. States larger than this are not
/// cached (the next launch falls back to the synchronous full load).
pub const MAX_SNAPSHOT_BYTES: usize = 12 * 1024;
pub const MAX_STRING_BYTES: usize = 512;
pub const MAX_CACHED_ROWS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CachedStats {
    #[default]
    Loading,
    Empty,
    Unavailable,
    Ready {
        streak: u32,
        minutes_today: u32,
        week_minutes: u32,
    },
}

/// Decoded cached core state. Discovery candidates carry only the fields
/// entries and launch use; unused manifest fields stay empty.
pub struct Decoded {
    pub discovery: Discovery,
    pub data: HomeData,
    pub stats: CachedStats,
    pub stats_loaded: bool,
}

pub struct Builder {
    out: Vec<u8>,
    ok: bool,
}

impl Builder {
    fn new() -> Builder {
        Builder {
            out: Vec::new(),
            ok: false,
        }
    }

    fn start(discovery: &Discovery) -> Builder {
        let mut b = Builder::new();
        if b.out
            .try_reserve_exact(HEADER_BYTES + FOOTER_BYTES)
            .is_err()
        {
            return b;
        }
        b.out.resize(HEADER_BYTES, 0);
        b.out[0..4].copy_from_slice(MAGIC);
        b.out[4] = VERSION;
        b.ok = true;
        b.discovery(discovery);
        b
    }

    fn need(&mut self, extra: usize) -> bool {
        if !self.ok {
            return false;
        }
        let Some(total) = self.out.len().checked_add(extra) else {
            self.ok = false;
            return false;
        };
        if total > MAX_SNAPSHOT_BYTES - FOOTER_BYTES {
            self.ok = false;
            return false;
        }
        if self.out.capacity() < total && self.out.try_reserve(extra).is_err() {
            self.ok = false;
            return false;
        }
        true
    }

    fn u8(&mut self, value: u8) {
        if self.need(1) {
            self.out.push(value);
        }
    }

    fn u16(&mut self, value: u16) {
        if self.need(2) {
            self.out.extend_from_slice(&value.to_le_bytes());
        }
    }

    fn u32(&mut self, value: u32) {
        if self.need(4) {
            self.out.extend_from_slice(&value.to_le_bytes());
        }
    }

    fn i32(&mut self, value: i32) {
        if self.need(4) {
            self.out.extend_from_slice(&value.to_le_bytes());
        }
    }

    fn u64(&mut self, value: u64) {
        if self.need(8) {
            self.out.extend_from_slice(&value.to_le_bytes());
        }
    }

    fn string(&mut self, text: &str) {
        if text.len() > MAX_STRING_BYTES || text.len() > u16::MAX as usize {
            self.ok = false;
            return;
        }
        self.u16(text.len() as u16);
        if self.need(text.len()) {
            self.out.extend_from_slice(text.as_bytes());
        }
    }

    fn optional_string(&mut self, text: Option<&str>) {
        match text {
            Some(text) => {
                self.u8(1);
                self.string(text);
            }
            None => self.u8(0),
        }
    }

    fn candidate(&mut self, candidate: &PluginCandidate) {
        self.u8(match candidate.kind {
            PluginKind::App => 0,
            PluginKind::Catalog => 1,
        });
        self.u64(candidate.id_hash);
        self.string(&candidate.dir);
        self.string(&candidate.label);
        self.string(&candidate.id_string);
        self.optional_string(candidate.icon_src.as_deref());
        self.optional_string(candidate.icon_cache.as_deref());
    }

    fn discovery(&mut self, discovery: &Discovery) {
        self.u8(u8::from(discovery.truncated));
        self.optional_candidate(discovery.library.as_ref());
        self.optional_candidate(discovery.reading_stats.as_ref());
        let count = discovery.plugins.len().min(MAX_PLUGIN_CANDIDATES);
        self.u16(count as u16);
        for plugin in discovery.plugins.iter().take(count) {
            self.candidate(plugin);
        }
    }

    fn optional_candidate(&mut self, candidate: Option<&PluginCandidate>) {
        match candidate {
            Some(candidate) => {
                self.u8(1);
                self.candidate(candidate);
            }
            None => self.u8(0),
        }
    }

    fn row(&mut self, row: &ShelfRow) {
        self.string(&row.path);
        self.string(&row.title);
        self.string(&row.author);
        self.string(&row.series);
        self.string(&row.badge);
        self.u8(match row.mark {
            dessen_data::library::ProgressMark::None => 0,
            dessen_data::library::ProgressMark::Percent => 1,
            dessen_data::library::ProgressMark::Read => 2,
        });
    }

    fn rows(&mut self, rows: &[ShelfRow]) {
        let count = rows.len().min(MAX_CACHED_ROWS);
        self.u8(count as u8);
        for row in rows.iter().take(count) {
            self.row(row);
        }
    }

    fn data(&mut self, data: &HomeData) {
        match data.current.as_ref() {
            Some(book) => {
                self.u8(1);
                self.string(&book.path);
                self.string(&book.title);
                self.string(&book.author);
                self.string(&book.series);
                self.i32(book.percent);
            }
            None => self.u8(0),
        }
        self.u8(u8::from(data.shelves.library_ready));
        self.rows(&data.shelves.added);
        self.rows(&data.shelves.recent);
        self.rows(&data.shelves.pinned);
    }

    fn stats(&mut self, stats: CachedStats, stats_loaded: bool) {
        self.u8(u8::from(stats_loaded));
        match stats {
            CachedStats::Loading => self.u8(0),
            CachedStats::Empty => self.u8(1),
            CachedStats::Unavailable => self.u8(2),
            CachedStats::Ready {
                streak,
                minutes_today,
                week_minutes,
            } => {
                self.u8(3);
                self.u32(streak);
                self.u32(minutes_today);
                self.u32(week_minutes);
            }
        }
    }

    fn finish(mut self) -> Option<Vec<u8>> {
        if !self.ok {
            return None;
        }
        let payload_len = self.out.len().checked_sub(HEADER_BYTES)?;
        if payload_len > u16::MAX as usize || self.out.len() + FOOTER_BYTES > MAX_SNAPSHOT_BYTES {
            return None;
        }
        self.out[5..7].copy_from_slice(&(payload_len as u16).to_le_bytes());
        let sum = fnv1a(&self.out);
        let mut out = self.out;
        if out.try_reserve_exact(FOOTER_BYTES).is_err() {
            return None;
        }
        out.extend_from_slice(&sum.to_le_bytes());
        Some(out)
    }
}

/// Starts an encoder with the discovery section, so a synchronous full load
/// can encode discovery before dropping it and append dashboard/stats later.
pub fn begin(discovery: &Discovery) -> Builder {
    Builder::start(discovery)
}

/// Appends the dashboard/current/shelves section to an open encoder.
pub fn append_data(builder: &mut Builder, data: &HomeData) {
    builder.data(data);
}

/// Finishes an encoder after the stats section, returning bounded bytes.
pub fn finish(mut builder: Builder, stats: CachedStats, stats_loaded: bool) -> Option<Vec<u8>> {
    builder.stats(stats, stats_loaded);
    builder.finish()
}

/// Encodes all sections at once (used by the post-frame fresh check).
pub fn encode(
    discovery: &Discovery,
    data: &HomeData,
    stats: CachedStats,
    stats_loaded: bool,
) -> Option<Vec<u8>> {
    let mut builder = Builder::start(discovery);
    builder.data(data);
    builder.stats(stats, stats_loaded);
    builder.finish()
}

pub fn fingerprint(bytes: &[u8]) -> u64 {
    fnv1a(bytes)
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
    end: usize,
}

impl<'a> Reader<'a> {
    fn u8(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.pos)?;
        if self.pos >= self.end {
            return None;
        }
        self.pos += 1;
        Some(byte)
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        if end > self.end {
            return None;
        }
        let slice = self.bytes.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        let b = self.take(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i32(&mut self) -> Option<i32> {
        self.u32().map(|value| value as i32)
    }

    fn u64(&mut self) -> Option<u64> {
        let b = self.take(8)?;
        Some(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn string(&mut self) -> Option<String> {
        let len = usize::from(self.u16()?);
        if len > MAX_STRING_BYTES {
            return None;
        }
        let bytes = self.take(len)?;
        let text = core::str::from_utf8(bytes).ok()?;
        let mut out = String::new();
        out.try_reserve_exact(len).ok()?;
        out.push_str(text);
        Some(out)
    }

    fn optional_string(&mut self) -> Option<Option<String>> {
        match self.u8()? {
            0 => Some(None),
            1 => Some(Some(self.string()?)),
            _ => None,
        }
    }

    fn candidate(&mut self) -> Option<PluginCandidate> {
        let kind = match self.u8()? {
            0 => PluginKind::App,
            1 => PluginKind::Catalog,
            _ => return None,
        };
        let id_hash = self.u64()?;
        let dir = self.string()?;
        let label = self.string()?;
        let id_string = self.string()?;
        let icon_src = self.optional_string()?;
        let icon_cache = self.optional_string()?;
        Some(PluginCandidate {
            folder: String::new(),
            dir,
            label,
            id_string,
            id_hash,
            manifest_id: String::new(),
            version: String::new(),
            icon_name: String::new(),
            icon_src,
            icon_cache,
            kind,
        })
    }

    fn optional_candidate(&mut self) -> Option<Option<PluginCandidate>> {
        match self.u8()? {
            0 => Some(None),
            1 => Some(Some(self.candidate()?)),
            _ => None,
        }
    }

    fn row(&mut self) -> Option<ShelfRow> {
        let path = self.string()?;
        let title = self.string()?;
        let author = self.string()?;
        let series = self.string()?;
        let badge = self.string()?;
        let mark = match self.u8()? {
            0 => dessen_data::library::ProgressMark::None,
            1 => dessen_data::library::ProgressMark::Percent,
            2 => dessen_data::library::ProgressMark::Read,
            _ => return None,
        };
        Some(ShelfRow {
            path,
            title,
            author,
            series,
            badge,
            mark,
        })
    }

    fn rows(&mut self) -> Option<Vec<ShelfRow>> {
        let count = usize::from(self.u8()?);
        if count > MAX_CACHED_ROWS {
            return None;
        }
        let mut rows = Vec::new();
        rows.try_reserve_exact(count).ok()?;
        for _ in 0..count {
            rows.push(self.row()?);
        }
        Some(rows)
    }

    fn data(&mut self) -> Option<HomeData> {
        let current = match self.u8()? {
            0 => None,
            1 => Some(CurrentBook {
                path: self.string()?,
                title: self.string()?,
                author: self.string()?,
                series: self.string()?,
                percent: self.i32()?,
            }),
            _ => return None,
        };
        let library_ready = match self.u8()? {
            0 => false,
            1 => true,
            _ => return None,
        };
        let added = self.rows()?;
        let recent = self.rows()?;
        let pinned = self.rows()?;
        Some(HomeData {
            current,
            shelves: Shelves {
                added,
                recent,
                pinned,
                library_ready,
            },
            degraded: !library_ready,
        })
    }

    fn stats(&mut self) -> Option<CachedStats> {
        let stats = match self.u8()? {
            0 => CachedStats::Loading,
            1 => CachedStats::Empty,
            2 => CachedStats::Unavailable,
            3 => CachedStats::Ready {
                streak: self.u32()?,
                minutes_today: self.u32()?,
                week_minutes: self.u32()?,
            },
            _ => return None,
        };
        Some(stats)
    }
}

/// Decodes a bounded snapshot; returns None on wrong magic/version, bad
/// length/checksum, truncated/trailing bytes, bad enum/bool values or
/// over-limit counts/strings so callers fall back to the synchronous load.
pub fn decode(bytes: &[u8]) -> Option<Decoded> {
    if bytes.len() < HEADER_BYTES + FOOTER_BYTES || bytes.len() > MAX_SNAPSHOT_BYTES {
        return None;
    }
    if &bytes[0..4] != MAGIC || bytes[4] != VERSION {
        return None;
    }
    let payload_len = u16::from_le_bytes([bytes[5], bytes[6]]) as usize;
    if bytes.len() != HEADER_BYTES + payload_len + FOOTER_BYTES {
        return None;
    }
    let body_end = HEADER_BYTES + payload_len;
    let stored = u64::from_le_bytes([
        bytes[body_end],
        bytes[body_end + 1],
        bytes[body_end + 2],
        bytes[body_end + 3],
        bytes[body_end + 4],
        bytes[body_end + 5],
        bytes[body_end + 6],
        bytes[body_end + 7],
    ]);
    if stored != fnv1a(&bytes[..body_end]) {
        return None;
    }
    let mut r = Reader {
        bytes,
        pos: HEADER_BYTES,
        end: body_end,
    };
    let truncated = match r.u8()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let library = r.optional_candidate()?;
    let reading_stats = r.optional_candidate()?;
    let count = usize::from(r.u16()?);
    if count > MAX_PLUGIN_CANDIDATES {
        return None;
    }
    let mut plugins = Vec::new();
    plugins.try_reserve_exact(count).ok()?;
    for _ in 0..count {
        plugins.push(r.candidate()?);
    }
    let discovery = Discovery {
        library,
        reading_stats,
        plugins,
        truncated,
    };
    let data = r.data()?;
    let stats_loaded = match r.u8()? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let stats = r.stats()?;
    if r.pos != r.end {
        return None;
    }
    Some(Decoded {
        discovery,
        data,
        stats,
        stats_loaded,
    })
}
