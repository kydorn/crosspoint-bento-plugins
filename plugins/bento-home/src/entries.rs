//! The agnostic shortcut model: fixed native destinations, optional
//! Library/Reading Stats/Files/plugin entries, default order, sanitize merge
//! with the persisted record, at most 8 visible shortcuts, and the balanced
//! one/two-row tiled shortcut grid geometry is in `layout`.

use alloc::string::String;
use alloc::vec::Vec;

use crate::discovery::{Discovery, PluginCandidate, PluginKind, id_hash};
use crate::icon::IconImage;
use crate::layout::{MODULE_LIBRARY, MODULE_STATS};
use crate::settings::{EntryFlag, LabelEntry, MAX_ENTRIES};
use crate::text;

/// Movable Home module ids in the persisted permutation order after the
/// fixed-first Hero. Index 0 is Reading pulse, 1 is Library, 2 is Shortcuts.
pub const MODULE_READING_PULSE: u8 = 0;
pub const MODULE_LIBRARY_ROW: u8 = 1;

pub const NATIVE_LIBRARY: u8 = 1;
pub const NATIVE_FILES: u8 = 0;
pub const NATIVE_PLUGINS: u8 = 2;
pub const NATIVE_TRANSFER: u8 = 4;
pub const NATIVE_SETTINGS: u8 = 5;
/// At most this many shortcuts are visible at once (two balanced rows of
/// up to four tiles). All retained entries stay in the Customize list so a
/// hidden optional can be swapped in by hiding another first.
pub const MAX_SHORTCUTS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Settings,
    Transfer,
    Explorer,
    Plugins,
    Library,
    Stats,
    Plugin,
    Customize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Native(u8),
    Customize,
    PluginApp(String),
    /// A `device.json` catalog plugin: opens the native Plugins picker
    /// (the dessen ABI has no direct catalog-launch call), with a pre-launch
    /// probe of the folder's device.json and inline error on failure.
    NativePluginsCatalog(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IconSlot {
    pub src: Option<String>,
    pub cache: Option<String>,
    pub image: Option<IconImage>,
    pub tried: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id_hash: u64,
    pub id: String,
    /// Effective display label (built-in default or user custom label).
    pub label: String,
    /// Built-in/discovered fallback label for blank-input reset.
    pub default_label: String,
    pub target: Target,
    pub fixed: bool,
    pub visible: bool,
    pub glyph: Glyph,
    pub icon: IconSlot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merge {
    pub entries: Vec<Entry>,
    /// More entries existed than MAX_ENTRIES; extras were omitted with a
    /// quiet notice (fixed/built-in entries were never dropped).
    pub omitted: bool,
    /// A visible optional was hidden by the 8-shortcut cap (loaded/old record
    /// had more than 8 visible); the sanitized record should be persisted.
    pub trimmed: bool,
}

fn basic_entry(id: &str, label: &str, target: Target, fixed: bool, glyph: Glyph) -> Option<Entry> {
    Some(Entry {
        id_hash: id_hash(id),
        id: text::copy_string(id)?,
        label: text::copy_string(label)?,
        default_label: text::copy_string(label)?,
        target,
        fixed,
        visible: true,
        glyph,
        icon: IconSlot::default(),
    })
}

fn plugin_entry(candidate: &PluginCandidate, glyph: Glyph) -> Option<Entry> {
    let target = match candidate.kind {
        PluginKind::App => Target::PluginApp(text::copy_string(&candidate.dir)?),
        PluginKind::Catalog => Target::NativePluginsCatalog(text::copy_string(&candidate.dir)?),
    };
    Some(Entry {
        id_hash: candidate.id_hash,
        id: text::copy_string(&candidate.id_string)?,
        label: text::copy_string(&candidate.label)?,
        default_label: text::copy_string(&candidate.label)?,
        target,
        fixed: false,
        visible: true,
        glyph,
        icon: IconSlot {
            src: match candidate.icon_src.as_deref() {
                Some(src) => Some(text::copy_string(src)?),
                None => None,
            },
            cache: match candidate.icon_cache.as_deref() {
                Some(cache) => Some(text::copy_string(cache)?),
                None => None,
            },
            image: None,
            tried: false,
        },
    })
}

fn clone_entry(entry: &Entry) -> Option<Entry> {
    Some(Entry {
        id_hash: entry.id_hash,
        id: text::copy_string(&entry.id)?,
        label: text::copy_string(&entry.label)?,
        default_label: text::copy_string(&entry.default_label)?,
        target: match &entry.target {
            Target::Native(dest) => Target::Native(*dest),
            Target::Customize => Target::Customize,
            Target::PluginApp(dir) => Target::PluginApp(text::copy_string(dir)?),
            Target::NativePluginsCatalog(dir) => {
                Target::NativePluginsCatalog(text::copy_string(dir)?)
            }
        },
        fixed: entry.fixed,
        visible: entry.visible,
        glyph: entry.glyph,
        icon: IconSlot {
            src: match entry.icon.src.as_deref() {
                Some(src) => Some(text::copy_string(src)?),
                None => None,
            },
            cache: match entry.icon.cache.as_deref() {
                Some(cache) => Some(text::copy_string(cache)?),
                None => None,
            },
            image: None,
            tried: entry.icon.tried,
        },
    })
}

fn try_push_entry(out: &mut Vec<Entry>, entry: Entry) -> bool {
    if out.len() >= out.capacity() && out.try_reserve(1).is_err() {
        return false;
    }
    out.push(entry);
    true
}

/// Default discovery order: `library` (always present; plugin app when
/// installed, native fallback otherwise), `settings`, `file-transfer`, the
/// discovered Reading Stats plugin (if present), `file-explorer`, `plugins`,
/// then other plugins in discovery order. Only Settings and File Transfer are
/// fixed.
pub fn default_entries(discovery: &Discovery) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    if out.try_reserve_exact(7 + discovery.plugins.len()).is_err() {
        return out;
    }
    let library_entry = discovery
        .library
        .as_ref()
        .and_then(|library| plugin_entry(library, Glyph::Library))
        .or_else(|| {
            basic_entry(
                "library",
                "Library",
                Target::Native(NATIVE_LIBRARY),
                false,
                Glyph::Library,
            )
        });
    if let Some(entry) = library_entry {
        out.push(entry);
    }
    for (id, label, target, glyph) in [
        (
            "settings",
            "Settings",
            Target::Native(NATIVE_SETTINGS),
            Glyph::Settings,
        ),
        (
            "file-transfer",
            "File Transfer",
            Target::Native(NATIVE_TRANSFER),
            Glyph::Transfer,
        ),
    ] {
        if let Some(entry) = basic_entry(id, label, target, true, glyph) {
            out.push(entry);
        }
    }
    if let Some(reading_stats) = discovery.reading_stats.as_ref()
        && let Some(entry) = plugin_entry(reading_stats, Glyph::Stats)
    {
        out.push(entry);
    }
    for (id, label, target, glyph) in [
        (
            "file-explorer",
            "File Explorer",
            Target::Native(NATIVE_FILES),
            Glyph::Explorer,
        ),
        (
            "plugins",
            "Plugins",
            Target::Native(NATIVE_PLUGINS),
            Glyph::Plugins,
        ),
    ] {
        if let Some(entry) = basic_entry(id, label, target, false, glyph) {
            out.push(entry);
        }
    }
    if let Some(mut entry) = basic_entry(
        "customize",
        "Customize",
        Target::Customize,
        false,
        Glyph::Customize,
    ) {
        // The Customize shortcut is toggled out of Shortcuts by default so
        // the Hero corner button is the visible entry point.
        entry.visible = false;
        out.push(entry);
    }
    for plugin in &discovery.plugins {
        if let Some(entry) = plugin_entry(plugin, Glyph::Plugin) {
            out.push(entry);
        }
    }
    out
}

/// Keeps fixed entries visible and limits visible shortcuts to
/// `MAX_SHORTCUTS`, preserving entry order: all fixed entries stay, then the
/// earliest visible optional entries keep their visibility up to the cap and
/// extra optionals become hidden (still available in Customize).
fn enforce_shortcut_cap(entries: &mut [Entry]) -> bool {
    let fixed = entries.iter().filter(|entry| entry.fixed).count();
    let mut optional_budget = MAX_SHORTCUTS.saturating_sub(fixed);
    let mut trimmed = false;
    for entry in entries.iter_mut() {
        if entry.fixed {
            entry.visible = true;
        } else if entry.visible {
            if optional_budget > 0 {
                optional_budget -= 1;
            } else {
                entry.visible = false;
                trimmed = true;
            }
        }
    }
    trimmed
}

/// Merges discovered entries with a persisted order/visibility list:
/// unknown/duplicate ids drop, fixed entries are forced present and visible,
/// hidden optional state and positions survive, newly discovered entries
/// append fixed entries visible and optionals visible only while fewer than
/// `MAX_SHORTCUTS` visible would remain (else hidden for swapping), loaded
/// records over 8 visible are deterministically trimmed to 8 keeping fixed
/// entries and the earliest optional order, and the 48-entry record cap keeps
/// fixed and built-in entries (dropping trailing plugins with `omitted`).
pub fn merge_entries(discovery: &Discovery, stored: Option<&[EntryFlag]>) -> Merge {
    let defaults = default_entries(discovery);
    let mut omitted = discovery.truncated;
    let mut entries: Vec<Entry> = Vec::new();
    match stored {
        None => {
            entries = defaults;
        }
        Some(flags) => {
            let mut taken: Vec<bool> = Vec::new();
            if taken.try_reserve_exact(defaults.len()).is_err() {
                return Merge {
                    entries: defaults,
                    omitted: true,
                    trimmed: false,
                };
            }
            taken.resize(defaults.len(), false);
            if entries
                .try_reserve_exact(defaults.len().min(MAX_ENTRIES + 1))
                .is_err()
            {
                return Merge {
                    entries: defaults,
                    omitted: true,
                    trimmed: false,
                };
            }
            for flag in flags.iter().take(MAX_ENTRIES) {
                let Some(index) = defaults
                    .iter()
                    .enumerate()
                    .position(|(i, entry)| entry.id_hash == flag.id_hash && !taken[i])
                else {
                    continue;
                };
                taken[index] = true;
                let Some(mut entry) = clone_entry(&defaults[index]) else {
                    omitted = true;
                    continue;
                };
                entry.visible = entry.fixed || flag.visible;
                if !try_push_entry(&mut entries, entry) {
                    omitted = true;
                    break;
                }
            }
            let mut visible_now = entries.iter().filter(|entry| entry.visible).count();
            // Missing fixed destinations first (default fixed order), then
            // other newly discovered entries in default order.
            for want_fixed in [true, false] {
                for (i, entry) in defaults.iter().enumerate() {
                    if taken[i] || entry.fixed != want_fixed {
                        continue;
                    }
                    taken[i] = true;
                    let Some(mut entry) = clone_entry(entry) else {
                        omitted = true;
                        continue;
                    };
                    let hidden_by_default = entry.id == "customize";
                    if want_fixed || (visible_now < MAX_SHORTCUTS && !hidden_by_default) {
                        entry.visible = true;
                        visible_now += 1;
                    } else {
                        entry.visible = false;
                    }
                    if !try_push_entry(&mut entries, entry) {
                        omitted = true;
                        break;
                    }
                }
            }
        }
    }
    // Fixed entries are always present and visible; cap shortcuts at 8.
    let trimmed = enforce_shortcut_cap(&mut entries);
    while entries.len() > MAX_ENTRIES {
        let drop_at = entries
            .iter()
            .rposition(|entry| !entry.fixed && entry.glyph == Glyph::Plugin)
            .or_else(|| entries.iter().rposition(|entry| !entry.fixed));
        let Some(index) = drop_at else {
            break;
        };
        entries.remove(index);
        omitted = true;
    }
    Merge {
        entries,
        omitted,
        trimmed,
    }
}

pub fn visible_indices(entries: &[Entry]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    if out.try_reserve_exact(entries.len()).is_err() {
        return out;
    }
    for (index, entry) in entries.iter().enumerate() {
        if entry.visible {
            out.push(index);
        }
    }
    out
}

pub fn visible_count(entries: &[Entry]) -> usize {
    entries.iter().filter(|entry| entry.visible).count()
}

pub fn flags_from_entries(entries: &[Entry]) -> Vec<EntryFlag> {
    let mut out: Vec<EntryFlag> = Vec::new();
    if out
        .try_reserve_exact(entries.len().min(MAX_ENTRIES))
        .is_err()
    {
        return out;
    }
    for entry in entries.iter().take(MAX_ENTRIES) {
        out.push(EntryFlag {
            id_hash: entry.id_hash,
            visible: entry.fixed || entry.visible,
        });
    }
    out
}

/// Applies custom labels from the sidecar record keyed by stable id hash.
/// Unknown/duplicate/empty/default labels are ignored; returns true when the
/// stored record contained labels that should be dropped from persistence.
pub fn apply_labels(entries: &mut [Entry], labels: Option<&[LabelEntry]>) -> bool {
    let Some(labels) = labels else {
        return false;
    };
    let mut cleaned = false;
    let mut used: Vec<bool> = Vec::new();
    if used.try_reserve_exact(labels.len()).is_err() {
        return false;
    }
    used.resize(labels.len(), false);
    for entry in entries.iter_mut() {
        let mut found = false;
        for (label_i, custom) in labels.iter().enumerate() {
            if used[label_i] || custom.id_hash != entry.id_hash {
                continue;
            }
            used[label_i] = true;
            if found || !text::valid_label(&custom.label) {
                cleaned = true;
                continue;
            }
            found = true;
            if custom.label == entry.default_label {
                cleaned = true;
                continue;
            }
            let Some(label) = text::copy_string(&custom.label) else {
                cleaned = true;
                continue;
            };
            entry.label = label;
        }
    }
    if used.iter().any(|used| !*used) {
        cleaned = true;
    }
    cleaned
}

/// Persisted custom labels (only entries whose effective label differs from
/// the built-in/discovered default), in current entry order.
pub fn labels_from_entries(entries: &[Entry]) -> Vec<LabelEntry> {
    let mut out: Vec<LabelEntry> = Vec::new();
    for entry in entries.iter().take(MAX_ENTRIES) {
        if entry.label == entry.default_label || !text::valid_label(&entry.label) {
            continue;
        }
        if out.try_reserve(1).is_err() {
            break;
        }
        let Some(label) = text::copy_string(&entry.label) else {
            break;
        };
        out.push(LabelEntry {
            id_hash: entry.id_hash,
            label,
        });
    }
    out
}

pub fn move_entry(entries: &mut [Entry], from: usize, to: usize) -> bool {
    if from >= entries.len() || to >= entries.len() || from == to {
        return false;
    }
    if from < to {
        for i in from..to {
            entries.swap(i, i + 1);
        }
    } else {
        for i in (to + 1..=from).rev() {
            entries.swap(i, i - 1);
        }
    }
    true
}

/// Effective Home modules: Library is treated as off while the Bento Library
/// plugin is unavailable, without clearing its persisted module bit.
pub fn effective_modules(modules: u8, library_available: bool) -> u8 {
    if library_available {
        modules
    } else {
        modules & !MODULE_LIBRARY
    }
}

/// Number of optional Home modules shown (Reading pulse + Library; Hero and
/// Shortcuts are always shown).
pub fn optional_modules_shown(modules: u8) -> usize {
    (modules & (MODULE_STATS | MODULE_LIBRARY)).count_ones() as usize
}

/// Toggles an optional Home module by movable-module id (0 Reading pulse,
/// 1 Library). Hero is mandatory and Shortcuts is always shown.
pub fn toggle_module(modules: u8, module_id: u8) -> u8 {
    match module_id {
        MODULE_READING_PULSE => modules ^ MODULE_STATS,
        MODULE_LIBRARY_ROW => modules ^ MODULE_LIBRARY,
        _ => modules,
    }
}

/// Moves a module one slot up/down in the three-module order; boundary moves
/// are rejected. Hero is fixed first and never part of this order.
pub fn move_module(order: &mut [u8; 3], index: usize, up: bool) -> bool {
    if index >= 3 {
        return false;
    }
    let target = if up {
        if index == 0 {
            return false;
        }
        index - 1
    } else {
        if index + 1 >= 3 {
            return false;
        }
        index + 1
    };
    order.swap(index, target);
    true
}

/// True when the Customize shortcut tile is shown in the Shortcuts grid, which
/// hides the Hero corner button so exactly one entry point is visible.
pub fn customize_shortcut_visible(entries: &[Entry]) -> bool {
    entries
        .iter()
        .any(|entry| entry.id == "customize" && entry.visible)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::PluginCandidate;

    fn candidate(folder: &str, label: &str) -> PluginCandidate {
        let id_string = String::from(folder);
        PluginCandidate {
            folder: String::from(folder),
            dir: alloc::format!("/plugins/{folder}"),
            label: String::from(label),
            id_hash: id_hash(&id_string),
            id_string,
            manifest_id: String::new(),
            version: String::new(),
            icon_name: String::new(),
            icon_src: None,
            icon_cache: None,
            kind: PluginKind::App,
        }
    }

    fn discovery(library: bool, reading_stats: bool, plugins: &[&str]) -> Discovery {
        let mut d = Discovery::default();
        if library {
            let mut c = candidate("library", "Library");
            c.id_string = String::from("library");
            c.id_hash = id_hash("library");
            c.manifest_id = String::from("org.example.library");
            d.library = Some(c);
        }
        if reading_stats {
            let mut c = candidate("reading-stats", "Reading Stats");
            c.id_string = String::from("reading-stats");
            c.id_hash = id_hash("reading-stats");
            c.manifest_id = String::from("org.example.reading-stats");
            d.reading_stats = Some(c);
        }
        for p in plugins {
            d.plugins.push(candidate(p, p));
        }
        d
    }

    #[test]
    fn default_order_and_fixed_policy() {
        let d = discovery(true, true, &["sketchpad", "sudoku"]);
        let merged = merge_entries(&d, None);
        let labels: Vec<&str> = merged.entries.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Library",
                "Settings",
                "File Transfer",
                "Reading Stats",
                "File Explorer",
                "Plugins",
                "Customize",
                "sketchpad",
                "sudoku"
            ]
        );
        let fixed: Vec<&str> = merged
            .entries
            .iter()
            .filter(|e| e.fixed)
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(fixed, ["settings", "file-transfer"]);
        assert!(
            merged
                .entries
                .iter()
                .any(|e| e.id == "plugins" && !e.fixed && e.visible)
        );
        assert!(
            merged
                .entries
                .iter()
                .any(|e| e.id == "file-explorer" && !e.fixed && e.visible)
        );
        assert!(
            merged
                .entries
                .iter()
                .filter(|e| e.id != "customize")
                .all(|e| e.visible)
        );
        let customize = merged.entries.iter().find(|e| e.id == "customize").unwrap();
        assert!(!customize.visible);
        assert!(!customize.fixed);
        assert!(!customize_shortcut_visible(&merged.entries));
        let stats = merged
            .entries
            .iter()
            .find(|e| e.id == "reading-stats")
            .unwrap();
        assert_eq!(stats.glyph, Glyph::Stats);
        assert_eq!(
            stats.target,
            Target::PluginApp(String::from("/plugins/reading-stats"))
        );
        // Without an installed Reading Stats plugin no default entry invents
        // one, and Library stays present with its native fallback target.
        let d_without = discovery(false, false, &[]);
        let without = merge_entries(&d_without, None);
        let ids: Vec<&str> = without.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "library",
                "settings",
                "file-transfer",
                "file-explorer",
                "plugins",
                "customize"
            ]
        );
        let fallback = without.entries.iter().find(|e| e.id == "library").unwrap();
        assert_eq!(fallback.label, "Library");
        assert_eq!(fallback.id_hash, id_hash("library"));
        assert_eq!(fallback.target, Target::Native(NATIVE_LIBRARY));
        assert_eq!(fallback.glyph, Glyph::Library);
        assert!(!fallback.fixed && fallback.visible);
    }

    #[test]
    fn library_fallback_keeps_identity_order_visibility_and_custom_label() {
        let installed = discovery(true, true, &["sketchpad"]);
        let absent = discovery(false, true, &["sketchpad"]);
        let mut installed_entries = merge_entries(&installed, None).entries;
        let plugin_library = installed_entries
            .iter()
            .find(|e| e.id == "library")
            .unwrap()
            .clone();
        assert_eq!(
            plugin_library.target,
            Target::PluginApp(String::from("/plugins/library"))
        );
        assert_eq!(
            installed_entries
                .iter()
                .find(|e| e.id == "library")
                .unwrap()
                .id_hash,
            id_hash("library")
        );
        let labels = alloc::vec![LabelEntry {
            id_hash: id_hash("library"),
            label: String::from("My Books"),
        }];
        assert!(!apply_labels(&mut installed_entries, Some(&labels)));
        let mut stored: Vec<EntryFlag> = flags_from_entries(&installed_entries);
        for flag in &mut stored {
            if flag.id_hash == id_hash("library") {
                flag.visible = false;
            }
        }
        let installed_again = merge_entries(&installed, Some(&stored));
        let plugin_entry = installed_again
            .entries
            .iter()
            .find(|e| e.id == "library")
            .unwrap();
        assert_eq!(
            plugin_entry.target,
            Target::PluginApp(String::from("/plugins/library"))
        );
        assert_eq!(plugin_entry.label, "Library");
        let mut installed_again = installed_again.entries;
        assert!(!apply_labels(&mut installed_again, Some(&labels)));
        assert_eq!(
            installed_again
                .iter()
                .find(|e| e.id == "library")
                .unwrap()
                .label,
            "My Books"
        );

        let absent_merged = merge_entries(&absent, Some(&stored));
        let fallback = absent_merged
            .entries
            .iter()
            .find(|e| e.id == "library")
            .unwrap();
        assert_eq!(fallback.id_hash, id_hash("library"));
        assert_eq!(fallback.target, Target::Native(NATIVE_LIBRARY));
        assert_eq!(fallback.glyph, Glyph::Library);
        assert!(!fallback.visible);
        assert_eq!(absent_merged.entries[0].id, "library");
        let mut absent_entries = absent_merged.entries;
        assert!(!apply_labels(&mut absent_entries, Some(&labels)));
        assert_eq!(
            absent_entries
                .iter()
                .find(|e| e.id == "library")
                .unwrap()
                .label,
            "My Books"
        );
        assert_eq!(
            flags_from_entries(&absent_entries)
                .iter()
                .find(|f| f.id_hash == id_hash("library"))
                .unwrap()
                .visible,
            false
        );
    }

    #[test]
    fn sanitize_drops_unknown_dupes_forces_fixed_and_appends_new() {
        let d = discovery(true, true, &["sketchpad"]);
        let settings_hash = id_hash("settings");
        let transfer_hash = id_hash("file-transfer");
        let stats_hash = id_hash("reading-stats");
        let stored = alloc::vec![
            EntryFlag {
                id_hash: stats_hash,
                visible: false,
            },
            EntryFlag {
                id_hash: 12345,
                visible: true,
            },
            EntryFlag {
                id_hash: stats_hash,
                visible: true,
            },
            EntryFlag {
                id_hash: transfer_hash,
                visible: false,
            },
            EntryFlag {
                id_hash: settings_hash,
                visible: false,
            },
        ];
        let merged = merge_entries(&d, Some(&stored));
        assert_eq!(merged.entries[0].id, "reading-stats");
        assert!(!merged.entries[0].visible);
        assert_eq!(merged.entries[1].id, "file-transfer");
        assert!(merged.entries[1].fixed && merged.entries[1].visible);
        assert_eq!(merged.entries[2].id, "settings");
        assert!(merged.entries[2].visible);
        // Missing fixed + new plugin appended (fixed forced visible).
        assert!(
            merged
                .entries
                .iter()
                .any(|e| e.id == "file-explorer" && !e.fixed && e.visible)
        );
        assert!(
            merged
                .entries
                .iter()
                .any(|e| e.id == "plugins" && !e.fixed && e.visible)
        );
        assert!(
            merged
                .entries
                .iter()
                .any(|e| e.id == "library" && e.visible)
        );
        assert!(
            merged
                .entries
                .iter()
                .any(|e| e.id == "sketchpad" && e.visible)
        );
    }

    #[test]
    fn cap_keeps_fixed_and_builtins() {
        let mut many = discovery(true, true, &["p1", "p2", "p3", "p4", "p5"]);
        for i in 0..50 {
            many.plugins.push(candidate(&alloc::format!("x{i}"), "X"));
        }
        let merged = merge_entries(&many, None);
        assert_eq!(merged.entries.len(), MAX_ENTRIES);
        assert!(merged.omitted);
        assert_eq!(merged.entries.iter().filter(|e| e.fixed).count(), 2);
        assert!(merged.entries.iter().any(|e| e.id == "reading-stats"));
    }

    #[test]
    fn shortcut_cap_trims_loaded_visibility_and_hides_new_optionals_when_full() {
        let ids: Vec<String> = [
            "library",
            "settings",
            "file-transfer",
            "reading-stats",
            "file-explorer",
            "plugins",
            "p1",
            "p2",
            "p3",
            "p4",
        ]
        .iter()
        .map(|s| String::from(*s))
        .collect();
        let d = discovery(true, true, &["p1", "p2", "p4"]);
        // Corrupt/old record marking 10 entries visible trims to 8 deterministically:
        // all fixed stay, earliest optional order survives, extras hidden.
        let stored: Vec<EntryFlag> = ids
            .iter()
            .map(|id| EntryFlag {
                id_hash: id_hash(id),
                visible: true,
            })
            .collect();
        let merged = merge_entries(&d, Some(&stored));
        assert_eq!(merged.entries.iter().filter(|e| e.visible).count(), 8);
        assert!(merged.trimmed);
        let visible: Vec<&str> = merged
            .entries
            .iter()
            .filter(|e| e.visible)
            .map(|e| e.id.as_str())
            .collect();
        assert_eq!(
            visible,
            [
                "library",
                "settings",
                "file-transfer",
                "reading-stats",
                "file-explorer",
                "plugins",
                "p1",
                "p2"
            ]
        );
        assert!(!merged.entries.iter().any(|e| e.fixed && !e.visible));
        // With 8 visible, a newly discovered optional is appended hidden.
        let mut d2 = d.clone();
        d2.plugins.push(candidate("p3", "p3"));
        let stored_visible: Vec<EntryFlag> = merged
            .entries
            .iter()
            .map(|e| EntryFlag {
                id_hash: e.id_hash,
                visible: e.visible,
            })
            .collect();
        let again = merge_entries(&d2, Some(&stored_visible));
        let p3 = again.entries.iter().find(|e| e.id == "p3").unwrap();
        assert!(!p3.visible, "new optional hidden while 8 visible");
        // Hiding one optional frees a slot; the same new optional becomes visible.
        let mut freed = stored_visible.clone();
        for flag in &mut freed {
            if flag.id_hash == id_hash("p1") {
                flag.visible = false;
            }
        }
        let merged_free = merge_entries(&d2, Some(&freed));
        let p3 = merged_free.entries.iter().find(|e| e.id == "p3").unwrap();
        assert!(p3.visible, "new optional visible when a slot is free");
        assert_eq!(merged_free.entries.iter().filter(|e| e.visible).count(), 8);
        // Defaults themselves also cap at 8 visible (first optional order), extras hidden.
        let many = discovery(false, false, &["a", "b", "c", "d", "e", "f"]);
        let defaults = merge_entries(&many, None);
        assert_eq!(defaults.entries.iter().filter(|e| e.visible).count(), 8);
        assert!(defaults.entries.iter().any(|e| e.id == "f" && !e.visible));
    }

    #[test]
    fn catalog_candidate_targets_native_plugins_picker_and_clones() {
        let mut c = candidate("catalog-one", "Catalog One");
        c.kind = PluginKind::Catalog;
        c.dir = String::from("/plugins/catalog-one");
        let mut d = Discovery::default();
        d.plugins.push(c);
        let merged = merge_entries(&d, None);
        let entry = merged
            .entries
            .iter()
            .find(|e| e.id == "catalog-one")
            .unwrap();
        assert_eq!(
            entry.target,
            Target::NativePluginsCatalog(String::from("/plugins/catalog-one"))
        );
        assert!(!entry.fixed);
        let stored = alloc::vec![EntryFlag {
            id_hash: entry.id_hash,
            visible: true,
        }];
        let again = merge_entries(&d, Some(&stored));
        let entry2 = again
            .entries
            .iter()
            .find(|e| e.id == "catalog-one")
            .unwrap();
        assert_eq!(entry2.target, entry.target);
    }

    #[test]
    fn move_and_modules() {
        let d = discovery(true, true, &["a", "b"]);
        let mut entries = merge_entries(&d, None).entries;
        assert!(move_entry(&mut entries, 0, 2));
        assert_eq!(entries[0].label, "Settings");
        assert_eq!(entries[2].label, "Library");
        assert!(!move_entry(&mut entries, 0, 0));
        assert_eq!(optional_modules_shown(MODULE_STATS | MODULE_LIBRARY), 2);
        assert_eq!(optional_modules_shown(0x0f), 2);
        assert_eq!(optional_modules_shown(1), 0);
        assert_eq!(
            effective_modules(MODULE_STATS | MODULE_LIBRARY, false),
            MODULE_STATS
        );
        assert_eq!(
            optional_modules_shown(effective_modules(MODULE_STATS | MODULE_LIBRARY, false)),
            1
        );
        assert_eq!(
            effective_modules(MODULE_STATS | MODULE_LIBRARY, true),
            MODULE_STATS | MODULE_LIBRARY
        );
        assert_eq!(
            toggle_module(MODULE_STATS | MODULE_LIBRARY, MODULE_LIBRARY_ROW),
            MODULE_STATS
        );
        assert_eq!(toggle_module(6, 9), 6);
        let mut order = [0, 1, 2];
        assert!(!move_module(&mut order, 0, true));
        assert!(move_module(&mut order, 2, true));
        assert_eq!(order, [0, 2, 1]);
        assert!(!move_module(&mut order, 2, false));
        assert!(move_module(&mut order, 0, false));
        assert_eq!(order, [2, 0, 1]);
    }

    #[test]
    fn custom_labels_apply_reset_fallback_and_drop_unknown() {
        let d = discovery(true, true, &["sketchpad"]);
        let mut merged = merge_entries(&d, None);
        let settings_hash = merged
            .entries
            .iter()
            .find(|e| e.id == "settings")
            .unwrap()
            .id_hash;
        let library_hash = merged
            .entries
            .iter()
            .find(|e| e.id == "library")
            .unwrap()
            .id_hash;
        let sketch_hash = merged
            .entries
            .iter()
            .find(|e| e.id == "sketchpad")
            .unwrap()
            .id_hash;
        let labels = alloc::vec![
            LabelEntry {
                id_hash: settings_hash,
                label: String::from("Prefs"),
            },
            LabelEntry {
                id_hash: library_hash,
                label: String::from("My Books"),
            },
            LabelEntry {
                id_hash: sketch_hash,
                label: String::from("Notes"),
            },
            LabelEntry {
                id_hash: 999,
                label: String::from("Unknown"),
            },
            LabelEntry {
                id_hash: settings_hash,
                label: String::from("Duplicate"),
            },
        ];
        assert!(apply_labels(&mut merged.entries, Some(&labels)));
        let label_of = |entries: &[Entry], id: &str| {
            entries
                .iter()
                .find(|e| e.id == id)
                .map(|e| e.label.clone())
                .unwrap()
        };
        assert_eq!(label_of(&merged.entries, "settings"), "Prefs");
        assert_eq!(label_of(&merged.entries, "library"), "My Books");
        assert_eq!(label_of(&merged.entries, "sketchpad"), "Notes");
        assert_eq!(label_of(&merged.entries, "file-transfer"), "File Transfer");
        let persisted = labels_from_entries(&merged.entries);
        assert_eq!(persisted.len(), 3);
        assert!(persisted.iter().any(|l| l.label == "Prefs"));
        // Reset restores the built-in/discovered default and drops persistence.
        merged
            .entries
            .iter_mut()
            .find(|e| e.id == "settings")
            .unwrap()
            .label = String::from("Settings");
        let persisted = labels_from_entries(&merged.entries);
        assert_eq!(persisted.len(), 2);
        assert!(!persisted.iter().any(|l| l.label == "Settings"));
        // Corrupt/unknown sidecar labels fall back without failing.
        assert!(apply_labels(
            &mut merged.entries,
            Some(&[LabelEntry {
                id_hash: 777,
                label: String::from("Gone"),
            }])
        ));
        // Duplicate labels for the same id keep first only and report cleaned.
        let mut with_dupe = merged.entries.clone();
        assert!(apply_labels(
            &mut with_dupe,
            Some(&[
                LabelEntry {
                    id_hash: library_hash,
                    label: String::from("First")
                },
                LabelEntry {
                    id_hash: library_hash,
                    label: String::from("Second")
                },
            ])
        ));
        assert_eq!(label_of(&with_dupe, "library"), "First");
    }
    #[test]
    fn customize_shortcut_defaults_off_and_roundtrips_visibility() {
        let d = discovery(true, true, &["sketchpad"]);
        // Even when fewer than 8 slots are visible, a stored record missing
        // Customize appends it hidden (default off), preserving old order.
        let stored = alloc::vec![
            EntryFlag {
                id_hash: id_hash("settings"),
                visible: true,
            },
            EntryFlag {
                id_hash: id_hash("file-transfer"),
                visible: true,
            },
        ];
        let merged = merge_entries(&d, Some(&stored));
        let customize = merged.entries.iter().find(|e| e.id == "customize").unwrap();
        assert!(!customize.visible);
        assert!(!customize_shortcut_visible(&merged.entries));
        let flags = flags_from_entries(&merged.entries);
        let shown: Vec<EntryFlag> = merged
            .entries
            .iter()
            .map(|e| EntryFlag {
                id_hash: e.id_hash,
                visible: if e.id == "customize" { true } else { e.visible },
            })
            .collect();
        let toggled = merge_entries(&d, Some(&shown));
        assert!(customize_shortcut_visible(&toggled.entries));
        assert!(flags.iter().any(|f| !f.visible));
        // Toggling it back off restores the corner-button entry point.
        let off: Vec<EntryFlag> = toggled
            .entries
            .iter()
            .map(|e| EntryFlag {
                id_hash: e.id_hash,
                visible: if e.id == "customize" {
                    false
                } else {
                    e.visible
                },
            })
            .collect();
        let restored = merge_entries(&d, Some(&off));
        assert!(!customize_shortcut_visible(&restored.entries));
    }
}
