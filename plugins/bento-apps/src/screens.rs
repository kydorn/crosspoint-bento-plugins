//! Root Bento Apps screen: cache/scan/recovery startup, check + metadata/icon
//! queues, update jobs, details and focus/key/touch handling.

use alloc::collections::VecDeque;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use xpui::{Either, Font, Key, Renderer, Screen, Size, SwipeDir, View, dismiss};

use dessen_ui::progress::{ProgressModal, ProgressModalData, ProgressStep};
use dessen_ui::status::Status;

use crate::backup;
use crate::cache::{self, CachedApp, Snapshot};
use crate::device::{self, DeviceFs, DeviceIo};
use crate::discovery::{self, InstalledApp, ScanResult};
use crate::icon::{self, IconImage};
use crate::job::UpdateJob;
use crate::manifest::{self, MAX_META_BYTES};
use crate::model::{self, Row, RowStatus};
use crate::releases;
use crate::views::{
    AppsView, DetailFocus, DetailView, ErrorKind, Focus, LineSpan, RootGeometry, RootTab,
    SkeletonView, root_page_for_row, root_page_geometry, root_page_prev, tab_row_indices,
    wrapped_line_spans,
};

#[derive(Clone, Debug)]
pub enum Msg {
    Boot,
    RunCheck,
    Refresh,
    Retry,
    UpdateAll,
    DetailUpdate,
    DetailOpen,
    OpenRow(usize),
    TabTap(usize),
    Key(Key),
    Swipe(SwipeDir),
    JobStep,
    IconStep,
    SwallowBack,
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Boot,
    ColdLoading,
    Idle,
    Checking,
    Updating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CheckStage {
    Connecting,
    CheckingGithub,
}

struct DetailState {
    app: String,
    description: String,
    lines: Vec<LineSpan>,
    focus: DetailFocus,
    scroll: usize,
}

#[derive(Clone)]
enum IconTask {
    Local {
        app: String,
        src: String,
        cache_name: String,
    },
    Raw {
        app: String,
        tag: String,
        icon_name: String,
        cache_name: String,
    },
}

pub struct AppsScreen {
    status: Status,
    now: u32,
    inset_top: i32,
    screen_w: i32,
    screen_h: i32,
    app_dir: Option<String>,
    cache: Option<Snapshot>,
    cache_slot: u8,
    cache_seq: u32,
    installed: Vec<InstalledApp>,
    rows: Vec<Row>,
    icons: Vec<Option<IconImage>>,
    phase: Phase,
    check_pending: bool,
    check_modal: bool,
    check_stage: CheckStage,
    check_error: Option<ErrorKind>,
    loading_hold: bool,
    banner: String,
    notice: String,
    recovery_notices: Vec<String>,
    suppressed_folders: Vec<String>,
    scan_incomplete_notice: String,
    incomplete_notice: String,
    detail: Option<DetailState>,
    tab: RootTab,
    focus: Focus,
    page_start: usize,
    job: Option<UpdateJob>,
    wifi_ready: bool,
    just_checked: bool,
    swallow_back_once: bool,
    icon_queue: VecDeque<IconTask>,
}

impl Default for AppsScreen {
    fn default() -> Self {
        AppsScreen::new()
    }
}

impl AppsScreen {
    pub fn new() -> AppsScreen {
        let size = Renderer::screen_size();
        let inset_top = device::inset_top();
        let clock = device::load_clock();
        let status = device::load_status(clock);
        let now = device::now_unix();
        let loading_hold = device::loading_hold();
        AppsScreen {
            status,
            now,
            inset_top,
            screen_w: size.width.max(0),
            screen_h: size.height.max(0),
            app_dir: device::raw_app_dir(),
            cache: None,
            cache_slot: 0,
            cache_seq: 0,
            installed: Vec::new(),
            rows: Vec::new(),
            icons: Vec::new(),
            phase: Phase::Boot,
            check_pending: false,
            check_modal: false,
            check_stage: CheckStage::Connecting,
            check_error: None,
            loading_hold,
            banner: String::new(),
            notice: String::new(),
            recovery_notices: Vec::new(),
            suppressed_folders: Vec::new(),
            scan_incomplete_notice: String::new(),
            incomplete_notice: String::new(),
            detail: None,
            tab: RootTab::Installed,
            focus: Focus::None,
            page_start: 0,
            job: None,
            wifi_ready: false,
            just_checked: false,
            swallow_back_once: false,
            icon_queue: VecDeque::new(),
        }
    }

