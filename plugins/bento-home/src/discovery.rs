//! Plugin discovery and pure validation: three firmware plugin roots, direct
//! child folders (quarantine `.installing` skipped), compact manifests and
//! on-device `device.json` catalog manifests (<= 8 KiB each), manifest
//! `requires` filtering, and the dessen RV32IM DSN1 image validator used
//! before offering and before launching a plugin. Dessen apps (`app.bin`)
//! take precedence over a device catalog in the same folder; web-only
//! (`plugin.js` without `device.json`/`app.bin`) and event-only/README-only
//! folders are omitted because they have no launchable on-device surface.

use alloc::string::String;
use alloc::vec::Vec;

use crate::text;
use dessen_data::json::{self, Field};
use dessen_data::library::{fnv1a, nonempty_hash};

pub const ROOTS: [&str; 3] = ["/.crosspoint/plugins", "/plugins", "/.plugins"];
pub const MAX_MANIFEST_BYTES: usize = 8192;
/// Bound for `device.json` (CrossPoint's on-device catalog manifest).
pub const MAX_DEVICE_BYTES: usize = 8192;
pub const DSN1_MAGIC: u32 = 0x314e_5344; // "DSN1" little-endian
pub const DSN_API_VERSION: u32 = 1;
pub const DSN_IMAGE_RVC: u32 = 0x8000_0000;
pub const PSRAM_CAP: u32 = 4 * 1024 * 1024;
pub const NO_PSRAM_CAP: u32 = 128 * 1024;
/// Non-Library plugin candidates discovered: 4 built-in entries + 43 plugins
/// (plus the special Bento Stats / optional Library entries, which do not
/// count here) fits 48 without Library; with Library present the merge sees
/// one extra default, trims a plugin to 48 and sets the omitted notice.
pub const MAX_PLUGIN_CANDIDATES: usize = 43;
/// Directories parsed per plugin root and processed across all roots: enough
/// to fill the 48-entry deck plus bounded room for skipped/invalid folders.
pub const MAX_DIRS_PER_ROOT: usize = 64;
pub const MAX_DIRS_TOTAL: usize = 96;
const MAX_USED_IDS: usize = 48;
pub const MAX_REQUIRES_TOKENS: usize = 8;
pub const REQUIRE_PSRAM: u8 = 1;
pub const REQUIRE_TOUCH: u8 = 2;
pub const REQUIRE_BUTTONS: u8 = 4;
const REQUIRE_KNOWN: u8 = REQUIRE_PSRAM | REQUIRE_TOUCH | REQUIRE_BUTTONS;

