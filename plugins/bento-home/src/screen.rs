//! Bento Home's screen state machine: startup stages (LoadCore, LoadStats,
//! LoadCover, PrepareIcons), Home focus/keys/touch, Customize sheet, immediate
//! A/B persistence and launch probes/notices. Reading Stats is a standalone
//! plugin launched from its shortcut or the Reading pulse strip.

use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;
use xpui::{Font, Key, Renderer, Screen, Size, SwipeDir, View};

use crate::adapter::{CurrentBook, HomeData, ShelfRow, Shelves};
use crate::device::{self, Cover};
use crate::discovery::Discovery;
use crate::entries::{self, Entry, Target};
use crate::layout::{
    self, HomeSpec, MODULE_LIBRARY, MODULE_ORDER_DEFAULT, MODULE_STATS, MODULES_ALL, Metrics,
    ORDER_LIBRARY, ORDER_READING_PULSE, ORDER_SHORTCUTS,
};
use crate::settings::{self, EntryFlag, HeroSettings, LabelRecord, Record, Slot};
use crate::snapshot::{self, CachedStats};
use crate::text;
#[cfg(feature = "inspect")]
use crate::views::BlankView;
use crate::views::{
    CustomizeView, Focus, HeroSettingsView, HomeRoot, HomeView, Msg, PreviewView,
    ShortcutsSettingsView, SkeletonView, StatsState, hero_layout_spec,
};
use dessen_data::reading::{BooksMetric, LogLoad, ReadingDays, ReadingSummary};

const MAX_ICON_CONVERSIONS_PER_STAGE: usize = 8;

/// Freshly loaded core state handed from the post-frame tick check to
/// `update`; only built when it differs from the painted cached snapshot.
#[derive(Clone, Debug)]
pub(crate) struct FreshCore {
    pub(crate) discovery: Discovery,
    pub(crate) data: HomeData,
    pub(crate) stats: StatsState,
    pub(crate) stats_loaded: bool,
    pub(crate) snapshot: Option<Vec<u8>>,
}

fn stats_state_to_cached(state: &StatsState) -> CachedStats {
    match state {
        StatsState::Loading => CachedStats::Loading,
        StatsState::Empty => CachedStats::Empty,
        StatsState::Unavailable => CachedStats::Unavailable,
        StatsState::Ready(summary) => CachedStats::Ready {
            streak: summary.streak,
            minutes_today: summary.minutes_today,
            week_minutes: summary.week_minutes,
        },
    }
}

fn cached_stats_to_state(stats: CachedStats) -> StatsState {
    match stats {
        CachedStats::Loading => StatsState::Loading,
        CachedStats::Empty => StatsState::Empty,
        CachedStats::Unavailable => StatsState::Unavailable,
        CachedStats::Ready {
            streak,
            minutes_today,
            week_minutes,
        } => StatsState::Ready(ReadingSummary {
            clock_valid: false,
            today: 0,
            streak,
            best_streak: 0,
            minutes_today,
            week_minutes,
            daily_avg: 0,
            week_days: [0; 7],
            books: BooksMetric::WorthTenths(0),
            valid_sessions: 0,
            total_seconds: 0,
            read_days: ReadingDays::empty(),
        }),
    }
}

pub struct Home {
    metrics: Metrics,
    modules: u8,
    module_order: [u8; 3],
    hero: HeroSettings,
    shortcuts_boxed: bool,
    entries: Vec<Entry>,
    visible: Vec<usize>,
    omitted: bool,
    shelves: Shelves,
    current: Option<CurrentBook>,
    cover_home: Option<Cover>,
    cover_home_tried: bool,
    stats: StatsState,
    stats_loaded: bool,
    reading_stats_dir: Option<String>,
    reading_stats_id: Option<String>,
    reading_stats_label: Option<String>,
    library_available: bool,
    clock: Option<text::Clock>,
    greeting: String,
    date: String,
    status: text::Status,
    shelf_tab: u8,
    focus: Option<Focus>,
    customize_open: bool,
    hero_settings_open: bool,
    shortcuts_settings_open: bool,
    shortcuts_tab: u8,
    preview_open: bool,
    entries_scroll: i32,
    save_notice: bool,
    launch_notice: Option<String>,
    settings_seq: u32,
    settings_slot: Option<Slot>,
    labels_seq: u32,
    labels_slot: Option<Slot>,
    pending_stored: Option<Vec<EntryFlag>>,
    core_loaded: bool,
    icons_prepared: bool,
    /// Fingerprint of the valid cache painted as the first frame; the fresh
    /// tick check compares its encoded state against this before asking for a
    /// repaint.
    snapshot_hash: Option<u64>,
    /// One-shot post-frame fresh check latch. XPUI dispatches any message from
    /// `tick` as a repaint, so the equal case must return None without a
    /// message; this Cell is only touched in tick/update and never read by
    /// `body`.
    fresh_pending: Cell<bool>,
    #[cfg(feature = "inspect")]
    startup_complete: bool,
    #[cfg(feature = "inspect")]
    loading_hold: bool,
    #[cfg(feature = "inspect")]
    boot_hold: bool,
    #[cfg(feature = "inspect")]
    snapshot_hold: bool,
    #[cfg(feature = "inspect")]
    snapshot_probe: bool,
    #[cfg(feature = "inspect")]
    fresh_probe: Cell<&'static str>,
    stops: Vec<Focus>,
}

impl Default for Home {
    fn default() -> Self {
        Home::new()
    }
}

