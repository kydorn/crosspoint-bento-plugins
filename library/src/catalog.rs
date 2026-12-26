//! The plugin-owned library catalogue: fixed-size book records written to
//! app-folder shards, a small meta file, and cached sort permutations and
//! group-start maps. Pure encoding and sorting logic; `device` supplies the
//! ranged storage and the EPUB scanner.
//!
//! Memory is bounded by building one sort order at a time with compact
//! 8-byte folded-key prefixes (plus a 64-bit full-key hash) and reading full
//! records only to resolve rare prefix collisions or series-volume ties.

use alloc::string::String;
use alloc::vec::Vec;

use crate::config::{TAB_AUTHOR, TAB_SERIES, TAB_TITLE};
use crate::series;
use crate::text;

pub const SLOT_BYTES: usize = 1600;
pub const SLOTS_PER_SHARD: u16 = 8;
pub const SHARD_BYTES: usize = SLOT_BYTES * SLOTS_PER_SHARD as usize;
pub const META_BYTES: usize = 32;
pub const MAX_PATH_BYTES: usize = 511;
pub const MAX_FIELD_BYTES: usize = 255;
pub const MAX_INDEX_BYTES: usize = 24;
const MAX_KEY_BYTES: usize = 256;

const META_MAGIC: &[u8; 4] = b"CAT2";
const META_VERSION: u8 = 2;
const PATH_OFF: usize = 32;
const NAME_OFF: usize = PATH_OFF + MAX_PATH_BYTES;
const TITLE_OFF: usize = NAME_OFF + MAX_FIELD_BYTES;
const AUTHOR_OFF: usize = TITLE_OFF + MAX_FIELD_BYTES;
const SERIES_OFF: usize = AUTHOR_OFF + MAX_FIELD_BYTES;
const INDEX_OFF: usize = SERIES_OFF + MAX_FIELD_BYTES;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CatalogMeta {
    pub book_count: u16,
    pub next_first_seen: u32,
    pub tree_hash: u64,
}

pub fn encode_meta(meta: &CatalogMeta, out: &mut [u8; META_BYTES]) {
    out.fill(0);
    out[0..4].copy_from_slice(META_MAGIC);
    out[4] = META_VERSION;
    out[8..10].copy_from_slice(&meta.book_count.to_le_bytes());
    out[12..16].copy_from_slice(&meta.next_first_seen.to_le_bytes());
    out[16..24].copy_from_slice(&meta.tree_hash.to_le_bytes());
}

pub fn decode_meta(bytes: &[u8]) -> Option<CatalogMeta> {
    if bytes.len() < META_BYTES || &bytes[0..4] != META_MAGIC || bytes[4] != META_VERSION {
        return None;
    }
    Some(CatalogMeta {
        book_count: u16::from_le_bytes([bytes[8], bytes[9]]),
        next_first_seen: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
        tree_hash: u64::from_le_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ]),
    })
}

pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

/// Stable path identity used by recents and catalogue shards.
pub fn path_hash(path: &str) -> u64 {
    nonempty_hash(fnv1a(path.as_bytes()))
}

fn nonempty_hash(hash: u64) -> u64 {
    if hash == 0 { 1 } else { hash }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub path: String,
    pub name: String,
    pub title: String,
    pub author: String,
    pub series: String,
    pub series_index: String,
    pub path_hash: u64,
    pub first_seen: u32,
    pub file_size: u32,
}

impl Book {
    pub fn display_title(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else if !self.name.is_empty() {
            &self.name
        } else {
            "(untitled)"
        }
    }
}

pub fn encode_slot(book: &Book, out: &mut [u8]) {
    if out.len() < SLOT_BYTES {
        return;
    }
    out[..SLOT_BYTES].fill(0);
    let path = series::clamp_utf8(&book.path, MAX_PATH_BYTES).as_bytes();
    let name = series::clamp_utf8(&book.name, MAX_FIELD_BYTES).as_bytes();
    let title = series::clamp_utf8(series::trim_ascii(&book.title), MAX_FIELD_BYTES).as_bytes();
    let author = series::clamp_utf8(series::trim_ascii(&book.author), MAX_FIELD_BYTES).as_bytes();
    let series_name =
        series::clamp_utf8(series::trim_ascii(&book.series), MAX_FIELD_BYTES).as_bytes();
    let (series_name, series_index) = if series_name.is_empty() {
        (&[][..], &[][..])
    } else {
        (
            series_name,
            series::clamp_utf8(series::trim_ascii(&book.series_index), MAX_INDEX_BYTES).as_bytes(),
        )
    };
    out[0] = 1;
    out[1] = name.len() as u8;
    out[2] = title.len() as u8;
    out[3] = author.len() as u8;
    out[4] = series_name.len() as u8;
    out[5] = series_index.len() as u8;
    out[6..8].copy_from_slice(&(path.len() as u16).to_le_bytes());
    out[8..16].copy_from_slice(&book.path_hash.to_le_bytes());
    out[16..20].copy_from_slice(&book.first_seen.to_le_bytes());
    out[20..24].copy_from_slice(&book.file_size.to_le_bytes());
    out[PATH_OFF..PATH_OFF + path.len()].copy_from_slice(path);
    out[NAME_OFF..NAME_OFF + name.len()].copy_from_slice(name);
    out[TITLE_OFF..TITLE_OFF + title.len()].copy_from_slice(title);
    out[AUTHOR_OFF..AUTHOR_OFF + author.len()].copy_from_slice(author);
    out[SERIES_OFF..SERIES_OFF + series_name.len()].copy_from_slice(series_name);
    out[INDEX_OFF..INDEX_OFF + series_index.len()].copy_from_slice(series_index);
}

