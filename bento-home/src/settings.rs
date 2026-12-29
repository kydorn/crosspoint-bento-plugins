//! Bento Home's layout record: a small versioned, checksummed binary record
//! persisted in alternating `settings.a` / `settings.b` slots (no atomic
//! rename API on the device). Pure encode/decode/select/sanitize helpers; the
//! device edge in `device.rs` does the reads and writes.

use alloc::string::String;
use alloc::vec::Vec;

use crate::text::MAX_LABEL_BYTES;

pub const MAGIC: &[u8; 4] = b"BENT";
pub const VERSION: u8 = 1;
pub const MAX_ENTRIES: usize = 48;
pub const RECORD_HEADER_BYTES: usize = 12;
pub const RECORD_FOOTER_BYTES: usize = 8;
pub const ENTRY_BYTES: usize = 9;
pub const MAX_RECORD_BYTES: usize =
    RECORD_HEADER_BYTES + MAX_ENTRIES * ENTRY_BYTES + RECORD_FOOTER_BYTES;
/// Read buffer: one byte larger than the largest valid record so a longer
/// file is detectable from the returned length.
pub const READ_BUFFER_BYTES: usize = MAX_RECORD_BYTES + 1;

/// Separate versioned checksummed A/B sidecar for custom shortcut labels;
/// old `BENT` v1 layout records stay byte-compatible.
pub const LABELS_MAGIC: &[u8; 4] = b"BNLB";
pub const LABELS_VERSION: u8 = 1;
pub const LABEL_HEADER_BYTES: usize = 12;
pub const LABEL_FOOTER_BYTES: usize = 8;
pub const LABEL_ENTRY_HEADER_BYTES: usize = 9;
pub const MAX_LABELS_BYTES: usize = LABEL_HEADER_BYTES
    + MAX_ENTRIES * (LABEL_ENTRY_HEADER_BYTES + MAX_LABEL_BYTES)
    + LABEL_FOOTER_BYTES;
pub const LABEL_READ_BUFFER_BYTES: usize = MAX_LABELS_BYTES + 1;

pub const MODULES_MASK: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    A,
    B,
}

