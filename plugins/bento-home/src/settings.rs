//! Bento Home's layout record: a small versioned, checksummed binary record
//! persisted in alternating `settings.a` / `settings.b` slots (no atomic
//! rename API on the device). Pure encode/decode/select/sanitize helpers; the
//! device edge in `device.rs` does the reads and writes.

use alloc::string::String;
use alloc::vec::Vec;

use crate::text::MAX_LABEL_BYTES;

pub const MAGIC: &[u8; 4] = b"BENT";
pub const VERSION: u8 = 3;
pub const LEGACY_HEADER_BYTES: usize = 12;
pub const MAX_ENTRIES: usize = 48;
pub const RECORD_HEADER_BYTES: usize = 14;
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

/// Optional Home modules: Reading pulse (bit 1) and Library (bit 2). Hero is
/// mandatory/fixed first, so legacy bit 0 (old Current book visibility) is
/// ignored on load and never stored again.
pub const MODULES_MASK: u8 = 0x06;
pub const MODULE_ORDER_DEFAULT: [u8; 3] = [0, 1, 2];
pub const MODULE_ORDER_DEFAULT_BYTE: u8 = 0x24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeroSettings {
    pub greeting: bool,
    pub date: bool,
    pub series: bool,
    pub author: bool,
    pub progress: bool,
    pub boxed: bool,
}

impl Default for HeroSettings {
    fn default() -> Self {
        HeroSettings {
            greeting: false,
            date: true,
            series: true,
            author: true,
            progress: true,
            boxed: true,
        }
    }
}

impl HeroSettings {
    pub fn encode(self) -> u8 {
        (u8::from(self.greeting))
            | (u8::from(self.date) << 1)
            | (u8::from(self.series) << 2)
            | (u8::from(self.author) << 3)
            | (u8::from(self.progress) << 4)
            | (u8::from(self.boxed) << 5)
    }

    pub fn decode(bits: u8) -> HeroSettings {
        HeroSettings {
            greeting: bits & 1 != 0,
            date: bits & 2 != 0,
            series: bits & 4 != 0,
            author: bits & 8 != 0,
            progress: bits & 16 != 0,
            boxed: bits & 32 != 0,
        }
    }
}

/// Packs a permutation of the three movable modules (0 Reading pulse,
/// 1 Library, 2 Shortcuts) as two bits per slot. Invalid bytes fall back to
/// the default Reading pulse, Library, Shortcuts order.
pub fn encode_module_order(order: [u8; 3]) -> u8 {
    let valid = order[0] < 3
        && order[1] < 3
        && order[2] < 3
        && order[0] != order[1]
        && order[0] != order[2]
        && order[1] != order[2];
    if !valid {
        return MODULE_ORDER_DEFAULT_BYTE;
    }
    order[0] | (order[1] << 2) | (order[2] << 4)
}

pub fn decode_module_order(byte: u8) -> [u8; 3] {
    let order = [byte & 3, (byte >> 2) & 3, (byte >> 4) & 3];
    if order[0] < 3
        && order[1] < 3
        && order[2] < 3
        && order[0] != order[1]
        && order[0] != order[2]
        && order[1] != order[2]
    {
        order
    } else {
        MODULE_ORDER_DEFAULT
    }
}

pub fn sanitize_module_order(byte: u8) -> u8 {
    encode_module_order(decode_module_order(byte))
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub seq: u32,
    pub modules: u8,
    /// Selected Home shelf tab: 0 Added, 1 Recent, 2 Pinned (reserved byte 11
    /// extension, v1-compatible: old records have 0 = Added).
    pub shelf_tab: u8,
    /// Movable module order after fixed-first Hero, 2 bits per slot.
    pub module_order: u8,
    pub hero: HeroSettings,
    /// Shortcuts module container style; false (tiled) is the legacy default.
    pub shortcuts_boxed: bool,
    pub entries: Vec<EntryFlag>,
}