impl Home {
    pub fn new() -> Home {
        let size = Renderer::screen_size();
        let body = Font::ui().line_height().max(1);
        let small = Font::ui_small().line_height().max(1);
        let metrics =
            Metrics::new(size.width, size.height, body, small).with_inset_top(device::inset_top());
        let (record, slot) = device::load_settings();
        let (
            modules,
            module_order,
            hero,
            shortcuts_boxed,
            shelf_tab,
            seq,
            settings_slot,
            pending_stored,
        ) = match record {
            Some(record) => (
                settings::sanitize_modules(record.modules),
                settings::decode_module_order(record.module_order),
                record.hero,
                record.shortcuts_boxed,
                settings::sanitize_shelf_tab(record.shelf_tab),
                record.seq,
                slot,
                Some(record.entries),
            ),
            None => (
                MODULES_ALL,
                MODULE_ORDER_DEFAULT,
                HeroSettings::default(),
                false,
                0,
                0,
                None,
                None,
            ),
        };
        let clock = device::load_clock();
        let greeting = text::copy_string(match clock {
            Some(clock) => clock.greeting(),
            None => "Hello",
        })
        .unwrap_or_default();
        let date = clock.map(|clock| clock.date_label()).unwrap_or_default();
        let status = device::load_status(clock);
        let mut stops: Vec<Focus> = Vec::new();
        let _ = stops.try_reserve_exact(160);
        #[cfg(feature = "inspect")]
        let loading_hold = device::stage_hold_requested();
        #[cfg(feature = "inspect")]
        let boot_hold = device::boot_hold_requested();
        #[cfg(feature = "inspect")]
        let snapshot_hold = device::snapshot_hold_requested();
        #[cfg(feature = "inspect")]
        let snapshot_probe = device::snapshot_probe_requested();
        let mut home = Home {
            metrics,
            modules,
            module_order,
            hero,
            shortcuts_boxed,
            entries: Vec::new(),
            visible: Vec::new(),
            omitted: false,
            shelves: Shelves {
                library_ready: true,
                ..Shelves::default()
            },
            current: None,
            cover_home: None,
            cover_home_tried: false,
            stats: StatsState::Loading,
            stats_loaded: false,
            reading_stats_dir: None,
            reading_stats_id: None,
            reading_stats_label: None,
            library_available: false,
            clock,
            greeting,
            date,
            status,
            shelf_tab,
            focus: None,
            customize_open: false,
            hero_settings_open: false,
            shortcuts_settings_open: false,
            shortcuts_tab: 0,
            preview_open: false,
            entries_scroll: 0,
            save_notice: false,
            launch_notice: None,
            settings_seq: seq,
            settings_slot,
            labels_seq: 0,
            labels_slot: None,
            pending_stored,
            core_loaded: false,
            icons_prepared: false,
            snapshot_hash: None,
            fresh_pending: Cell::new(false),
            #[cfg(feature = "inspect")]
            startup_complete: false,
            #[cfg(feature = "inspect")]
            loading_hold,
            #[cfg(feature = "inspect")]
            boot_hold,
            #[cfg(feature = "inspect")]
            snapshot_hold,
            #[cfg(feature = "inspect")]
            snapshot_probe,
            #[cfg(feature = "inspect")]
            fresh_probe: Cell::new("miss"),
            stops,
        };
        home.load_startup();
        home
    }

    /// Paints the cached core first when a valid snapshot exists, then checks
    /// fresh sources after that frame (in `tick`). Without a valid snapshot
    /// this keeps the synchronous full load before first paint and writes a
    /// new snapshot. Inspect builds can hold the neutral skeleton
    /// (`.boot-hold`), stop after core (`.stage-hold`), or hold the cached
    /// first frame without the fresh check (`.snapshot-hold`).
    fn load_startup(&mut self) {
        #[cfg(feature = "inspect")]
        if self.boot_hold {
            return;
        }
        if self.try_load_snapshot() {
            return;
        }
        self.load_full_startup();
    }

    /// Missing/invalid snapshot path: the complete synchronous load before
    /// first paint, plus a fresh snapshot write.
    fn load_full_startup(&mut self) {
        let discovery = device::discover_plugins();
        let mut builder = snapshot::begin(&discovery);
        let library_dir = discovery
            .library
            .as_ref()
            .map(|library| library.dir.as_str());
        let data = device::load_dashboard(library_dir);
        snapshot::append_data(&mut builder, &data);
        let stored = self.pending_stored.take();
        self.apply_core(&discovery, data, stored.as_deref(), true);
        #[cfg(feature = "inspect")]
        if self.loading_hold {
            return;
        }
        if self.modules & MODULE_STATS != 0 {
            self.run_load_stats();
        }
        if self.current.is_some() {
            self.load_home_cover();
        }
        self.prepare_icons();
        let stats = stats_state_to_cached(&self.stats);
        if let Some(bytes) = snapshot::finish(builder, stats, self.stats_loaded) {
            let _ = device::save_core_snapshot(&bytes);
            #[cfg(feature = "inspect")]
            if self.snapshot_probe {
                let ok = device::load_core_snapshot()
                    .and_then(|saved| snapshot::decode(&saved))
                    .is_some();
                self.fresh_probe.set(if ok { "recovered" } else { "miss" });
            }
        }
    }

    /// Cached first frame: decode/apply the snapshot, keep the hero cover and
    /// icon loads synchronous, and arm the post-frame fresh check unless an
    /// inspect hold suppresses it. Bad magic/version/checksum/format returns
    /// false so the caller takes the full synchronous path.
    fn try_load_snapshot(&mut self) -> bool {
        let Some(bytes) = device::load_core_snapshot() else {
            return false;
        };
        let Some(decoded) = snapshot::decode(&bytes) else {
            return false;
        };
        let hash = snapshot::fingerprint(&bytes);
        let stored = self.pending_stored.clone();
        // Cached entries are derived with today's settings/labels; cleanup
        // saves are deferred until the fresh check confirms the discovery is
        // current so a stale snapshot cannot rewrite layout records.
        self.apply_core(&decoded.discovery, decoded.data, stored.as_deref(), false);
        #[cfg(feature = "inspect")]
        if self.loading_hold {
            return true;
        }
        if self.modules & MODULE_STATS != 0 {
            self.stats = cached_stats_to_state(decoded.stats);
            self.stats_loaded = decoded.stats_loaded;
        } else {
            self.stats = StatsState::Loading;
            self.stats_loaded = false;
        }
        if self.current.is_some() {
            self.load_home_cover();
        }
        self.prepare_icons();
        self.snapshot_hash = Some(hash);
        let hold = {
            #[cfg(feature = "inspect")]
            {
                self.snapshot_hold
            }
            #[cfg(not(feature = "inspect"))]
            {
                false
            }
        };
        if !hold {
            self.fresh_pending.set(true);
            #[cfg(feature = "inspect")]
            self.fresh_probe.set("pending");
        } else {
            #[cfg(feature = "inspect")]
            self.fresh_probe.set("hold");
        }
        true
    }

    fn refresh_visible(&mut self) {
        self.visible = entries::visible_indices(&self.entries);
    }

    fn clamp_focus(&mut self) {
        self.rebuild_stops();
        if let Some(focus) = self.focus
            && !self.stops.contains(&focus)
        {
            self.focus = None;
        }
        self.clamp_entries_scroll();
        self.ensure_focus_visible();
    }

    fn active_rows(&self) -> &[ShelfRow] {
        match self.shelf_tab {
            0 => &self.shelves.added,
            1 => &self.shelves.recent,
            _ => &self.shelves.pinned,
        }
    }