const RESERVED_IDS: [&str; 8] = [
    "settings",
    "file-transfer",
    "file-explorer",
    "plugins",
    "library",
    "bento-library",
    "bento-stats",
    "reading-stats",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceFacts {
    pub has_touch: bool,
    pub has_buttons: bool,
    pub has_psram: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub title: String,
    pub id: String,
    pub version: String,
    /// Validated icon basename (png/jpg/jpeg, no separators/controls), or empty.
    pub icon: String,
    /// Bitflags of known `requires` tokens (psram/touch/buttons); bounded.
    pub requires: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PluginKind {
    /// Dessen RV32IM app (`app.bin`, DSN1-validated).
    #[default]
    App,
    /// CrossPoint `device.json` catalog (`browse.url` present); opens through
    /// the native Plugins picker because the dessen ABI cannot launch it
    /// directly.
    Catalog,
}

/// The picked fields of a valid on-device catalog manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceCatalog {
    /// `title` (clamped to 64 bytes), empty when absent.
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginCandidate {
    pub folder: String,
    pub dir: String,
    pub label: String,
    pub id_string: String,
    pub id_hash: u64,
    pub manifest_id: String,
    pub version: String,
    pub icon_name: String,
    pub icon_src: Option<String>,
    pub icon_cache: Option<String>,
    pub kind: PluginKind,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Discovery {
    pub library: Option<PluginCandidate>,
    /// The standalone Bento Stats plugin (or legacy reading-stats identity)
    /// when installed and valid.
    pub reading_stats: Option<PluginCandidate>,
    pub plugins: Vec<PluginCandidate>,
    /// More valid plugins were found than the 48-entry record can hold.
    pub truncated: bool,
}

/// The storage operations discovery needs; host tests implement this over an
/// in-memory tree, `device.rs` over `xpui_dessen::system`.
pub trait DiscoveryFs {
    fn list_dir(&mut self, dir: &str, out: &mut [u8]) -> i32;
    fn read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32;
    fn app_dir(&mut self) -> Option<String>;
}

pub fn id_string_for(folder: &str, used_hashes: &[u64]) -> Option<String> {
    let reserved = RESERVED_IDS.contains(&folder);
    let plain_hash = id_hash(folder);
    let collision = used_hashes.contains(&plain_hash);
    let candidate = if reserved || collision {
        let mut prefixed = String::new();
        prefixed.try_reserve_exact(7 + folder.len()).ok()?;
        prefixed.push_str("plugin:");
        prefixed.push_str(folder);
        prefixed
    } else {
        text::copy_string(folder)?
    };
    let candidate_hash = id_hash(&candidate);
    if used_hashes.contains(&candidate_hash) {
        return None;
    }
    Some(candidate)
}

pub fn id_hash(id: &str) -> u64 {
    nonempty_hash(fnv1a(id.as_bytes()))
}

fn clamp_utf8(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn valid_icon_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 64 || name == "." || name == ".." {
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

/// Parses one compact plugin manifest (valid JSON object; title optional with
/// folder fallback, clamped; icon optional/basename; requires strict array of
/// strings). Returns `None` for malformed JSON or a non-array/non-string
/// `requires`.
pub fn parse_manifest(bytes: &[u8], folder: &str) -> Option<Manifest> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return None;
    }
    let mut manifest = Manifest::default();
    let mut title_present = false;
    let mut bad = false;
    let ok = json::parse_object(bytes, &mut |key, field| match key {
        "title" => {
            if let Field::Str(raw) = field {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, 64) {
                    manifest.title = value;
                    title_present = true;
                } else {
                    bad = true;
                }
            } else {
                bad = true;
            }
        }
        "id" => {
            if let Field::Str(raw) = field {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, 128) {
                    manifest.id = value;
                } else {
                    bad = true;
                }
            } else {
                bad = true;
            }
        }
        "version" => {
            if let Field::Str(raw) = field {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, 32) {
                    manifest.version = value;
                } else {
                    bad = true;
                }
            } else {
                bad = true;
            }
        }
        "icon" => {
            if let Field::Str(raw) = field {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, 64) {
                    if valid_icon_name(&value) {
                        manifest.icon = value;
                    }
                } else {
                    bad = true;
                }
            } else {
                bad = true;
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
        manifest.title = text::copy_string(clamp_utf8(folder, 64))?;
    }
    Some(manifest)
}

/// Parses an on-device catalog manifest (`device.json`): valid JSON object
/// <= 8 KiB with a string `browse.url` non-empty and optional string `title`
/// (clamped to 64 bytes). Unknown fields are ignored; an event-only or
/// README-only manifest, malformed JSON, oversize input, or non-string/empty
/// URL returns `None` (not a launchable catalog).
pub fn parse_device_catalog(bytes: &[u8]) -> Option<DeviceCatalog> {
    if bytes.len() > MAX_DEVICE_BYTES {
        return None;
    }
    let mut catalog = DeviceCatalog::default();
    let mut has_browse = false;
    let ok = json::parse_object(bytes, &mut |key, field| match key {
        "title" => {
            if let Field::Str(raw) = field {
                let mut value = String::new();
                if json::decode_string(raw, &mut value, 64) {
                    catalog.title = value;
                }
            }
        }
        "browse" => {
            has_browse = false;
            if let Field::Object(raw) = field {
                let mut url_ok = false;
                let nested = json::parse_object(raw, &mut |nkey, nfield| {
                    if nkey == "url"
                        && let Field::Str(url_raw) = nfield
                    {
                        let mut url = String::new();
                        if json::decode_string(url_raw, &mut url, 512) && !url.is_empty() {
                            url_ok = true;
                        }
                    }
                });
                has_browse = nested && url_ok;
            }
        }
        _ => {}
    });
    if !ok || !has_browse {
        return None;
    }
    Some(catalog)
}

/// Bounded read of a small config file into the shared 513 B small buffer or
/// the lazily allocated `large` buffer (cap+1 bytes); returns the parsed
/// value or `None` for missing/oversize/invalid input.
fn read_bounded<T>(
    fs: &mut impl DiscoveryFs,
    path: &str,
    small: &mut [u8],
    large: &mut Vec<u8>,
    cap: usize,
    parse: impl FnOnce(&[u8]) -> Option<T>,
) -> Option<T> {
    let got = fs.read_at(path, 0, small);
    if got <= 0 {
        return None;
    }
    let small_len = (got as usize).min(small.len());
    if small_len < 512 {
        return parse(&small[..small_len]);
    }
    if large.is_empty() {
        if large.try_reserve_exact(cap + 1).is_err() {
            return None;
        }
        large.resize(cap + 1, 0);
    }
    if large.len() < cap + 1 {
        return None;
    }
    let len = read_small_into(fs, path, cap, large)?;
    parse(&large[..len])
}

/// Re-validates a device.json catalog file (used by the launch probe).
pub fn validate_device_catalog_file(fs: &mut impl DiscoveryFs, path: &str) -> bool {
    let mut small: Vec<u8> = Vec::new();
    if small.try_reserve_exact(513).is_err() {
        return false;
    }
    small.resize(513, 0);
    let mut large: Vec<u8> = Vec::new();
    read_bounded(
        fs,
        path,
        &mut small,
        &mut large,
        MAX_DEVICE_BYTES,
        |bytes| parse_device_catalog(bytes).map(|_| ()),
    )
    .is_some()
}

/// Home-side `requires` filter: known tokens are checked against the device;
/// an unknown token or any unmet requirement omits the plugin.
pub fn requires_ok(requires: u8, facts: DeviceFacts) -> bool {
    if requires & !REQUIRE_KNOWN != 0 {
        return false;
    }
    if requires & REQUIRE_PSRAM != 0 && !facts.has_psram {
        return false;
    }
    if requires & REQUIRE_TOUCH != 0 && !facts.has_touch {
        return false;
    }
    if requires & REQUIRE_BUTTONS != 0 && !facts.has_buttons {
        return false;
    }
    true
}

/// Validates a dessen RV32IM image with bounded reads. `read` receives
/// `(offset, out)` and answers bytes written, 0 at/past EOF, or a negative
/// error.
pub fn validate_dsn1_read(
    read: &mut impl FnMut(u32, &mut [u8]) -> i32,
    facts: DeviceFacts,
) -> bool {
    // Header plus the first 4 payload bytes in one read: for the common
    // entry=16 image this also validates the entry probe without a second
    // open/read. A later entry gets its own 4-byte probe below.
    let mut header = [0u8; 20];
    if read(0, &mut header) != 20 {
        return false;
    }
    let magic = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let mem_size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    let entry = u32::from_le_bytes([header[8], header[9], header[10], header[11]]);
    let api = u32::from_le_bytes([header[12], header[13], header[14], header[15]]);
    if magic != DSN1_MAGIC {
        return false;
    }
    if api & DSN_IMAGE_RVC != 0 || api & !DSN_IMAGE_RVC != DSN_API_VERSION {
        return false;
    }
    let cap = if facts.has_psram {
        PSRAM_CAP
    } else {
        NO_PSRAM_CAP
    };
    if mem_size % 16 != 0 || mem_size < 32 || mem_size > cap {
        return false;
    }
    if entry < 16 || entry >= mem_size || entry % 4 != 0 {
        return false;
    }
    if entry != 16 {
        let mut probe = [0u8; 4];
        if read(entry, &mut probe) != 4 {
            return false;
        }
    }
    let mut end = [0u8; 1];
    read(mem_size, &mut end) == 0
}

pub fn validate_dsn1_file(fs: &mut impl DiscoveryFs, path: &str, facts: DeviceFacts) -> bool {
    let mut read = |offset: u32, out: &mut [u8]| fs.read_at(path, offset, out);
    validate_dsn1_read(&mut read, facts)
}

fn ascii_ci_cmp(a: &str, b: &str) -> core::cmp::Ordering {
    let mut ai = a.bytes();
    let mut bi = b.bytes();
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return core::cmp::Ordering::Equal,
            (None, Some(_)) => return core::cmp::Ordering::Less,
            (Some(_), None) => return core::cmp::Ordering::Greater,
            (Some(ac), Some(bc)) => {
                let al = ac.to_ascii_lowercase();
                let bl = bc.to_ascii_lowercase();
                if al != bl {
                    return al.cmp(&bl);
                }
            }
        }
    }
}

fn join_path(dir: &str, name: &str) -> Option<String> {
    let len = dir.len().checked_add(1 + name.len())?;
    let mut out = String::new();
    out.try_reserve_exact(len).ok()?;
    out.push_str(dir);
    out.push('/');
    out.push_str(name);
    Some(out)
}

fn read_small_into(
    fs: &mut impl DiscoveryFs,
    path: &str,
    cap: usize,
    buf: &mut [u8],
) -> Option<usize> {
    if buf.len() < cap.checked_add(1)? {
        return None;
    }
    let got = fs.read_at(path, 0, buf);
    if got <= 0 || got as usize > cap {
        return None;
    }
    Some(got as usize)
}

fn parse_folder_listing(bytes: &[u8], out: &mut [(u32, u16); MAX_DIRS_PER_ROOT]) -> (usize, bool) {
    let mut count = 0usize;
    let mut overflow = false;
    let mut pos = 0usize;
    while pos < bytes.len() {
        let end = bytes[pos..]
            .iter()
            .position(|&byte| byte == b'\n')
            .map(|at| pos + at)
            .unwrap_or(bytes.len());
        let line = &bytes[pos..end];
        let line_start = pos;
        pos = if end < bytes.len() {
            end + 1
        } else {
            bytes.len()
        };
        let Some(name_bytes) = line.strip_suffix(b"/") else {
            continue;
        };
        if name_bytes.is_empty() || name_bytes.starts_with(b".") || name_bytes.contains(&b'/') {
            continue;
        }
        if core::str::from_utf8(name_bytes).is_err() || name_bytes.len() > u16::MAX as usize {
            continue;
        }
        if count >= MAX_DIRS_PER_ROOT {
            overflow = true;
            break;
        }
        out[count] = (line_start as u32, name_bytes.len() as u16);
        count += 1;
    }
    out[..count].sort_unstable_by(|a, b| {
        let name = |entry: &(u32, u16)| {
            let start = entry.0 as usize;
            let len = entry.1 as usize;
            core::str::from_utf8(&bytes[start..start + len]).unwrap_or("")
        };
        ascii_ci_cmp(name(a), name(b)).then_with(|| name(a).as_bytes().cmp(name(b).as_bytes()))
    });
    (count, overflow)
}