    fn boot(&mut self) {
        if self.phase != Phase::Boot {
            return;
        }
        let forced_no_location = device::no_location();
        let app_dir = device::resolve_app_dir();
        let mut cache: Option<Snapshot> = None;
        let mut cache_slot = 0u8;
        let mut cache_seq = 0u32;
        if let Some(dir) = app_dir.as_deref() {
            let a = device::read_file_capped(
                &device::app_child(dir, device::CACHE_A),
                cache::MAX_SNAPSHOT_BYTES,
            )
            .unwrap_or_default();
            let b = device::read_file_capped(
                &device::app_child(dir, device::CACHE_B),
                cache::MAX_SNAPSHOT_BYTES,
            )
            .unwrap_or_default();
            if let Some(loaded) = cache::select_slot(&a, &b) {
                cache = Some(loaded.snapshot);
                cache_slot = loaded.slot;
                cache_seq = loaded.seq;
            }
        }
        // Recovery runs before scanning/using plugins.
        let mut recovery_notices: Vec<String> = Vec::new();
        let mut suppressed_folders: Vec<String> = Vec::new();
        if let Some(dir) = app_dir.as_deref() {
            match backup::recover(&mut DeviceIo, dir, Some(dir)) {
                Some(result) => {
                    for issue in &result.issues {
                        push_unique(&mut recovery_notices, recovery_issue_notice(issue));
                        if !issue.folder.is_empty()
                            && matches!(
                                issue.kind,
                                backup::RecoveryIssueKind::Quarantined
                                    | backup::RecoveryIssueKind::CleanupPending
                                    | backup::RecoveryIssueKind::MarkerRetry
                                    | backup::RecoveryIssueKind::UncertainCommit
                            )
                        {
                            if !suppressed_folders.iter().any(|f| f == &issue.folder) {
                                let _ = suppressed_folders.try_reserve(1);
                                suppressed_folders.push(issue.folder.clone());
                            }
                        }
                    }
                }
                None => push_unique(
                    &mut recovery_notices,
                    String::from(model::RECOVERY_LIST_FAILED),
                ),
            }
        }
        let apps: Vec<String> = cache
            .as_ref()
            .map(|s| s.apps.iter().map(|a| a.app.clone()).collect())
            .unwrap_or_default();
        let mut scan = if forced_no_location {
            ScanResult {
                roots_ok: false,
                own_dir: app_dir.clone(),
                ..ScanResult::default()
            }
        } else {
            discovery::scan(&mut DeviceFs, &apps)
        };
        let mut own_dir = app_dir.or(scan.own_dir.clone());
        if let Some(dir) = own_dir.as_deref() {
            scan.own_dir = Some(dir.to_string());
        }
        let mut scan_notice = String::new();
        for inc in &scan.incomplete {
            if suppressed_folders.iter().any(|f| f == &inc.folder) {
                continue;
            }
            let line = model::incomplete_notice(&inc.label);
            if !scan_notice.is_empty() {
                scan_notice.push_str(" \u{00B7} ");
            }
            scan_notice.push_str(&line);
        }
        let mut incomplete_notice = String::new();
        for line in recovery_notices.iter() {
            if !incomplete_notice.is_empty() {
                incomplete_notice.push_str(" \u{00B7} ");
            }
            incomplete_notice.push_str(line);
        }
        if !scan_notice.is_empty() {
            if !incomplete_notice.is_empty() {
                incomplete_notice.push_str(" \u{00B7} ");
            }
            incomplete_notice.push_str(&scan_notice);
        }
        self.app_dir = own_dir.take();
        self.cache = cache;
        self.cache_slot = cache_slot;
        self.cache_seq = cache_seq;
        self.installed = scan.installed.clone();
        self.recovery_notices = recovery_notices;
        self.suppressed_folders = suppressed_folders;
        self.scan_incomplete_notice = scan_notice;
        self.incomplete_notice = incomplete_notice;
        self.rows.clear();
        self.icons.clear();
        self.detail = None;
        self.focus = Focus::None;
        self.page_start = 0;
        if !scan.roots_ok {
            self.check_error = Some(ErrorKind::Location);
            self.phase = Phase::Idle;
            self.check_pending = false;
            self.focus = Focus::Retry;
            return;
        }
        self.check_error = None;
        self.rebuild_rows(false);
        self.choose_initial_focus();
        if self.loading_hold {
            self.phase = Phase::ColdLoading;
            self.check_pending = false;
        } else if self.cache.is_some() {
            // Any valid cache opens immediately without network; checks run
            // only on explicit Refresh.
            self.phase = Phase::Idle;
            self.check_pending = false;
        } else {
            self.phase = Phase::ColdLoading;
            self.check_pending = true;
        }
        // The immediate Boot frame already showed the skeleton; for a cold
        // no-cache start, run the auto check in the same Boot update so no
        // extra skeleton repaint is needed before it blocks.
        if !self.loading_hold && self.cache.is_none() && self.check_pending {
            self.run_check();
        }
        #[cfg(feature = "inspect")]
        if !self.loading_hold && !self.check_pending {
            self.process_all_icons_inspect();
        }
    }

    fn rebuild_rows(&mut self, reset_focus: bool) {
        self.rows = match self.cache.as_ref() {
            Some(snapshot) => model::build_rows(snapshot, &self.installed),
            None => Vec::new(),
        };
        if let Some(dir) = self.app_dir.as_deref() {
            for row in self.rows.iter_mut() {
                if !row.icon_cache.is_empty()
                    && device::load_cached_icon(dir, &row.icon_cache).is_none()
                    && !row.local_icon_cache.is_empty()
                    && device::load_cached_icon(dir, &row.local_icon_cache).is_some()
                {
                    row.icon_cache = row.local_icon_cache.clone();
                }
            }
        }
        self.reload_icons();
        if reset_focus || self.tab_rows(self.tab).is_empty() {
            self.page_start = 0;
        } else {
            self.clamp_page_start();
        }
        self.clamp_or_reset_focus(reset_focus);
        if let Focus::Row(index) = self.focus {
            self.ensure_row_page(index);
        }
        self.sync_detail();
        self.enqueue_local_icons();
    }

    fn reload_icons(&mut self) {
        let app_dir = self.app_dir.clone();
        self.icons.clear();
        if self.icons.try_reserve_exact(self.rows.len()).is_err() {
            return;
        }
        for row in &self.rows {
            let icon = if row.icon_cache.is_empty() {
                None
            } else {
                app_dir
                    .as_deref()
                    .and_then(|dir| device::load_cached_icon(dir, &row.icon_cache))
            };
            self.icons.push(icon);
        }
    }

    fn enqueue_local_icons(&mut self) {
        let Some(app_dir) = self.app_dir.clone() else {
            return;
        };
        for row in &self.rows {
            let Some(target) = row.target.as_ref() else {
                continue;
            };
            if target.icon_name.is_empty() || row.local_icon_cache.is_empty() {
                continue;
            }
            let cache_name = row.local_icon_cache.clone();
            if device::load_cached_icon(&app_dir, &cache_name).is_some() {
                continue;
            }
            let src = device::join_path(&target.dir, &target.icon_name);
            if !device::file_exists(&src) {
                continue;
            }
            let already = self.icon_queue.iter().any(|task| match task {
                IconTask::Local { cache_name: c, .. } => c == &cache_name,
                _ => false,
            });
            if !already {
                self.icon_queue.push_back(IconTask::Local {
                    app: row.app.clone(),
                    src,
                    cache_name,
                });
            }
        }
    }