impl Slot {
    pub fn file_name(self) -> &'static str {
        match self {
            Slot::A => "settings.a",
            Slot::B => "settings.b",
        }
    }
    pub fn label_file_name(self) -> &'static str {
        match self {
            Slot::A => "labels.a",
            Slot::B => "labels.b",
        }
    }
    pub fn other(self) -> Slot {
        match self {
            Slot::A => Slot::B,
            Slot::B => Slot::A,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryFlag {
    pub id_hash: u64,
    pub visible: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub seq: u32,
    pub modules: u8,
    /// Selected Home shelf tab: 0 Added, 1 Recent, 2 Pinned (reserved byte 11
    /// extension, v1-compatible: old records have 0 = Added).
    pub shelf_tab: u8,
    pub entries: Vec<EntryFlag>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelEntry {
    pub id_hash: u64,
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabelRecord {
    pub seq: u32,
    pub labels: Vec<LabelEntry>,
}

pub fn sanitize_modules(modules: u8) -> u8 {
    modules & MODULES_MASK
}

pub fn sanitize_shelf_tab(tab: u8) -> u8 {
    if tab <= 2 { tab } else { 0 }
}

/// Encodes the stored modules byte: optional bits plus the entries-written
/// bit (bit 3, ignored on read), reserved bits zero.
pub fn encode_modules(modules: u8) -> u8 {
    (modules & MODULES_MASK) | 0x08
}

pub fn next_seq(last: u32) -> u32 {
    let next = last.wrapping_add(1);
    if next == 0 { 1 } else { next }
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

pub fn encode(record: &Record) -> Vec<u8> {
    let count = record.entries.len().min(MAX_ENTRIES);
    let len = RECORD_HEADER_BYTES + count * ENTRY_BYTES + RECORD_FOOTER_BYTES;
    let mut out: Vec<u8> = Vec::new();
    if out.try_reserve_exact(len).is_err() {
        return out;
    }
    out.resize(len, 0);
    out[0..4].copy_from_slice(MAGIC);
    out[4] = VERSION;
    out[5..9].copy_from_slice(&record.seq.to_le_bytes());
    out[9] = encode_modules(record.modules);
    out[10] = count as u8;
    out[11] = sanitize_shelf_tab(record.shelf_tab);
    for (i, entry) in record.entries.iter().take(count).enumerate() {
        let at = RECORD_HEADER_BYTES + i * ENTRY_BYTES;
        out[at..at + 8].copy_from_slice(&entry.id_hash.to_le_bytes());
        out[at + 8] = u8::from(entry.visible);
    }
    let body = RECORD_HEADER_BYTES + count * ENTRY_BYTES;
    let sum = checksum(&out[..body]);
    out[body..body + 8].copy_from_slice(&sum.to_le_bytes());
    out
}

pub fn decode(bytes: &[u8]) -> Option<Record> {
    if bytes.len() < RECORD_HEADER_BYTES + RECORD_FOOTER_BYTES || bytes.len() > READ_BUFFER_BYTES {
        return None;
    }
    if &bytes[0..4] != MAGIC || bytes[4] != VERSION {
        return None;
    }
    let seq = u32::from_le_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
    let modules = sanitize_modules(bytes[9]);
    let count = usize::from(bytes[10]);
    let shelf_tab = sanitize_shelf_tab(bytes[11]);
    if count > MAX_ENTRIES {
        return None;
    }
    let expected = RECORD_HEADER_BYTES + count * ENTRY_BYTES + RECORD_FOOTER_BYTES;
    if bytes.len() != expected {
        return None;
    }
    let body = RECORD_HEADER_BYTES + count * ENTRY_BYTES;
    let stored = u64::from_le_bytes([
        bytes[body],
        bytes[body + 1],
        bytes[body + 2],
        bytes[body + 3],
        bytes[body + 4],
        bytes[body + 5],
        bytes[body + 6],
        bytes[body + 7],
    ]);
    if stored != checksum(&bytes[..body]) {
        return None;
    }
    let mut entries: Vec<EntryFlag> = Vec::new();
    if entries.try_reserve_exact(count).is_err() {
        return None;
    }
    for i in 0..count {
        let at = RECORD_HEADER_BYTES + i * ENTRY_BYTES;
        let id_hash = u64::from_le_bytes([
            bytes[at],
            bytes[at + 1],
            bytes[at + 2],
            bytes[at + 3],
            bytes[at + 4],
            bytes[at + 5],
            bytes[at + 6],
            bytes[at + 7],
        ]);
        entries.push(EntryFlag {
            id_hash,
            visible: bytes[at + 8] & 1 != 0,
        });
    }
    Some(Record {
        seq,
        modules,
        shelf_tab,
        entries,
    })
}

pub fn encode_labels(record: &LabelRecord) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    let mut count = 0usize;
    for label in &record.labels {
        if count >= MAX_ENTRIES {
            break;
        }
        if !crate::text::valid_label(&label.label) {
            continue;
        }
        count += 1;
        let need = LABEL_ENTRY_HEADER_BYTES + label.label.len();
        if body.len() + need > MAX_LABELS_BYTES - LABEL_HEADER_BYTES - LABEL_FOOTER_BYTES {
            count -= 1;
            break;
        }
        if body.try_reserve_exact(need).is_err() {
            return Vec::new();
        }
        body.extend_from_slice(&label.id_hash.to_le_bytes());
        body.push(label.label.len() as u8);
        body.extend_from_slice(label.label.as_bytes());
    }
    let len = LABEL_HEADER_BYTES + body.len() + LABEL_FOOTER_BYTES;
    let mut out: Vec<u8> = Vec::new();
    if out.try_reserve_exact(len).is_err() {
        return out;
    }
    out.resize(len, 0);
    out[0..4].copy_from_slice(LABELS_MAGIC);
    out[4] = LABELS_VERSION;
    out[5..9].copy_from_slice(&record.seq.to_le_bytes());
    out[9] = count as u8;
    out[10] = 0;
    out[11] = 0;
    out[12..12 + body.len()].copy_from_slice(&body);
    let body_end = LABEL_HEADER_BYTES + body.len();
    let sum = checksum(&out[..body_end]);
    out[body_end..body_end + 8].copy_from_slice(&sum.to_le_bytes());
    out
}

pub fn decode_labels(bytes: &[u8]) -> Option<LabelRecord> {
    if bytes.len() < LABEL_HEADER_BYTES + LABEL_FOOTER_BYTES
        || bytes.len() > LABEL_READ_BUFFER_BYTES
    {
        return None;
    }
    if &bytes[0..4] != LABELS_MAGIC || bytes[4] != LABELS_VERSION {
        return None;
    }
    let seq = u32::from_le_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
    let count = usize::from(bytes[9]);
    if count > MAX_ENTRIES || bytes[10] != 0 || bytes[11] != 0 {
        return None;
    }
    let body = &bytes[LABEL_HEADER_BYTES..bytes.len() - LABEL_FOOTER_BYTES];
    let at_end = bytes.len() - LABEL_FOOTER_BYTES;
    let stored = u64::from_le_bytes([
        bytes[at_end],
        bytes[at_end + 1],
        bytes[at_end + 2],
        bytes[at_end + 3],
        bytes[at_end + 4],
        bytes[at_end + 5],
        bytes[at_end + 6],
        bytes[at_end + 7],
    ]);
    if stored != checksum(&bytes[..at_end]) {
        return None;
    }
    let mut labels: Vec<LabelEntry> = Vec::new();
    if labels.try_reserve_exact(count).is_err() {
        return None;
    }
    let mut pos = 0usize;
    for _ in 0..count {
        if pos + LABEL_ENTRY_HEADER_BYTES > body.len() {
            return None;
        }
        let id_hash = u64::from_le_bytes([
            body[pos],
            body[pos + 1],
            body[pos + 2],
            body[pos + 3],
            body[pos + 4],
            body[pos + 5],
            body[pos + 6],
            body[pos + 7],
        ]);
        let len = usize::from(body[pos + 8]);
        pos += LABEL_ENTRY_HEADER_BYTES;
        if len == 0 || len > MAX_LABEL_BYTES || pos + len > body.len() {
            return None;
        }
        let Ok(text) = core::str::from_utf8(&body[pos..pos + len]) else {
            return None;
        };
        if !crate::text::valid_label(text) {
            return None;
        }
        let mut label = String::new();
        if label.try_reserve_exact(text.len()).is_err() {
            return None;
        }
        label.push_str(text);
        labels.push(LabelEntry { id_hash, label });
        pos += len;
    }
    if pos != body.len() {
        return None;
    }
    Some(LabelRecord { seq, labels })
}

pub fn select_labels(
    a: Option<LabelRecord>,
    b: Option<LabelRecord>,
) -> Option<(Slot, LabelRecord)> {
    match (a, b) {
        (Some(a), Some(b)) => {
            if a.seq >= b.seq {
                Some((Slot::A, a))
            } else {
                Some((Slot::B, b))
            }
        }
        (Some(a), None) => Some((Slot::A, a)),
        (None, Some(b)) => Some((Slot::B, b)),
        (None, None) => None,
    }
}

/// Picks the valid slot with the higher sequence; ties choose A.
pub fn select(a: Option<Record>, b: Option<Record>) -> Option<(Slot, Record)> {
    match (a, b) {
        (Some(a), Some(b)) => {
            if a.seq >= b.seq {
                Some((Slot::A, a))
            } else {
                Some((Slot::B, b))
            }
        }
        (Some(a), None) => Some((Slot::A, a)),
        (None, Some(b)) => Some((Slot::B, b)),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{MODULE_BOOK, MODULE_LIBRARY, MODULES_ALL};

    #[test]
    fn roundtrip_and_checksum() {
        let record = Record {
            seq: 7,
            modules: MODULE_BOOK | MODULE_LIBRARY,
            shelf_tab: 2,
            entries: alloc::vec![
                EntryFlag {
                    id_hash: 0x1111,
                    visible: true,
                },
                EntryFlag {
                    id_hash: 0x2222,
                    visible: false,
                },
            ],
        };
        let bytes = encode(&record);
        assert_eq!(bytes.len(), 12 + 2 * 9 + 8);
        assert_eq!(bytes[9], 0x08 | MODULE_BOOK | MODULE_LIBRARY);
        assert_eq!(bytes[11], 2);
        assert_eq!(decode(&bytes), Some(record.clone()));
        // Old v1 record byte 11 = 0 migrates to Added; invalid >2 falls back.
        let mut old = bytes.clone();
        old[11] = 0;
        let body = RECORD_HEADER_BYTES + 2 * ENTRY_BYTES;
        let sum = checksum(&old[..body]);
        old[body..body + 8].copy_from_slice(&sum.to_le_bytes());
        assert_eq!(decode(&old).unwrap().shelf_tab, 0);
        let bad = Record {
            seq: 8,
            modules: MODULES_ALL,
            shelf_tab: 7,
            entries: Vec::new(),
        };
        assert_eq!(decode(&encode(&bad)).unwrap().shelf_tab, 0);
        assert_eq!(sanitize_shelf_tab(1), 1);
        assert_eq!(sanitize_shelf_tab(2), 2);
        assert_eq!(sanitize_shelf_tab(3), 0);
        let mut corrupt = bytes.clone();
        corrupt[14] ^= 1;
        assert_eq!(decode(&corrupt), None);
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert_eq!(decode(&trailing), None);
    }

    #[test]
    fn label_record_roundtrip_validation_and_migration() {
        // Old BENT v1 layout records remain unchanged/decodable.
        let layouts = Record {
            seq: 3,
            modules: MODULES_ALL,
            shelf_tab: 0,
            entries: alloc::vec![EntryFlag {
                id_hash: 7,
                visible: true
            }],
        };
        let bytes = encode(&layouts);
        assert_eq!(bytes[4], 1);
        assert_eq!(decode(&bytes), Some(layouts));
        let labels = LabelRecord {
            seq: 9,
            labels: alloc::vec![
                LabelEntry {
                    id_hash: 7,
                    label: String::from("Prefs")
                },
                LabelEntry {
                    id_hash: 0xabcd,
                    label: String::from("Very Long Custom Name 12345")
                },
            ],
        };
        let encoded = encode_labels(&labels);
        assert_eq!(encoded[0..4], *b"BNLB");
        assert_eq!(encoded[4], 1);
        assert_eq!(decode_labels(&encoded), Some(labels.clone()));
        let mut corrupt = encoded.clone();
        corrupt[20] ^= 1;
        assert_eq!(decode_labels(&corrupt), None);
        let mut trailing = encoded.clone();
        trailing.push(0);
        assert_eq!(decode_labels(&trailing), None);
        // Invalid/overlong labels are skipped at encode; decode rejects
        // non-UTF8/control labels/truncated bodies.
        let bad = LabelRecord {
            seq: 1,
            labels: alloc::vec![
                LabelEntry {
                    id_hash: 1,
                    label: String::new()
                },
                LabelEntry {
                    id_hash: 2,
                    label: String::from("has\ncontrol")
                },
                LabelEntry {
                    id_hash: 3,
                    label: String::from("123456789012345678901234567890123")
                },
            ],
        };
        let empty = encode_labels(&bad);
        assert_eq!(decode_labels(&empty).unwrap().labels.len(), 0);
        let over = encode_labels(&records_over());
        // 48 labels fit the bounded record.
        assert!(over.len() <= MAX_LABELS_BYTES);
        assert_eq!(decode_labels(&over).unwrap().labels.len(), 48);
        assert_eq!(
            select_labels(Some(labels.clone()), None).unwrap().0,
            Slot::A
        );
        let later = LabelRecord {
            seq: 10,
            labels: Vec::new(),
        };
        assert_eq!(select_labels(Some(labels), Some(later)).unwrap().0, Slot::B);
    }

    fn records_over() -> LabelRecord {
        let mut labels = Vec::new();
        for i in 0..48u64 {
            labels.push(LabelEntry {
                id_hash: i,
                label: String::from("12345678901234567890123456789012"),
            });
        }
        LabelRecord { seq: 1, labels }
    }

    #[test]
    fn select_a_b_and_wrap() {
        let rec = |seq| Record {
            seq,
            modules: MODULES_ALL,
            shelf_tab: 0,
            entries: Vec::new(),
        };
        assert_eq!(select(Some(rec(2)), Some(rec(1))).unwrap().0, Slot::A);
        assert_eq!(select(Some(rec(2)), Some(rec(2))).unwrap().0, Slot::A);
        assert_eq!(select(Some(rec(1)), Some(rec(2))).unwrap().0, Slot::B);
        assert_eq!(select(None, Some(rec(1))).unwrap().0, Slot::B);
        assert_eq!(next_seq(0), 1);
        assert_eq!(next_seq(u32::MAX), 1);
        assert_eq!(next_seq(41), 42);
    }
}