    fn home_spec(&self) -> HomeSpec {
        let corner = !entries::customize_shortcut_visible(&self.entries);
        let hero = hero_layout_spec(
            self.metrics,
            self.current.as_ref(),
            self.hero,
            self.greeting.as_str(),
            self.date.as_str(),
            corner,
        );
        HomeSpec {
            metrics: self.metrics,
            modules: entries::effective_modules(self.modules, self.library_available),
            module_order: self.module_order,
            hero,
            shortcuts_boxed: self.shortcuts_boxed,
            degraded: !self.shelves.library_ready,
            shelf_rows: layout::shelf_reserved_rows(
                self.shelves.added.len(),
                self.shelves.recent.len(),
                self.shelves.pinned.len(),
            ),
            entry_rows: layout::shortcut_row_count(self.visible.len()) as u8,
        }
    }

    fn shelf_rows_limit(&self) -> usize {
        let spec = self.home_spec();
        layout::layout_home(&spec).shelf_rows as usize
    }

    fn rebuild_stops(&mut self) {
        let mut out = core::mem::take(&mut self.stops);
        out.clear();
        let mut push = |focus: Focus| {
            if out.len() == out.capacity() && out.try_reserve(1).is_err() {
                return;
            }
            out.push(focus);
        };
        if self.preview_open {
            self.stops = out;
            return;
        }
        if self.hero_settings_open {
            for i in 0..6 {
                push(Focus::HeroSetting(i));
            }
            push(Focus::HeroSettingsDone);
            self.stops = out;
            return;
        }
        if self.shortcuts_settings_open {
            push(Focus::ShortcutsTab(0));
            push(Focus::ShortcutsTab(1));
            if self.shortcuts_tab == 0 {
                let full = entries::visible_count(&self.entries) >= entries::MAX_SHORTCUTS;
                for (index, entry) in self.entries.iter().enumerate() {
                    if !entry.fixed && (entry.visible || !full) {
                        push(Focus::EntryToggle(index));
                    }
                    push(Focus::EntryRename(index));
                    if index > 0 {
                        push(Focus::EntryUp(index));
                    }
                    if index + 1 < self.entries.len() {
                        push(Focus::EntryDown(index));
                    }
                }
            } else {
                push(Focus::ShortcutsSetting(0));
            }
            push(Focus::ShortcutsSettingsDone);
            self.stops = out;
            return;
        }
        if self.customize_open {
            push(Focus::HeroSettings);
            let order = self.module_order;
            for (pos, &id) in order.iter().enumerate() {
                if id == ORDER_READING_PULSE || (id == ORDER_LIBRARY && self.library_available) {
                    push(Focus::ModuleToggle(id));
                }
                if id == ORDER_SHORTCUTS {
                    push(Focus::ShortcutsSettings);
                }
                if pos > 0 {
                    push(Focus::ModuleUp(id));
                }
                if pos + 1 < 3 {
                    push(Focus::ModuleDown(id));
                }
            }
            push(Focus::Preview);
            push(Focus::Done);
            self.stops = out;
            return;
        }
        if !entries::customize_shortcut_visible(&self.entries) {
            push(Focus::Customize);
        }
        if self.current.is_some() {
            push(Focus::Hero);
        }
        for module in self.module_order {
            match module {
                ORDER_READING_PULSE
                    if self.modules & MODULE_STATS != 0 && self.reading_stats_dir.is_some() =>
                {
                    push(Focus::StatsStrip);
                }
                ORDER_LIBRARY if self.library_available && self.modules & MODULE_LIBRARY != 0 => {
                    for i in 0..3u8 {
                        push(Focus::ShelfTab(i));
                    }
                    let rows = self.active_rows().len().min(self.shelf_rows_limit());
                    for i in 0..rows {
                        push(Focus::ShelfRow(i));
                    }
                }
                ORDER_SHORTCUTS => {
                    for vis in 0..self.visible.len().min(entries::MAX_SHORTCUTS) {
                        push(Focus::DeckEntry(vis));
                    }
                }
                _ => {}
            }
        }
        self.stops = out;
    }

    fn move_focus(&mut self, delta: isize) {
        self.rebuild_stops();
        if self.stops.is_empty() {
            self.focus = None;
            return;
        }
        let current = self
            .focus
            .and_then(|focus| self.stops.iter().position(|stop| *stop == focus));
        let next = match current {
            Some(index) => (index as isize + delta).rem_euclid(self.stops.len() as isize) as usize,
            None => {
                if delta < 0 {
                    self.stops.len() - 1
                } else {
                    0
                }
            }
        };
        self.focus = Some(self.stops[next]);
        self.ensure_focus_visible();
    }

    fn shortcuts_geometry(&self) -> (i32, i32, i32, i32) {
        let size = Renderer::screen_size();
        let body = Font::ui().line_height().max(1);
        let small = Font::ui_small().line_height().max(1);
        let m = Metrics::new(size.width, size.height, body, small)
            .with_inset_top(self.metrics.inset_top);
        let title_w = Font::ui().bold().text_width("Shortcuts");
        let header = dessen_ui::header::header_layout_with_trailing(
            m.screen_w,
            m.inset_top,
            title_w,
            body,
            96,
        );
        let subline_bottom = header.content_top + small;
        let tabs_y = subline_bottom + layout::SECOND_LEVEL_SUBLINE_GAP;
        let head_y = tabs_y + layout::SHELF_TABS_H + layout::SECOND_LEVEL_SUBLINE_GAP;
        let list_y = head_y + small + layout::ROW_GAP;
        let list_h = (m.screen_h - 12 - list_y).max(0);
        let row_h = layout::entry_row_h(body, small);
        (list_y, list_h, row_h, layout::ROW_GAP)
    }

    fn clamp_entries_scroll(&mut self) {
        let (_, list_h, row_h, gap) = self.shortcuts_geometry();
        let total = layout::entries_content_height(self.entries.len(), row_h, gap);
        self.entries_scroll = layout::clamp_scroll(self.entries_scroll, total, list_h);
    }

    fn ensure_focus_visible(&mut self) {
        if !self.customize_open || !self.shortcuts_settings_open {
            return;
        }
        let row_index = match self.focus {
            Some(
                Focus::EntryToggle(i)
                | Focus::EntryRename(i)
                | Focus::EntryUp(i)
                | Focus::EntryDown(i),
            ) => Some(i),
            _ => None,
        };
        let Some(index) = row_index else {
            return;
        };
        let (_, list_h, row_h, gap) = self.shortcuts_geometry();
        let row_top = index as i32 * (row_h + gap);
        let row_bottom = row_top + row_h;
        let desired = layout::scroll_to_show(row_top, row_bottom, list_h, self.entries_scroll);
        let total = layout::entries_content_height(self.entries.len(), row_h, gap);
        self.entries_scroll = layout::clamp_scroll(desired, total, list_h);
    }

