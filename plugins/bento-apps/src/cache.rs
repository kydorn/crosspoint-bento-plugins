//! BNAS v1 A/B release snapshot cache (apps-cache.a / apps-cache.b), freshness
//! rules and checked-age labels. Pure encode/decode with checksums.

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::fmt::push_u32;
use dessen_data::hash::fnv1a;

pub const MAGIC: &[u8; 4] = b"BNAS";
pub const VERSION: u8 = 1;
pub const HEADER_BYTES: usize = 11;
pub const FOOTER_BYTES: usize = 8;
pub const MAX_SNAPSHOT_BYTES: usize = 32 * 1024;
pub const MAX_APPS: usize = 24;
pub const MAX_APP_BYTES: usize = 64;
pub const MAX_TITLE_BYTES: usize = 64;
pub const MAX_DESCRIPTION_BYTES: usize = 256;
pub const MAX_ICON_NAME_BYTES: usize = 64;
pub const MAX_VERSION_BYTES: usize = 32;
pub const MAX_TAG_BYTES: usize = 64;
pub const MAX_ASSET_NAME_BYTES: usize = 128;
pub const MAX_URL_BYTES: usize = 320;
pub const MAX_ICON_CACHE_BYTES: usize = 32;
pub const FRESH_SECONDS: u32 = 600;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CachedApp {
    pub app: String,
    pub title: String,
    pub description: String,
    pub icon_name: String,
    pub latest_version: String,
    pub tag: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u32,
    pub icon_cache: String,
    pub meta_version: String,
    pub meta_ok: bool,
    pub icon_version: String,
    pub icon_ok: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub last_checked: u32,
    pub apps: Vec<CachedApp>,
}

#[derive(Clone, Debug)]
pub struct Loaded {
    pub snapshot: Snapshot,
    /// 0 = A, 1 = B.
    pub slot: u8,
    pub seq: u32,
}

fn push_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn push_le_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn push_str8(out: &mut Vec<u8>, s: &str, cap: usize) -> Option<()> {
    if s.len() > cap || s.len() > u8::MAX as usize {
        return None;
    }
    out.push(s.len() as u8);
    out.extend_from_slice(s.as_bytes());
    Some(())
}
fn push_str16(out: &mut Vec<u8>, s: &str, cap: usize) -> Option<()> {
    if s.len() > cap || s.len() > u16::MAX as usize {
        return None;
    }
    push_u16(out, s.len() as u16);
    out.extend_from_slice(s.as_bytes());
    Some(())
}

