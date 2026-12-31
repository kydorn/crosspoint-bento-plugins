//! Bento Home's screen state machine: startup stages (LoadCore, LoadStats,
//! LoadCover, PrepareIcons), Home focus/keys/touch, Customize sheet, immediate
//! A/B persistence and launch probes/notices. Reading Stats is a standalone
//! plugin launched from its shortcut or the Reading pulse strip.

use alloc::string::String;
use alloc::vec::Vec;
use xpui::{Font, Key, Renderer, Screen, Size, SwipeDir, View};

use crate::adapter::{CurrentBook, ShelfRow, Shelves};
use crate::device::{self, Cover};
use crate::entries::{self, Entry, Target};
use crate::layout::{self, HomeSpec, MODULE_BOOK, MODULE_STATS, MODULES_ALL, Metrics};
use crate::settings::{self, EntryFlag, LabelRecord, Record, Slot};
use crate::text;
#[cfg(feature = "inspect")]
use crate::views::BlankView;
use crate::views::{
    CustomizeView, Focus, HomeRoot, HomeView, Msg, PreviewView, SkeletonView, StatsState,
};
use dessen_data::reading::LogLoad;

const MAX_ICON_CONVERSIONS_PER_STAGE: usize = 8;

pub struct Home {
    metrics: Metrics,
    modules: u8,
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
    clock: Option<text::Clock>,
    greeting: String,
    date: String,
    status: text::Status,
    shelf_tab: u8,
    focus: Option<Focus>,
    customize_open: bool,
    preview_open: bool,
    customize_tab: u8,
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
    #[cfg(feature = "inspect")]
    startup_complete: bool,
    #[cfg(feature = "inspect")]
    loading_hold: bool,
    #[cfg(feature = "inspect")]
    boot_hold: bool,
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
        let (modules, shelf_tab, seq, settings_slot, pending_stored) = match record {
            Some(record) => (
                settings::sanitize_modules(record.modules),
                settings::sanitize_shelf_tab(record.shelf_tab),
                record.seq,
                slot,
                Some(record.entries),
            ),
            None => (MODULES_ALL, 0, 0, None, None),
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
        let mut home = Home {
            metrics,
            modules,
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
            clock,
            greeting,
            date,
            status,
            shelf_tab,
            focus: None,
            customize_open: false,
            preview_open: false,
            customize_tab: 0,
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
            #[cfg(feature = "inspect")]
            startup_complete: false,
            #[cfg(feature = "inspect")]
            loading_hold,
            #[cfg(feature = "inspect")]
            boot_hold,
            stops,
        };
        home.load_startup();
        home
    }