/// Enumerates the three plugin roots, validates manifests and `app.bin`
/// targets, filters `requires`, and separates the Library plugin identity.
/// Directory parsing/processing and retained candidate sets are bounded and
/// all retained allocations are fallible so a large or malformed listing
/// degrades to a truncated deck/notice instead of aborting.
pub fn discover(fs: &mut impl DiscoveryFs, facts: DeviceFacts) -> Discovery {
    let own_dir = fs.app_dir();
    let mut seen_hashes: Vec<u64> = Vec::new();
    if seen_hashes.try_reserve_exact(MAX_DIRS_TOTAL).is_err() {
        return Discovery::default();
    }
    let mut used_hashes = [0u64; MAX_USED_IDS];
    let mut used_count = 0usize;
    let mut discovery = Discovery::default();
    if discovery.plugins.try_reserve_exact(4).is_err() {
        return Discovery::default();
    }
    let mut library_seen = false;
    let mut reading_stats_seen = false;
    let mut processed_dirs = 0usize;
    let mut entries = [(0u32, 0u16); MAX_DIRS_PER_ROOT];

    let mut listing: Vec<u8> = Vec::new();
    if listing.try_reserve_exact(1024).is_err() {
        return discovery;
    }
    listing.resize(1024, 0);
    // Most manifests are a few hundred bytes: read into a small shared buffer
    // first and allocate the full 8 KiB cap only when a manifest actually
    // exceeds it (still bounded by MAX_MANIFEST_BYTES).
    let mut manifest_small: Vec<u8> = Vec::new();
    if manifest_small.try_reserve_exact(513).is_err() {
        return discovery;
    }
    manifest_small.resize(513, 0);
    let mut manifest_buf: Vec<u8> = Vec::new();

    'roots: for root in ROOTS {
        if processed_dirs >= MAX_DIRS_TOTAL {
            discovery.truncated = true;
            break;
        }
        let mut got = fs.list_dir(root, &mut listing);
        if got == -3 && listing.len() < 8192 {
            let mut grown: Vec<u8> = Vec::new();
            if grown.try_reserve_exact(8192).is_err() {
                discovery.truncated = true;
                continue;
            }
            grown.resize(8192, 0);
            listing = grown;
            got = fs.list_dir(root, &mut listing);
        }
        if got <= 0 {
            continue;
        }
        let len = (got as usize).min(listing.len());
        let (count, overflow) = parse_folder_listing(&listing[..len], &mut entries);
        if overflow {
            discovery.truncated = true;
        }
        for &(start, name_len) in entries[..count].iter() {
            if processed_dirs >= MAX_DIRS_TOTAL {
                discovery.truncated = true;
                break 'roots;
            }
            let start = start as usize;
            let Some(name_bytes) = listing.get(start..start + usize::from(name_len)) else {
                continue;
            };
            let Ok(folder) = core::str::from_utf8(name_bytes) else {
                continue;
            };
            let folder_hash = nonempty_hash(fnv1a(folder.as_bytes()));
            if seen_hashes.contains(&folder_hash) {
                continue;
            }
            if seen_hashes.len() >= seen_hashes.capacity() {
                discovery.truncated = true;
                break 'roots;
            }
            seen_hashes.push(folder_hash);
            processed_dirs += 1;
            let Some(dir) = join_path(root, folder) else {
                continue;
            };
            if own_dir.as_deref() == Some(dir.as_str()) || dir.len() > 200 {
                continue;
            }
            // Quarantine: a plugin folder with `.installing` is mid-install.
            let Some(installing) = join_path(&dir, ".installing") else {
                continue;
            };
            let mut probe = [0u8; 1];
            if fs.read_at(&installing, 0, &mut probe) >= 0 {
                continue;
            }
            let manifest_path = join_path(&dir, "manifest.json");
            let manifest = manifest_path.as_deref().and_then(|path| {
                read_bounded(
                    fs,
                    path,
                    &mut manifest_small,
                    &mut manifest_buf,
                    MAX_MANIFEST_BYTES,
                    |bytes| parse_manifest(bytes, folder),
                )
            });
            let is_bento_library = manifest.as_ref().is_some_and(|m| {
                m.id == "org.example.bento-library"
                    || (m.id.is_empty() && folder == "bento-library")
            });
            let is_library = is_bento_library
                || manifest.as_ref().is_some_and(|m| {
                    m.id == "org.example.library" || (m.id.is_empty() && folder == "library")
                });
            if is_library {
                if library_seen {
                    continue;
                }
                library_seen = true;
            }
            let is_bento_stats = manifest.as_ref().is_some_and(|m| {
                m.id == "org.example.bento-stats" || (m.id.is_empty() && folder == "bento-stats")
            });
            let is_reading_stats = is_bento_stats
                || manifest.as_ref().is_some_and(|m| {
                    m.id == "org.example.reading-stats"
                        || (m.id.is_empty() && folder == "reading-stats")
                });
            if is_reading_stats {
                if reading_stats_seen {
                    continue;
                }
                reading_stats_seen = true;
            }
            if let Some(m) = manifest.as_ref()
                && !requires_ok(m.requires, facts)
            {
                continue;
            }
            // Native PluginCatalog runs a valid `app.bin` first; only when
            // there is no valid Dessen app fall back to the device catalog.
            let app_ok = manifest.is_some()
                && join_path(&dir, "app.bin")
                    .is_some_and(|app_bin| validate_dsn1_file(fs, &app_bin, facts));
            if (is_library || is_reading_stats) && !app_ok {
                continue;
            }
            let catalog = if app_ok {
                None
            } else {
                join_path(&dir, "device.json").and_then(|path| {
                    read_bounded(
                        fs,
                        &path,
                        &mut manifest_small,
                        &mut manifest_buf,
                        MAX_DEVICE_BYTES,
                        parse_device_catalog,
                    )
                })
            };
            if !app_ok && catalog.is_none() {
                continue;
            }
            let kind = if app_ok {
                PluginKind::App
            } else {
                PluginKind::Catalog
            };
            let id_string = if is_library {
                let Some(id) = text::copy_string("library") else {
                    discovery.truncated = true;
                    continue;
                };
                id
            } else if is_reading_stats {
                let Some(id) = text::copy_string(if is_bento_stats {
                    "bento-stats"
                } else {
                    "reading-stats"
                }) else {
                    discovery.truncated = true;
                    continue;
                };
                id
            } else {
                let Some(id) = id_string_for(folder, &used_hashes[..used_count]) else {
                    continue;
                };
                id
            };
            let hash = id_hash(&id_string);
            if used_hashes[..used_count].contains(&hash) {
                continue;
            }
            if used_count >= MAX_USED_IDS {
                discovery.truncated = true;
                continue;
            }
            used_hashes[used_count] = hash;
            used_count += 1;
            let Some(folder) = text::copy_string(folder) else {
                discovery.truncated = true;
                continue;
            };
            let label = if kind == PluginKind::App {
                let Some(m) = manifest.as_ref() else {
                    continue;
                };
                let Some(title) = text::copy_string(&m.title) else {
                    discovery.truncated = true;
                    continue;
                };
                title
            } else if let Some(device) = catalog
                && !device.title.is_empty()
            {
                device.title
            } else if let Some(m) = manifest.as_ref()
                && !m.title.is_empty()
            {
                let Some(title) = text::copy_string(&m.title) else {
                    discovery.truncated = true;
                    continue;
                };
                title
            } else {
                let Some(title) = text::copy_string(clamp_utf8(&folder, 64)) else {
                    discovery.truncated = true;
                    continue;
                };
                title
            };
            let (manifest_id, version) = match manifest.as_ref() {
                Some(m) => {
                    let Some(id) = text::copy_string(&m.id) else {
                        discovery.truncated = true;
                        continue;
                    };
                    let Some(version) = text::copy_string(&m.version) else {
                        discovery.truncated = true;
                        continue;
                    };
                    (id, version)
                }
                None => (String::new(), String::new()),
            };
            let icon_name = match manifest.as_ref() {
                Some(m) => {
                    let Some(icon) = text::copy_string(&m.icon) else {
                        discovery.truncated = true;
                        continue;
                    };
                    icon
                }
                None => String::new(),
            };
            let (icon_src, icon_cache) = if !icon_name.is_empty() {
                if let Some(src) = join_path(&dir, &icon_name) {
                    let mut icon_probe = [0u8; 1];
                    if fs.read_at(&src, 0, &mut icon_probe) >= 0 {
                        match crate::icon::try_cache_name(
                            &folder,
                            &manifest_id,
                            &version,
                            &icon_name,
                        ) {
                            Some(cache) => (Some(src), Some(cache)),
                            None => (None, None),
                        }
                    } else {
                        (None, None)
                    }
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            };
            let candidate = PluginCandidate {
                folder,
                dir,
                label,
                id_string,
                id_hash: hash,
                manifest_id,
                version,
                icon_name,
                icon_src,
                icon_cache,
                kind,
            };
            if is_library {
                discovery.library = Some(candidate);
            } else if is_reading_stats {
                discovery.reading_stats = Some(candidate);
            } else if discovery.plugins.len() < MAX_PLUGIN_CANDIDATES {
                let len = discovery.plugins.len();
                if len == discovery.plugins.capacity() {
                    let grow = len.max(4).min(MAX_PLUGIN_CANDIDATES - len);
                    if grow == 0 || discovery.plugins.try_reserve_exact(grow).is_err() {
                        discovery.truncated = true;
                        continue;
                    }
                }
                discovery.plugins.push(candidate);
            } else {
                discovery.truncated = true;
            }
        }
    }
    discovery
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeMap;

    struct MemFs {
        dirs: BTreeMap<String, Vec<String>>,
        files: BTreeMap<String, Vec<u8>>,
        app_dir: String,
    }

    impl MemFs {
        fn new() -> MemFs {
            MemFs {
                dirs: BTreeMap::new(),
                files: BTreeMap::new(),
                app_dir: String::from("/plugins/bento-home"),
            }
        }
        fn add_file(&mut self, path: &str, bytes: &[u8]) {
            self.files.insert(String::from(path), bytes.to_vec());
        }
        fn add_dir(&mut self, path: &str, entries: &[&str]) {
            self.dirs.insert(
                String::from(path),
                entries.iter().map(|e| String::from(*e)).collect(),
            );
        }
    }

    impl DiscoveryFs for MemFs {
        fn list_dir(&mut self, dir: &str, out: &mut [u8]) -> i32 {
            let Some(entries) = self.dirs.get(dir) else {
                return -2;
            };
            let joined = entries.join("\n");
            let bytes = joined.as_bytes();
            if bytes.len() > out.len() {
                return -3;
            }
            out[..bytes.len()].copy_from_slice(bytes);
            bytes.len() as i32
        }
        fn read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32 {
            let Some(bytes) = self.files.get(path) else {
                return -2;
            };
            let start = offset as usize;
            if start >= bytes.len() {
                return 0;
            }
            let n = (bytes.len() - start).min(out.len());
            out[..n].copy_from_slice(&bytes[start..start + n]);
            n as i32
        }
        fn app_dir(&mut self) -> Option<String> {
            Some(self.app_dir.clone())
        }
    }

    fn dsn1(file_len: usize, mem_size: u32, entry: u32, api: u32) -> Vec<u8> {
        let mut bytes = alloc::vec![0xAAu8; file_len];
        if file_len >= 16 {
            bytes[0..4].copy_from_slice(&DSN1_MAGIC.to_le_bytes());
            if file_len >= 8 {
                bytes[4..8].copy_from_slice(&mem_size.to_le_bytes());
            }
            if file_len >= 12 {
                bytes[8..12].copy_from_slice(&entry.to_le_bytes());
            }
            if file_len >= 16 {
                bytes[12..16].copy_from_slice(&api.to_le_bytes());
            }
        }
        bytes
    }

    fn facts() -> DeviceFacts {
        DeviceFacts {
            has_touch: true,
            has_buttons: true,
            has_psram: true,
        }
    }

    #[test]
    fn dsn1_validator_matrix() {
        let ok = |bytes: Vec<u8>, facts: DeviceFacts| {
            validate_dsn1_read(
                &mut |offset, out| {
                    let start = offset as usize;
                    if start >= bytes.len() {
                        return 0;
                    }
                    let n = (bytes.len() - start).min(out.len());
                    out[..n].copy_from_slice(&bytes[start..start + n]);
                    n as i32
                },
                facts,
            )
        };
        assert!(ok(dsn1(64, 64, 16, 1), facts()));
        assert!(ok(dsn1(64, 64, 20, 1), facts())); // entry beyond the first probe
        assert!(!ok(dsn1(20, 64, 20, 1), facts())); // entry bytes unreadable
        assert!(ok(dsn1(20, 64, 16, 1), facts())); // compact file, payload+entry readable
        assert!(!ok(dsn1(64, 64, 16, 2), facts()));
        assert!(!ok(dsn1(64, 64, 16, 0x8000_0001), facts()));
        assert!(ok(
            dsn1(64, 64, 16, 1),
            DeviceFacts {
                has_psram: false,
                ..facts()
            }
        ));
        assert!(!ok(
            dsn1(64, NO_PSRAM_CAP + 16, 16, 1),
            DeviceFacts {
                has_psram: false,
                ..facts()
            }
        ));
        assert!(!ok(dsn1(16, 64, 16, 1), facts())); // header only
        assert!(!ok(dsn1(8, 64, 16, 1), facts()));
        assert!(!ok(dsn1(64, 40, 16, 1), facts())); // unaligned
        assert!(!ok(dsn1(64, 16, 16, 1), facts())); // <32
        assert!(!ok(dsn1(65, 64, 16, 1), facts())); // file > mem_size
        assert!(!ok(dsn1(64, 64, 18, 1), facts())); // misaligned entry
        assert!(!ok(dsn1(64, 64, 12, 1), facts())); // entry < 16
        assert!(!ok(dsn1(64, 64, 64, 1), facts())); // entry out of range
        let mut corrupt = dsn1(64, 64, 16, 1);
        corrupt[0] = b'X';
        assert!(!ok(corrupt, facts()));
        assert!(!ok(dsn1(64, PSRAM_CAP + 16, 16, 1), facts())); // > PSRAM cap
        // A negative read error on the header/entry/EOF read rejects the target.
        let bytes = dsn1(64, 64, 20, 1);
        let mut negative_entry = false;
        assert!(!validate_dsn1_read(
            &mut |offset, out| {
                if offset == 20 && !negative_entry {
                    negative_entry = true;
                    return -2;
                }
                let start = offset as usize;
                if start >= bytes.len() {
                    return 0;
                }
                let n = (bytes.len() - start).min(out.len());
                out[..n].copy_from_slice(&bytes[start..start + n]);
                n as i32
            },
            facts()
        ));
        assert!(!validate_dsn1_read(&mut |_, _| -4, facts()));
    }

    #[test]
    fn manifest_requires_and_filter() {
        let manifest = parse_manifest(
            br#"{"title":"Sketch","id":"org.example.sketch","version":"1.2","icon":"sk.png","requires":["psram","touch"]}"#,
            "sketchpad",
        )
        .unwrap();
        assert_eq!(manifest.title, "Sketch");
        assert!(manifest.title.len() <= 64);
        assert!(requires_ok(manifest.requires, facts()));
        assert!(!requires_ok(
            manifest.requires,
            DeviceFacts {
                has_touch: false,
                ..facts()
            }
        ));
        assert!(parse_manifest(br#"{"requires":["wifi"]}"#, "x").is_none());
        assert!(parse_manifest(br#"{"title":"A","requires":"psram"}"#, "x").is_none());
        assert!(parse_manifest(b"{bad", "x").is_none());
        let fallback = parse_manifest(br#"{}"#, "folder").unwrap();
        assert_eq!(fallback.title, "folder");
    }

    #[test]
    fn manifest_requires_bounds_oversize_escapes_and_icon() {
        // 8 requires tokens are the cap; duplicate tokens dedupe into bits.
        let eight = br#"{"requires":["psram","psram","touch","buttons","psram","touch","buttons","psram"]}"#;
        let ok = parse_manifest(eight, "dup").unwrap();
        assert_eq!(ok.requires, REQUIRE_PSRAM | REQUIRE_TOUCH | REQUIRE_BUTTONS);
        // A 9th token (even a duplicate) is rejected without collecting.
        let nine = br#"{"requires":["psram","psram","psram","psram","psram","psram","psram","psram","psram"]}"#;
        assert!(parse_manifest(nine, "nine").is_none());

        // Thousands of duplicate or empty tokens stay bounded and rejected.
        let mut many = alloc::vec::Vec::new();
        many.extend_from_slice(br#"{"requires":["#);
        for i in 0..1000 {
            if i > 0 {
                many.push(b',');
            }
            many.extend_from_slice(b"\"psram\"");
        }
        many.extend_from_slice(b"]}");
        assert!(many.len() <= MAX_MANIFEST_BYTES);
        assert!(parse_manifest(&many, "many").is_none());
        let mut empties = alloc::vec::Vec::new();
        empties.extend_from_slice(br#"{"requires":["#);
        for i in 0..2000 {
            if i > 0 {
                empties.push(b',');
            }
            empties.extend_from_slice(b"\"\"");
        }
        empties.extend_from_slice(b"]}");
        assert!(empties.len() <= MAX_MANIFEST_BYTES);
        assert!(parse_manifest(&empties, "empty").is_none());

        // Oversize manifests (>8 KiB) are rejected before parsing.
        let mut big = alloc::vec![b' '; MAX_MANIFEST_BYTES + 1];
        big[0] = b'{';
        big[1] = b'}';
        assert!(parse_manifest(&big, "big").is_none());
        assert!(parse_manifest(&[b'{'; MAX_MANIFEST_BYTES + 1], "big2").is_none());

        // Escapes/unicode in strings; control/separator/control-char icons
        // fall back instead of being accepted.
        let escaped = parse_manifest(
            br#"{"title":"Caf\u00e9 \"Quoted\"","icon":"bad\u0001.png","requires":["psram"]}"#,
            "esc",
        )
        .unwrap();
        assert_eq!(escaped.title, "Café \"Quoted\"");
        assert!(escaped.icon.is_empty());
        let sep = parse_manifest(br#"{"icon":"../escape.png"}"#, "sep").unwrap();
        assert!(sep.icon.is_empty());
        assert!(parse_manifest(br#"{"icon":7}"#, "badtype").is_none());
        assert!(parse_manifest(br#"{"title":"T","requires":["psram"]} trailing"#, "t").is_none());
    }

    #[test]
    fn manifest_parse_handles_unicode_fallback_and_trailing_whitespace() {
        let parsed = parse_manifest(br#" { "title" : "Tidefall \u2014 One" } "#, "f").unwrap();
        assert_eq!(parsed.title, "Tidefall — One");
        let fallback = parse_manifest(br#"{"title":""}"#, "fallback").unwrap();
        assert_eq!(fallback.title, "fallback");
    }

    #[test]
    fn discovery_roots_quarantine_priority_and_cap() {
        let mut fs = MemFs::new();
        let entries_cross = alloc::vec!["zeta/", "alpha/", "hidden/", ".dot/"];
        fs.add_dir("/.crosspoint/plugins", &entries_cross);
        fs.add_dir("/plugins", &["alpha/", "beta/", "library/", "bento-home/"]);
        fs.add_dir("/.plugins", &["gamma/"]);
        fs.add_file(
            "/.crosspoint/plugins/alpha/manifest.json",
            br#"{"title":"Alpha"}"#,
        );
        fs.add_file("/.crosspoint/plugins/alpha/app.bin", &dsn1(64, 64, 16, 1));
        fs.add_file(
            "/.crosspoint/plugins/zeta/manifest.json",
            br#"{"title":"Zeta"}"#,
        );
        fs.add_file("/.crosspoint/plugins/zeta/app.bin", &dsn1(64, 64, 16, 1));
        fs.add_file(
            "/.crosspoint/plugins/hidden/manifest.json",
            br#"{"title":"Hidden"}"#,
        );
        fs.add_file("/.crosspoint/plugins/hidden/.installing", b"1");
        fs.add_file("/.crosspoint/plugins/hidden/app.bin", &dsn1(64, 64, 16, 1));
        // Duplicate name in a later root is ignored (first root wins).
        fs.add_file(
            "/plugins/alpha/manifest.json",
            br#"{"title":"Other Alpha"}"#,
        );
        fs.add_file("/plugins/alpha/app.bin", &dsn1(64, 64, 16, 1));
        fs.add_file(
            "/plugins/beta/manifest.json",
            br#"{"title":"Beta","requires":["touch"]}"#,
        );
        fs.add_file("/plugins/beta/app.bin", &dsn1(64, 64, 16, 1));
        fs.add_file(
            "/plugins/library/manifest.json",
            br#"{"title":"Library","id":"org.example.library"}"#,
        );
        fs.add_file("/plugins/library/app.bin", &dsn1(64, 64, 16, 1));
        fs.add_file(
            "/plugins/bento-home/manifest.json",
            br#"{"title":"Bento Home","home":true}"#,
        );
        fs.add_file("/plugins/bento-home/app.bin", &dsn1(64, 64, 16, 1));
        fs.add_file(
            "/.plugins/gamma/manifest.json",
            br#"{"title":"Gamma","requires":["buttons"]}"#,
        );
        fs.add_file("/.plugins/gamma/app.bin", &dsn1(64, 64, 16, 1));
        let found = discover(&mut fs, facts());
        assert_eq!(found.library.as_ref().unwrap().label, "Library");
        let labels: Vec<&str> = found.plugins.iter().map(|p| p.label.as_str()).collect();
        // Within each root folders are sorted case-insensitively then raw:
        // alpha, hidden (quarantined), zeta; then beta from /plugins; then
        // gamma from the third root /.plugins.
        assert_eq!(labels, ["Alpha", "Zeta", "Beta", "Gamma"]);
        assert_eq!(found.plugins[0].dir, "/.crosspoint/plugins/alpha");
    }

    #[test]
    fn discovery_bounds_max_size_listing_and_many_folders() {
        // A full 8 KiB listing of many short directory names parses into a
        // bounded per-root array and sets the truncated notice/flag.
        let mut listing = alloc::vec::Vec::new();
        for i in 0..1500 {
            listing.extend_from_slice(alloc::format!("d{i:04}/").as_bytes());
            listing.push(b'\n');
        }
        listing.truncate(8192);
        let mut out = [(0u32, 0u16); MAX_DIRS_PER_ROOT];
        let (count, overflow) = parse_folder_listing(&listing[..8192], &mut out);
        assert_eq!(count, MAX_DIRS_PER_ROOT);
        assert!(overflow);

        // Discovery with hundreds of listed folders processes only the
        // bounded set, retains no huge seen-folder list, and degrades.
        let mut fs = MemFs::new();
        let names: alloc::vec::Vec<String> = (0..300).map(|i| alloc::format!("d{i:03}/")).collect();
        let refs: alloc::vec::Vec<&str> = names.iter().map(String::as_str).collect();
        fs.add_dir("/plugins", &refs);
        let found = discover(&mut fs, facts());
        assert!(found.plugins.is_empty());
        assert!(found.library.is_none());
        assert!(found.truncated);
    }

    #[test]
    fn discovery_listing_too_big_skips_root_safely() {
        let mut fs = MemFs::new();
        let names: alloc::vec::Vec<String> =
            (0..3000).map(|i| alloc::format!("d{i:04}/")).collect();
        let refs: alloc::vec::Vec<&str> = names.iter().map(String::as_str).collect();
        fs.add_dir("/plugins", &refs);
        let found = discover(&mut fs, facts());
        assert!(found.plugins.is_empty());
        assert!(found.library.is_none());
    }

    #[test]
    fn invalid_library_target_is_absent_and_bad_icon_falls_back() {
        let mut fs = MemFs::new();
        fs.add_dir("/plugins", &["library/", "toolong/", "badicon/"]);
        fs.add_file(
            "/plugins/library/manifest.json",
            br#"{"title":"Library","id":"org.example.library"}"#,
        );
        fs.add_file("/plugins/library/app.bin", &dsn1_app_bad());
        fs.add_file(
            "/plugins/toolong/manifest.json",
            br#"{"title":"Tool","requires":["psram"]}"#,
        );
        fs.add_file("/plugins/toolong/app.bin", &dsn1(64, 64, 16, 1));
        fs.add_file(
            "/plugins/badicon/manifest.json",
            br#"{"title":"Bad Icon","icon":"../escape.png"}"#,
        );
        fs.add_file("/plugins/badicon/app.bin", &dsn1(64, 64, 16, 1));
        let found = discover(&mut fs, facts());
        assert!(found.library.is_none());
        let labels: Vec<&str> = found.plugins.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(labels, ["Bad Icon", "Tool"]);
        let bad_icon = &found.plugins[0];
        assert!(bad_icon.icon_src.is_none() && bad_icon.icon_cache.is_none());
    }

    fn dsn1_app_bad() -> Vec<u8> {
        let mut bytes = dsn1(64, 64, 16, 1);
        bytes[0] = b'X';
        bytes
    }

    #[test]
    fn device_catalog_parse_and_validation_matrix() {
        let hub = br#"{
            "title":"Catalog \u2014 One",
            "description":"ignored",
            "version":"0.1.18",
            "browse":{"format":"json","url":"https://example.test/catalog.json","items":"plugins","page_size":16,"fields":{"title":"title"}},
            "download":{"dest_dir":"/.crosspoint/plugins","bundle":{"base":"base"}}
        }"#;
        let parsed = parse_device_catalog(hub).unwrap();
        assert_eq!(parsed.title, "Catalog — One");
        let no_title =
            parse_device_catalog(br#"{"browse":{"url":"https://example.test/c.json"}}"#).unwrap();
        assert_eq!(no_title.title, "");
        // Title is clamped to 64 bytes.
        let mut long = Vec::from(br#"{"title":""#);
        long.extend_from_slice(&[b'A'; 200]);
        long.extend_from_slice(br#"","browse":{"url":"u"}}"#);
        assert_eq!(parse_device_catalog(&long).unwrap().title.len(), 64);
        for bad in [
            &br#"{}"#[..],
            &br#"{"browse":{}}"#[..],
            &br#"{"browse":{"url":""}}"#[..],
            &br#"{"browse":{"url":7}}"#[..],
            &br#"{"browse":[]}"#[..],
            &br#"{"browse":"https://example.test"}"#[..],
            &br#"{"events":{"onSleep":{"x":1}}}"#[..],
            &br#"{"title":"Events","browse":{"format":"json"},"events":{}}"#[..],
            &br#"{"browse":{"url":"https://example.test"}} trailing"#[..],
            &br#"{"browse":{"url":"unterminated}}"#[..],
            &b"[]"[..],
            &b"{bad"[..],
        ] {
            assert!(
                parse_device_catalog(bad).is_none(),
                "{:?}",
                core::str::from_utf8(bad)
            );
        }
        let mut oversize = Vec::from(br#"{"title":""#);
        oversize.extend_from_slice(&[b'A'; MAX_DEVICE_BYTES]);
        oversize.extend_from_slice(br#"","browse":{"url":"u"}}"#);
        assert!(oversize.len() > MAX_DEVICE_BYTES);
        assert!(parse_device_catalog(&oversize).is_none());
        let mut fs = MemFs::new();
        fs.add_file(
            "/plugins/cat/device.json",
            br#"{"title":"Cat","browse":{"url":"https://example.test/c"}}"#,
        );
        assert!(validate_device_catalog_file(
            &mut fs,
            "/plugins/cat/device.json"
        ));
        fs.add_file(
            "/plugins/cat/events.json",
            br#"{"title":"Events","events":{"onSleep":{}}}"#,
        );
        assert!(!validate_device_catalog_file(
            &mut fs,
            "/plugins/cat/events.json"
        ));
        assert!(!validate_device_catalog_file(
            &mut fs,
            "/plugins/cat/missing.json"
        ));
    }

    #[test]
    fn discovery_device_catalogs_omit_inert_keep_precedence_and_bounds() {
        let mut fs = MemFs::new();
        fs.add_dir(
            "/plugins",
            &[
                "appboth/",
                "appbad/",
                "badtitle/",
                "big/",
                "catalog/",
                "corrupt/",
                "deviceonly/",
                "emptyurl/",
                "events/",
                "installed/",
                "manifesttitle/",
                "pluginjsonly/",
                "requires/",
                "settings/",
                "webonly/",
            ],
        );
        fs.add_dir("/.plugins", &["catalog/"]);
        // manifest icon + device title override with catalog kind.
        fs.add_file(
            "/plugins/catalog/manifest.json",
            br#"{"name":"catalog","title":"Card Title","description":"web card","author":"A","version":"1.2","files":["manifest.json","device.json","plugin.js"],"icon":"icon.png"}"#,
        );
        fs.add_file(
            "/plugins/catalog/device.json",
            br#"{"title":"Catalog Entry","description":"on device","version":"1.2","browse":{"format":"json","url":"https://example.test/catalog.json"},"download":{"dest_dir":"/.crosspoint/plugins"}}"#,
        );
        fs.add_file(
            "/plugins/catalog/plugin.js",
            b"// fabricated browser UI
",
        );
        fs.add_file("/plugins/catalog/icon.png", b"icon bytes");
        // Later root duplicate folder is skipped by root priority.
        fs.add_file(
            "/.plugins/catalog/device.json",
            br#"{"title":"Other Root","browse":{"url":"https://example.test/other"}}"#,
        );
        // device.json alone is enough (no manifest); label from device title.
        fs.add_file(
            "/plugins/deviceonly/device.json",
            br#"{"title":"Device Only","browse":{"url":"https://example.test/device"}}"#,
        );
        // Device catalog without a title falls back to manifest title + icon.
        fs.add_file(
            "/plugins/manifesttitle/manifest.json",
            br#"{"title":"Manifest Title","version":"1.0","icon":"icon.png"}"#,
        );
        fs.add_file(
            "/plugins/manifesttitle/device.json",
            br#"{"browse":{"url":"https://example.test/mt"}}"#,
        );
        fs.add_file("/plugins/manifesttitle/icon.png", b"icon bytes");
        // Valid app.bin wins over device.json.
        fs.add_file(
            "/plugins/appboth/manifest.json",
            br#"{"title":"App Wins","version":"1.0","icon":"icon.png"}"#,
        );
        fs.add_file("/plugins/appboth/app.bin", &dsn1(64, 64, 16, 1));
        fs.add_file(
            "/plugins/appboth/device.json",
            br#"{"title":"Catalog Loses","browse":{"url":"https://example.test/lost"}}"#,
        );
        fs.add_file("/plugins/appboth/icon.png", b"icon bytes");
        // Invalid app.bin falls back to the device catalog.
        fs.add_file(
            "/plugins/appbad/manifest.json",
            br#"{"title":"Fallback Card"}"#,
        );
        fs.add_file("/plugins/appbad/app.bin", &dsn1_app_bad());
        fs.add_file(
            "/plugins/appbad/device.json",
            br#"{"title":"Fallback Catalog","browse":{"url":"https://example.test/fb"}}"#,
        );
        // Valid catalog with non-string title falls back to folder label.
        fs.add_file(
            "/plugins/badtitle/device.json",
            br#"{"title":7,"browse":{"url":"https://example.test/bt"}}"#,
        );
        // >8 KiB device.json is omitted; corrupt/event/web-only/empty-url are omitted.
        let mut big = Vec::from(br#"{"title":"Big","browse":{"url":"u"},"x":""#);
        big.extend_from_slice(&[b'A'; MAX_DEVICE_BYTES]);
        big.extend_from_slice(br#""}"#);
        fs.add_file("/plugins/big/device.json", &big);
        fs.add_file(
            "/plugins/corrupt/manifest.json",
            br#"{"title":"Corrupt Device"}"#,
        );
        fs.add_file("/plugins/corrupt/device.json", b"{not json");
        fs.add_file(
            "/plugins/emptyurl/device.json",
            br#"{"title":"Empty Browse","browse":{"url":""}}"#,
        );
        fs.add_file(
            "/plugins/events/manifest.json",
            br#"{"title":"Events Only"}"#,
        );
        fs.add_file(
            "/plugins/events/device.json",
            br#"{"title":"Events Only","events":{"onSleep":{}}}"#,
        );
        fs.add_file("/plugins/webonly/manifest.json", br#"{"title":"Web Only"}"#);
        fs.add_file(
            "/plugins/webonly/plugin.js",
            b"// web only
",
        );
        fs.add_file(
            "/plugins/pluginjsonly/plugin.js",
            b"// web only
",
        );
        // Reserved folder name gets the plugin: prefix; quarantine skips catalog.
        fs.add_file(
            "/plugins/settings/device.json",
            br#"{"title":"Reserved Catalog","browse":{"url":"https://example.test/r"}}"#,
        );
        fs.add_file(
            "/plugins/installed/device.json",
            br#"{"title":"Installing","browse":{"url":"https://example.test/i"}}"#,
        );
        fs.add_file("/plugins/installed/.installing", b"1");
        // requires filter applies to manifest-declared catalog plugins.
        fs.add_file(
            "/plugins/requires/manifest.json",
            br#"{"title":"Needs PS","requires":["psram"]}"#,
        );
        fs.add_file(
            "/plugins/requires/device.json",
            br#"{"title":"Needs PS","browse":{"url":"https://example.test/ps"}}"#,
        );
        let found = discover(&mut fs, facts());
        assert!(found.library.is_none());
        let rows: Vec<(&str, &str, PluginKind)> = found
            .plugins
            .iter()
            .map(|p| (p.folder.as_str(), p.label.as_str(), p.kind))
            .collect();
        assert_eq!(
            rows,
            [
                ("appbad", "Fallback Catalog", PluginKind::Catalog),
                ("appboth", "App Wins", PluginKind::App),
                ("badtitle", "badtitle", PluginKind::Catalog),
                ("catalog", "Catalog Entry", PluginKind::Catalog),
                ("deviceonly", "Device Only", PluginKind::Catalog),
                ("manifesttitle", "Manifest Title", PluginKind::Catalog),
                ("requires", "Needs PS", PluginKind::Catalog),
                ("settings", "Reserved Catalog", PluginKind::Catalog),
            ]
        );
        let catalog = found
            .plugins
            .iter()
            .find(|p| p.folder == "catalog")
            .unwrap();
        assert_eq!(catalog.id_string, "catalog");
        assert!(catalog.icon_src.is_some() && catalog.icon_cache.is_some());
        let manifest_title = found
            .plugins
            .iter()
            .find(|p| p.folder == "manifesttitle")
            .unwrap();
        assert!(manifest_title.icon_src.is_some() && manifest_title.icon_cache.is_some());
        let reserved = found
            .plugins
            .iter()
            .find(|p| p.folder == "settings")
            .unwrap();
        assert_eq!(reserved.id_string, "plugin:settings");
        assert!(reserved.icon_src.is_none());
        // Unmet requires drops the device catalog too.
        let no_psram = DeviceFacts {
            has_psram: false,
            ..facts()
        };
        let filtered = discover(&mut fs, no_psram);
        assert!(
            !filtered.plugins.iter().any(|p| p.folder == "requires"),
            "manifest requires gate catalog entries"
        );
    }

    #[test]
    fn discovery_catalog_entries_count_toward_candidate_cap() {
        let mut fs = MemFs::new();
        let names: Vec<String> = (0..50).map(|i| alloc::format!("c{i:02}/")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        fs.add_dir("/plugins", &refs);
        for i in 0..50 {
            fs.add_file(
                &alloc::format!("/plugins/c{i:02}/device.json"),
                alloc::format!(
                    r#"{{"title":"Catalog {i}","browse":{{"url":"https://example.test/{i}"}}}}"#
                )
                .as_bytes(),
            );
        }
        let found = discover(&mut fs, facts());
        assert_eq!(found.plugins.len(), MAX_PLUGIN_CANDIDATES);
        assert!(found.truncated);
        assert!(found.plugins.iter().all(|p| p.kind == PluginKind::Catalog));
    }

    #[test]
    fn discovery_caps_extra_plugins() {
        let mut fs = MemFs::new();
        let names: Vec<String> = (0..50).map(|i| alloc::format!("p{i:02}/")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        fs.add_dir("/plugins", &refs);
        for i in 0..50 {
            let dir = alloc::format!("/plugins/p{i:02}");
            fs.add_file(
                &alloc::format!("{dir}/manifest.json"),
                alloc::format!(r#"{{"title":"Plugin {i}"}}"#).as_bytes(),
            );
            fs.add_file(&alloc::format!("{dir}/app.bin"), &dsn1(64, 64, 16, 1));
        }
        let found = discover(&mut fs, facts());
        assert_eq!(found.plugins.len(), MAX_PLUGIN_CANDIDATES);
        assert!(found.truncated);
    }

    #[test]
    fn discovery_reading_stats_identity_and_reserved_other_folder() {
        let mut fs = MemFs::new();
        fs.add_dir(
            "/plugins",
            &["other-stats/", "reading-stats/", "reading-stats-other/"],
        );
        // Manifest id identifies a Reading Stats plugin in any folder name.
        fs.add_file(
            "/plugins/other-stats/manifest.json",
            br#"{"title":"Reading Stats","id":"org.example.reading-stats","version":"0.1.0","requires":["psram"]}"#,
        );
        fs.add_file("/plugins/other-stats/app.bin", &dsn1(64, 64, 16, 1));
        // Folder fallback when the manifest has no id: first seen wins.
        fs.add_file(
            "/plugins/reading-stats/manifest.json",
            br#"{"title":"Another Stats","version":"9.9"}"#,
        );
        fs.add_file("/plugins/reading-stats/app.bin", &dsn1(64, 64, 16, 1));
        // A different id in the reserved folder gets the plugin: prefix.
        fs.add_file(
            "/plugins/reading-stats-other/manifest.json",
            br#"{"title":"Other App","id":"org.example.other"}"#,
        );
        fs.add_file("/plugins/reading-stats-other/app.bin", &dsn1(64, 64, 16, 1));
        let found = discover(&mut fs, facts());
        let stats = found.reading_stats.unwrap();
        assert_eq!(stats.id_string, "reading-stats");
        assert_eq!(stats.label, "Reading Stats");
        assert_eq!(stats.folder, "other-stats");
        assert_eq!(stats.dir, "/plugins/other-stats");
        assert_eq!(stats.kind, PluginKind::App);
        // The duplicate identity folder is skipped; the other app stays normal.
        assert_eq!(found.plugins.len(), 1);
        assert_eq!(found.plugins[0].folder, "reading-stats-other");
        assert_eq!(found.plugins[0].id_string, "reading-stats-other");

        // Folder-only identity works when no manifest id is present.
        let mut folder_only = MemFs::new();
        folder_only.add_dir("/plugins", &["reading-stats/"]);
        folder_only.add_file(
            "/plugins/reading-stats/manifest.json",
            br#"{"title":"Reading Stats","version":"0.1.0","requires":["psram"]}"#,
        );
        folder_only.add_file("/plugins/reading-stats/app.bin", &dsn1(64, 64, 16, 1));
        let found = discover(&mut folder_only, facts());
        assert_eq!(found.reading_stats.unwrap().id_string, "reading-stats");
        assert!(found.plugins.is_empty());

        // A special identity with an invalid app.bin is omitted, not offered.
        let mut invalid = MemFs::new();
        invalid.add_dir("/plugins", &["bad-stats/"]);
        invalid.add_file(
            "/plugins/bad-stats/manifest.json",
            br#"{"title":"Broken Stats","id":"org.example.reading-stats"}"#,
        );
        invalid.add_file("/plugins/bad-stats/app.bin", &dsn1_app_bad());
        let found = discover(&mut invalid, facts());
        assert!(found.reading_stats.is_none());
        assert!(found.plugins.is_empty());

        // A reserved folder name with another id gets the plugin: prefix.
        let mut reserved = MemFs::new();
        reserved.add_dir("/plugins", &["reading-stats/"]);
        reserved.add_file(
            "/plugins/reading-stats/manifest.json",
            br#"{"title":"Not Stats","id":"org.example.not-stats"}"#,
        );
        reserved.add_file("/plugins/reading-stats/app.bin", &dsn1(64, 64, 16, 1));
        let found = discover(&mut reserved, facts());
        assert!(found.reading_stats.is_none());
        assert_eq!(found.plugins[0].id_string, "plugin:reading-stats");

        // Renamed Bento Stats identity (manifest id or no-id folder bento-stats)
        // gets the canonical bento-stats id and keeps first-valid-wins.
        let mut renamed = MemFs::new();
        renamed.add_dir("/plugins", &["a-stats/", "bento-stats/"]);
        renamed.add_file(
            "/plugins/a-stats/manifest.json",
            br#"{"title":"Bento Stats","id":"org.example.bento-stats","version":"0.2.0","requires":["psram"]}"#,
        );
        renamed.add_file("/plugins/a-stats/app.bin", &dsn1(64, 64, 16, 1));
        renamed.add_file(
            "/plugins/bento-stats/manifest.json",
            br#"{"title":"Duplicate","id":"org.example.bento-stats"}"#,
        );
        renamed.add_file("/plugins/bento-stats/app.bin", &dsn1(64, 64, 16, 1));
        let found = discover(&mut renamed, facts());
        let stats = found.reading_stats.unwrap();
        assert_eq!(stats.id_string, "bento-stats");
        assert_eq!(stats.label, "Bento Stats");
        assert_eq!(stats.folder, "a-stats");
        assert!(found.plugins.is_empty());

        let mut renamed_folder = MemFs::new();
        renamed_folder.add_dir("/plugins", &["bento-stats/"]);
        renamed_folder.add_file(
            "/plugins/bento-stats/manifest.json",
            br#"{"title":"Bento Stats","version":"0.2.0","requires":["psram"]}"#,
        );
        renamed_folder.add_file("/plugins/bento-stats/app.bin", &dsn1(64, 64, 16, 1));
        let found = discover(&mut renamed_folder, facts());
        assert_eq!(found.reading_stats.unwrap().id_string, "bento-stats");

        // Renamed Bento Library identity (manifest id or no-id folder) keeps
        // the stable `library` entry id and uses the manifest title.
        let mut renamed_library = MemFs::new();
        renamed_library.add_dir("/plugins", &["bento-library/"]);
        renamed_library.add_file(
            "/plugins/bento-library/manifest.json",
            br#"{"title":"Bento Library","id":"org.example.bento-library","version":"0.5.10"}"#,
        );
        renamed_library.add_file("/plugins/bento-library/app.bin", &dsn1(64, 64, 16, 1));
        let found = discover(&mut renamed_library, facts());
        let library = found.library.unwrap();
        assert_eq!(library.id_string, "library");
        assert_eq!(library.label, "Bento Library");
        assert_eq!(library.folder, "bento-library");
        assert!(found.plugins.is_empty());

        let mut renamed_library_folder = MemFs::new();
        renamed_library_folder.add_dir("/plugins", &["bento-library/"]);
        renamed_library_folder.add_file(
            "/plugins/bento-library/manifest.json",
            br#"{"title":"Bento Library","version":"0.5.10"}"#,
        );
        renamed_library_folder.add_file("/plugins/bento-library/app.bin", &dsn1(64, 64, 16, 1));
        let found = discover(&mut renamed_library_folder, facts());
        assert_eq!(found.library.unwrap().id_string, "library");
    }
}
