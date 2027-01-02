//! Manifests, release metadata, identity aliases and the DSN1 image validator.

use alloc::string::String;

use dessen_data::json::{self, Field};

pub const ROOTS: [&str; 3] = ["/.crosspoint/plugins", "/plugins", "/.plugins"];
pub const MAX_MANIFEST_BYTES: usize = 8192;
pub const MAX_META_BYTES: usize = 8192;
pub const MAX_TITLE_BYTES: usize = 64;
pub const MAX_DESCRIPTION_BYTES: usize = 256;
pub const MAX_ID_BYTES: usize = 128;
pub const MAX_VERSION_BYTES: usize = 32;
pub const MAX_ICON_BYTES: usize = 64;
pub const MAX_REQUIRES_TOKENS: usize = 8;
pub const REQUIRE_PSRAM: u8 = 1;
pub const REQUIRE_TOUCH: u8 = 2;
pub const REQUIRE_BUTTONS: u8 = 4;

pub const DSN1_MAGIC: u32 = 0x314e_5344;
pub const DSN_API_VERSION: u32 = 1;
pub const DSN_IMAGE_RVC: u32 = 0x8000_0000;
pub const PSRAM_CAP: u32 = 4 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub title: String,
    pub id: String,
    pub version: String,
    pub icon: String,
    pub description: Option<String>,
    pub requires: u8,
}

pub fn clamp_utf8(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Replaces control characters (including newline/tab) with spaces and clamps
/// at a UTF-8 boundary.
pub fn sanitize(text: &str, max: usize) -> String {
    let mut out = String::new();
    let budget = max;
    if out.try_reserve_exact(text.len().min(budget + 4)).is_err() {
        return out;
    }
    for ch in text.chars() {
        let ch = if ch.is_control() { ' ' } else { ch };
        let mut buf = [0u8; 4];
        let piece = ch.encode_utf8(&mut buf);
        if out.len() + piece.len() > budget {
            break;
        }
        out.push_str(piece);
    }
    out
}

pub fn sanitize_trimmed(text: &str, max: usize) -> String {
    let mut out = sanitize(text, max);
    while out.ends_with(' ') {
        out.pop();
    }
    while out.starts_with(' ') {
        out.remove(0);
    }
    out
}

pub fn valid_icon_name(name: &str) -> bool {
    if name.is_empty() || name.len() > MAX_ICON_BYTES || name == "." || name == ".." {
        return false;
    }
    if name
        .bytes()
        .any(|byte| byte < 0x20 || byte == 0x7f || byte == b'/' || byte == b'\\')
    {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg")
}

pub fn parse_manifest(bytes: &[u8], folder: &str) -> Option<Manifest> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    let mut manifest = Manifest::default();
    let mut title_present = false;
    let mut bad = false;
    let ok = json::parse_object(bytes, &mut |key, field| match key {
        "title" => match field {
            Field::Str(raw) => {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_TITLE_BYTES) {
                    manifest.title = sanitize(&value, MAX_TITLE_BYTES);
                    title_present = true;
                } else {
                    bad = true;
                }
            }
            _ => bad = true,
        },
        "id" => match field {
            Field::Str(raw) => {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_ID_BYTES) {
                    manifest.id = sanitize(&value, MAX_ID_BYTES);
                } else {
                    bad = true;
                }
            }
            _ => bad = true,
        },
        "version" => match field {
            Field::Str(raw) => {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_VERSION_BYTES) {
                    manifest.version = sanitize(&value, MAX_VERSION_BYTES);
                } else {
                    bad = true;
                }
            }
            _ => bad = true,
        },
        "icon" => match field {
            Field::Str(raw) => {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_ICON_BYTES) {
                    if valid_icon_name(&value) {
                        manifest.icon = value;
                    }
                } else {
                    bad = true;
                }
            }
            _ => bad = true,
        },
        "description" => {
            // Optional metadata field: non-string or malformed description is
            // ignored and never invalidates the manifest (m9).
            if let Field::Str(raw) = field {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_DESCRIPTION_BYTES) {
                    let text = sanitize(&value, MAX_DESCRIPTION_BYTES);
                    manifest.description = (!text.is_empty()).then_some(text);
                }
            }
        }
        "requires" => match field {
            Field::Array(raw) => {
                let mut bits = 0u8;
                let array_ok =
                    json::parse_string_array_bounded(raw, MAX_REQUIRES_TOKENS, &mut |token| {
                        let bit = match token {
                            "psram" => REQUIRE_PSRAM,
                            "touch" => REQUIRE_TOUCH,
                            "buttons" => REQUIRE_BUTTONS,
                            _ => {
                                bad = true;
                                return false;
                            }
                        };
                        bits |= bit;
                        true
                    });
                if array_ok {
                    manifest.requires = bits;
                } else {
                    bad = true;
                }
            }
            _ => bad = true,
        },
        _ => {}
    });
    if !ok || bad {
        return None;
    }
    if !title_present || manifest.title.is_empty() {
        manifest.title = sanitize(clamp_utf8(folder, MAX_TITLE_BYTES), MAX_TITLE_BYTES);
    }
    Some(manifest)
}