    fn enqueue_raw_icons(&mut self) {
        let Some(app_dir) = self.app_dir.clone() else {
            return;
        };
        let Some(snapshot) = self.cache.as_ref() else {
            return;
        };
        for entry in &snapshot.apps {
            if entry.icon_name.is_empty() {
                continue;
            }
            let Some(cache_name) = icon::try_cache_name(
                &entry.app,
                &manifest::canonical_id(&entry.app),
                &entry.latest_version,
                &entry.icon_name,
            ) else {
                continue;
            };
            let expected_valid = entry.icon_ok
                && entry.icon_version == entry.latest_version
                && entry.icon_cache == cache_name
                && device::load_cached_icon(&app_dir, &cache_name).is_some();
            if expected_valid {
                continue;
            }
            let already = self.icon_queue.iter().any(|task| match task {
                IconTask::Raw { cache_name: c, .. } => c == &cache_name,
                _ => false,
            });
            if already {
                continue;
            }
            if self.icon_queue.try_reserve(1).is_err() {
                continue;
            }
            self.icon_queue.push_back(IconTask::Raw {
                app: entry.app.clone(),
                tag: entry.tag.clone(),
                icon_name: entry.icon_name.clone(),
                cache_name,
            });
        }
    }

    fn updates_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.status == RowStatus::Update && r.is_installed())
            .count()
    }

    fn tab_rows(&self, tab: RootTab) -> Vec<usize> {
        tab_row_indices(&self.rows, tab)
    }

    fn focus_order(&self) -> Vec<Focus> {
        let mut stops = Vec::new();
        if stops.try_reserve(8).is_err() {
            return stops;
        }
        if self.check_error.is_some() {
            stops.push(Focus::Retry);
            return stops;
        }
        let rows = self.tab_rows(self.tab);
        if self.tab == RootTab::Updates {
            if rows.is_empty() {
                stops.push(Focus::Refresh);
                return stops;
            }
            stops.push(Focus::UpdateAll);
        }
        for index in rows {
            stops.push(Focus::Row(index));
        }
        stops
    }

    fn initial_focus_for_tab(&self, tab: RootTab) -> Focus {
        if self.check_error.is_some() {
            return Focus::Retry;
        }
        let rows = self.tab_rows(tab);
        if let Some(index) = rows.first() {
            Focus::Row(*index)
        } else if tab == RootTab::Updates {
            Focus::Refresh
        } else {
            Focus::None
        }
    }

    fn initial_focus(&self) -> Focus {
        self.initial_focus_for_tab(self.tab)
    }

    fn choose_initial_focus(&mut self) {
        self.focus = self.initial_focus();
    }

    fn clamp_or_reset_focus(&mut self, reset: bool) {
        if reset {
            self.choose_initial_focus();
            return;
        }
        let stops = self.focus_order();
        if !stops.contains(&self.focus) {
            self.focus = self.initial_focus();
        }
    }

    fn switch_tab(&mut self, tab: RootTab) {
        if self.tab == tab
            || self.phase != Phase::Idle
            || self.detail.is_some()
            || self.job.is_some()
            || self.check_error.is_some()
        {
            return;
        }
        self.tab = tab;
        self.page_start = 0;
        self.focus = self.initial_focus_for_tab(tab);
    }

    fn switch_tab_relative(&mut self, delta: isize) {
        let next = self.tab.step(delta);
        self.switch_tab(next);
    }

    fn move_focus(&mut self, delta: isize) {
        let stops = self.focus_order();
        if stops.is_empty() {
            self.focus = Focus::None;
            return;
        }
        if !stops.contains(&self.focus) {
            self.focus = stops[0];
        } else {
            let pos = stops.iter().position(|f| *f == self.focus).unwrap_or(0);
            let max = stops.len() - 1;
            let next = (pos as isize + delta).clamp(0, max as isize) as usize;
            self.focus = stops[next];
        }
        if let Focus::Row(index) = self.focus {
            self.ensure_row_page(index);
        }
    }

    fn scroll_notice_text(&self) -> &str {
        if !self.notice.is_empty() {
            &self.notice
        } else if !self.banner.is_empty() {
            &self.banner
        } else {
            &self.incomplete_notice
        }
    }

    fn page_geometry(&self) -> RootGeometry {
        let tab_rows = self.tab_rows(self.tab);
        root_page_geometry(
            self.screen_w,
            self.screen_h,
            self.inset_top,
            self.tab,
            tab_rows.len(),
            self.updates_count(),
            self.scroll_notice_text(),
            self.page_start,
        )
    }

    fn page_for_row_start(&self, logical_row: usize) -> usize {
        let tab_rows = self.tab_rows(self.tab);
        root_page_for_row(
            self.screen_w,
            self.screen_h,
            self.inset_top,
            self.tab,
            tab_rows.len(),
            self.updates_count(),
            self.scroll_notice_text(),
            logical_row,
        )
    }

    fn clamp_page_start(&mut self) {
        let tab_rows = self.tab_rows(self.tab);
        if tab_rows.is_empty() {
            self.page_start = 0;
            return;
        }
        let target = self.page_start.min(tab_rows.len() - 1);
        self.page_start = self.page_for_row_start(target);
    }

    fn ensure_row_page(&mut self, index: usize) {
        if self.detail.is_some() {
            return;
        }
        let tab_rows = self.tab_rows(self.tab);
        let Some(target) = tab_rows.iter().position(|&i| i == index) else {
            return;
        };
        let geom = self.page_geometry();
        if geom.rows.iter().any(|(_, logical)| *logical == target) {
            self.page_start = geom.page_start;
            return;
        }
        self.page_start = self.page_for_row_start(target);
    }

    fn page_step(&mut self, forward: bool) {
        if self.detail.is_some() {
            return;
        }
        let tab_rows = self.tab_rows(self.tab);
        if tab_rows.is_empty() {
            return;
        }
        let geom = self.page_geometry();
        self.page_start = geom.page_start;
        let next = if forward {
            let end = geom.page_start + geom.rows.len().max(1);
            if end < tab_rows.len() {
                end
            } else {
                geom.page_start
            }
        } else {
            root_page_prev(
                self.screen_w,
                self.screen_h,
                self.inset_top,
                self.tab,
                tab_rows.len(),
                self.updates_count(),
                self.scroll_notice_text(),
                geom.page_start,
            )
        };
        if next != self.page_start {
            self.page_start = next;
            self.focus = tab_rows
                .get(next)
                .copied()
                .map(Focus::Row)
                .unwrap_or_else(|| self.initial_focus_for_tab(self.tab));
        }
    }

    fn effective_notice(&self) -> &str {
        if !self.notice.is_empty() {
            &self.notice
        } else if self.banner.is_empty() {
            &self.incomplete_notice
        } else {
            ""
        }
    }

    fn summary_text(&self) -> Option<String> {
        let updates = self.updates_count();
        (updates > 0).then(|| model::summary_text(updates))
    }

    fn checked_text(&self) -> String {
        let last = self.cache.as_ref().map(|s| s.last_checked).unwrap_or(0);
        let checking = self.phase == Phase::Checking;
        cache::checked_label(self.now, last, self.just_checked, checking)
    }

    fn begin_check(&mut self) {
        if self.job.is_some() || matches!(self.phase, Phase::Checking | Phase::Updating) {
            return;
        }
        self.notice.clear();
        self.banner.clear();
        self.just_checked = false;
        self.check_error = None;
        if self.cache.is_none() {
            self.rows.clear();
            self.icons.clear();
        }
        self.check_modal = true;
        self.check_stage = if self.wifi_ready {
            CheckStage::CheckingGithub
        } else {
            CheckStage::Connecting
        };
        self.phase = Phase::Checking;
        self.check_pending = true;
    }

    fn rescan_installed(&mut self) -> ScanResult {
        let apps: Vec<String> = self
            .cache
            .as_ref()
            .map(|s| s.apps.iter().map(|a| a.app.clone()).collect())
            .unwrap_or_default();
        if device::no_location() {
            return ScanResult {
                roots_ok: false,
                own_dir: self.app_dir.clone(),
                ..ScanResult::default()
            };
        }
        let scan = discovery::scan(&mut DeviceFs, &apps);
        if let Some(own) = scan.own_dir.as_ref() {
            self.app_dir = Some(own.clone());
        }
        scan
    }

    fn apply_scan_incomplete(&mut self, scan: &ScanResult) {
        let mut scan_notice = String::new();
        for inc in &scan.incomplete {
            if self.suppressed_folders.iter().any(|f| f == &inc.folder) {
                continue;
            }
            let line = model::incomplete_notice(&inc.label);
            if !scan_notice.is_empty() {
                scan_notice.push_str(" \u{00B7} ");
            }
            scan_notice.push_str(&line);
        }
        self.scan_incomplete_notice = scan_notice;
        let mut combined = String::new();
        for line in &self.recovery_notices {
            if !combined.is_empty() {
                combined.push_str(" \u{00B7} ");
            }
            combined.push_str(line);
        }
        if !self.scan_incomplete_notice.is_empty() {
            if !combined.is_empty() {
                combined.push_str(" \u{00B7} ");
            }
            combined.push_str(&self.scan_incomplete_notice);
        }
        self.incomplete_notice = combined;
    }

    fn retry_location(&mut self) {
        let scan = self.rescan_installed();
        self.apply_scan_incomplete(&scan);
        self.installed = scan.installed.clone();
        if !scan.roots_ok {
            self.check_error = Some(ErrorKind::Location);
            self.rows.clear();
            self.icons.clear();
            self.focus = Focus::Retry;
            return;
        }
        self.check_error = None;
        self.rebuild_rows(true);
        if self.cache.is_some() {
            self.phase = Phase::Idle;
            self.check_pending = false;
        } else {
            self.phase = Phase::ColdLoading;
            self.check_pending = true;
        }
    }

    fn retry(&mut self) {
        if self.check_error == Some(ErrorKind::Location) {
            self.retry_location();
        } else {
            self.begin_check();
        }
    }

    fn run_check(&mut self) {
        self.check_pending = false;
        let has_cache = self.cache.is_some();
        let manual = self.check_modal;
        if manual {
            self.check_stage = if self.wifi_ready {
                CheckStage::CheckingGithub
            } else {
                CheckStage::Connecting
            };
            dessen_ui::frame::flush_painted();
            if self.check_stage == CheckStage::Connecting && device::hold_check_connecting() {
                return;
            }
        }
        if !self.wifi_ready {
            let wifi = device::connect_wifi();
            if wifi < 0 {
                let kind = match wifi {
                    -4 => ErrorKind::NoWifi,
                    -6 => ErrorKind::Cancelled,
                    _ => ErrorKind::Connection,
                };
                self.finish_check_error(kind, has_cache);
                return;
            }
            self.wifi_ready = true;
            if manual {
                // Let the next frame paint the new stage before blocking on
                // the GitHub request; flush_painted only flushes what is
                // already painted.
                self.check_stage = CheckStage::CheckingGithub;
                self.check_pending = true;
                return;
            }
        }
        if manual && device::hold_check_github() {
            return;
        }
        let mut buf: Vec<u8> = Vec::new();
        if buf.try_reserve_exact(releases::RELEASES_BUF_CAP).is_err() {
            self.finish_check_error(ErrorKind::Unexpected, has_cache);
            return;
        }
        buf.resize(releases::RELEASES_BUF_CAP, 0);
        let got = device::net_releases(&mut buf);
        if got < 0 {
            let kind = match got {
                -4 => ErrorKind::NoWifi,
                -6 => ErrorKind::Cancelled,
                -2 => ErrorKind::Connection,
                -3 | -1 => ErrorKind::Unexpected,
                _ => ErrorKind::Connection,
            };
            self.finish_check_error(kind, has_cache);
            return;
        }
        let len = got as usize;
        if len > buf.len() || 4usize.checked_add(len).map_or(true, |e| e > buf.len()) {
            self.finish_check_error(ErrorKind::Unexpected, has_cache);
            return;
        }
        let status = u16::from_be_bytes([buf[0], buf[1]]);
        let skip = u16::from_be_bytes([buf[2], buf[3]]) as usize;
        let body_start = 4usize.saturating_add(skip);
        let Some(body_end) = body_start.checked_add(len) else {
            self.finish_check_error(ErrorKind::Unexpected, has_cache);
            return;
        };
        if body_end > buf.len() {
            self.finish_check_error(ErrorKind::Unexpected, has_cache);
            return;
        }
        if status == 403 || status == 429 {
            self.finish_check_error(ErrorKind::RateLimit, has_cache);
            return;
        }
        if status != 200 {
            self.finish_check_error(ErrorKind::Unexpected, has_cache);
            return;
        }
        let parsed = releases::parse_releases(&buf[body_start..body_end]);
        drop(buf);
        let Ok(releases) = parsed else {
            self.finish_check_error(ErrorKind::Unexpected, has_cache);
            return;
        };
        let app_dir = self
            .app_dir
            .clone()
            .unwrap_or_else(|| String::from(device::APP_DIR_FALLBACK));
        let old = self.cache.clone();
        let mut entries: Vec<CachedApp> = Vec::new();
        let mut cancelled = false;
        for release in &releases {
            let old_entry = old
                .as_ref()
                .and_then(|s| s.apps.iter().find(|a| a.app == release.app));
            let need_meta = !old_entry.is_some_and(|a| {
                a.meta_ok
                    && a.meta_version == release.version_text
                    && !a.title.is_empty()
                    && !a.icon_name.is_empty()
            });
            let mut fetched_meta: Option<manifest::Manifest> = None;
            if need_meta {
                let url = releases::metadata_url(release);
                let tmp = device::app_child(&app_dir, device::META_TMP);
                let code = device::fetch_to_sd_url(&url, &tmp);
                if code == -6 {
                    let _ = device::remove_present(&tmp);
                    self.swallow_back_once = true;
                    cancelled = true;
                    break;
                }
                if code > 0 {
                    if let Ok(bytes) = device::read_file_capped(&tmp, MAX_META_BYTES) {
                        fetched_meta = manifest::validate_release_metadata(
                            &release.app,
                            &release.version_text,
                            &bytes,
                        );
                    }
                }
                let _ = device::remove_present(&tmp);
            }
            let old_icon_file_exists = old_entry.is_some_and(|a| {
                !a.icon_cache.is_empty()
                    && device::load_cached_icon(&app_dir, &a.icon_cache).is_some()
            });
            if entries.try_reserve(1).is_err() {
                break;
            }
            entries.push(model::merge_release_entry(
                release,
                old_entry,
                fetched_meta.as_ref(),
                need_meta,
                old_icon_file_exists,
            ));
        }
        if cancelled {
            self.finish_check_error(ErrorKind::Cancelled, has_cache);
            return;
        }
        let snapshot = Snapshot {
            last_checked: self.now,
            apps: entries,
        };
        self.save_snapshot_value(&snapshot);
        self.cache = Some(snapshot);
        self.just_checked = true;
        self.check_error = None;
        self.banner.clear();
        self.check_modal = false;
        self.check_stage = CheckStage::Connecting;
        self.phase = Phase::Idle;
        let scan = self.rescan_installed();
        self.installed = scan.installed.clone();
        self.apply_scan_incomplete(&scan);
        if scan.roots_ok {
            self.rebuild_rows(true);
            self.enqueue_raw_icons();
            #[cfg(feature = "inspect")]
            self.process_all_icons_inspect();
        } else {
            self.check_error = Some(ErrorKind::Location);
            self.detail = None;
            self.rows.clear();
            self.icons.clear();
            self.focus = Focus::Retry;
        }
    }

    fn finish_check_error(&mut self, kind: ErrorKind, has_cache: bool) {
        self.check_pending = false;
        self.just_checked = false;
        self.check_modal = false;
        self.check_stage = CheckStage::Connecting;
        if has_cache && self.cache.is_some() {
            let last = self.cache.as_ref().map(|s| s.last_checked).unwrap_or(0);
            let prefix = match kind {
                ErrorKind::NoWifi | ErrorKind::Connection => model::BANNER_OFFLINE,
                ErrorKind::RateLimit => model::BANNER_RATE,
                ErrorKind::Unexpected => model::BANNER_UNEXPECTED,
                ErrorKind::Cancelled => model::BANNER_CANCELLED,
                ErrorKind::Location => model::BANNER_UNEXPECTED,
            };
            self.banner = model::failure_banner(prefix, self.now, last);
            self.phase = Phase::Idle;
            self.check_error = None;
            self.clamp_or_reset_focus(false);
        } else {
            self.phase = Phase::Idle;
            self.check_error = Some(kind);
            self.detail = None;
            self.rows.clear();
            self.icons.clear();
            self.focus = Focus::Retry;
        }
    }

    fn save_snapshot_value(&mut self, snapshot: &Snapshot) {
        let Some(app_dir) = self.app_dir.clone() else {
            return;
        };
        let next_seq = self.cache_seq.wrapping_add(1).max(1);
        let slot = if self.cache.is_some() {
            1 - self.cache_slot
        } else {
            0
        };
        let Some(bytes) = cache::encode_snapshot(snapshot, next_seq) else {
            return;
        };
        let name = if slot == 0 {
            device::CACHE_A
        } else {
            device::CACHE_B
        };
        let path = device::app_child(&app_dir, name);
        if device::write_file(&path, &bytes) {
            self.cache_slot = slot;
            self.cache_seq = next_seq;
        }
    }

    fn open_row(&mut self, index: usize) {
        let Some(row) = self.rows.get(index).cloned() else {
            return;
        };
        self.notice.clear();
        let description = row.description.clone();
        let lines = detail_lines(&description, self.screen_w);
        self.detail = Some(DetailState {
            app: row.app.clone(),
            description,
            lines,
            focus: detail_initial_focus(&row),
            scroll: 0,
        });
    }

    fn close_detail(&mut self) {
        if let Some(detail) = self.detail.take() {
            if let Some(index) = self.rows.iter().position(|r| r.app == detail.app) {
                self.focus = Focus::Row(index);
                self.ensure_row_page(index);
            } else {
                self.focus = self.initial_focus();
            }
        }
    }

    fn detail_row(&self) -> Option<&Row> {
        let detail = self.detail.as_ref()?;
        self.rows.iter().find(|r| r.app == detail.app)
    }

    fn sync_detail(&mut self) {
        let Some(app) = self.detail.as_ref().map(|d| d.app.clone()) else {
            return;
        };
        let Some(row) = self.rows.iter().find(|r| r.app == app).cloned() else {
            self.detail = None;
            return;
        };
        let description = row.description.clone();
        let lines = detail_lines(&description, self.screen_w);
        let initial = detail_initial_focus(&row);
        let stops = detail_focus_stops(&row);
        if let Some(detail) = self.detail.as_mut() {
            if detail.description != description {
                detail.description = description;
                detail.lines = lines;
                detail.scroll = 0;
            } else if detail.lines.is_empty() && !detail.description.is_empty() {
                detail.lines = lines;
            }
            if !stops.contains(&detail.focus) {
                detail.focus = initial;
            }
        }
    }

    fn open_detail_target(&mut self) {
        let Some(row) = self.detail_row().cloned() else {
            return;
        };
        if !row.detail_can_open() {
            return;
        }
        let Some(target) = row.target.as_ref() else {
            return;
        };
        self.notice.clear();
        let result = device::open_app_dir(&target.dir);
        if result != 0 {
            self.banner.clear();
            self.notice = model::open_failure_notice(&row.title);
        }
    }

    fn start_update_all(&mut self) {
        if self.phase != Phase::Idle || self.job.is_some() {
            return;
        }
        let queue = model::update_queue(&self.rows);
        let app_dir = self
            .app_dir
            .clone()
            .unwrap_or_else(|| String::from(device::APP_DIR_FALLBACK));
        if let Some(job) = UpdateJob::update_all(queue, self.wifi_ready, app_dir) {
            self.notice.clear();
            self.banner.clear();
            self.detail = None;
            self.job = Some(job);
            self.phase = Phase::Updating;
        }
    }

    fn start_detail_update(&mut self) {
        if self.phase != Phase::Idle || self.job.is_some() {
            return;
        }
        let Some(row) = self.detail_row().cloned() else {
            return;
        };
        if row.status != RowStatus::Update || row.target.is_none() {
            return;
        }
        let app_dir = self
            .app_dir
            .clone()
            .unwrap_or_else(|| String::from(device::APP_DIR_FALLBACK));
        let job = UpdateJob::update_one(row, self.wifi_ready, app_dir);
        self.notice.clear();
        self.banner.clear();
        self.job = Some(job);
        self.phase = Phase::Updating;
    }

    fn finish_job(&mut self) {
        let Some(job) = self.job.take() else {
            return;
        };
        self.wifi_ready = job.wifi_ready();
        if job.swallow_back() {
            self.swallow_back_once = true;
        }
        self.notice = String::from(job.notice());
        self.detail = None;
        self.phase = Phase::Idle;
        let scan = self.rescan_installed();
        self.installed = scan.installed.clone();
        self.apply_scan_incomplete(&scan);
        self.rebuild_rows(true);
        self.page_start = 0;
        #[cfg(feature = "inspect")]
        self.process_all_icons_inspect();
    }

    fn activate_detail(&mut self) {
        let Some(focus) = self.detail.as_ref().map(|d| d.focus) else {
            return;
        };
        match focus {
            DetailFocus::None => {}
            DetailFocus::Open => self.open_detail_target(),
            DetailFocus::Update => self.start_detail_update(),
        }
    }

    fn move_detail_focus(&mut self, delta: isize) {
        let Some(row) = self.detail_row().cloned() else {
            return;
        };
        let stops = detail_focus_stops(&row);
        if stops.is_empty() {
            return;
        }
        let pos = self
            .detail
            .as_ref()
            .and_then(|d| stops.iter().position(|f| *f == d.focus))
            .unwrap_or(0);
        let max = stops.len() - 1;
        let next = (pos as isize + delta).clamp(0, max as isize) as usize;
        if let Some(detail) = self.detail.as_mut() {
            detail.focus = stops[next];
        }
    }

    fn handle_detail_key(&mut self, key: Key) {
        match key {
            Key::Back => self.close_detail(),
            Key::Up | Key::Left => self.move_detail_focus(-1),
            Key::Down | Key::Right => self.move_detail_focus(1),
            Key::Confirm => self.activate_detail(),
            Key::PageBack => self.scroll_detail(-4),
            Key::PageForward => self.scroll_detail(4),
            _ => {}
        }
    }

    fn scroll_detail(&mut self, delta: i32) {
        let Some(detail) = self.detail.as_mut() else {
            return;
        };
        let max = detail.lines.len().saturating_sub(1);
        let next = detail.scroll as i32 + delta;
        detail.scroll = next.clamp(0, max as i32) as usize;
    }

    fn activate_focus(&mut self) {
        match self.focus {
            Focus::None => {}
            Focus::UpdateAll => self.start_update_all(),
            Focus::Refresh => self.refresh_action(),
            Focus::Row(index) => self.open_row(index),
            Focus::Retry => self.retry(),
        }
    }

    fn refresh_action(&mut self) {
        if self.phase == Phase::Updating || self.phase == Phase::Checking || self.job.is_some() {
            return;
        }
        if self.check_error.is_some() {
            self.retry();
        } else if self.phase == Phase::Idle {
            self.begin_check();
        }
    }

    fn handle_root_key(&mut self, key: Key) {
        match key {
            Key::Back => dismiss(),
            Key::Left => self.switch_tab_relative(-1),
            Key::Right => self.switch_tab_relative(1),
            Key::Up => self.move_focus(-1),
            Key::Down => self.move_focus(1),
            Key::Confirm => self.activate_focus(),
            Key::PageBack => self.page_step(false),
            Key::PageForward => self.page_step(true),
            _ => {}
        }
    }

    fn process_one_icon_task(&mut self, task: IconTask) -> bool {
        let Some(app_dir) = self.app_dir.clone() else {
            return false;
        };
        match task {
            IconTask::Local {
                app,
                src,
                cache_name,
            } => {
                if device::prepare_icon(&src, &app_dir, &cache_name).is_some() {
                    for row in self.rows.iter_mut() {
                        if row.local_icon_cache == cache_name {
                            row.icon_cache = cache_name.clone();
                        }
                    }
                    self.reload_icons();
                }
                let _ = app;
                true
            }
            IconTask::Raw {
                app,
                tag,
                icon_name,
                cache_name,
            } => {
                let Some(raw_name) = icon::raw_icon_name(&icon_name) else {
                    return true;
                };
                let raw_path = device::app_child(&app_dir, &raw_name);
                let _ = device::remove_present(&raw_path);
                let url = {
                    let mut s = String::from(releases::REPO_RAW_BASE);
                    s.push('/');
                    s.push_str(&tag);
                    s.push_str("/plugins/");
                    s.push_str(&app);
                    s.push('/');
                    s.push_str(&icon_name);
                    s
                };
                let code = device::fetch_to_sd_url(&url, &raw_path);
                if code == -6 {
                    let _ = device::remove_present(&raw_path);
                    self.swallow_back_once = true;
                    if self.cache.is_some() {
                        let last = self.cache.as_ref().map(|s| s.last_checked).unwrap_or(0);
                        self.banner =
                            model::failure_banner(model::BANNER_CANCELLED, self.now, last);
                        self.just_checked = false;
                    }
                    return false;
                }
                if code <= 0 || code as usize > icon::MAX_ICON_RAW_BYTES {
                    let _ = device::remove_present(&raw_path);
                    return true;
                }
                let converted = device::prepare_icon(&raw_path, &app_dir, &cache_name);
                let _ = device::remove_present(&raw_path);
                if converted.is_some() {
                    if let Some(snapshot) = self.cache.as_mut() {
                        if let Some(entry) = snapshot.apps.iter_mut().find(|a| a.app == app) {
                            entry.icon_ok = true;
                            entry.icon_version = entry.latest_version.clone();
                            entry.icon_cache = cache_name;
                        }
                    }
                    if let Some(snapshot) = self.cache.clone() {
                        self.save_snapshot_value(&snapshot);
                    }
                    self.rebuild_rows(false);
                }
                true
            }
        }
    }

    fn process_icon_queue(&mut self) {
        if self.job.is_some() || self.phase == Phase::Checking {
            return;
        }
        for _ in 0..2 {
            let Some(task) = self.icon_queue.pop_front() else {
                break;
            };
            if !self.process_one_icon_task(task) {
                self.icon_queue.clear();
                break;
            }
        }
    }

    #[cfg(feature = "inspect")]
    fn process_all_icons_inspect(&mut self) {
        while let Some(task) = self.icon_queue.pop_front() {
            if !self.process_one_icon_task(task) {
                self.icon_queue.clear();
                break;
            }
        }
    }
}