    /// Loads the complete Home before its first frame so shipped startup is
    /// one paint/refresh instead of a skeleton flash plus staged repaints.
    /// Inspect builds can hold the neutral skeleton (`.boot-hold`) or stop
    /// after core for the partial loading-frame golden (`.stage-hold`).
    fn load_startup(&mut self) {
        #[cfg(feature = "inspect")]
        if self.boot_hold {
            return;
        }
        self.load_core();
        #[cfg(feature = "inspect")]
        if self.loading_hold {
            return;
        }
        if self.modules & MODULE_STATS != 0 {
            self.run_load_stats();
        }
        if self.current.is_some() && self.modules & MODULE_BOOK != 0 {
            self.load_home_cover();
        }
        self.prepare_icons();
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

    fn shelf_rows_limit(&self) -> usize {
        let spec = HomeSpec {
            metrics: self.metrics,
            modules: self.modules,
            has_book: self.current.is_some(),
            degraded: !self.shelves.library_ready,
            shelf_rows: layout::shelf_reserved_rows(
                self.shelves.added.len(),
                self.shelves.recent.len(),
                self.shelves.pinned.len(),
            ),
            entry_rows: layout::shortcut_row_count(self.visible.len()) as u8,
        };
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
        if self.customize_open {
            push(Focus::CustomizeBack);
            push(Focus::CustomizeTab(0));
            push(Focus::CustomizeTab(1));
            if self.customize_tab == 0 {
                for i in 0..3 {
                    push(Focus::ModuleToggle(i));
                }
                push(Focus::Preview);
            } else {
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
            }
            push(Focus::Done);
            self.stops = out;
            return;
        }
        push(Focus::Customize);
        if self.modules & MODULE_BOOK != 0 && self.current.is_some() {
            push(Focus::Hero);
        }
        if self.modules & MODULE_STATS != 0 {
            push(Focus::StatsStrip);
        }
        if self.modules & layout::MODULE_LIBRARY != 0 {
            for i in 0..3u8 {
                push(Focus::ShelfTab(i));
            }
            let rows = self.active_rows().len().min(self.shelf_rows_limit());
            for i in 0..rows {
                push(Focus::ShelfRow(i));
            }
        }
        for vis in 0..self.visible.len().min(entries::MAX_SHORTCUTS) {
            push(Focus::DeckEntry(vis));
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

    fn customize_geometry(&self) -> (i32, i32, i32, i32) {
        let size = Renderer::screen_size();
        let body = Font::ui().line_height().max(1);
        let small = Font::ui_small().line_height().max(1);
        let top = 8;
        let status_h = small;
        let header_h = 56.max(body + 2 + small);
        let header_y = top + status_h + 4;
        let tabs_y = header_y + header_h + 8;
        let head_y = tabs_y + 56 + 8;
        let list_y = head_y + small + 6;
        let list_h = (size.height - 12 - list_y).max(0);
        let row_h = layout::entry_row_h(body, small);
        (list_y, list_h, row_h, 4)
    }

    fn clamp_entries_scroll(&mut self) {
        let (_, list_h, row_h, gap) = self.customize_geometry();
        let total = layout::entries_content_height(self.entries.len(), row_h, gap);
        self.entries_scroll = layout::clamp_scroll(self.entries_scroll, total, list_h);
    }

    fn ensure_focus_visible(&mut self) {
        if !self.customize_open || self.customize_tab != 1 {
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
        let (_, list_h, row_h, gap) = self.customize_geometry();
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
            .and_then(|library| text::copy_string(&library.dir));
        let reading_stats_dir = discovery
            .reading_stats
            .as_ref()
            .and_then(|stats| text::copy_string(&stats.dir));
        let reading_stats_id = discovery
            .reading_stats
            .as_ref()
            .and_then(|stats| text::copy_string(&stats.id_string));
        let reading_stats_label = discovery
            .reading_stats
            .as_ref()
            .and_then(|stats| text::copy_string(&stats.label));
        let stored = self.pending_stored.take();
        let mut merged = entries::merge_entries(&discovery, stored.as_deref());
        drop(discovery);
        drop(stored);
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
        if trimmed || cleaned {
            self.save_layout();
        }
        self.reading_stats_dir = reading_stats_dir;
        self.reading_stats_id = reading_stats_id;
        self.reading_stats_label = reading_stats_label;
        let data = device::load_dashboard(library_dir.as_deref());
        drop(library_dir);
        self.shelves = data.shelves;
        self.current = data.current;
        self.cover_home = None;
        self.cover_home_tried = false;
        self.core_loaded = true;
        self.clamp_focus();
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
            self.cover_home = device::load_cover(&book.path, 132);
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

    fn open_customize(&mut self) {
        self.customize_open = true;
        self.preview_open = false;
        self.customize_tab = 0;
        self.entries_scroll = 0;
        self.focus = None;
        self.launch_notice = None;
    }

    fn close_customize(&mut self) {
        self.customize_open = false;
        self.preview_open = false;
        self.focus = None;
    }

    fn open_preview(&mut self) {
        if self.customize_open && self.customize_tab == 0 {
            self.preview_open = true;
        }
    }

    fn close_preview(&mut self) {
        self.preview_open = false;
        self.clamp_focus();
    }

    fn rename_entry(&mut self, index: usize) {
        if !self.customize_open || self.preview_open || self.customize_tab != 1 {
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

    fn toggle_module(&mut self, index: usize) {
        if index >= 3 {
            return;
        }
        self.modules = entries::toggle_module(self.modules, index);
        self.save_layout();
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
        if id > 2 {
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

    fn launch_entry(&mut self, index: usize) {
        let Some(entry) = self.entries.get(index) else {
            return;
        };
        let label = entry.label.clone();
        let id = entry.id.clone();
        let target = entry.target.clone();
        self.launch_notice = None;
        match target {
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
    /// strip (or shows the same inline launch notice as any other entry when
    /// it is absent or fails its pre-launch probe).
    fn launch_reading_stats(&mut self) {
        self.launch_notice = None;
        let Some(dir) = self.reading_stats_dir.clone() else {
            self.launch_notice = Some(String::from("Couldn't open Reading Stats"));
            return;
        };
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
            self.launch_entry(entry_index);
        }
    }

    fn activate_focus(&mut self) {
        let Some(focus) = self.focus else {
            return;
        };
        match focus {
            Focus::Customize => self.open_customize(),
            Focus::CustomizeBack => self.close_customize(),
            Focus::Preview => self.open_preview(),
            Focus::Done => self.close_customize(),
            Focus::Hero => {
                if let Some(book) = self.current.as_ref() {
                    let path = book.path.clone();
                    self.launch_book(&path);
                }
            }
            Focus::StatsStrip => self.launch_reading_stats(),
            Focus::ShelfTab(id) => self.select_shelf_tab(id, true),
            Focus::ShelfRow(index) => {
                let path = self.active_rows().get(index).map(|row| row.path.clone());
                if let Some(path) = path {
                    self.launch_book(&path);
                }
            }
            Focus::DeckEntry(vis) => {
                if let Some(&entry_index) = self.visible.get(vis) {
                    self.launch_entry(entry_index);
                }
            }
            Focus::CustomizeTab(tab) => {
                self.customize_tab = tab.min(1);
                self.clamp_entries_scroll();
            }
            Focus::ModuleToggle(index) => self.toggle_module(index),
            Focus::EntryToggle(index) => self.toggle_entry(index),
            Focus::EntryRename(index) => self.rename_entry(index),
            Focus::EntryUp(index) => self.move_entry(index, true),
            Focus::EntryDown(index) => self.move_entry(index, false),
        }
    }

    fn switch_customize_tab(&mut self, tab: u8) {
        self.customize_tab = tab.min(1);
        self.entries_scroll = 0;
        self.clamp_focus();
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
            Key::Up | Key::PageBack => self.move_focus(-1),
            Key::Down | Key::PageForward => self.move_focus(1),
            Key::Left => match self.focus {
                Some(Focus::CustomizeTab(tab)) => {
                    self.switch_customize_tab(tab ^ 1);
                    self.focus = Some(Focus::CustomizeTab(self.customize_tab));
                }
                _ => self.move_focus(-1),
            },
            Key::Right => match self.focus {
                Some(Focus::CustomizeTab(tab)) => {
                    self.switch_customize_tab(tab ^ 1);
                    self.focus = Some(Focus::CustomizeTab(self.customize_tab));
                }
                _ => self.move_focus(1),
            },
            Key::Confirm => self.activate_focus(),
            _ => {}
        }
    }

    fn on_key_update(&mut self, key: Key) {
        if self.preview_open {
            if key == Key::Back {
                self.close_preview();
            }
        } else if self.customize_open {
            self.on_customize_key(key);
        } else {
            self.on_home_key(key);
        }
    }

    fn scroll_entries(&mut self, direction: i32) {
        if !self.customize_open || self.customize_tab != 1 || direction == 0 {
            return;
        }
        let (_, list_h, row_h, gap) = self.customize_geometry();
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
                status: &self.status,
                current: self.current.as_ref(),
                cover: self.cover_home.as_ref(),
                cover_tried: self.cover_home_tried,
                stats: &self.stats,
                shelves: &self.shelves,
                shelf_tab: self.shelf_tab,
                entries: self.entries.as_slice(),
                visible: self.visible.as_slice(),
                measured: Size::ZERO,
            })
        } else if self.customize_open {
            let view = CustomizeView {
                metrics: self.metrics,
                status: &self.status,
                save_notice: self.save_notice,
                tab: self.customize_tab,
                modules: self.modules,
                entries: self.entries.as_slice(),
                visible_count: entries::visible_count(&self.entries),
                focus: self.focus,
                scroll: self.entries_scroll,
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
            );
            HomeRoot::Home(view)
        }
    }

    fn update(&mut self, message: Msg) {
        match message {
            Msg::Key(key) => self.on_key_update(key),
            Msg::CustomizeTap => self.open_customize(),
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
                let path = self.active_rows().get(index).map(|row| row.path.clone());
                if let Some(path) = path {
                    self.launch_book(&path);
                }
            }
            Msg::DeckTap(cell) => self.handle_deck_cell(cell),
            Msg::CustomizeTabTap(tab) => {
                if self.customize_open {
                    self.switch_customize_tab(tab);
                }
            }
            Msg::ModuleToggleTap(index) => {
                if self.customize_open && self.customize_tab == 0 && index < 3 {
                    self.focus = Some(Focus::ModuleToggle(index));
                    self.toggle_module(index);
                }
            }
            Msg::EntryToggleTap(index) => {
                let full = entries::visible_count(&self.entries) >= entries::MAX_SHORTCUTS;
                if self.customize_open
                    && !self.preview_open
                    && self.customize_tab == 1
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
                if self.customize_open && !self.preview_open && self.customize_tab == 1 {
                    self.focus = Some(Focus::EntryRename(index));
                    self.rename_entry(index);
                }
            }
            Msg::EntryMoveTap { index, up } => {
                if self.customize_open && !self.preview_open && self.customize_tab == 1 {
                    self.move_entry(index, up);
                }
            }
            Msg::PreviewTap => self.open_preview(),
            Msg::PreviewBackTap => self.close_preview(),
            Msg::BackTap => {
                if self.customize_open {
                    self.close_customize();
                }
            }
            Msg::LoadCore => self.load_core(),
            Msg::LoadStats => self.run_load_stats(),
            Msg::LoadCover => self.load_home_cover(),
            Msg::PrepareIcons => self.prepare_icons(),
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
        if !self.stats_loaded && self.modules & MODULE_STATS != 0 {
            return Some(Msg::LoadStats);
        }
        if !self.cover_home_tried && self.current.is_some() && self.modules & MODULE_BOOK != 0 {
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
        if self.customize_open && self.customize_tab == 1 {
            return match direction {
                SwipeDir::Up => Some(Msg::Swipe(1)),
                SwipeDir::Down => Some(Msg::Swipe(-1)),
                _ => None,
            };
        }
        None
    }
}
