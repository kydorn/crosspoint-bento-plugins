//! Installed plugin discovery: three roots (priority order), bounded manifests,
//! quarantine markers, own-folder resolution/fallback and alias matching.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::manifest::{self, MAX_MANIFEST_BYTES, Manifest, ROOTS};

pub const MAX_LIST_BYTES: usize = 32 * 1024;
pub const MAX_DIRS_PER_ROOT: usize = 64;
pub const MAX_DIRS_TOTAL: usize = 96;
pub const MAX_BENTO_APPS: usize = 24;

pub trait DiscoveryFs {
    fn list_dir(&mut self, dir: &str, out: &mut [u8]) -> i32;
    fn read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32;
    fn app_dir(&mut self) -> Option<String>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstalledApp {
    /// Canonical release app key (e.g. `bento-library`).
    pub app: String,
    pub folder: String,
    pub root: String,
    pub dir: String,
    pub title: String,
    pub manifest_id: String,
    pub version: String,
    pub description: Option<String>,
    pub icon_name: String,
    pub is_self: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IncompleteInstall {
    pub app: Option<String>,
    pub folder: String,
    pub label: String,
}

#[derive(Clone, Debug, Default)]
pub struct ScanResult {
    pub installed: Vec<InstalledApp>,
    pub incomplete: Vec<IncompleteInstall>,
    pub roots_ok: bool,
    pub own_dir: Option<String>,
    pub own_root: Option<String>,
    pub own_folder: Option<String>,
    pub truncated: bool,
}

pub fn join_path(dir: &str, name: &str) -> Option<String> {
    let len = dir.len().checked_add(1 + name.len())?;
    if len > 255 {
        return None;
    }
    let mut out = String::new();
    out.try_reserve_exact(len).ok()?;
    if dir.is_empty() || dir == "/" {
        out.push('/');
        out.push_str(name);
    } else {
        out.push_str(dir.trim_end_matches('/'));
        out.push('/');
        out.push_str(name);
    }
    Some(out)
}

fn trim_dir(dir: &str) -> String {
    const MAX: usize = 200;
    let mut out = String::new();
    let bytes = dir.as_bytes();
    let mut end = bytes.len().min(MAX + 1);
    while end > 0 && !dir.is_char_boundary(end) {
        end -= 1;
    }
    let slice = &dir[..end];
    for (i, ch) in slice.chars().enumerate() {
        let _ = i;
        out.push(ch);
    }
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

fn valid_own_dir(dir: &str) -> bool {
    if dir.len() > 200 || !dir.starts_with('/') || dir == "/" || dir.ends_with('/') {
        return false;
    }
    let rest = &dir[1..];
    if rest.is_empty()
        || rest
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return false;
    }
    !dir.bytes().any(|b| b < 0x20 || b == 0x7f)
}

fn derive_root_folder(dir: &str) -> Option<(String, String)> {
    let (root, folder) = match dir.rsplit_once('/') {
        Some((r, f)) if !f.is_empty() => {
            let r = if r.is_empty() { "/" } else { r };
            (String::from(r), String::from(f))
        }
        _ => return None,
    };
    Some((root, folder))
}

fn parse_listing(bytes: &[u8]) -> Vec<String> {
    let mut entries: Vec<(usize, usize)> = Vec::new();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let end = bytes[pos..]
            .iter()
            .position(|&b| b == b'\n')
            .map(|at| pos + at)
            .unwrap_or(bytes.len());
        let line_start = pos;
        let line = &bytes[pos..end];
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
        if core::str::from_utf8(name_bytes).is_err() || name_bytes.len() > 255 {
            continue;
        }
        entries.push((line_start, name_bytes.len()));
    }
    entries.sort_by(|a, b| {
        let name = |e: &(usize, usize)| {
            let start = e.0;
            let len = e.1;
            core::str::from_utf8(&bytes[start..start + len]).unwrap_or("")
        };
        crate::releases::ascii_ci_cmp(name(a), name(b))
            .then_with(|| name(a).as_bytes().cmp(name(b).as_bytes()))
    });
    let mut out = Vec::new();
    for (start, len) in entries.into_iter().take(MAX_DIRS_PER_ROOT) {
        if let Ok(name) = core::str::from_utf8(&bytes[start..start + len]) {
            if out.len() >= out.capacity() {
                let grow = (out.len() / 2).max(4).min(MAX_DIRS_PER_ROOT - out.len());
                if grow == 0 || out.try_reserve_exact(grow).is_err() {
                    break;
                }
            }
            out.push(String::from(name));
        }
    }
    out
}

fn read_manifest(fs: &mut impl DiscoveryFs, path: &str) -> Option<Manifest> {
    let mut small = [0u8; 513];
    let got = fs.read_at(path, 0, &mut small);
    if got < 0 {
        return None;
    }
    let got = got as usize;
    if got < small.len() {
        return manifest::parse_manifest(&small[..got.min(small.len())], "");
    }
    let mut large: Vec<u8> = Vec::new();
    if large.try_reserve_exact(MAX_MANIFEST_BYTES + 1).is_err() {
        return None;
    }
    large.resize(MAX_MANIFEST_BYTES + 1, 0);
    let got = fs.read_at(path, 0, &mut large);
    if got <= 0 || got as usize > MAX_MANIFEST_BYTES {
        return None;
    }
    manifest::parse_manifest(&large[..got as usize], "")
}

fn read_dir_listing(fs: &mut impl DiscoveryFs, dir: &str) -> Result<Vec<u8>, i32> {
    let mut buf: Vec<u8> = Vec::new();
    if buf.try_reserve_exact(1024).is_err() {
        return Err(-1);
    }
    buf.resize(1024, 0);
    let got = fs.list_dir(dir, &mut buf);
    if got == -3 {
        if buf.try_reserve_exact(MAX_LIST_BYTES - buf.len()).is_err() {
            return Err(-1);
        }
        buf.resize(MAX_LIST_BYTES, 0);
        let got = fs.list_dir(dir, &mut buf);
        if got < 0 {
            return Err(got);
        }
        buf.truncate(got as usize);
        return Ok(buf);
    }
    if got < 0 {
        return Err(got);
    }
    buf.truncate(got as usize);
    Ok(buf)
}

fn find_app(apps: &[String], folder: &str, id: &str) -> Option<String> {
    for app in apps {
        if manifest::matches_installed(app, folder, id) {
            return Some(app.clone());
        }
    }
    // Known Bento apps may still be matched for quarantine notices even if
    // the release list is empty.
    for app in [
        "bento-home",
        "bento-library",
        "bento-firmware",
        "bento-stats",
        "bento-webnovels",
        "bento-apps",
    ] {
        if manifest::folder_matches(app, folder) || manifest::id_matches(app, id) {
            return Some(String::from(app));
        }
    }
    None
}

fn incomplete_label(manifest_title: Option<&str>, app: &str, folder: &str) -> String {
    if let Some(t) = manifest_title {
        if !t.is_empty() {
            return String::from(t);
        }
    }
    if !app.is_empty() {
        match app {
            "bento-home" | "bento-library" | "bento-firmware" | "bento-stats"
            | "bento-webnovels" | "bento-apps" => {
                return String::from(manifest::title_for_app(app));
            }
            _ => {}
        }
    }
    String::from(folder)
}

fn manifest_for_own(fs: &mut impl DiscoveryFs, dir: &str) -> Option<Manifest> {
    let path = join_path(dir, "manifest.json")?;
    read_manifest(fs, &path)
}

/// Scans installed Bento plugins. `apps` is the list of release app keys.
pub fn scan(fs: &mut impl DiscoveryFs, apps: &[String]) -> ScanResult {
    let mut result = ScanResult::default();
    let own_raw = fs.app_dir().map(|s| trim_dir(&s));
    let mut own_dir = own_raw.filter(|d| valid_own_dir(d));
    let mut own_manifest = own_dir.as_deref().and_then(|dir| manifest_for_own(fs, dir));

    let mut seen_folders: Vec<String> = Vec::new();
    let mut processed_dirs = 0usize;
    let mut any_root_listable = false;
    let mut found_from_roots = 0usize;

    // Direct own candidate is self first.
    if let Some(dir) = own_dir.as_deref() {
        if let Some(m) = own_manifest.as_ref() {
            let folder = derive_root_folder(dir).map(|(_, f)| f).unwrap_or_default();
            if apps.iter().any(|a| a == "bento-apps")
                && manifest::matches_installed("bento-apps", &folder, &m.id)
            {
                let root = derive_root_folder(dir).map(|(r, _)| r).unwrap_or_default();
                result.installed.push(InstalledApp {
                    app: String::from("bento-apps"),
                    folder,
                    root,
                    dir: dir.to_string(),
                    title: m.title.clone(),
                    manifest_id: m.id.clone(),
                    version: m.version.clone(),
                    description: m.description.clone(),
                    icon_name: m.icon.clone(),
                    is_self: true,
                });
            }
        }
    }

    let mut scanned_roots: Vec<String> = Vec::new();
    for root in ROOTS {
        if processed_dirs >= MAX_DIRS_TOTAL {
            break;
        }
        scanned_roots.push(String::from(root));
        scan_root(
            fs,
            root,
            apps,
            &mut own_dir,
            &mut own_manifest,
            &mut result,
            &mut seen_folders,
            &mut processed_dirs,
            &mut any_root_listable,
            &mut found_from_roots,
        );
    }

    if let Some(dir) = own_dir.clone() {
        if let Some((root, folder)) = derive_root_folder(&dir) {
            result.own_dir = Some(dir);
            result.own_root = Some(root.clone());
            result.own_folder = Some(folder);
            if (!any_root_listable || found_from_roots == 0)
                && !scanned_roots.iter().any(|r| r == &root)
                && processed_dirs < MAX_DIRS_TOTAL
            {
                scan_root(
                    fs,
                    &root,
                    apps,
                    &mut own_dir,
                    &mut own_manifest,
                    &mut result,
                    &mut seen_folders,
                    &mut processed_dirs,
                    &mut any_root_listable,
                    &mut found_from_roots,
                );
            }
        }
    }

    if let Some(self_candidate) = result.installed.iter().position(|x| x.is_self) {
        if self_candidate != 0 {
            let item = result.installed.remove(self_candidate);
            result.installed.insert(0, item);
        }
    }
    if result.installed.len() > MAX_BENTO_APPS {
        result.installed.truncate(MAX_BENTO_APPS);
        result.truncated = true;
    }
    result.roots_ok = any_root_listable || own_manifest.is_some();
    result
}

#[allow(clippy::too_many_arguments)]
fn scan_root(
    fs: &mut impl DiscoveryFs,
    root: &str,
    apps: &[String],
    own_dir: &mut Option<String>,
    own_manifest: &mut Option<Manifest>,
    result: &mut ScanResult,
    seen_folders: &mut Vec<String>,
    processed_dirs: &mut usize,
    any_listable: &mut bool,
    found_roots: &mut usize,
) {
    let Ok(listing) = read_dir_listing(fs, root) else {
        return;
    };
    *any_listable = true;
    let names = parse_listing(&listing);
    if names.len() >= MAX_DIRS_PER_ROOT {
        result.truncated = true;
    }
    for folder in names {
        if *processed_dirs >= MAX_DIRS_TOTAL {
            result.truncated = true;
            break;
        }
        if seen_folders.iter().any(|f| f == &folder) {
            continue;
        }
        if seen_folders.len() >= MAX_DIRS_TOTAL {
            result.truncated = true;
            break;
        }
        if seen_folders.try_reserve(1).is_err() {
            result.truncated = true;
            continue;
        }
        seen_folders.push(folder.clone());
        *processed_dirs += 1;
        let Some(dir) = join_path(root, &folder) else {
            continue;
        };
        if dir.len() > 200 || own_dir.as_deref() == Some(dir.as_str()) {
            continue;
        }
        let Some(manifest_path) = join_path(&dir, "manifest.json") else {
            continue;
        };
        let installing = join_path(&dir, ".installing");
        let is_installing = installing.as_deref().is_some_and(|p| {
            let mut probe = [0u8; 1];
            fs.read_at(p, 0, &mut probe) >= 0
        });
        if is_installing {
            let m = read_manifest(fs, &manifest_path);
            let id = m.as_ref().map(|m| m.id.as_str()).unwrap_or("");
            if let Some(app) = find_app(apps, &folder, id) {
                let label = incomplete_label(m.as_ref().map(|m| m.title.as_str()), &app, &folder);
                if result.incomplete.try_reserve(1).is_ok() {
                    result.incomplete.push(IncompleteInstall {
                        app: Some(app),
                        folder: folder.clone(),
                        label,
                    });
                }
            }
            continue;
        }
        let Some(m) = read_manifest(fs, &manifest_path) else {
            continue;
        };
        let Some(app) = find_app(apps, &folder, &m.id) else {
            continue;
        };
        if app == "bento-apps" && own_dir.is_none() {
            *own_dir = Some(dir.clone());
            *own_manifest = Some(m.clone());
            result.own_dir = Some(dir.clone());
            if let Some((r, f)) = derive_root_folder(&dir) {
                result.own_root = Some(r);
                result.own_folder = Some(f);
            }
        }
        let is_self = app == "bento-apps" && own_dir.as_deref() == Some(dir.as_str());
        if result.installed.iter().any(|existing| existing.app == app) {
            continue;
        }
        if result.installed.len() >= MAX_BENTO_APPS {
            result.truncated = true;
            continue;
        }
        if result.installed.try_reserve(1).is_err() {
            result.truncated = true;
            continue;
        }
        let installed = InstalledApp {
            app: app.clone(),
            folder,
            root: String::from(root),
            dir,
            title: m.title,
            manifest_id: m.id,
            version: m.version,
            description: m.description,
            icon_name: m.icon,
            is_self,
        };
        if !is_self {
            *found_roots += 1;
        }
        result.installed.push(installed);
    }
}