fn detail_lines(description: &str, screen_w: i32) -> Vec<LineSpan> {
    let width = (screen_w - 40).max(0);
    let font = Font::ui();
    wrapped_line_spans(description, width, |line| font.text_width(line))
}

fn detail_focus_stops(row: &Row) -> Vec<DetailFocus> {
    let mut stops = Vec::new();
    if stops.try_reserve(2).is_ok() {
        if row.detail_can_open() {
            stops.push(DetailFocus::Open);
        }
        if row.detail_can_update() {
            stops.push(DetailFocus::Update);
        }
    }
    stops
}

fn detail_initial_focus(row: &Row) -> DetailFocus {
    if row.detail_can_update() {
        DetailFocus::Update
    } else if row.detail_can_open() {
        DetailFocus::Open
    } else {
        DetailFocus::None
    }
}

fn push_unique(list: &mut Vec<String>, value: String) {
    if !list.iter().any(|v| v == &value) && list.try_reserve(1).is_ok() {
        list.push(value);
    }
}

fn recovery_issue_notice(issue: &backup::RecoveryIssue) -> String {
    match issue.kind {
        backup::RecoveryIssueKind::Quarantined => model::incomplete_notice(&issue.label),
        backup::RecoveryIssueKind::CleanupPending => {
            model::recovery_cleanup_notice(&issue.label, issue.label == "Bento Apps")
        }
        backup::RecoveryIssueKind::MarkerRetry => model::recovery_marker_notice(&issue.label),
        backup::RecoveryIssueKind::CorruptRecord => model::corrupt_record_notice(&issue.label),
        backup::RecoveryIssueKind::UncertainCommit => model::uncertain_commit_notice(&issue.label),
    }
}