pub fn decode_slot(bytes: &[u8]) -> Option<Book> {
    if bytes.len() < SLOT_BYTES || bytes[0] != 1 {
        return None;
    }
    let name_len = usize::from(bytes[1]).min(MAX_FIELD_BYTES);
    let title_len = usize::from(bytes[2]).min(MAX_FIELD_BYTES);
    let author_len = usize::from(bytes[3]).min(MAX_FIELD_BYTES);
    let series_len = usize::from(bytes[4]).min(MAX_FIELD_BYTES);
    let index_len = usize::from(bytes[5]).min(MAX_INDEX_BYTES);
    let path_len = usize::from(u16::from_le_bytes([bytes[6], bytes[7]])).min(MAX_PATH_BYTES);
    Some(Book {
        path: String::from_utf8_lossy(&bytes[PATH_OFF..PATH_OFF + path_len]).into_owned(),
        name: String::from_utf8_lossy(&bytes[NAME_OFF..NAME_OFF + name_len]).into_owned(),
        title: String::from_utf8_lossy(&bytes[TITLE_OFF..TITLE_OFF + title_len]).into_owned(),
        author: String::from_utf8_lossy(&bytes[AUTHOR_OFF..AUTHOR_OFF + author_len]).into_owned(),
        series: String::from_utf8_lossy(&bytes[SERIES_OFF..SERIES_OFF + series_len]).into_owned(),
        series_index: String::from_utf8_lossy(&bytes[INDEX_OFF..INDEX_OFF + index_len])
            .into_owned(),
        path_hash: u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]),
        first_seen: u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
        file_size: u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]),
    })
}

pub fn slot_path_hash(bytes: &[u8]) -> Option<u64> {
    if bytes.len() < SLOT_BYTES || bytes[0] != 1 {
        return None;
    }
    Some(u64::from_le_bytes([
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
    ]))
}

/// Borrowed view into one encoded slot, avoiding the full String decode on
/// the order-building hot path.
#[derive(Clone, Copy)]
pub struct SlotView<'a> {
    bytes: &'a [u8],
}

impl<'a> SlotView<'a> {
    pub fn parse(bytes: &'a [u8]) -> Option<SlotView<'a>> {
        if bytes.len() < SLOT_BYTES || bytes[0] != 1 {
            return None;
        }
        Some(SlotView {
            bytes: &bytes[..SLOT_BYTES],
        })
    }

    fn field_len(&self, at: usize, max: usize) -> usize {
        usize::from(self.bytes[at]).min(max)
    }

    fn path_len(&self) -> usize {
        usize::from(u16::from_le_bytes([self.bytes[6], self.bytes[7]])).min(MAX_PATH_BYTES)
    }

    fn bytes_at(&self, start: usize, len: usize) -> &'a [u8] {
        &self.bytes[start..start + len]
    }

    fn text_at(&self, start: usize, len: usize) -> &'a str {
        core::str::from_utf8(self.bytes_at(start, len)).unwrap_or("")
    }

    pub fn path(&self) -> &'a str {
        self.text_at(PATH_OFF, self.path_len())
    }

    pub fn name(&self) -> &'a str {
        self.text_at(NAME_OFF, self.field_len(1, MAX_FIELD_BYTES))
    }

    pub fn title(&self) -> &'a str {
        self.text_at(TITLE_OFF, self.field_len(2, MAX_FIELD_BYTES))
    }

    pub fn author(&self) -> &'a str {
        self.text_at(AUTHOR_OFF, self.field_len(3, MAX_FIELD_BYTES))
    }

    pub fn series(&self) -> &'a str {
        self.text_at(SERIES_OFF, self.field_len(4, MAX_FIELD_BYTES))
    }

    pub fn series_index(&self) -> &'a str {
        self.text_at(INDEX_OFF, self.field_len(5, MAX_INDEX_BYTES))
    }

    pub fn first_seen(&self) -> u32 {
        u32::from_le_bytes([
            self.bytes[16],
            self.bytes[17],
            self.bytes[18],
            self.bytes[19],
        ])
    }

    pub fn display_title(&self) -> &'a str {
        let title = self.title();
        if !title.is_empty() {
            title
        } else {
            let name = self.name();
            if !name.is_empty() { name } else { "(untitled)" }
        }
    }
}

pub fn slot_path_matches(bytes: &[u8], path: &str) -> bool {
    SlotView::parse(bytes).is_some_and(|view| view.path() == path)
}

/// Search match against one borrowed slot, in the same title/author/series
/// order as the library search. `needle` is already folded.
pub fn slot_matches_query(book: &SlotView<'_>, needle: &[u8]) -> bool {
    let title = text::fold(book.display_title());
    if text::matches_query(title.as_bytes(), needle) {
        return true;
    }
    let author = text::fold(book.author());
    if text::matches_query(author.as_bytes(), needle) {
        return true;
    }
    if !book.series().is_empty() {
        let series = text::fold(book.series());
        if text::matches_query(series.as_bytes(), needle) {
            return true;
        }
    }
    false
}