/// Encodes a snapshot with the given sequence number. Fallible: returns None
/// when allocation fails or the encoded payload exceeds the 32 KiB cap.
pub fn encode_snapshot(snapshot: &Snapshot, seq: u32) -> Option<Vec<u8>> {
    if snapshot.apps.len() > MAX_APPS {
        return None;
    }
    let mut payload = Vec::new();
    if payload.try_reserve_exact(1024).is_err() {
        return None;
    }
    push_le_u32(&mut payload, snapshot.last_checked);
    payload.push(snapshot.apps.len() as u8);
    for app in &snapshot.apps {
        push_str8(&mut payload, &app.app, MAX_APP_BYTES)?;
        push_str8(&mut payload, &app.title, MAX_TITLE_BYTES)?;
        push_str16(&mut payload, &app.description, MAX_DESCRIPTION_BYTES)?;
        push_str8(&mut payload, &app.icon_name, MAX_ICON_NAME_BYTES)?;
        push_str8(&mut payload, &app.latest_version, MAX_VERSION_BYTES)?;
        push_str8(&mut payload, &app.tag, MAX_TAG_BYTES)?;
        push_str8(&mut payload, &app.asset_name, MAX_ASSET_NAME_BYTES)?;
        push_str16(&mut payload, &app.asset_url, MAX_URL_BYTES)?;
        push_le_u32(&mut payload, app.asset_size);
        push_str8(&mut payload, &app.icon_cache, MAX_ICON_CACHE_BYTES)?;
        push_str8(&mut payload, &app.meta_version, MAX_VERSION_BYTES)?;
        payload.push(u8::from(app.meta_ok));
        push_str8(&mut payload, &app.icon_version, MAX_VERSION_BYTES)?;
        payload.push(u8::from(app.icon_ok));
        payload.push(0);
    }
    let total = HEADER_BYTES
        .checked_add(payload.len())?
        .checked_add(FOOTER_BYTES)?;
    if total > MAX_SNAPSHOT_BYTES || payload.len() > u16::MAX as usize {
        return None;
    }
    let mut out = Vec::new();
    out.try_reserve_exact(total).ok()?;
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    push_le_u32(&mut out, seq);
    push_u16(&mut out, payload.len() as u16);
    out.extend_from_slice(&payload);
    let sum = fnv1a(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    Some(out)
}

pub fn decode_snapshot(bytes: &[u8]) -> Option<Snapshot> {
    if bytes.len() < HEADER_BYTES + FOOTER_BYTES || bytes.len() > MAX_SNAPSHOT_BYTES {
        return None;
    }
    if &bytes[0..4] != MAGIC || bytes[4] != VERSION {
        return None;
    }
    let payload_len = u16::from_le_bytes([bytes[9], bytes[10]]) as usize;
    if HEADER_BYTES
        .checked_add(payload_len)?
        .checked_add(FOOTER_BYTES)?
        != bytes.len()
    {
        return None;
    }
    let sum_at = bytes.len() - FOOTER_BYTES;
    let expected = u64::from_le_bytes([
        bytes[sum_at],
        bytes[sum_at + 1],
        bytes[sum_at + 2],
        bytes[sum_at + 3],
        bytes[sum_at + 4],
        bytes[sum_at + 5],
        bytes[sum_at + 6],
        bytes[sum_at + 7],
    ]);
    if fnv1a(&bytes[..sum_at]) != expected {
        return None;
    }
    let payload = &bytes[HEADER_BYTES..sum_at];
    let mut at = 0usize;
    let mut last_checked_bytes = [0u8; 4];
    take(payload, &mut at, 4, &mut last_checked_bytes)?;
    let last_checked = u32::from_le_bytes(last_checked_bytes);
    let count = take_u8(payload, &mut at)? as usize;
    if count > MAX_APPS {
        return None;
    }
    let mut apps = Vec::new();
    if apps.try_reserve_exact(count).is_err() {
        return None;
    }
    for _ in 0..count {
        let app = take_str8(payload, &mut at, MAX_APP_BYTES)?;
        let title = take_str8(payload, &mut at, MAX_TITLE_BYTES)?;
        let description = take_str16(payload, &mut at, MAX_DESCRIPTION_BYTES)?;
        let icon_name = take_str8(payload, &mut at, MAX_ICON_NAME_BYTES)?;
        let latest_version = take_str8(payload, &mut at, MAX_VERSION_BYTES)?;
        let tag = take_str8(payload, &mut at, MAX_TAG_BYTES)?;
        let asset_name = take_str8(payload, &mut at, MAX_ASSET_NAME_BYTES)?;
        let asset_url = take_str16(payload, &mut at, MAX_URL_BYTES)?;
        let mut size_bytes = [0u8; 4];
        take(payload, &mut at, 4, &mut size_bytes)?;
        let asset_size = u32::from_le_bytes(size_bytes);
        let icon_cache = take_str8(payload, &mut at, MAX_ICON_CACHE_BYTES)?;
        let meta_version = take_str8(payload, &mut at, MAX_VERSION_BYTES)?;
        let meta_ok = take_u8(payload, &mut at)? != 0;
        let icon_version = take_str8(payload, &mut at, MAX_VERSION_BYTES)?;
        let icon_ok = take_u8(payload, &mut at)? != 0;
        let flags = take_u8(payload, &mut at)?;
        if flags != 0 {
            return None;
        }
        apps.push(CachedApp {
            app,
            title,
            description,
            icon_name,
            latest_version,
            tag,
            asset_name,
            asset_url,
            asset_size,
            icon_cache,
            meta_version,
            meta_ok,
            icon_version,
            icon_ok,
        });
    }
    if at != payload.len() {
        return None;
    }
    Some(Snapshot { last_checked, apps })
}

fn take<'a>(bytes: &'a [u8], at: &mut usize, n: usize, out: &mut [u8]) -> Option<()> {
    let slice = bytes.get(*at..*at + n)?;
    out.copy_from_slice(slice);
    *at += n;
    Some(())
}
fn take_u8(bytes: &[u8], at: &mut usize) -> Option<u8> {
    let v = *bytes.get(*at)?;
    *at += 1;
    Some(v)
}
fn take_str8(bytes: &[u8], at: &mut usize, cap: usize) -> Option<String> {
    let len = take_u8(bytes, at)? as usize;
    take_str(bytes, at, len, cap)
}
fn take_str16(bytes: &[u8], at: &mut usize, cap: usize) -> Option<String> {
    let slice = bytes.get(*at..*at + 2)?;
    *at += 2;
    let len = u16::from_le_bytes([slice[0], slice[1]]) as usize;
    take_str(bytes, at, len, cap)
}
fn take_str(bytes: &[u8], at: &mut usize, len: usize, cap: usize) -> Option<String> {
    if len > cap {
        return None;
    }
    let slice = bytes.get(*at..*at + len)?;
    *at += len;
    let text = core::str::from_utf8(slice).ok()?;
    let mut out = String::new();
    out.try_reserve_exact(text.len()).ok()?;
    out.push_str(text);
    Some(out)
}