/// Raw release metadata `app.json`: lenient on optional description, strict on
/// known field types; missing title/icon/version are allowed and validated by
/// the caller against the release.
pub fn parse_metadata(bytes: &[u8]) -> Option<Manifest> {
    if bytes.len() > MAX_META_BYTES {
        return None;
    }
    let mut manifest = Manifest::default();
    let mut bad = false;
    let ok = json::parse_object(bytes, &mut |key, field| match key {
        "title" => match field {
            Field::Str(raw) => {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_TITLE_BYTES) {
                    manifest.title = sanitize(&value, MAX_TITLE_BYTES);
                } else {
                    bad = true;
                }
            }
            _ => bad = true,
        },
        "id" => match field {
            Field::Str(raw) => {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_ID_BYTES) {
                    manifest.id = sanitize(&value, MAX_ID_BYTES);
                } else {
                    bad = true;
                }
            }
            _ => bad = true,
        },
        "version" => match field {
            Field::Str(raw) => {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_VERSION_BYTES) {
                    manifest.version = sanitize(&value, MAX_VERSION_BYTES);
                } else {
                    bad = true;
                }
            }
            _ => bad = true,
        },
        "icon" => match field {
            Field::Str(raw) => {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_ICON_BYTES) && valid_icon_name(&value) {
                    manifest.icon = value;
                } else {
                    bad = true;
                }
            }
            _ => bad = true,
        },
        "description" => {
            if let Field::Str(raw) = field {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, MAX_DESCRIPTION_BYTES) {
                    let text = sanitize(&value, MAX_DESCRIPTION_BYTES);
                    manifest.description = (!text.is_empty()).then_some(text);
                }
            }
        }
        _ => {}
    });
    if !ok || bad {
        return None;
    }
    Some(manifest)
}

/// Validates raw release metadata before it may be marked authoritative:
/// non-empty title, non-empty valid icon, version (when present) equal to the
/// release, and id (when present) matching the release app identity.
pub fn validate_release_metadata(app: &str, version: &str, bytes: &[u8]) -> Option<Manifest> {
    let mut meta = parse_metadata(bytes)?;
    meta.title = sanitize_trimmed(&meta.title, MAX_TITLE_BYTES);
    meta.description = meta
        .description
        .map(|d| sanitize(&d, MAX_DESCRIPTION_BYTES));
    if meta.title.is_empty() || !valid_icon_name(&meta.icon) {
        return None;
    }
    if !meta.id.is_empty() && !id_matches(app, &meta.id) {
        return None;
    }
    if !meta.version.is_empty() && meta.version != version {
        return None;
    }
    Some(meta)
}

/// Precheck an installed target manifest before starting the update
/// transaction: valid manifest for the expected app folder and version.
pub fn target_manifest_matches(app: &str, folder: &str, version: &str, bytes: &[u8]) -> bool {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return false;
    }
    let Some(m) = parse_manifest(bytes, folder) else {
        return false;
    };
    matches_installed(app, folder, &m.id) && m.version == version
}

pub fn canonical_id(app: &str) -> String {
    let mut out = String::from("org.example.");
    out.push_str(app);
    out
}

/// Known legacy folder and manifest-id aliases for the published Bento apps.
pub fn legacy_folders(app: &str) -> &'static [&'static str] {
    match app {
        "bento-library" => &["library"],
        "bento-firmware" => &["firmware"],
        "bento-stats" => &["reading-stats"],
        "bento-webnovels" => &["webnovel-reloaded"],
        _ => &[],
    }
}

pub fn legacy_ids(app: &str) -> &'static [&'static str] {
    match app {
        "bento-library" => &["org.example.library"],
        "bento-firmware" => &["org.example.firmware"],
        "bento-stats" => &["org.example.reading-stats"],
        "bento-webnovels" => &["org.example.webnovel-reloaded"],
        _ => &[],
    }
}

pub fn folder_matches(app: &str, folder: &str) -> bool {
    folder == app || legacy_folders(app).contains(&folder)
}

pub fn id_matches(app: &str, id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    let canonical = canonical_id(app);
    id == canonical || legacy_ids(app).contains(&id)
}

/// Installed identity match by folder or manifest id (including legacy names);
/// an empty manifest id matches by folder alias.
pub fn matches_installed(app: &str, folder: &str, id: &str) -> bool {
    folder_matches(app, folder) || id_matches(app, id)
}

pub fn package_id_matches(app: &str, id: &str) -> bool {
    id_matches(app, id)
}

pub fn title_for_app(app: &str) -> &'static str {
    match app {
        "bento-home" => "Bento Home",
        "bento-library" => "Bento Library",
        "bento-firmware" => "Bento Firmware",
        "bento-stats" => "Bento Stats",
        "bento-webnovels" => "Bento Webnovels",
        "bento-apps" => "Bento Apps",
        _ => "Bento plugin",
    }
}

/// Validates a DSN1 image header and the entry/EOF probes from an in-memory
/// package file. The app is always PSRAM (the manifest requires it).
pub fn validate_dsn1_slice(bytes: &[u8]) -> bool {
    if bytes.len() < 20 {
        return false;
    }
    let read_u32 =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let magic = read_u32(0);
    let mem_size = read_u32(4);
    let entry = read_u32(8);
    let api = read_u32(12);
    if magic != DSN1_MAGIC {
        return false;
    }
    if api & DSN_IMAGE_RVC != 0 || api & !DSN_IMAGE_RVC != DSN_API_VERSION {
        return false;
    }
    if mem_size % 16 != 0 || !(32..=PSRAM_CAP).contains(&mem_size) {
        return false;
    }
    if entry < 16 || entry >= mem_size || entry % 4 != 0 {
        return false;
    }
    // 4-byte probe at entry.
    let entry_end = match (entry as usize).checked_add(4) {
        Some(v) => v,
        None => return false,
    };
    if bytes.len() < entry_end {
        return false;
    }
    // EOF probe read(mem_size)==0: files longer than mem_size fail, shorter
    // files pass (read-at-EOF returns 0).
    if bytes.len() > mem_size as usize {
        return false;
    }
    true
}