/// Inverts the little-endian u16 order permutation into ordinal -> row
/// ranks (`2 * n` bytes, fallibly reserved). Returns false on a short,
/// long, out-of-range or duplicate-entry permutation, or allocation failure.
pub fn build_rank_map(perm: &[u8], n: u16, out: &mut Vec<u16>) -> bool {
    out.clear();
    let count = usize::from(n);
    if perm.len() != count * 2 {
        return false;
    }
    if out.try_reserve_exact(count).is_err() {
        return false;
    }
    out.resize(count, u16::MAX);
    for row in 0..count {
        let at = row * 2;
        let ordinal = u16::from_le_bytes([perm[at], perm[at + 1]]);
        let ordinal = usize::from(ordinal);
        if ordinal >= count || out[ordinal] != u16::MAX {
            out.clear();
            return false;
        }
        out[ordinal] = row as u16;
    }
    true
}

// ------------------------------------------------------------------ orders --

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortOrder {
    RecentAsc,
    RecentDesc,
    TitleAsc,
    TitleDesc,
    AuthorAsc,
    AuthorDesc,
    SeriesAsc,
    SeriesDesc,
}

impl SortOrder {
    pub fn for_tab(tab: u8, descending_mask: u8) -> SortOrder {
        let desc = (descending_mask & (1 << tab)) != 0;
        match tab {
            TAB_TITLE => {
                if desc {
                    SortOrder::TitleDesc
                } else {
                    SortOrder::TitleAsc
                }
            }
            TAB_AUTHOR => {
                if desc {
                    SortOrder::AuthorDesc
                } else {
                    SortOrder::AuthorAsc
                }
            }
            TAB_SERIES => {
                if desc {
                    SortOrder::SeriesDesc
                } else {
                    SortOrder::SeriesAsc
                }
            }
            _ => {
                if desc {
                    SortOrder::RecentDesc
                } else {
                    SortOrder::RecentAsc
                }
            }
        }
    }

    pub fn is_descending(self) -> bool {
        matches!(
            self,
            SortOrder::RecentDesc
                | SortOrder::TitleDesc
                | SortOrder::AuthorDesc
                | SortOrder::SeriesDesc
        )
    }

    pub fn tab(self) -> u8 {
        match self {
            SortOrder::RecentAsc | SortOrder::RecentDesc => crate::config::TAB_RECENT,
            SortOrder::TitleAsc | SortOrder::TitleDesc => TAB_TITLE,
            SortOrder::AuthorAsc | SortOrder::AuthorDesc => TAB_AUTHOR,
            SortOrder::SeriesAsc | SortOrder::SeriesDesc => TAB_SERIES,
        }
    }

    pub fn perm_suffix(self) -> &'static [u8] {
        match self {
            SortOrder::RecentAsc => b"/cat-recent-asc",
            SortOrder::RecentDesc => b"/cat-recent-desc",
            SortOrder::TitleAsc => b"/cat-title-asc",
            SortOrder::TitleDesc => b"/cat-title-desc",
            SortOrder::AuthorAsc => b"/cat-author-asc",
            SortOrder::AuthorDesc => b"/cat-author-desc",
            SortOrder::SeriesAsc => b"/cat-series-asc",
            SortOrder::SeriesDesc => b"/cat-series-desc",
        }
    }
}

pub fn group_suffix(tab: u8, descending: bool) -> &'static [u8] {
    match (tab, descending) {
        (TAB_TITLE, false) => b"/cat-groups-title-asc",
        (TAB_TITLE, true) => b"/cat-groups-title-desc",
        (TAB_AUTHOR, false) => b"/cat-groups-author-asc",
        (TAB_AUTHOR, true) => b"/cat-groups-author-desc",
        (TAB_SERIES, false) => b"/cat-groups-series-asc",
        (TAB_SERIES, true) => b"/cat-groups-series-desc",
        _ => b"",
    }
}

// ------------------------------------------------------------------- keys --

fn author_sort_key(author: &str) -> Vec<u8> {
    let folded = text::fold(series::trim_ascii(author));
    if folded.is_empty() {
        return Vec::new();
    }
    let Some(last_space) = folded.rfind(' ') else {
        return folded.into_bytes();
    };
    if last_space + 1 >= folded.len() {
        return folded.into_bytes();
    }
    let mut key = Vec::with_capacity(folded.len());
    key.extend_from_slice(&folded.as_bytes()[last_space + 1..]);
    key.push(b' ');
    key.extend_from_slice(&folded.as_bytes()[..last_space]);
    key
}

pub fn author_group_key(author: &str) -> Vec<u8> {
    author_sort_key(author)
}

fn key_for_book(book: &SlotView<'_>, kind: u8) -> Option<Vec<u8>> {
    match kind {
        TAB_TITLE => {
            let folded = text::fold(book.display_title());
            if folded.is_empty() {
                None
            } else {
                Some(folded.into_bytes())
            }
        }
        TAB_AUTHOR => {
            let key = author_sort_key(book.author());
            if key.is_empty() { None } else { Some(key) }
        }
        TAB_SERIES => {
            let name = series::trim_ascii(book.series());
            if name.is_empty() {
                None
            } else {
                let folded = text::fold(name);
                if folded.is_empty() {
                    None
                } else {
                    Some(folded.into_bytes())
                }
            }
        }
        _ => None,
    }
}

fn prefix8(key: &[u8]) -> [u8; 8] {
    let mut out = [0u8; 8];
    let n = key.len().min(8);
    out[..n].copy_from_slice(&key[..n]);
    out
}

fn chunk8(key: &[u8], offset: usize) -> [u8; 8] {
    let mut out = [0u8; 8];
    if offset < key.len() {
        let n = (key.len() - offset).min(8);
        out[..n].copy_from_slice(&key[offset..offset + n]);
    }
    out
}