impl Default for Record {
    fn default() -> Self {
        Record {
            seq: 0,
            modules: 0,
            shelf_tab: 0,
            module_order: MODULE_ORDER_DEFAULT_BYTE,
            hero: HeroSettings::default(),
            shortcuts_boxed: false,
            entries: Vec::new(),
        }
    }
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
    out[12] = sanitize_module_order(record.module_order);
    out[13] = record.hero.encode() | (u8::from(record.shortcuts_boxed) << 6);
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
    if bytes.len() < LEGACY_HEADER_BYTES + RECORD_FOOTER_BYTES || bytes.len() > READ_BUFFER_BYTES {
        return None;
    }
    if &bytes[0..4] != MAGIC {
        return None;
    }
    let version = bytes[4];
    let header = match version {
        1 => LEGACY_HEADER_BYTES,
        2 | 3 => RECORD_HEADER_BYTES,
        _ => return None,
    };
    if bytes.len() < header + RECORD_FOOTER_BYTES {
        return None;
    }
    let seq = u32::from_le_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
    let modules = sanitize_modules(bytes[9]);
    let count = usize::from(bytes[10]);
    let shelf_tab = sanitize_shelf_tab(bytes[11]);
    if count > MAX_ENTRIES {
        return None;
    }
    let expected = header + count * ENTRY_BYTES + RECORD_FOOTER_BYTES;
    if bytes.len() != expected {
        return None;
    }
    let body = header + count * ENTRY_BYTES;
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
    let (module_order, hero, shortcuts_boxed) = if version == 1 {
        (MODULE_ORDER_DEFAULT_BYTE, HeroSettings::default(), false)
    } else {
        let mut hero = HeroSettings::decode(bytes[13] & 0x3f);
        if version == 2 {
            // v2 predates Boxed; existing records keep the default checked.
            hero.boxed = true;
        }
        // Bit 6 in v3+; v1/v2 records predate it and decode as tiled/off.
        let shortcuts_boxed = version >= 3 && bytes[13] & 0x40 != 0;
        (sanitize_module_order(bytes[12]), hero, shortcuts_boxed)
    };
    let mut entries: Vec<EntryFlag> = Vec::new();
    if entries.try_reserve_exact(count).is_err() {
        return None;
    }
    for i in 0..count {
        let at = header + i * ENTRY_BYTES;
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
        module_order,
        hero,
        shortcuts_boxed,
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
    use crate::layout::{MODULE_LIBRARY, MODULE_STATS};

    fn record(seq: u32, modules: u8) -> Record {
        Record {
            seq,
            modules,
            shelf_tab: 0,
            module_order: MODULE_ORDER_DEFAULT_BYTE,
            hero: HeroSettings::default(),
            shortcuts_boxed: false,
            entries: Vec::new(),
        }
    }

    #[test]
    fn roundtrip_and_checksum() {
        let mut record = record(7, MODULE_STATS | MODULE_LIBRARY);
        record.shelf_tab = 2;
        record.module_order = encode_module_order([2, 0, 1]);
        record.hero = HeroSettings {
            greeting: true,
            date: false,
            series: true,
            author: false,
            progress: true,
            boxed: false,
        };
        record.shortcuts_boxed = true;
        record.entries = alloc::vec![
            EntryFlag {
                id_hash: 0x1111,
                visible: true,
            },
            EntryFlag {
                id_hash: 0x2222,
                visible: false,
            },
        ];
        let bytes = encode(&record);
        assert_eq!(bytes[4], 3);
        assert_eq!(bytes.len(), 14 + 2 * 9 + 8);
        assert_eq!(bytes[9], 0x08 | MODULE_STATS | MODULE_LIBRARY);
        assert_eq!(bytes[11], 2);
        assert_eq!(bytes[13] & 0x40, 0x40);
        assert_eq!(decode(&bytes), Some(record.clone()));
        let bad = Record {
            seq: 8,
            modules: MODULES_MASK | 1,
            shelf_tab: 7,
            module_order: 0xff,
            hero: HeroSettings::decode(0xff),
            shortcuts_boxed: true,
            entries: Vec::new(),
        };
        let decoded_bad = decode(&encode(&bad)).unwrap();
        assert_eq!(decoded_bad.shelf_tab, 0);
        assert_eq!(decoded_bad.modules, MODULES_MASK);
        assert_eq!(decoded_bad.module_order, MODULE_ORDER_DEFAULT_BYTE);
        assert_eq!(decoded_bad.hero, HeroSettings::decode(0x3f));
        assert!(decoded_bad.shortcuts_boxed);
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
    fn legacy_v1_migrates_without_loss_and_ignores_hero_hidden() {
        // Hand-built v1 record: header 12, old modules byte has legacy book
        // bit (bit0) off and stats/library on (bit3 = entries-written).
        let mut body = Vec::new();
        body.extend_from_slice(b"BENT");
        body.push(1);
        body.extend_from_slice(&[9, 0, 0, 0]);
        body.push(0x08 | 0x01); // legacy book-only visibility (bit0), entries bit
        body.push(1);
        body.push(2); // Recent shelf tab
        body.extend_from_slice(&0x1234u64.to_le_bytes());
        body.push(1);
        let sum = checksum(&body).to_le_bytes();
        body.extend_from_slice(&sum);
        let decoded = decode(&body).unwrap();
        assert_eq!(decoded.seq, 9);
        // Legacy Hero-hidden bit is dropped; Hero stays mandatory.
        assert_eq!(decoded.modules, 0);
        assert_eq!(decoded.shelf_tab, 2);
        assert_eq!(decoded.module_order, MODULE_ORDER_DEFAULT_BYTE);
        assert_eq!(decoded.hero, HeroSettings::default());
        assert!(!decoded.shortcuts_boxed);
        assert_eq!(
            decoded.entries,
            alloc::vec![EntryFlag {
                id_hash: 0x1234,
                visible: true
            }]
        );
        // Old all-on modules byte keeps Reading pulse + Library.
        let v2 = Record {
            seq: 3,
            modules: MODULE_STATS | MODULE_LIBRARY,
            shelf_tab: 1,
            module_order: MODULE_ORDER_DEFAULT_BYTE,
            hero: HeroSettings::default(),
            shortcuts_boxed: false,
            entries: Vec::new(),
        };
        let old = encode(&v2);
        // Convert the encoded v2 bytes into a valid v1 record with default
        // fields removed and the legacy bit0 set on modules.
        let count = usize::from(old[10]);
        let mut v1 = Vec::new();
        v1.extend_from_slice(&old[..12]);
        v1[4] = 1;
        v1[9] = old[9] | 0x01;
        let entry_bytes = &old[14..14 + count * 9];
        v1.extend_from_slice(entry_bytes);
        let sum = checksum(&v1);
        v1.extend_from_slice(&sum.to_le_bytes());
        let migrated = decode(&v1).unwrap();
        assert_eq!(migrated.modules, MODULE_STATS | MODULE_LIBRARY);
        assert_eq!(migrated.shelf_tab, 1);
        assert_eq!(migrated.hero, HeroSettings::default());
        assert_eq!(migrated.module_order, MODULE_ORDER_DEFAULT_BYTE);
        assert!(!migrated.shortcuts_boxed);
    }

    #[test]
    fn hero_settings_defaults_and_bits() {
        let default = HeroSettings::default();
        assert!(!default.greeting);
        assert!(default.date);
        assert!(default.series);
        assert!(default.author);
        assert!(default.progress);
        assert!(default.boxed);
        assert_eq!(default.encode(), 0b111110);
        for bits in 0u8..=0x3f {
            assert_eq!(HeroSettings::decode(bits).encode(), bits);
        }
    }

    #[test]
    fn legacy_v2_defaults_boxed_on_and_v3_persists_off() {
        // Hand-built BENT v2: bit5 did not exist, so Boxed defaults checked.
        let mut body = Vec::new();
        body.extend_from_slice(b"BENT");
        body.push(2);
        body.extend_from_slice(&[1, 0, 0, 0]);
        body.push(0x0e);
        body.push(0);
        body.push(0);
        body.push(MODULE_ORDER_DEFAULT_BYTE);
        body.push(0x1e);
        let sum = checksum(&body).to_le_bytes();
        body.extend_from_slice(&sum);
        let decoded = decode(&body).unwrap();
        assert!(decoded.hero.boxed);
        assert_eq!(decoded.hero, HeroSettings::default());
        // v3 with Boxed cleared persists it off.
        let mut off = Record {
            seq: 2,
            modules: MODULES_MASK,
            shelf_tab: 0,
            module_order: MODULE_ORDER_DEFAULT_BYTE,
            hero: HeroSettings {
                boxed: false,
                ..HeroSettings::default()
            },
            shortcuts_boxed: false,
            entries: Vec::new(),
        };
        off.seq = 2;
        let bytes = encode(&off);
        assert_eq!(bytes[4], 3);
        assert_eq!(bytes[13] & 32, 0);
        let again = decode(&bytes).unwrap();
        assert!(!again.hero.boxed);
        assert_eq!(again.hero.date, true);
        assert!(!again.shortcuts_boxed);
    }

    #[test]
    fn shortcuts_boxed_defaults_off_and_roundtrips() {
        let default = Record::default();
        assert!(!default.shortcuts_boxed);
        let mut on = record(4, MODULES_MASK);
        on.shortcuts_boxed = true;
        let bytes = encode(&on);
        assert_eq!(bytes[13] & 0x40, 0x40);
        assert_eq!(bytes[13] & 0x3f, on.hero.encode());
        assert_eq!(decode(&bytes), Some(on));
        // Legacy v2 and v3 records (bit 6 unset) decode Boxed off.
        let mut body = Vec::new();
        body.extend_from_slice(b"BENT");
        body.push(3);
        body.extend_from_slice(&[2, 0, 0, 0]);
        body.push(0x0e);
        body.push(0);
        body.push(0);
        body.push(MODULE_ORDER_DEFAULT_BYTE);
        body.push(0x3e);
        let sum = checksum(&body).to_le_bytes();
        body.extend_from_slice(&sum);
        let legacy_v3 = decode(&body).unwrap();
        assert_eq!(legacy_v3.hero, HeroSettings::default());
        assert!(!legacy_v3.shortcuts_boxed);
    }

    #[test]
    fn module_order_permutations_and_fallback() {
        let perms = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for order in perms {
            let packed = encode_module_order(order);
            assert_eq!(decode_module_order(packed), order);
        }
        assert_eq!(encode_module_order([0, 0, 2]), MODULE_ORDER_DEFAULT_BYTE);
        assert_eq!(decode_module_order(0xff), MODULE_ORDER_DEFAULT);
        assert_eq!(decode_module_order(0), MODULE_ORDER_DEFAULT);
    }

    #[test]
    fn label_record_roundtrip_validation_and_migration() {
        // Old BENT v1 layout records remain decodable.
        let layouts = Record {
            seq: 3,
            modules: MODULE_STATS | MODULE_LIBRARY,
            shelf_tab: 0,
            module_order: MODULE_ORDER_DEFAULT_BYTE,
            hero: HeroSettings::default(),
            shortcuts_boxed: false,
            entries: alloc::vec![EntryFlag {
                id_hash: 7,
                visible: true
            }],
        };
        let bytes = encode(&layouts);
        assert_eq!(bytes[4], 3);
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
        let rec = |seq| record(seq, MODULES_MASK);
        assert_eq!(select(Some(rec(2)), Some(rec(1))).unwrap().0, Slot::A);
        assert_eq!(select(Some(rec(2)), Some(rec(2))).unwrap().0, Slot::A);
        assert_eq!(select(Some(rec(1)), Some(rec(2))).unwrap().0, Slot::B);
        assert_eq!(select(None, Some(rec(1))).unwrap().0, Slot::B);
        assert_eq!(next_seq(0), 1);
        assert_eq!(next_seq(u32::MAX), 1);
        assert_eq!(next_seq(41), 42);
    }
}