fn seq_of(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < HEADER_BYTES + FOOTER_BYTES || &bytes[0..4] != MAGIC || bytes[4] != VERSION {
        return None;
    }
    let seq = u32::from_le_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
    let _ = decode_snapshot(bytes)?;
    Some(seq)
}

/// Selects the valid snapshot with the higher sequence number (tie -> A).
pub fn select_slot(a: &[u8], b: &[u8]) -> Option<Loaded> {
    let valid_a = decode_snapshot(a).map(|s| (s, seq_of(a).unwrap_or(0)));
    let valid_b = decode_snapshot(b).map(|s| (s, seq_of(b).unwrap_or(0)));
    match (valid_a, valid_b) {
        (Some((snap_a, seq_a)), Some((snap_b, seq_b))) => {
            if seq_b > seq_a {
                Some(Loaded {
                    snapshot: snap_b,
                    slot: 1,
                    seq: seq_b,
                })
            } else {
                Some(Loaded {
                    snapshot: snap_a,
                    slot: 0,
                    seq: seq_a,
                })
            }
        }
        (Some((snap, seq)), None) => Some(Loaded {
            snapshot: snap,
            slot: 0,
            seq,
        }),
        (None, Some((snap, seq))) => Some(Loaded {
            snapshot: snap,
            slot: 1,
            seq,
        }),
        (None, None) => None,
    }
}

pub fn is_fresh(now: u32, last_checked: u32) -> bool {
    last_checked != 0 && now != 0 && now.saturating_sub(last_checked) < FRESH_SECONDS
}

fn age_value(now: u32, last: u32) -> u32 {
    now.saturating_sub(last)
}

/// `just now` / `Nm ago` / `Nh ago` / `Nd ago` / `unknown`.
pub fn age_phrase(now: u32, last_checked: u32) -> String {
    let mut out = String::new();
    if last_checked == 0 || now == 0 {
        out.push_str("unknown");
        return out;
    }
    let age = age_value(now, last_checked);
    if age < 60 {
        out.push_str("just now");
    } else if age < 3600 {
        push_u32(&mut out, age / 60);
        out.push_str("m ago");
    } else if age < 86_400 {
        push_u32(&mut out, age / 3600);
        out.push_str("h ago");
    } else {
        push_u32(&mut out, age / 86_400);
        out.push_str("d ago");
    }
    out
}

/// Summary right-side label for the list.
pub fn checked_label(now: u32, last_checked: u32, just_checked: bool, checking: bool) -> String {
    if checking {
        return String::from("Checking\u{2026}");
    }
    if just_checked {
        return String::from("Checked just now");
    }
    let mut out = String::new();
    if last_checked == 0 || now == 0 {
        out.push_str("Last checked unknown");
        return out;
    }
    let age = age_value(now, last_checked);
    if age < 60 {
        out.push_str("Checked just now");
    } else if age < 3600 {
        out.push_str("Last checked ");
        push_u32(&mut out, age / 60);
        out.push_str("m ago");
    } else if age < 86_400 {
        out.push_str("Last checked ");
        push_u32(&mut out, age / 3600);
        out.push_str("h ago");
    } else {
        out.push_str("Last checked ");
        push_u32(&mut out, age / 86_400);
        out.push_str("d ago");
    }
    out
}

/// Banner copy for a failed check while the cached list is shown.
pub fn failure_banner(prefix: &str, now: u32, last_checked: u32) -> String {
    let mut out = String::new();
    out.push_str(prefix);
    out.push_str(" \u{00B7} Showing last check ");
    out.push_str(&age_phrase(now, last_checked));
    out
}
