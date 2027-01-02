//! Pure row/detail model, copy/pluralization, notices and progress math.

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::fmt::push_u32;

use crate::cache::{CachedApp, Snapshot};
use crate::discovery::InstalledApp;
use crate::icon;
use crate::manifest::{self, Manifest};
use crate::releases::{Release, ascii_ci_cmp};
use crate::semver::Version;

pub const ARROW: &str = "->";
pub const EMDASH: &str = "\u{2014}";

/// Splits logical version-transition copy (`A -> B`) into its two text
/// segments. The arrow is rendered as a vector glyph in the UI; the logical
/// string keeps `ARROW` for inspect/accessibility and host tests.
pub fn version_transition_parts(text: &str) -> Option<(&str, &str)> {
    text.split_once(" -> ")
}

/// Bounds dynamic third-party plugin titles inside notices so static notice
/// copy (e.g. `Old version kept.`) never falls off the two-line notice band.
/// Only the dynamic title segment can be shortened with an ASCII ellipsis.
pub fn notice_label(title: &str) -> String {
    const MAX_CHARS: usize = 18;
    if title.chars().count() <= MAX_CHARS {
        return String::from(title);
    }
    let mut out = String::new();
    for ch in title.chars().take(MAX_CHARS) {
        out.push(ch);
    }
    out.push_str("...");
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowStatus {
    Update,
    UpToDate,
    Available,
}

impl RowStatus {
    #[allow(dead_code)]
    pub fn key(self) -> &'static str {
        match self {
            RowStatus::Update => "update",
            RowStatus::UpToDate => "up_to_date",
            RowStatus::Available => "available",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub app: String,
    pub folder: String,
    pub root: String,
    pub dir: String,
    pub is_self: bool,
    pub installed_version: String,
    pub manifest_id: String,
    pub icon_name: String,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub app: String,
    pub title: String,
    pub subtitle: String,
    pub status: RowStatus,
    pub installed_version: String,
    pub latest_version: String,
    pub asset_url: String,
    pub asset_size: u32,
    pub description: String,
    pub meta_ok: bool,
    pub meta_version: String,
    pub icon_name: String,
    pub icon_cache: String,
    pub local_icon_cache: String,
    pub target: Option<Target>,
}

impl Row {
    pub fn installed_display(&self) -> String {
        if self.installed_version.is_empty() || Version::parse(&self.installed_version).is_none() {
            String::from("unknown")
        } else {
            self.installed_version.clone()
        }
    }

    pub fn is_installed(&self) -> bool {
        self.target.is_some()
    }

    pub fn is_self(&self) -> bool {
        self.target.as_ref().is_some_and(|t| t.is_self)
    }

    /// Details Open is offered for installed Bento plugins except self.
    pub fn detail_can_open(&self) -> bool {
        self.target.as_ref().is_some_and(|t| !t.is_self)
    }

    /// Details Update is offered when the installed row has an update.
    pub fn detail_can_update(&self) -> bool {
        self.target.is_some() && self.status == RowStatus::Update
    }

    pub fn detail_versions(&self) -> String {
        let mut out = String::new();
        match self.status {
            RowStatus::Update => {
                out.push_str("Installed ");
                out.push_str(&self.installed_display());
                out.push(' ');
                out.push_str(ARROW);
                out.push_str(" Latest ");
                out.push_str(&self.latest_version);
            }
            RowStatus::UpToDate => {
                out.push_str("Version ");
                out.push_str(&self.installed_display());
            }
            RowStatus::Available => {
                out.push_str("Latest ");
                out.push_str(&self.latest_version);
            }
        }
        out
    }

    pub fn detail_status(&self) -> &'static str {
        match self.status {
            RowStatus::Update => "Update available",
            RowStatus::UpToDate => "Up to date",
            RowStatus::Available => "Not installed",
        }
    }

    pub fn authoritative_title(&self) -> Option<&str> {
        if self.meta_ok && self.meta_version == self.latest_version && !self.title.is_empty() {
            Some(self.title.as_str())
        } else {
            None
        }
    }

    pub fn authoritative_icon(&self) -> Option<&str> {
        if self.meta_ok && self.meta_version == self.latest_version && !self.icon_name.is_empty() {
            Some(self.icon_name.as_str())
        } else {
            None
        }
    }
}

fn old_display(version: &str) -> String {
    if version.is_empty() || Version::parse(version).is_none() {
        String::from("unknown")
    } else {
        String::from(version)
    }
}

fn local_icon_cache(installed: &InstalledApp) -> String {
    if installed.icon_name.is_empty() {
        return String::new();
    }
    let id = if installed.manifest_id.is_empty() {
        String::from("")
    } else {
        installed.manifest_id.clone()
    };
    icon::try_cache_name(
        &installed.folder,
        &id,
        &installed.version,
        &installed.icon_name,
    )
    .unwrap_or_default()
}

pub fn build_rows(snapshot: &Snapshot, installed: &[InstalledApp]) -> Vec<Row> {
    let mut updates = Vec::new();
    let mut up_to_date = Vec::new();
    let mut available = Vec::new();
    for cached in &snapshot.apps {
        let inst = installed.iter().find(|i| i.app == cached.app);
        let title = if !cached.title.is_empty() {
            cached.title.clone()
        } else if let Some(i) = inst {
            if !i.title.is_empty() {
                i.title.clone()
            } else {
                String::from(manifest::title_for_app(&cached.app))
            }
        } else {
            String::from(manifest::title_for_app(&cached.app))
        };
        let local_key = inst.map(local_icon_cache).unwrap_or_default();
        // Prefer the validated release cache; when metadata/icon refresh
        // failed, preserve the prior cached icon name for display fallback
        // (screens substitute the local installed icon if that file is gone).
        let icon_cache = if !cached.icon_cache.is_empty() {
            cached.icon_cache.clone()
        } else {
            local_key.clone()
        };
        // Authoritative release metadata or a carried prior cached description
        // first; then the installed manifest description, then honest fallback.
        let description = if !cached.description.is_empty() {
            cached.description.clone()
        } else if let Some(desc) = inst.and_then(|i| i.description.as_ref()) {
            if !desc.is_empty() {
                desc.clone()
            } else {
                String::from("No description")
            }
        } else {
            String::from("No description")
        };
        let (status, subtitle) = if let Some(i) = inst {
            if crate::semver::is_newer(&cached.latest_version, &i.version) {
                let old = old_display(&i.version);
                let mut subtitle = String::new();
                subtitle.push_str(&old);
                subtitle.push(' ');
                subtitle.push_str(ARROW);
                subtitle.push(' ');
                subtitle.push_str(&cached.latest_version);
                (RowStatus::Update, subtitle)
            } else {
                (RowStatus::UpToDate, old_display(&i.version))
            }
        } else {
            let mut subtitle = String::from("Latest ");
            subtitle.push_str(&cached.latest_version);
            (RowStatus::Available, subtitle)
        };
        let target = inst.map(|i| Target {
            app: cached.app.clone(),
            folder: i.folder.clone(),
            root: i.root.clone(),
            dir: i.dir.clone(),
            is_self: i.is_self,
            installed_version: i.version.clone(),
            manifest_id: i.manifest_id.clone(),
            icon_name: i.icon_name.clone(),
        });
        let row = Row {
            app: cached.app.clone(),
            title,
            subtitle,
            status,
            installed_version: inst.map(|i| i.version.clone()).unwrap_or_default(),
            latest_version: cached.latest_version.clone(),
            asset_url: cached.asset_url.clone(),
            asset_size: cached.asset_size,
            description,
            meta_ok: cached.meta_ok,
            meta_version: cached.meta_version.clone(),
            icon_name: cached.icon_name.clone(),
            icon_cache,
            local_icon_cache: local_key,
            target,
        };
        match status {
            RowStatus::Update => updates.push(row),
            RowStatus::UpToDate => up_to_date.push(row),
            RowStatus::Available => available.push(row),
        }
    }
    let sort = |rows: &mut Vec<Row>| {
        rows.sort_by(|a, b| {
            ascii_ci_cmp(&a.app, &b.app).then_with(|| a.title.as_bytes().cmp(b.title.as_bytes()))
        });
    };
    sort(&mut updates);
    sort(&mut up_to_date);
    sort(&mut available);
    let mut out = Vec::new();
    out.extend(updates);
    out.extend(up_to_date);
    out.extend(available);
    out
}

pub fn update_queue(rows: &[Row]) -> Vec<Row> {
    let mut queue: Vec<Row> = rows
        .iter()
        .filter(|r| r.status == RowStatus::Update && r.target.is_some())
        .cloned()
        .collect();
    let self_positions: Vec<usize> = queue
        .iter()
        .enumerate()
        .filter(|(_, r)| r.app == "bento-apps")
        .map(|(i, _)| i)
        .collect();
    for pos in self_positions.into_iter().rev() {
        let row = queue.remove(pos);
        queue.push(row);
    }
    queue
}

pub fn single_update_notice(title: &str, is_self: bool, cleanup_pending: bool) -> String {
    let mut out = String::new();
    if is_self {
        out.push_str("Bento Apps updated ");
        out.push_str(EMDASH);
        out.push_str(" reopen to use it.");
    } else {
        out.push_str("Updated ");
        out.push_str(&notice_label(title));
        out.push('.');
    }
    if cleanup_pending {
        out.push_str(" Cleanup pending.");
    }
    out
}

pub fn update_all_notice(
    succeeded: usize,
    failed: usize,
    self_updated: bool,
    cleanup_pending: bool,
) -> String {
    let mut out = String::new();
    if failed > 0 {
        out.push_str("Updated ");
        push_u32(&mut out, succeeded as u32);
        out.push_str(" \u{00B7} ");
        push_u32(&mut out, failed as u32);
        out.push_str(" failed.");
        return out;
    }
    if self_updated {
        out.push_str("Bento Apps updated ");
        out.push_str(EMDASH);
        out.push_str(" reopen to use it.");
        if cleanup_pending {
            out.push_str(" Cleanup pending.");
        }
        return out;
    }
    out.push_str("Updated ");
    push_u32(&mut out, succeeded as u32);
    if succeeded == 1 {
        out.push_str(" plugin.");
    } else {
        out.push_str(" plugins.");
    }
    if cleanup_pending {
        out.push_str(" Cleanup pending.");
    }
    out
}

pub fn update_failure_notice(title: &str, is_self: bool) -> String {
    if is_self {
        return String::from("Couldn't update Bento Apps. Old version kept.");
    }
    let mut out = String::from("Couldn't update ");
    out.push_str(&notice_label(title));
    out.push_str(". Old version kept.");
    out
}

pub fn open_failure_notice(title: &str) -> String {
    let mut out = String::from("Couldn't open ");
    out.push_str(&notice_label(title));
    out.push('.');
    out
}

pub fn verify_failure_notice(title: &str) -> String {
    let mut out = String::from("Couldn't verify ");
    out.push_str(&notice_label(title));
    out.push_str(" package. Old version kept.");
    out
}

pub fn marker_failure_notice(title: &str) -> String {
    let mut out = String::from("Couldn't finish updating ");
    out.push_str(&notice_label(title));
    out.push_str(". It will finish next launch.");
    out
}

pub const UPDATE_ALL_CONNECT_FAILED: &str = "Couldn't connect to Wi-Fi. Nothing was updated.";
pub const RECOVERY_LIST_FAILED: &str = "Couldn't read update records; will retry next launch.";

/// Connect failure copy: single-plugin keeps the PRD old-version notice;
/// Update all reports that nothing was attempted.
pub fn connect_failure_notice(update_all: bool, title: &str, is_self: bool) -> String {
    if update_all {
        String::from(UPDATE_ALL_CONNECT_FAILED)
    } else {
        update_failure_notice(title, is_self)
    }
}

pub fn recovery_cleanup_notice(label: &str, is_self: bool) -> String {
    single_update_notice(label, is_self, true)
}

pub fn recovery_marker_notice(label: &str) -> String {
    marker_failure_notice(label)
}

pub fn corrupt_record_notice(label: &str) -> String {
    if label.is_empty() || label == "record" {
        return String::from("Couldn't read an update record; kept for retry.");
    }
    let mut out = String::from("Couldn't read update record for ");
    out.push_str(&notice_label(label));
    out.push_str("; kept for retry.");
    out
}

pub fn uncertain_commit_notice(label: &str) -> String {
    let mut out = String::from("Couldn't check update state for ");
    out.push_str(&notice_label(label));
    out.push_str("; kept for retry.");
    out
}

pub fn incomplete_notice(label: &str) -> String {
    let mut out = String::from("Incomplete install: ");
    out.push_str(&notice_label(label));
    out.push_str(" \u{2014} reinstall from Plugin Hub");
    out
}

pub fn summary_text(updates: usize) -> String {
    let mut out = String::new();
    push_u32(&mut out, updates as u32);
    if updates == 1 {
        out.push_str(" update available");
    } else {
        out.push_str(" updates available");
    }
    out
}

pub fn failure_banner(prefix: &str, now: u32, last: u32) -> String {
    crate::cache::failure_banner(prefix, now, last)
}

pub const BANNER_OFFLINE: &str = "Offline";
pub const BANNER_RATE: &str = "GitHub rate limit reached";
pub const BANNER_UNEXPECTED: &str = "Couldn't check for updates";
pub const BANNER_CANCELLED: &str = "Check cancelled";

pub const PLUGIN_HUB_HINT: &str = "Use Home > Plugins > Plugin Hub.";

/// Bottom-right root-list pagination readout: `shown/total plugins` (always
/// plural, like Library/Webnovels position text), empty for no rows.
pub fn plugin_position_text(page_start: usize, rows_on_page: usize, total: usize) -> String {
    if total == 0 {
        return String::new();
    }
    let shown = page_start.saturating_add(rows_on_page).min(total);
    let mut out = String::new();
    push_u32(&mut out, shown as u32);
    out.push('/');
    push_u32(&mut out, total as u32);
    out.push_str(" plugins");
    out
}

pub fn detail_available_hint() -> (&'static str, &'static str) {
    ("Not installed", PLUGIN_HUB_HINT)
}

/// Deterministic stage-based progress percent: 42/70/92, scaled into each
/// plugin's share for Update all. `None` for the indeterminate Connect stage.
pub fn progress_percent(index: usize, total: usize, milestone: Option<u32>) -> Option<u32> {
    let milestone = milestone?;
    if total <= 1 {
        return Some(milestone.min(100));
    }
    let total = total as u32;
    let value = (index as u32).saturating_mul(100).saturating_add(milestone) / total.max(1);
    Some(value.min(100))
}

#[allow(dead_code)]
pub fn update_button_label(title: &str) -> String {
    let mut out = String::from("Update ");
    out.push_str(title);
    out
}

/// Applies one checked release to the previous cached entry: metadata is only
/// authoritative when `meta` is Some (validated title/icon/id/version), while
/// metadata and icon validity remain independent; prior display fields/cache
/// are carried on failure.
pub fn merge_release_entry(
    release: &Release,
    old: Option<&CachedApp>,
    meta: Option<&Manifest>,
    need_meta: bool,
    old_icon_file_exists: bool,
) -> CachedApp {
    let mut title = old.map(|a| a.title.clone()).unwrap_or_default();
    let mut description = old.map(|a| a.description.clone()).unwrap_or_default();
    let mut icon_name = old.map(|a| a.icon_name.clone()).unwrap_or_default();
    let (meta_ok, meta_version) = if need_meta {
        if let Some(m) = meta {
            if !m.title.is_empty() {
                title = m.title.clone();
            }
            description = m.description.clone().unwrap_or_default();
            icon_name = m.icon.clone();
            (true, release.version_text.clone())
        } else {
            (
                false,
                old.map(|a| a.meta_version.clone()).unwrap_or_default(),
            )
        }
    } else {
        (true, release.version_text.clone())
    };
    if title.is_empty() {
        title = String::from(manifest::title_for_app(&release.app));
    }
    let expected_key = if icon_name.is_empty() {
        None
    } else {
        icon::try_cache_name(
            &release.app,
            &manifest::canonical_id(&release.app),
            &release.version_text,
            &icon_name,
        )
    };
    let old_icon_valid = old.is_some_and(|a| {
        a.icon_ok
            && a.icon_version == release.version_text
            && expected_key.as_deref() == Some(a.icon_cache.as_str())
            && !a.icon_cache.is_empty()
    }) && old_icon_file_exists;
    let (icon_ok, icon_version, icon_cache) = if old_icon_valid {
        (
            true,
            release.version_text.clone(),
            old.map(|a| a.icon_cache.clone()).unwrap_or_default(),
        )
    } else {
        (
            false,
            old.map(|a| a.icon_version.clone()).unwrap_or_default(),
            old.map(|a| a.icon_cache.clone()).unwrap_or_default(),
        )
    };
    CachedApp {
        app: release.app.clone(),
        title: manifest::sanitize_trimmed(&title, manifest::MAX_TITLE_BYTES),
        description: manifest::sanitize(&description, manifest::MAX_DESCRIPTION_BYTES),
        icon_name,
        latest_version: release.version_text.clone(),
        tag: release.tag.clone(),
        asset_name: release.asset_name.clone(),
        asset_url: release.asset_url.clone(),
        asset_size: release.asset_size,
        icon_cache,
        meta_version,
        meta_ok,
        icon_version,
        icon_ok,
    }
}