const NONE_KEY: [u8; 8] = [0xFF; 8];
const NO_VOLUME: i32 = i32::MAX;

pub trait BookLookup {
    fn slot(&mut self, ordinal: u16) -> Option<&[u8]>;
}

pub trait CatalogWriter {
    fn write_perm(&mut self, order: SortOrder, bytes: &[u8]) -> bool;
    fn write_groups(&mut self, tab: u8, descending: bool, groups: &[u16]) -> bool;
}

fn load_keys<L: BookLookup>(
    n: u16,
    kind: u8,
    lookup: &mut L,
    keys: &mut Vec<u8>,
    hashes: &mut Vec<u64>,
) -> bool {
    let count = usize::from(n);
    keys.clear();
    hashes.clear();
    if keys.try_reserve_exact(count * 8).is_err() || hashes.try_reserve_exact(count).is_err() {
        return false;
    }
    for ordinal in 0..n {
        let key = {
            let Some(slot) = lookup.slot(ordinal) else {
                return false;
            };
            let Some(book) = SlotView::parse(slot) else {
                return false;
            };
            key_for_book(&book, kind)
        };
        match key {
            Some(key) => {
                keys.extend_from_slice(&prefix8(&key));
                hashes.push(nonempty_hash(fnv1a(&key)));
            }
            None => {
                keys.extend_from_slice(&NONE_KEY);
                hashes.push(0);
            }
        }
    }
    true
}

fn key_at(keys: &[u8], ordinal: u16) -> &[u8] {
    let at = usize::from(ordinal) * 8;
    &keys[at..at + 8]
}

fn sort_by_keys(order: &mut [u16], keys: &[u8]) {
    order.sort_unstable_by(|&a, &b| key_at(keys, a).cmp(key_at(keys, b)).then(a.cmp(&b)));
}

fn refine_slice<L: BookLookup>(
    order: &mut [u16],
    keys: &mut [u8],
    hashes: &[u64],
    kind: u8,
    lookup: &mut L,
    offset: usize,
) -> bool {
    let mut run_start = 0usize;
    while run_start < order.len() {
        let first_key = key_at(keys, order[run_start]);
        let mut run_end = run_start + 1;
        while run_end < order.len() && key_at(keys, order[run_end]) == first_key {
            run_end += 1;
        }
        if run_end - run_start > 1 && offset < MAX_KEY_BYTES {
            let first_hash = hashes[usize::from(order[run_start])];
            let same_hash = order[run_start..run_end]
                .iter()
                .all(|&ordinal| hashes[usize::from(ordinal)] == first_hash);
            if !same_hash {
                for &ordinal in &order[run_start..run_end] {
                    let full = {
                        let Some(slot) = lookup.slot(ordinal) else {
                            return false;
                        };
                        let Some(book) = SlotView::parse(slot) else {
                            return false;
                        };
                        key_for_book(&book, kind).unwrap_or_default()
                    };
                    let chunk = chunk8(&full, offset);
                    let at = usize::from(ordinal) * 8;
                    keys[at..at + 8].copy_from_slice(&chunk);
                }
                let slice = &mut order[run_start..run_end];
                slice.sort_unstable_by(|&a, &b| {
                    key_at(keys, a).cmp(key_at(keys, b)).then(a.cmp(&b))
                });
                if !refine_slice(slice, keys, hashes, kind, lookup, offset + 8) {
                    return false;
                }
            }
        }
        run_start = run_end;
    }
    true
}

fn refine_order<L: BookLookup>(
    order: &mut [u16],
    keys: &mut [u8],
    hashes: &[u64],
    kind: u8,
    lookup: &mut L,
) -> bool {
    refine_slice(order, keys, hashes, kind, lookup, 8)
}

fn title_groups_from_prefix(order: &[u16], keys: &[u8]) -> Option<Vec<u16>> {
    let mut groups = Vec::new();
    if groups.try_reserve_exact(order.len()).is_err() {
        return None;
    }
    let mut previous: Option<u32> = None;
    for (row, &ordinal) in order.iter().enumerate() {
        let initial = text::folded_group_initial(key_at(keys, ordinal));
        if previous != Some(initial) {
            groups.push(row as u16);
            previous = Some(initial);
        }
    }
    Some(groups)
}

fn groups_from_hashes(order: &[u16], hashes: &[u64]) -> Option<Vec<u16>> {
    let mut groups = Vec::new();
    if groups.try_reserve_exact(order.len()).is_err() {
        return None;
    }
    let mut previous: Option<u64> = None;
    for (row, &ordinal) in order.iter().enumerate() {
        let hash = hashes[usize::from(ordinal)];
        if previous != Some(hash) {
            groups.push(row as u16);
            previous = Some(hash);
        }
    }
    Some(groups)
}

fn descending_groups_from_asc(groups: &[u16], n: u16) -> Option<Vec<u16>> {
    let count = usize::from(n);
    let mut out = Vec::new();
    if out.try_reserve_exact(groups.len()).is_err() {
        return None;
    }
    let mut group_end = count;
    let mut row = 0usize;
    for &start in groups.iter().rev() {
        let start = usize::from(start);
        out.push(row as u16);
        row += group_end.saturating_sub(start);
        group_end = start;
    }
    Some(out)
}