    fn save_layout(&mut self) {
        let record = Record {
            seq: settings::next_seq(self.settings_seq),
            modules: settings::sanitize_modules(self.modules),
            shelf_tab: settings::sanitize_shelf_tab(self.shelf_tab),
            module_order: settings::encode_module_order(self.module_order),
            hero: self.hero,
            shortcuts_boxed: self.shortcuts_boxed,
            entries: entries::flags_from_entries(&self.entries),
        };
        let bytes = settings::encode(&record);
        let target = self.settings_slot.map(Slot::other).unwrap_or(Slot::A);
        let settings_ok = !bytes.is_empty() && device::save_settings_slot(target, &bytes);
        if settings_ok {
            self.settings_seq = record.seq;
            self.settings_slot = Some(target);
        }
        let labels_record = LabelRecord {
            seq: settings::next_seq(self.labels_seq),
            labels: entries::labels_from_entries(&self.entries),
        };
        let label_bytes = settings::encode_labels(&labels_record);
        let labels_target = self.labels_slot.map(Slot::other).unwrap_or(Slot::A);
        let labels_ok =
            !label_bytes.is_empty() && device::save_labels_slot(labels_target, &label_bytes);
        if labels_ok {
            self.labels_seq = labels_record.seq;
            self.labels_slot = Some(labels_target);
        }
        self.save_notice = !(settings_ok && labels_ok);
    }

    fn load_core(&mut self) {
        let discovery = device::discover_plugins();
        let library_dir = discovery
            .library
            .as_ref()
            .map(|library| library.dir.as_str());
        let data = device::load_dashboard(library_dir);
        let stored = self.pending_stored.take();
        self.apply_core(&discovery, data, stored.as_deref(), true);
    }

    fn apply_core(
        &mut self,
        discovery: &Discovery,
        data: HomeData,
        stored: Option<&[EntryFlag]>,
        save_cleanup: bool,
    ) {
        // The pulse only links to a launchable Reading Stats plugin. A
        // discovery-valid app whose pre-launch probe fails (inspect marker
        // or removed app.bin) stays non-interactive like an absent one.
        let reading_stats = discovery
            .reading_stats
            .as_ref()
            .filter(|stats| device::probe_plugin_launch(&stats.dir, &stats.id_string));
        let reading_stats_dir = reading_stats.and_then(|stats| text::copy_string(&stats.dir));
        let reading_stats_id = reading_stats.and_then(|stats| text::copy_string(&stats.id_string));
        let reading_stats_label = reading_stats.and_then(|stats| text::copy_string(&stats.label));
        let mut merged = entries::merge_entries(discovery, stored);
        let (label_record, label_slot) = device::load_labels();
        self.labels_seq = label_record.as_ref().map(|r| r.seq).unwrap_or(0);
        self.labels_slot = label_slot;
        let cleaned = entries::apply_labels(
            &mut merged.entries,
            label_record.as_ref().map(|r| r.labels.as_slice()),
        );
        drop(label_record);
        let trimmed = merged.trimmed;
        self.entries = merged.entries;
        self.omitted = merged.omitted;
        self.refresh_visible();
        if save_cleanup && (trimmed || cleaned) {
            self.save_layout();
        }
        self.reading_stats_dir = reading_stats_dir;
        self.reading_stats_id = reading_stats_id;
        self.reading_stats_label = reading_stats_label;
        self.library_available = discovery.library.is_some();
        self.shelves = data.shelves;
        self.current = data.current;
        self.cover_home = None;
        self.cover_home_tried = false;
        self.core_loaded = true;
        self.clamp_focus();
    }

    /// Runs after the cached first frame: loads the real sources, encodes the
    /// same projection as the cache and returns a message only when it
    /// differs. Returning None leaves XPUI clean so it does not repaint.
    fn check_fresh_core(&self) -> Option<Msg> {
        let discovery = device::discover_plugins();
        let library_dir = discovery
            .library
            .as_ref()
            .map(|library| library.dir.as_str());
        let data = device::load_dashboard(library_dir);
        let (stats, stats_loaded) = if self.modules & MODULE_STATS != 0 {
            let today = self.clock.and_then(|clock| clock.day());
            let state = match device::load_stats(today) {
                LogLoad::Empty => StatsState::Empty,
                LogLoad::Unavailable => StatsState::Unavailable,
                LogLoad::Ready(summary) => StatsState::Ready(summary),
            };
            (state, true)
        } else {
            (StatsState::Loading, false)
        };
        let cached = stats_state_to_cached(&stats);
        let fresh = snapshot::encode(&discovery, &data, cached, stats_loaded);
        let equal = match (fresh.as_deref(), self.snapshot_hash) {
            (Some(bytes), Some(hash)) => snapshot::fingerprint(bytes) == hash,
            _ => false,
        };
        if equal {
            self.fresh_pending.set(false);
            #[cfg(feature = "inspect")]
            self.fresh_probe.set("equal");
            return None;
        }
        Some(Msg::RefreshCore(alloc::boxed::Box::new(FreshCore {
            discovery,
            data,
            stats,
            stats_loaded,
            snapshot: fresh,
        })))
    }

    fn apply_fresh_core(&mut self, core: FreshCore) {
        let FreshCore {
            discovery,
            data,
            stats,
            stats_loaded,
            snapshot,
        } = core;
        let same_current = match (self.current.as_ref(), data.current.as_ref()) {
            (Some(old), Some(new)) => old.path == new.path,
            (None, None) => true,
            _ => false,
        };
        let old_cover = if same_current {
            self.cover_home.take()
        } else {
            None
        };
        let old_tried = self.cover_home_tried;
        let stored = self.pending_stored.take();
        self.apply_core(&discovery, data, stored.as_deref(), true);
        self.stats = if self.modules & MODULE_STATS != 0 {
            stats
        } else {
            StatsState::Loading
        };
        self.stats_loaded = stats_loaded;
        if same_current {
            self.cover_home = old_cover;
            self.cover_home_tried = old_tried;
        } else {
            self.load_home_cover();
        }
        self.prepare_icons();
        if let Some(bytes) = snapshot {
            let _ = device::save_core_snapshot(&bytes);
            self.snapshot_hash = Some(snapshot::fingerprint(&bytes));
        } else {
            self.snapshot_hash = None;
        }
        self.fresh_pending.set(false);
        #[cfg(feature = "inspect")]
        self.fresh_probe.set("changed");
    }

    fn run_load_stats(&mut self) {
        let today = self.clock.and_then(|clock| clock.day());
        self.stats = match device::load_stats(today) {
            LogLoad::Empty => StatsState::Empty,
            LogLoad::Unavailable => StatsState::Unavailable,
            LogLoad::Ready(summary) => StatsState::Ready(summary),
        };
        self.stats_loaded = true;
    }

    fn load_home_cover(&mut self) {
        if self.cover_home_tried {
            return;
        }
        self.cover_home_tried = true;
        if let Some(book) = self.current.as_ref() {
            self.cover_home = device::load_cover(&book.path, layout::HERO_COVER_H);
        }
    }