impl Screen for AppsScreen {
    type Message = Msg;

    fn title(&self) -> Option<&'static str> {
        Some("Bento Apps")
    }

    fn body(&self) -> impl View<Msg> {
        if let Some(job) = &self.job {
            return Either::First(ProgressModal {
                data: ProgressModalData {
                    operation: "Updating",
                    step: (job.total() > 1).then_some(ProgressStep {
                        label: "Plugin",
                        index: job.index(),
                        total: job.total(),
                    }),
                    title: job.title(),
                    stage: job.stage_label(),
                    percent: job.percent(),
                },
                measured: Size::ZERO,
            });
        }
        if self.check_modal && self.phase == Phase::Checking {
            return Either::First(ProgressModal {
                data: ProgressModalData {
                    operation: "Checking",
                    step: None,
                    title: "Bento Apps",
                    stage: match self.check_stage {
                        CheckStage::Connecting => "Connecting to Wi-Fi",
                        CheckStage::CheckingGithub => "Checking GitHub",
                    },
                    percent: None,
                },
                measured: Size::ZERO,
            });
        }
        if matches!(self.phase, Phase::Boot | Phase::ColdLoading)
            || (self.loading_hold && self.rows.is_empty())
        {
            return Either::Second(Either::First(SkeletonView {
                status: &self.status,
                inset_top: self.inset_top,
                screen_w: self.screen_w,
                screen_h: self.screen_h,
                back_enabled: self.phase != Phase::Boot,
                measured: Size::ZERO,
            }));
        }
        let updates = self.updates_count();
        let installed = self.rows.iter().filter(|r| r.is_installed()).count();
        let summary = self.summary_text();
        let checked = self.checked_text();
        let notice = self.effective_notice();
        let detail = self.detail.as_ref().and_then(|d| {
            let index = self.rows.iter().position(|r| r.app == d.app)?;
            let row = self.rows.get(index)?;
            let icon = self.icons.get(index).and_then(|i| i.as_ref());
            Some(DetailView {
                row,
                icon,
                description: &d.description,
                lines: &d.lines,
                focus: d.focus,
                scroll: d.scroll,
            })
        });
        Either::Second(Either::Second(AppsView {
            status: &self.status,
            inset_top: self.inset_top,
            screen_w: self.screen_w,
            screen_h: self.screen_h,
            rows: &self.rows,
            icons: &self.icons,
            tab: self.tab,
            focus: self.focus,
            page_start: self.page_start,
            notice,
            banner: &self.banner,
            summary,
            checked,
            updates,
            installed,
            error: self.check_error,
            detail,
            measured: Size::ZERO,
        }))
    }

    fn tick(&self) -> Option<Msg> {
        if self.phase == Phase::Boot {
            if device::hold_boot() {
                return None;
            }
            return Some(Msg::Boot);
        }
        if let Some(job) = &self.job {
            if job.is_done() || job.is_parked() {
                return None;
            }
            if job.is_write_stage() && device::hold_write() {
                return None;
            }
            return Some(Msg::JobStep);
        }
        if self.check_pending && matches!(self.phase, Phase::ColdLoading | Phase::Checking) {
            return Some(Msg::RunCheck);
        }
        if !self.icon_queue.is_empty() && self.phase == Phase::Idle && self.detail.is_none() {
            return Some(Msg::IconStep);
        }
        None
    }

    fn update(&mut self, message: Msg) {
        if self.phase == Phase::Boot {
            if matches!(message, Msg::Boot) {
                self.boot();
            }
            return;
        }
        if matches!(message, Msg::SwallowBack) {
            self.swallow_back_once = false;
            return;
        }
        if self.job.is_some() {
            if matches!(message, Msg::JobStep) {
                if let Some(job) = self.job.as_mut() {
                    job.step();
                    if job.is_done() {
                        self.finish_job();
                    }
                }
            }
            return;
        }
        match message {
            Msg::Boot => {}
            Msg::RunCheck => {
                if self.check_pending && matches!(self.phase, Phase::ColdLoading | Phase::Checking)
                {
                    self.run_check();
                }
            }
            Msg::Refresh => self.refresh_action(),
            Msg::Retry => self.retry(),
            Msg::UpdateAll => self.start_update_all(),
            Msg::DetailUpdate => {
                if self.detail.is_some() {
                    self.start_detail_update();
                }
            }
            Msg::DetailOpen => {
                if self.detail.is_some() {
                    self.open_detail_target();
                }
            }
            Msg::OpenRow(index) => {
                if self.phase == Phase::Idle && self.detail.is_none() && self.job.is_none() {
                    self.open_row(index);
                }
            }
            Msg::TabTap(index) => {
                if self.phase == Phase::Idle && self.detail.is_none() && self.job.is_none() {
                    if let Some(tab) = RootTab::from_index(index) {
                        self.switch_tab(tab);
                    }
                }
            }
            Msg::Key(key) => {
                if self.detail.is_some() {
                    self.handle_detail_key(key);
                } else if self.phase == Phase::ColdLoading && self.check_pending {
                    // loading/checking keys are ignored
                } else if self.phase == Phase::Checking {
                    // check request in flight: ignore
                } else {
                    self.handle_root_key(key);
                }
            }
            Msg::Swipe(dir) => {
                if self.detail.is_some() {
                    match dir {
                        SwipeDir::Up => self.scroll_detail(4),
                        SwipeDir::Down => self.scroll_detail(-4),
                        _ => {}
                    }
                } else if self.phase == Phase::Idle {
                    match dir {
                        SwipeDir::Left => self.switch_tab_relative(1),
                        SwipeDir::Right => self.switch_tab_relative(-1),
                        SwipeDir::Up => self.page_step(true),
                        SwipeDir::Down => self.page_step(false),
                        _ => {}
                    }
                }
            }
            Msg::IconStep => self.process_icon_queue(),
            Msg::SwallowBack | Msg::Ignore | Msg::JobStep => {}
        }
    }

    fn on_key(&self, key: Key) -> Option<Msg> {
        if self.phase == Phase::Boot {
            return Some(Msg::Ignore);
        }
        if self.swallow_back_once && key == Key::Back {
            return Some(Msg::SwallowBack);
        }
        if self.job.is_some() || self.phase == Phase::Checking {
            return Some(Msg::Ignore);
        }
        if self.phase == Phase::ColdLoading && self.check_pending {
            return Some(Msg::Ignore);
        }
        Some(Msg::Key(key))
    }

    fn on_swipe(&self, direction: SwipeDir) -> Option<Msg> {
        if self.phase == Phase::Boot {
            return Some(Msg::Ignore);
        }
        if self.job.is_some() || self.phase == Phase::Checking {
            return Some(Msg::Ignore);
        }
        if self.phase == Phase::ColdLoading && self.check_pending {
            return Some(Msg::Ignore);
        }
        Some(Msg::Swipe(direction))
    }
}