fn tie_author(order: &mut [u16], hashes: &[u64], title_rank: &[u16]) {
    let mut start = 0usize;
    while start < order.len() {
        let hash = hashes[usize::from(order[start])];
        let mut end = start + 1;
        while end < order.len() && hashes[usize::from(order[end])] == hash {
            end += 1;
        }
        if end - start > 1 {
            order[start..end].sort_unstable_by(|&a, &b| {
                title_rank[usize::from(a)]
                    .cmp(&title_rank[usize::from(b)])
                    .then(a.cmp(&b))
            });
        }
        start = end;
    }
}

fn volume_of(book: &SlotView<'_>) -> i32 {
    if series::trim_ascii(book.series()).is_empty() {
        NO_VOLUME
    } else {
        series::parse_series_index(series::trim_ascii(book.series_index())).unwrap_or(NO_VOLUME)
    }
}

fn tie_series<L: BookLookup>(
    order: &mut [u16],
    hashes: &[u64],
    title_rank: &[u16],
    lookup: &mut L,
    series_volumes: &mut [i32],
) -> bool {
    let mut pairs: Vec<(i32, u16)> = Vec::new();
    let mut start = 0usize;
    while start < order.len() {
        let hash = hashes[usize::from(order[start])];
        let mut end = start + 1;
        while end < order.len() && hashes[usize::from(order[end])] == hash {
            end += 1;
        }
        if end - start > 1 {
            let len = end - start;
            pairs.clear();
            if pairs.try_reserve_exact(len).is_err() {
                return false;
            }
            for &ordinal in &order[start..end] {
                let volume = {
                    let Some(slot) = lookup.slot(ordinal) else {
                        return false;
                    };
                    let Some(book) = SlotView::parse(slot) else {
                        return false;
                    };
                    volume_of(&book)
                };
                series_volumes[usize::from(ordinal)] = volume;
                pairs.push((volume, ordinal));
            }
            pairs.sort_unstable_by(|&(va, a), &(vb, b)| {
                va.cmp(&vb)
                    .then(title_rank[usize::from(a)].cmp(&title_rank[usize::from(b)]))
                    .then(a.cmp(&b))
            });
            for (slot, &(_, ordinal)) in pairs.iter().enumerate() {
                order[start + slot] = ordinal;
            }
        }
        start = end;
    }
    true
}

fn series_desc_order_and_groups(
    asc: &[u16],
    groups: &[u16],
    series_volumes: &[i32],
) -> Option<(Vec<u16>, Vec<u16>)> {
    let count = asc.len();
    let mut desc = Vec::new();
    if desc.try_reserve_exact(count).is_err() {
        return None;
    }
    let mut desc_groups = Vec::new();
    if desc_groups.try_reserve_exact(groups.len()).is_err() {
        return None;
    }
    for group_index in (0..groups.len()).rev() {
        let start = usize::from(groups[group_index]);
        let end = if group_index + 1 < groups.len() {
            usize::from(groups[group_index + 1])
        } else {
            count
        };
        if start > end || end > count {
            return None;
        }
        desc_groups.push(desc.len() as u16);
        let len = end - start;
        if len == 0 {
            continue;
        }
        if len == 1 {
            desc.push(asc[start]);
            continue;
        }
        let mut numbered_end = len;
        for (offset, &ordinal) in asc[start..end].iter().enumerate() {
            if *series_volumes.get(usize::from(ordinal))? == NO_VOLUME {
                numbered_end = offset;
                break;
            }
        }
        let mut run_end = numbered_end;
        while run_end > 0 {
            let volume = *series_volumes.get(usize::from(asc[start + run_end - 1]))?;
            let mut run_start = run_end - 1;
            while run_start > 0
                && *series_volumes.get(usize::from(asc[start + run_start - 1]))? == volume
            {
                run_start -= 1;
            }
            desc.extend_from_slice(&asc[start + run_start..start + run_end]);
            run_end = run_start;
        }
        desc.extend_from_slice(&asc[start + numbered_end..end]);
    }
    Some((desc, desc_groups))
}

fn write_order_perm<W: CatalogWriter>(writer: &mut W, order: SortOrder, ordinals: &[u16]) -> bool {
    if ordinals.is_empty() {
        return true;
    }
    let mut bytes = Vec::new();
    if bytes.try_reserve_exact(ordinals.len() * 2).is_err() {
        return false;
    }
    for &ordinal in ordinals {
        bytes.extend_from_slice(&ordinal.to_le_bytes());
    }
    writer.write_perm(order, &bytes)
}

fn fill_order(order: &mut Vec<u16>, n: u16) -> bool {
    order.clear();
    if order.try_reserve_exact(usize::from(n)).is_err() {
        return false;
    }
    order.extend(0..n);
    true
}