    fn has_pending_visible_icon(&self) -> bool {
        self.entries.iter().any(|entry| {
            entry.visible
                && entry.icon.image.is_none()
                && !entry.icon.tried
                && (entry.icon.src.is_some() || entry.icon.cache.is_some())
        })
    }

    fn prepare_icons(&mut self) {
        let mut converted = 0usize;
        for entry in &mut self.entries {
            // Hidden optional entries keep their fallback glyph until shown;
            // when toggled visible, tick runs this stage again for them.
            if !entry.visible || entry.icon.image.is_some() || entry.icon.tried {
                continue;
            }
            if entry.icon.cache.is_none() && entry.icon.src.is_none() {
                continue;
            }
            let loaded = entry
                .icon
                .cache
                .as_deref()
                .and_then(device::load_cached_icon);
            if let Some(image) = loaded {
                entry.icon.image = Some(image);
                entry.icon.tried = true;
                continue;
            }
            if entry.icon.src.is_none() || entry.icon.cache.is_none() {
                entry.icon.tried = true;
                continue;
            }
            // Bound blocking conversions on first launch; surplus visible
            // entries stay on the fallback glyph instead of stalling.
            if converted >= MAX_ICON_CONVERSIONS_PER_STAGE {
                entry.icon.tried = true;
                continue;
            }
            converted += 1;
            entry.icon.tried = true;
            let prepared = match (entry.icon.src.as_deref(), entry.icon.cache.as_deref()) {
                (Some(src), Some(cache)) => Some(device::prepare_icon(src, cache)),
                _ => None,
            };
            if let Some(Some(image)) = prepared {
                entry.icon.image = Some(image);
            }
        }
        self.icons_prepared = true;
        #[cfg(feature = "inspect")]
        {
            self.startup_complete = true;
        }
    }

    fn open_customize(&mut self, keyboard: bool) {
        self.customize_open = true;
        self.hero_settings_open = false;
        self.shortcuts_settings_open = false;
        self.shortcuts_tab = 0;
        self.preview_open = false;
        self.entries_scroll = 0;
        self.focus = if keyboard {
            Some(Focus::HeroSettings)
        } else {
            None
        };
        self.launch_notice = None;
    }

    fn open_hero_settings(&mut self, keyboard: bool) {
        self.hero_settings_open = true;
        self.focus = if keyboard {
            Some(Focus::HeroSetting(0))
        } else {
            None
        };
        self.launch_notice = None;
    }

    fn close_customize(&mut self) {
        self.customize_open = false;
        self.hero_settings_open = false;
        self.shortcuts_settings_open = false;
        self.shortcuts_tab = 0;
        self.preview_open = false;
        self.focus = None;
    }

    fn open_preview(&mut self) {
        if self.customize_open && !self.hero_settings_open && !self.shortcuts_settings_open {
            self.preview_open = true;
        }
    }

    fn close_preview(&mut self) {
        self.preview_open = false;
        self.clamp_focus();
    }

    fn rename_entry(&mut self, index: usize) {
        if !self.customize_open
            || !self.shortcuts_settings_open
            || self.shortcuts_tab != 0
            || self.preview_open
        {
            return;
        }
        let Some(entry) = self.entries.get(index) else {
            return;
        };
        let prompt = text::label_prompt(&entry.label, &entry.default_label);
        let mut buf = [0u8; text::MAX_LABEL_BYTES + 1];
        let result = device::ask_label_text(prompt.as_str().as_bytes(), &mut buf);
        match text::interpret_label_input(result, &buf) {
            text::LabelInput::Unchanged => {}
            text::LabelInput::Reset => {
                if let Some(entry) = self.entries.get_mut(index) {
                    let default = entry.default_label.clone();
                    entry.label = default;
                }
                self.save_layout();
            }
            text::LabelInput::Set(label) => {
                if let Some(entry) = self.entries.get_mut(index) {
                    entry.label = label;
                }
                self.save_layout();
            }
        }
        self.clamp_focus();
    }

    fn toggle_module(&mut self, module_id: u8) {
        if module_id == ORDER_SHORTCUTS || (module_id == ORDER_LIBRARY && !self.library_available) {
            return;
        }
        self.modules = entries::toggle_module(self.modules, module_id);
        self.save_layout();
        self.clamp_focus();
    }

    fn move_module(&mut self, index: usize, up: bool) {
        if index >= 3 {
            return;
        }
        let module = self.module_order[index];
        if !entries::move_module(&mut self.module_order, index, up) {
            return;
        }
        let new_index = self
            .module_order
            .iter()
            .position(|&id| id == module)
            .unwrap_or(index);
        self.save_layout();
        self.focus = Some(if up {
            if new_index == 0 {
                Focus::ModuleDown(module)
            } else {
                Focus::ModuleUp(module)
            }
        } else if new_index == 2 {
            Focus::ModuleUp(module)
        } else {
            Focus::ModuleDown(module)
        });
        self.clamp_focus();
    }

    fn toggle_hero_setting(&mut self, index: usize) {
        match index {
            0 => self.hero.greeting = !self.hero.greeting,
            1 => self.hero.date = !self.hero.date,
            2 => self.hero.series = !self.hero.series,
            3 => self.hero.author = !self.hero.author,
            4 => self.hero.progress = !self.hero.progress,
            5 => self.hero.boxed = !self.hero.boxed,
            _ => return,
        }
        self.save_layout();
        self.clamp_focus();
    }

    fn toggle_shortcut_setting(&mut self, index: usize) {
        if index == 0 {
            self.shortcuts_boxed = !self.shortcuts_boxed;
            self.save_layout();
            self.clamp_focus();
        }
    }

    /// First content focus stop for the active Shortcuts settings tab: the
    /// first entry's toggle when enabled (else its Rename), or Boxed on the
    /// Settings tab. Tabs stay in the stop list for explicit keyboard nav.
    fn shortcuts_tab_content_focus(&self, tab: u8) -> Option<Focus> {
        if tab == 0 {
            if let Some((index, entry)) = self.entries.iter().enumerate().next() {
                let full = entries::visible_count(&self.entries) >= entries::MAX_SHORTCUTS;
                if !entry.fixed && (entry.visible || !full) {
                    Some(Focus::EntryToggle(index))
                } else {
                    Some(Focus::EntryRename(index))
                }
            } else {
                Some(Focus::ShortcutsSettingsDone)
            }
        } else {
            Some(Focus::ShortcutsSetting(0))
        }
    }

    fn open_shortcuts_settings(&mut self, keyboard: bool) {
        self.shortcuts_settings_open = true;
        self.shortcuts_tab = 0;
        self.entries_scroll = 0;
        self.focus = if keyboard {
            self.shortcuts_tab_content_focus(0)
        } else {
            None
        };
        self.launch_notice = None;
        self.clamp_entries_scroll();
    }