/// Builds and writes every permutation and group-start map for the catalogue.
pub fn build_orders_and_store<L: BookLookup, W: CatalogWriter>(
    n: u16,
    lookup: &mut L,
    writer: &mut W,
) -> bool {
    let count = usize::from(n);

    // Recent arrival (first-seen) order.
    let mut first_seen: Vec<u32> = Vec::new();
    if first_seen.try_reserve_exact(count).is_err() {
        return false;
    }
    for ordinal in 0..n {
        let seen = {
            let Some(slot) = lookup.slot(ordinal) else {
                return false;
            };
            let Some(book) = SlotView::parse(slot) else {
                return false;
            };
            book.first_seen()
        };
        first_seen.push(seen);
    }
    let mut order: Vec<u16> = Vec::new();
    if !fill_order(&mut order, n) {
        return false;
    }
    order.sort_unstable_by(|&a, &b| {
        first_seen[usize::from(a)]
            .cmp(&first_seen[usize::from(b)])
            .then(a.cmp(&b))
    });
    if !write_order_perm(writer, SortOrder::RecentAsc, &order) {
        return false;
    }
    order.reverse();
    if !write_order_perm(writer, SortOrder::RecentDesc, &order) {
        return false;
    }
    drop(order);
    drop(first_seen);

    // Title order: the ascending order is the tie-break rank for the other
    // alphabetical tabs, as in the firmware's record-ordinal tie-break.
    let mut keys: Vec<u8> = Vec::new();
    let mut hashes: Vec<u64> = Vec::new();
    if !load_keys(n, TAB_TITLE, lookup, &mut keys, &mut hashes) {
        return false;
    }
    let mut order: Vec<u16> = Vec::new();
    if !fill_order(&mut order, n) {
        return false;
    }
    sort_by_keys(&mut order, &keys);
    // Group initials depend only on the first bytes of the folded title, so
    // refining within an equal-prefix run cannot change these start rows.
    let Some(title_groups) = title_groups_from_prefix(&order, &keys) else {
        return false;
    };
    if !refine_order(&mut order, &mut keys, &hashes, TAB_TITLE, lookup) {
        return false;
    }
    let mut title_rank: Vec<u16> = Vec::new();
    if title_rank.try_reserve_exact(count).is_err() {
        return false;
    }
    title_rank.resize(count, 0);
    for (row, &ordinal) in order.iter().enumerate() {
        title_rank[usize::from(ordinal)] = row as u16;
    }
    if !write_order_perm(writer, SortOrder::TitleAsc, &order)
        || !writer.write_groups(TAB_TITLE, false, &title_groups)
    {
        return false;
    }
    let Some(desc_groups) = descending_groups_from_asc(&title_groups, n) else {
        return false;
    };
    order.reverse();
    if !write_order_perm(writer, SortOrder::TitleDesc, &order)
        || !writer.write_groups(TAB_TITLE, true, &desc_groups)
    {
        return false;
    }
    drop(keys);
    drop(hashes);
    drop(order);
    drop(title_groups);
    drop(desc_groups);

    // Author order, with equal authors (including the empty author) ordered
    // by title rank and descending order reversed.
    let mut keys: Vec<u8> = Vec::new();
    let mut hashes: Vec<u64> = Vec::new();
    if !load_keys(n, TAB_AUTHOR, lookup, &mut keys, &mut hashes) {
        return false;
    }
    let mut order: Vec<u16> = Vec::new();
    if !fill_order(&mut order, n) {
        return false;
    }
    sort_by_keys(&mut order, &keys);
    if !refine_order(&mut order, &mut keys, &hashes, TAB_AUTHOR, lookup) {
        return false;
    }
    drop(keys);
    tie_author(&mut order, &hashes, &title_rank);
    let Some(author_groups) = groups_from_hashes(&order, &hashes) else {
        return false;
    };
    drop(hashes);
    if !write_order_perm(writer, SortOrder::AuthorAsc, &order)
        || !writer.write_groups(TAB_AUTHOR, false, &author_groups)
    {
        return false;
    }
    let Some(desc_groups) = descending_groups_from_asc(&author_groups, n) else {
        return false;
    };
    order.reverse();
    if !write_order_perm(writer, SortOrder::AuthorDesc, &order)
        || !writer.write_groups(TAB_AUTHOR, true, &desc_groups)
    {
        return false;
    }
    drop(order);
    drop(author_groups);
    drop(desc_groups);

    // Series order: name first, then volume, unnumbered volumes last in each
    // group; descending reverses groups and volumes but keeps unnumbered
    // volumes last inside each group.
    let mut keys: Vec<u8> = Vec::new();
    let mut hashes: Vec<u64> = Vec::new();
    if !load_keys(n, TAB_SERIES, lookup, &mut keys, &mut hashes) {
        return false;
    }
    let mut order: Vec<u16> = Vec::new();
    if !fill_order(&mut order, n) {
        return false;
    }
    sort_by_keys(&mut order, &keys);
    if !refine_order(&mut order, &mut keys, &hashes, TAB_SERIES, lookup) {
        return false;
    }
    drop(keys);
    let Some(series_groups) = groups_from_hashes(&order, &hashes) else {
        return false;
    };
    let mut series_volumes: Vec<i32> = Vec::new();
    if series_volumes.try_reserve_exact(count).is_err() {
        return false;
    }
    series_volumes.resize(count, NO_VOLUME);
    if !tie_series(
        &mut order,
        &hashes,
        &title_rank,
        lookup,
        &mut series_volumes,
    ) {
        return false;
    }
    drop(hashes);
    drop(title_rank);
    if !write_order_perm(writer, SortOrder::SeriesAsc, &order)
        || !writer.write_groups(TAB_SERIES, false, &series_groups)
    {
        return false;
    }
    let Some((desc, desc_groups)) =
        series_desc_order_and_groups(&order, &series_groups, &series_volumes)
    else {
        return false;
    };
    drop(order);
    drop(series_groups);
    drop(series_volumes);
    write_order_perm(writer, SortOrder::SeriesDesc, &desc)
        && writer.write_groups(TAB_SERIES, true, &desc_groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    struct Lookup {
        slots: Vec<u8>,
        count: u16,
    }

    impl Lookup {
        fn new(books: &[Book]) -> Lookup {
            let mut slots = vec![0u8; books.len() * SLOT_BYTES];
            for (i, book) in books.iter().enumerate() {
                encode_slot(book, &mut slots[i * SLOT_BYTES..(i + 1) * SLOT_BYTES]);
            }
            Lookup {
                slots,
                count: books.len() as u16,
            }
        }
    }

    impl BookLookup for Lookup {
        fn slot(&mut self, ordinal: u16) -> Option<&[u8]> {
            if ordinal >= self.count {
                return None;
            }
            let at = usize::from(ordinal) * SLOT_BYTES;
            self.slots.get(at..at + SLOT_BYTES)
        }
    }

    #[derive(Default)]
    struct Capture {
        perms: Vec<(SortOrder, Vec<u16>)>,
        groups: Vec<(u8, bool, Vec<u16>)>,
    }

    impl CatalogWriter for Capture {
        fn write_perm(&mut self, order: SortOrder, bytes: &[u8]) -> bool {
            let values = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            self.perms.push((order, values));
            true
        }

        fn write_groups(&mut self, tab: u8, descending: bool, groups: &[u16]) -> bool {
            self.groups.push((tab, descending, groups.to_vec()));
            true
        }
    }

    fn book(name: &str, title: &str, author: &str, series: &str, index: &str, first: u32) -> Book {
        Book {
            path: alloc::format!("/books/{name}"),
            name: String::from(name),
            title: String::from(title),
            author: String::from(author),
            series: String::from(series),
            series_index: String::from(index),
            path_hash: path_hash(&alloc::format!("/books/{name}")),
            first_seen: first,
            file_size: 0,
        }
    }

    #[test]
    fn slot_round_trip_and_meta() {
        let book = book(
            "a.epub",
            "Lantern Coast",
            "Rowan Hale",
            "The Expanse",
            "2.5",
            7,
        );
        let mut slot = [0u8; SLOT_BYTES];
        encode_slot(&book, &mut slot);
        let decoded = decode_slot(&slot).unwrap();
        assert_eq!(decoded.path, "/books/a.epub");
        assert_eq!(decoded.title, "Lantern Coast");
        assert_eq!(decoded.author, "Rowan Hale");
        assert_eq!(decoded.series, "The Expanse");
        assert_eq!(decoded.series_index, "2.5");
        assert_eq!(decoded.first_seen, 7);
        assert_eq!(slot_path_hash(&slot), Some(book.path_hash));
        let view = SlotView::parse(&slot).unwrap();
        assert_eq!(view.path(), "/books/a.epub");
        assert_eq!(view.title(), "Lantern Coast");
        assert_eq!(view.author(), "Rowan Hale");
        assert_eq!(view.series(), "The Expanse");
        assert_eq!(view.series_index(), "2.5");
        assert_eq!(view.first_seen(), 7);
        assert!(slot_path_matches(&slot, "/books/a.epub"));
        assert!(!slot_path_matches(&slot, "/books/b.epub"));
        let meta = CatalogMeta {
            book_count: 12,
            next_first_seen: 99,
            tree_hash: 0x1234_5678_9ABC_DEF0,
        };
        let mut mb = [0u8; META_BYTES];
        encode_meta(&meta, &mut mb);
        assert_eq!(decode_meta(&mb), Some(meta));
    }

    #[test]
    fn sorts_orders_groups_and_prefix_collisions() {
        let mut books = vec![
            book(
                "p1.epub",
                "The Chronicles of Prydain",
                "A. Author",
                "The Chronicles of Prydain",
                "1",
                5,
            ),
            book(
                "n2.epub",
                "The Chronicles of Narnia",
                "B. Author",
                "The Chronicles of Narnia",
                "2",
                2,
            ),
            book(
                "n1.epub",
                "The Chronicles of Narnia",
                "B. Author",
                "The Chronicles of Narnia",
                "1",
                1,
            ),
            book(
                "u.epub",
                "Unnumbered",
                "B. Author",
                "The Chronicles of Narnia",
                "",
                3,
            ),
            book("none.epub", "No Series", "", "", "", 0),
            book(
                "p2.epub",
                "The Chronicles of Prydain",
                "A. Author",
                "The Chronicles of Prydain",
                "2",
                4,
            ),
        ];
        // Give the first book a path-based hash distinct from its name field.
        for (i, b) in books.iter_mut().enumerate() {
            b.path_hash = path_hash(&b.path);
            b.file_size = i as u32;
        }
        let mut lookup = Lookup::new(&books);
        let mut capture = Capture::default();
        assert!(build_orders_and_store(
            books.len() as u16,
            &mut lookup,
            &mut capture
        ));
        let get = |order| {
            capture
                .perms
                .iter()
                .find(|(o, _)| *o == order)
                .map(|(_, values)| values.clone())
                .unwrap()
        };
        // Ordinals: p1=0, n2=1, n1=2, u=3, none=4, p2=5.
        // Title order: n1, n2 (equal title tie by ordinal), none, p1, p2
        // (Prydain equal title tie), u? "the..." < "unnumbered" => let's
        // just assert every permutation is complete and specific relations.
        for order in [
            SortOrder::RecentAsc,
            SortOrder::RecentDesc,
            SortOrder::TitleAsc,
            SortOrder::TitleDesc,
            SortOrder::AuthorAsc,
            SortOrder::AuthorDesc,
            SortOrder::SeriesAsc,
            SortOrder::SeriesDesc,
        ] {
            let mut sorted = get(order);
            assert_eq!(sorted.len(), 6);
            sorted.sort_unstable();
            assert_eq!(sorted, [0u16, 1, 2, 3, 4, 5], "{order:?}");
        }
        assert_eq!(get(SortOrder::RecentAsc), vec![4, 2, 1, 3, 5, 0]);
        assert_eq!(get(SortOrder::RecentDesc), vec![0, 5, 3, 1, 2, 4]);
        assert_eq!(get(SortOrder::TitleAsc), vec![4, 1, 2, 0, 5, 3]);
        assert_eq!(get(SortOrder::TitleDesc), vec![3, 5, 0, 2, 1, 4]);
        assert_eq!(get(SortOrder::AuthorAsc), vec![0, 5, 1, 2, 3, 4]);
        assert_eq!(get(SortOrder::AuthorDesc), vec![4, 3, 2, 1, 5, 0]);
        assert_eq!(get(SortOrder::SeriesAsc), vec![2, 1, 3, 0, 5, 4]);
        assert_eq!(get(SortOrder::SeriesDesc), vec![4, 5, 0, 1, 2, 3]);
        let series_groups = capture
            .groups
            .iter()
            .find(|(tab, desc, _)| *tab == TAB_SERIES && !*desc)
            .map(|(_, _, g)| g.clone())
            .unwrap();
        assert_eq!(series_groups, vec![0, 3, 5]);
    }

    #[test]
    fn authors_and_volumes_tie_break_by_title_order() {
        let books = vec![
            book("z.epub", "Zeta", "Same Author", "Shared", "2", 1),
            book("a.epub", "Alpha", "Same Author", "Shared", "1", 2),
            book("m.epub", "Mid", "Same Author", "Shared", "", 3),
            book("aa.epub", "Alpha", "Same Author", "Shared", "2", 4),
        ];
        let mut lookup = Lookup::new(&books);
        let mut capture = Capture::default();
        assert!(build_orders_and_store(
            books.len() as u16,
            &mut lookup,
            &mut capture
        ));
        let get = |order| {
            capture
                .perms
                .iter()
                .find(|(o, _)| *o == order)
                .map(|(_, values)| values.clone())
                .unwrap()
        };
        // Title order: "Alpha" ord1 then ord3 (same title -> ordinal), "Mid"
        // ord2, "Zeta" ord0. Author and same-volume series ties follow it.
        assert_eq!(get(SortOrder::TitleAsc), vec![1, 3, 2, 0]);
        assert_eq!(get(SortOrder::AuthorAsc), vec![1, 3, 2, 0]);
        assert_eq!(get(SortOrder::SeriesAsc), vec![1, 3, 0, 2]);
    }

    #[test]
    fn builds_all_orders_for_4096_books() {
        let mut books = Vec::new();
        for i in 0..4096u16 {
            let author = alloc::format!("Author {}", i % 24);
            let series = if i % 10 == 9 {
                String::new()
            } else {
                alloc::format!("Series {}", i / 10 % 26)
            };
            let index = alloc::format!("{}", i % 7);
            let title = alloc::format!("Title {:04}", (u32::from(i) * 7919) % 4096);
            let name = alloc::format!("book-{i:04}.epub");
            let mut b = book(&name, &title, &author, &series, &index, u32::from(i));
            b.path = alloc::format!("/Shelf {}/{}", i % 8, name);
            b.path_hash = path_hash(&b.path);
            books.push(b);
        }
        let mut lookup = Lookup::new(&books);
        let mut capture = Capture::default();
        assert!(build_orders_and_store(4096, &mut lookup, &mut capture));
        for (order, values) in &capture.perms {
            assert_eq!(values.len(), 4096, "{order:?}");
            let mut check = values.clone();
            check.sort_unstable();
            assert_eq!(check[0], 0);
            assert_eq!(check[4095], 4095, "{order:?} covers every ordinal");
        }
        let author_groups = capture
            .groups
            .iter()
            .find(|(tab, desc, _)| *tab == TAB_AUTHOR && !*desc)
            .unwrap();
        assert_eq!(author_groups.2.len(), 24);
        let series_groups = capture
            .groups
            .iter()
            .find(|(tab, desc, _)| *tab == TAB_SERIES && !*desc)
            .unwrap();
        assert_eq!(series_groups.2.len(), 27);
    }

    #[test]
    fn rank_map_inverts_permutations_and_slot_search_matches_fields() {
        let mut rank: Vec<u16> = Vec::new();
        assert!(build_rank_map(&[2, 0, 0, 0, 1, 0], 3, &mut rank));
        assert_eq!(rank, vec![1, 2, 0]);
        assert!(!build_rank_map(&[0, 0], 2, &mut rank));
        assert!(!build_rank_map(&[0, 0, 0, 0], 1, &mut rank));
        assert!(!build_rank_map(&[3, 0, 0, 0], 2, &mut rank));
        assert!(!build_rank_map(&[0, 0, 0, 0, 1, 0], 3, &mut rank));

        let book = book(
            "glass.epub",
            "The Glass Tide",
            "Rowan Hale",
            "Lantern Coast",
            "3",
            1,
        );
        let mut slot = [0u8; SLOT_BYTES];
        encode_slot(&book, &mut slot);
        let view = SlotView::parse(&slot).unwrap();
        for query in ["glass", "hale", "coast"] {
            let needle = text::fold(query).into_bytes();
            assert!(slot_matches_query(&view, &needle), "{query}");
        }
        assert!(!slot_matches_query(&view, b"zzz"));
    }
}