    fn select_shortcuts_tab(&mut self, id: u8, keep_tab_focus: bool) {
        if id > 1 {
            return;
        }
        let changed = self.shortcuts_tab != id;
        self.shortcuts_tab = id;
        if keep_tab_focus {
            self.focus = Some(Focus::ShortcutsTab(id));
        } else {
            self.focus = None;
        }
        if changed {
            self.entries_scroll = 0;
        }
        self.clamp_focus();
    }

    fn toggle_entry(&mut self, index: usize) {
        let full = entries::visible_count(&self.entries) >= entries::MAX_SHORTCUTS;
        let Some(entry) = self.entries.get_mut(index) else {
            return;
        };
        if entry.fixed || (!entry.visible && full) {
            return;
        }
        entry.visible = !entry.visible;
        self.refresh_visible();
        self.save_layout();
        self.clamp_focus();
    }

    fn move_entry(&mut self, index: usize, up: bool) {
        if index >= self.entries.len() {
            return;
        }
        let target = if up {
            if index == 0 {
                return;
            }
            index - 1
        } else {
            if index + 1 >= self.entries.len() {
                return;
            }
            index + 1
        };
        if !entries::move_entry(&mut self.entries, index, target) {
            return;
        }
        self.refresh_visible();
        self.save_layout();
        self.focus = Some(if up {
            if target == 0 {
                Focus::EntryDown(target)
            } else {
                Focus::EntryUp(target)
            }
        } else if target + 1 >= self.entries.len() {
            Focus::EntryUp(target)
        } else {
            Focus::EntryDown(target)
        });
        self.clamp_focus();
    }

    fn select_shelf_tab(&mut self, id: u8, keep_tab_focus: bool) {
        if id > 2 || !self.library_available {
            return;
        }
        let changed = self.shelf_tab != id;
        self.shelf_tab = id;
        if keep_tab_focus {
            self.focus = Some(Focus::ShelfTab(id));
        } else if !matches!(self.focus, Some(Focus::ShelfTab(_))) {
            self.focus = None;
        }
        if changed {
            self.save_layout();
        }
        self.clamp_focus();
    }

    fn launch_book(&mut self, path: &str) -> bool {
        self.launch_notice = None;
        if !device::probe_book_launch(path) {
            self.launch_notice = Some(String::from("Couldn't open book"));
            return false;
        }
        let result = device::open_book_path(path);
        if result != 0 {
            self.launch_notice = Some(String::from("Couldn't open book"));
            return false;
        }
        true
    }

    fn entry_open_message(label: &str) -> String {
        let mut out = String::from("Couldn't open ");
        out.push_str(label);
        out
    }

    fn launch_entry(&mut self, index: usize, keyboard: bool) {
        let Some(entry) = self.entries.get(index) else {
            return;
        };
        let label = entry.label.clone();
        let id = entry.id.clone();
        let target = entry.target.clone();
        self.launch_notice = None;
        match target {
            Target::Customize => self.open_customize(keyboard),
            Target::Native(dest) => {
                let result = device::open_home(dest);
                if result != 0 {
                    self.launch_notice = Some(Self::entry_open_message(&label));
                }
            }
            Target::PluginApp(dir) => self.launch_plugin_at(&dir, &id, &label),
            Target::NativePluginsCatalog(dir) => {
                if !device::probe_catalog_launch(&dir, &id) {
                    self.launch_notice = Some(Self::entry_open_message(&label));
                    return;
                }
                let result = device::open_home(entries::NATIVE_PLUGINS);
                if result != 0 {
                    self.launch_notice = Some(Self::entry_open_message(&label));
                }
            }
        }
    }

    fn launch_plugin_at(&mut self, dir: &str, id: &str, label: &str) {
        if !device::probe_plugin_launch(dir, id) {
            self.launch_notice = Some(Self::entry_open_message(label));
            return;
        }
        if device::open_app_dir(dir) != 0 {
            self.launch_notice = Some(Self::entry_open_message(label));
        }
    }

    /// Launches the installed standalone Bento Stats plugin from the pulse
    /// strip; the strip has no tap/focus action while the plugin is absent.
    fn launch_reading_stats(&mut self) {
        let Some(dir) = self.reading_stats_dir.clone() else {
            return;
        };
        self.launch_notice = None;
        let id = self
            .reading_stats_id
            .clone()
            .unwrap_or_else(|| String::from("reading-stats"));
        let label = self
            .reading_stats_label
            .clone()
            .unwrap_or_else(|| String::from("Reading Stats"));
        self.launch_plugin_at(&dir, &id, &label);
    }

    fn handle_deck_cell(&mut self, visible_index: usize) {
        if let Some(&entry_index) = self.visible.get(visible_index) {
            self.launch_entry(entry_index, false);
        }
    }

    fn activate_focus(&mut self) {
        let Some(focus) = self.focus else {
            return;
        };
        match focus {
            Focus::Customize => self.open_customize(true),
            Focus::Preview => self.open_preview(),
            Focus::Done => self.close_customize(),
            Focus::HeroSettings => self.open_hero_settings(true),
            Focus::HeroSetting(index) => self.toggle_hero_setting(index),
            Focus::HeroSettingsDone => {
                self.hero_settings_open = false;
                self.focus = Some(Focus::HeroSettings);
                self.clamp_focus();
            }
            Focus::Hero => {
                if let Some(book) = self.current.as_ref() {
                    let path = book.path.clone();
                    self.launch_book(&path);
                }
            }
            Focus::StatsStrip => self.launch_reading_stats(),
            Focus::ShelfTab(id) => self.select_shelf_tab(id, true),
            Focus::ShelfRow(index) => {
                let path = if self.library_available {
                    self.active_rows().get(index).map(|row| row.path.clone())
                } else {
                    None
                };
                if let Some(path) = path {
                    self.launch_book(&path);
                }
            }
            Focus::DeckEntry(vis) => {
                if let Some(&entry_index) = self.visible.get(vis) {
                    self.launch_entry(entry_index, true);
                }
            }
            Focus::ShortcutsSettings => self.open_shortcuts_settings(true),
            Focus::ShortcutsSettingsDone => {
                self.shortcuts_settings_open = false;
                self.shortcuts_tab = 0;
                self.focus = Some(Focus::ShortcutsSettings);
                self.clamp_focus();
            }
            Focus::ShortcutsTab(id) => self.select_shortcuts_tab(id, true),
            Focus::ShortcutsSetting(index) => self.toggle_shortcut_setting(index),
            Focus::ModuleToggle(id) => self.toggle_module(id),
            Focus::ModuleUp(id) | Focus::ModuleDown(id) => {
                let up = matches!(focus, Focus::ModuleUp(_));
                if let Some(index) = self.module_order.iter().position(|&m| m == id) {
                    self.move_module(index, up);
                }
            }
            Focus::EntryToggle(index) => self.toggle_entry(index),
            Focus::EntryRename(index) => self.rename_entry(index),
            Focus::EntryUp(index) => self.move_entry(index, true),
            Focus::EntryDown(index) => self.move_entry(index, false),
        }
    }

    fn on_home_key(&mut self, key: Key) {
        match key {
            Key::Back => {
                // Home is the root: Back is a no-op (keep_root is also set).
            }
            Key::Up | Key::PageBack => self.move_focus(-1),
            Key::Down | Key::PageForward => self.move_focus(1),
            Key::Left => match self.focus {
                Some(Focus::ShelfTab(i)) => self.select_shelf_tab((i + 2) % 3, true),
                _ => self.move_focus(-1),
            },
            Key::Right => match self.focus {
                Some(Focus::ShelfTab(i)) => self.select_shelf_tab((i + 1) % 3, true),
                _ => self.move_focus(1),
            },
            Key::Confirm => self.activate_focus(),
            _ => {}
        }
    }

    fn on_customize_key(&mut self, key: Key) {
        match key {
            Key::Back => self.close_customize(),
            Key::Up | Key::PageBack | Key::Left => self.move_focus(-1),
            Key::Down | Key::PageForward | Key::Right => self.move_focus(1),
            Key::Confirm => self.activate_focus(),
            _ => {}
        }
    }

    fn on_shortcuts_settings_key(&mut self, key: Key) {
        match key {
            Key::Back => {
                self.shortcuts_settings_open = false;
                self.shortcuts_tab = 0;
                self.focus = Some(Focus::ShortcutsSettings);
                self.clamp_focus();
            }
            Key::Up | Key::PageBack => self.move_focus(-1),
            Key::Down | Key::PageForward => self.move_focus(1),
            Key::Left => match self.focus {
                Some(Focus::ShortcutsTab(i)) => {
                    self.select_shortcuts_tab(u8::from(i == 0), true);
                }
                _ => self.move_focus(-1),
            },
            Key::Right => match self.focus {
                Some(Focus::ShortcutsTab(i)) => {
                    self.select_shortcuts_tab(u8::from(i == 0), true);
                }
                _ => self.move_focus(1),
            },
            Key::Confirm => self.activate_focus(),
            _ => {}
        }
    }

    fn on_hero_settings_key(&mut self, key: Key) {
        match key {
            Key::Back => {
                self.hero_settings_open = false;
                self.focus = Some(Focus::HeroSettings);
                self.clamp_focus();
            }
            Key::Up | Key::PageBack => self.move_focus(-1),
            Key::Down | Key::PageForward => self.move_focus(1),
            Key::Confirm => self.activate_focus(),
            _ => {}
        }
    }

    fn on_key_update(&mut self, key: Key) {
        if self.preview_open {
            if key == Key::Back {
                self.close_preview();
            }
        } else if self.hero_settings_open {
            self.on_hero_settings_key(key);
        } else if self.shortcuts_settings_open {
            self.on_shortcuts_settings_key(key);
        } else if self.customize_open {
            self.on_customize_key(key);
        } else {
            self.on_home_key(key);
        }
    }

    fn scroll_entries(&mut self, direction: i32) {
        if !self.customize_open
            || !self.shortcuts_settings_open
            || self.shortcuts_tab != 0
            || direction == 0
        {
            return;
        }
        let (_, list_h, row_h, gap) = self.shortcuts_geometry();
        let step = (row_h + gap).max(1);
        let desired = self.entries_scroll + direction * step;
        let total = layout::entries_content_height(self.entries.len(), row_h, gap);
        self.entries_scroll = layout::clamp_scroll(desired, total, list_h);
    }
}

impl Screen for Home {
    type Message = Msg;

    fn title(&self) -> Option<&'static str> {
        Some("Bento Home")
    }

    fn body(&self) -> impl View<Msg> {
        if !self.core_loaded {
            return HomeRoot::Skeleton(SkeletonView::new(
                self.metrics,
                &self.status,
                self.greeting.as_str(),
                self.date.as_str(),
                self.shortcuts_boxed,
            ));
        }
        #[cfg(feature = "inspect")]
        if !self.startup_complete && !self.loading_hold {
            return HomeRoot::Blank(BlankView::new());
        }
        if self.preview_open {
            HomeRoot::Preview(PreviewView {
                metrics: self.metrics,
                modules: self.modules,
                module_order: self.module_order,
                hero_settings: self.hero,
                status: &self.status,
                greeting: self.greeting.as_str(),
                date: self.date.as_str(),
                current: self.current.as_ref(),
                cover: self.cover_home.as_ref(),
                cover_tried: self.cover_home_tried,
                stats: &self.stats,
                shelves: &self.shelves,
                shelf_tab: self.shelf_tab,
                entries: self.entries.as_slice(),
                visible: self.visible.as_slice(),
                shortcuts_boxed: self.shortcuts_boxed,
                stats_available: self.reading_stats_dir.is_some(),
                library_available: self.library_available,
                measured: Size::ZERO,
            })
        } else if self.customize_open && self.hero_settings_open {
            let view = HeroSettingsView {
                metrics: self.metrics,
                status: &self.status,
                save_notice: self.save_notice,
                hero: self.hero,
                focus: self.focus,
                measured: Size::ZERO,
            };
            HomeRoot::HeroSettings(view)
        } else if self.customize_open && self.shortcuts_settings_open {
            let view = ShortcutsSettingsView {
                metrics: self.metrics,
                status: &self.status,
                save_notice: self.save_notice,
                entries: self.entries.as_slice(),
                visible_count: entries::visible_count(&self.entries),
                shortcuts_boxed: self.shortcuts_boxed,
                tab: self.shortcuts_tab,
                focus: self.focus,
                scroll: self.entries_scroll,
                measured: Size::ZERO,
            };
            HomeRoot::ShortcutsSettings(view)
        } else if self.customize_open {
            let view = CustomizeView {
                metrics: self.metrics,
                status: &self.status,
                save_notice: self.save_notice,
                modules: self.modules,
                module_order: self.module_order,
                library_available: self.library_available,
                focus: self.focus,
                measured: Size::ZERO,
            };
            HomeRoot::Customize(view)
        } else {
            let notice = if let Some(notice) = self.launch_notice.as_deref() {
                Some(notice)
            } else if self.save_notice {
                Some("Couldn't save layout")
            } else {
                None
            };
            let view = HomeView::new(
                self.metrics,
                self.modules,
                self.module_order,
                self.hero,
                &self.status,
                self.greeting.as_str(),
                self.date.as_str(),
                self.current.as_ref(),
                self.cover_home.as_ref(),
                self.cover_home_tried,
                &self.stats,
                &self.shelves,
                self.shelf_tab,
                self.entries.as_slice(),
                self.visible.as_slice(),
                self.focus,
                notice,
                self.omitted,
                self.shortcuts_boxed,
                self.reading_stats_dir.is_some(),
                self.library_available,
            );
            #[cfg(feature = "inspect")]
            let view = {
                let mut view = view;
                if self.snapshot_probe {
                    view.snapshot_probe = self.fresh_probe.get();
                }
                view
            };
            HomeRoot::Home(view)
        }
    }

    fn update(&mut self, message: Msg) {
        match message {
            Msg::Key(key) => self.on_key_update(key),
            Msg::CustomizeTap => self.open_customize(false),
            Msg::DoneTap => self.close_customize(),
            Msg::ShelfTabTap(id) => self.select_shelf_tab(id, false),
            Msg::HeroTap => {
                if let Some(book) = self.current.as_ref() {
                    let path = book.path.clone();
                    self.launch_book(&path);
                }
            }
            Msg::StatsStripTap => self.launch_reading_stats(),
            Msg::RowTap(index) => {
                let path = if self.library_available {
                    self.active_rows().get(index).map(|row| row.path.clone())
                } else {
                    None
                };
                if let Some(path) = path {
                    self.launch_book(&path);
                }
            }
            Msg::DeckTap(cell) => self.handle_deck_cell(cell),
            Msg::HeroSettingsTap => {
                if self.customize_open && !self.shortcuts_settings_open {
                    self.open_hero_settings(false);
                }
            }
            Msg::HeroSettingTap(index) => {
                if self.customize_open && self.hero_settings_open && index < 6 {
                    self.focus = Some(Focus::HeroSetting(index));
                    self.toggle_hero_setting(index);
                }
            }
            Msg::HeroSettingsBackTap | Msg::HeroSettingsDoneTap => {
                if self.customize_open && self.hero_settings_open {
                    self.hero_settings_open = false;
                    self.focus = None;
                    self.clamp_focus();
                }
            }
            Msg::ShortcutsSettingsTap => {
                if self.customize_open
                    && !self.hero_settings_open
                    && !self.shortcuts_settings_open
                    && !self.preview_open
                {
                    self.open_shortcuts_settings(false);
                }
            }
            Msg::ShortcutsSettingsBackTap | Msg::ShortcutsSettingsDoneTap => {
                if self.customize_open && self.shortcuts_settings_open {
                    self.shortcuts_settings_open = false;
                    self.shortcuts_tab = 0;
                    self.focus = None;
                    self.clamp_focus();
                }
            }
            Msg::ShortcutsTabTap(id) => {
                if self.customize_open && !self.preview_open && self.shortcuts_settings_open {
                    self.select_shortcuts_tab(id, false);
                }
            }
            Msg::ShortcutsSettingTap(index) => {
                if self.customize_open
                    && !self.preview_open
                    && self.shortcuts_settings_open
                    && self.shortcuts_tab == 1
                    && index == 0
                {
                    self.focus = Some(Focus::ShortcutsSetting(index));
                    self.toggle_shortcut_setting(index);
                }
            }
            Msg::ModuleToggleTap(id) => {
                if self.customize_open
                    && !self.hero_settings_open
                    && !self.shortcuts_settings_open
                    && id != ORDER_SHORTCUTS
                    && (id != ORDER_LIBRARY || self.library_available)
                {
                    self.focus = Some(Focus::ModuleToggle(id));
                    self.toggle_module(id);
                }
            }
            Msg::ModuleMoveTap { index, up } => {
                if self.customize_open && !self.hero_settings_open && !self.shortcuts_settings_open
                {
                    self.move_module(index, up);
                }
            }
            Msg::EntryToggleTap(index) => {
                let full = entries::visible_count(&self.entries) >= entries::MAX_SHORTCUTS;
                if self.customize_open
                    && !self.preview_open
                    && self.shortcuts_settings_open
                    && self.shortcuts_tab == 0
                    && self
                        .entries
                        .get(index)
                        .is_some_and(|entry| !entry.fixed && (entry.visible || !full))
                {
                    self.focus = Some(Focus::EntryToggle(index));
                    self.toggle_entry(index);
                }
            }
            Msg::EntryRenameTap(index) => {
                if self.customize_open
                    && !self.preview_open
                    && self.shortcuts_settings_open
                    && self.shortcuts_tab == 0
                {
                    self.focus = Some(Focus::EntryRename(index));
                    self.rename_entry(index);
                }
            }
            Msg::EntryMoveTap { index, up } => {
                if self.customize_open
                    && !self.preview_open
                    && self.shortcuts_settings_open
                    && self.shortcuts_tab == 0
                {
                    self.move_entry(index, up);
                }
            }
            Msg::PreviewTap => self.open_preview(),
            Msg::PreviewBackTap => {
                self.focus = None;
                self.close_preview();
            }
            Msg::BackTap => {
                if self.customize_open {
                    self.close_customize();
                }
            }
            Msg::LoadCore => self.load_core(),
            Msg::LoadStats => self.run_load_stats(),
            Msg::LoadCover => self.load_home_cover(),
            Msg::PrepareIcons => self.prepare_icons(),
            Msg::RefreshCore(core) => self.apply_fresh_core(*core),
            Msg::Swipe(direction) => self.scroll_entries(direction),
        }
    }

    fn tick(&self) -> Option<Msg> {
        if !self.core_loaded {
            #[cfg(feature = "inspect")]
            if self.boot_hold {
                return None;
            }
            return Some(Msg::LoadCore);
        }
        #[cfg(feature = "inspect")]
        if self.loading_hold {
            return None;
        }
        if self.fresh_pending.get() {
            return self.check_fresh_core();
        }
        if !self.stats_loaded && self.modules & MODULE_STATS != 0 {
            return Some(Msg::LoadStats);
        }
        if !self.cover_home_tried && self.current.is_some() {
            return Some(Msg::LoadCover);
        }
        if self.core_loaded && (!self.icons_prepared || self.has_pending_visible_icon()) {
            return Some(Msg::PrepareIcons);
        }
        None
    }

    fn on_key(&self, key: Key) -> Option<Msg> {
        Some(Msg::Key(key))
    }

    fn on_swipe(&self, direction: SwipeDir) -> Option<Msg> {
        if self.customize_open && self.shortcuts_settings_open {
            return match direction {
                SwipeDir::Up => Some(Msg::Swipe(1)),
                SwipeDir::Down => Some(Msg::Swipe(-1)),
                _ => None,
            };
        }
        None
    }
}
