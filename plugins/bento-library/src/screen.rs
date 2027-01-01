//! The Library screen: state, row/group/search logic over the plugin-owned
//! catalogue, input and the XPUI `Screen` implementation. The firmware's
//! LibraryListActivity is the model: same tabs, sort directions, grouping,
//! collapse behaviour, search and subtitle conventions, plus the book action
//! sheet, plugin-owned pins and delete with confirmation.

use alloc::string::String;
use alloc::vec::Vec;
use xpui::{
    Input, Key, Renderer, Screen, Size, SwipeDir, Theme, ThemeMetric, View, dismiss, zstack,
};

use dessen_ui::frame::flush_painted;
use dessen_ui::header::header_layout_with_trailing;
use dessen_ui::progress::{ProgressModal, ProgressModalData};
use dessen_ui::status::Status;

use crate::catalog::{Book, SlotView, SortOrder};
use crate::config::{self, Config, TAB_AUTHOR, TAB_COUNT, TAB_RECENT, TAB_SERIES, TAB_TITLE};
use crate::device::{self, Catalog};
use crate::pins;
use crate::recents::{self, ProgressMark, RecentEntry};
use crate::sheet::{self, Action, Cover, SheetBook};
use crate::text;
use crate::views::{
    LoadingRoot, Metrics, PageView, PickerView, Row, SheetData, SheetView, SkeletonView,
};

#[derive(Clone, Debug)]
pub enum Msg {
    Key(Key),
    RowTap(usize),
    HeadingTap(usize),
    TabTap(u8),
    TabHold(u8),
    Gear,
    PickerToggle(usize),
    PickerDone,
    PickerNone,
    SheetTap(usize),
    SheetOutside,
    Search,
    Clear,
    SwipeNext,
    SwipePrev,
    Refresh,
    Init,
    PrepareCatalog,
    RefreshStep,
    LoadCover,
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingReason {
    Initial,
    Refresh,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum GroupKey {
    Initial(u32),
    Author(Vec<u8>),
    Series(Vec<u8>),
}

fn group_key(tab: u8, book: &Book) -> GroupKey {
    match tab {
        TAB_AUTHOR => GroupKey::Author(crate::catalog::author_group_key(&book.author)),
        TAB_SERIES => GroupKey::Series(text::series_group_key(&book.series)),
        _ => {
            let folded = text::fold(book.display_title());
            GroupKey::Initial(text::folded_group_initial(folded.as_bytes()))
        }
    }
}

fn heading_text(tab: u8, book: &Book) -> String {
    match tab {
        TAB_TITLE => {
            let folded = text::fold(book.display_title());
            let initial = text::folded_group_initial(folded.as_bytes());
            text::heading_upper(&text::initial_heading(initial))
        }
        TAB_AUTHOR => text::heading_upper(&text::author_heading(&book.author)),
        TAB_SERIES => text::heading_upper(&text::series_heading(&book.series)),
        _ => String::new(),
    }
}

#[derive(Clone, Debug)]
struct PinBook {
    path: String,
    title: String,
    author: String,
    series: String,
    series_index: String,
    in_catalogue: bool,
    percent: i32,
    recent_percent: i32,
}

/// A firmware recent-store row plus the catalogue series index resolved once
/// while loading (empty when the path is absent or has no series index).
#[derive(Clone, Debug)]
struct RecentPin {
    entry: RecentEntry,
    series_index: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SheetKind {
    Actions,
    Confirm,
}

struct SheetState {
    book: SheetBook,
    percent: i32,
    pinned: bool,
    kind: SheetKind,
    cursor: usize,
    cover: Option<Cover>,
    cover_tried: bool,
    cover_height: i32,
    error: Option<String>,
}

pub struct Library {
    catalog: Option<Catalog>,
    config: Config,
    /// Non-empty in the storage/scan failure state: first line is the heading,
    /// the rest the explanation.
    problem: Vec<String>,
    /// Non-empty when the list area shows an empty / no-results message or
    /// the startup loading message.
    message: Vec<String>,
    header_title: String,
    metrics: Metrics,
    status: Status,
    inset_top: i32,
    hints_height: i32,
    content_height: i32,
    content_width: i32,
    list_height: i32,
    order: SortOrder,
    /// Raw little-endian u16 permutation for the active sort order.
    order_perm: Vec<u8>,
    rows: Vec<Row>,
    selection: usize,
    page_start: usize,
    query: String,
    matches: Vec<u16>,
    filter_failed: bool,
    groups: Vec<u16>,
    saved_selection: usize,
    saved_page_start: usize,
    focus_tabs: bool,
    tab_cursor: usize,
    position: String,
    picker_open: bool,
    picker_mask: u8,
    picker_cursor: usize,
    picker_from_tabs: bool,
    /// Recently opened books from the firmware's store, newest read first,
    /// shown under `RECENTLY OPENED` on the unfiltered Recent shelf in both
    /// directions.
    pinned: Vec<RecentPin>,
    /// Plugin-owned PINNED section entries (paths persisted in `<app>/pins`).
    book_pins: Vec<PinBook>,
    /// Paths deleted by the plugin, persisted in `<app>/deleted` so stale
    /// firmware recent entries for the deleted file stay hidden.
    deleted_paths: Vec<String>,
    /// Open book action sheet / delete confirmation, if any.
    sheet: Option<SheetState>,
    /// True when the expanded list was entered from the collapsed Groups
    /// overview, so Back returns to that overview instead of exiting.
    entered_from_overview: bool,
    overview_group: usize,
    /// First frame paints the loading view, then `tick` opens the catalogue
    /// and activates the cached one (or starts the scan). Keeps opening fast.
    opening: bool,
    /// The first frame paints the loading state, then `tick` runs the SD walk
    /// and rebuilds the catalogue if paths changed.
    catalog_pending: bool,
    /// Stepwise scan/refresh state while catalog_pending.
    refresh_job: Option<device::RefreshJob>,
    progress_stage: String,
    progress_percent: Option<u32>,
    /// Next tick hands the already-painted progress frame to the panel
    /// before running the next blocking refresh step.
    progress_flush_due: bool,
    /// Copy and progress wording for a pending scan: initial load or manual
    /// refresh (including automatic cache recovery).
    pending_reason: PendingReason,
}

impl Library {
    pub fn new() -> Library {
        let metrics = Metrics::measure();
        let size = Renderer::screen_size();
        let clock = device::load_clock();
        let status = device::load_status(clock);
        let inset_top = device::inset_top();
        let hints_height = Theme::metric(ThemeMetric::ButtonHintsHeight);
        let list_height = metrics.list_height(size.width, size.height, inset_top, hints_height);
        let content_top =
            header_layout_with_trailing(size.width, inset_top, 0, metrics.body_lh, 0).content_top;
        let content_height = (size.height - hints_height.max(0) - content_top).max(0);
        let content_width = (size.width - 2 * metrics.list_inset).max(0);

        let config = Config::default();
        let initial_mask = config.visible;
        let initial_order = SortOrder::for_tab(config.active, config.descending);
        let library = Library {
            catalog: None,
            config,
            problem: Vec::new(),
            message: Vec::new(),
            header_title: String::from("Bento Library"),
            metrics,
            status,
            inset_top,
            hints_height,
            content_height,
            content_width,
            list_height,
            order: initial_order,
            order_perm: Vec::new(),
            rows: Vec::new(),
            selection: 0,
            page_start: 0,
            query: String::new(),
            matches: Vec::new(),
            filter_failed: false,
            groups: Vec::new(),
            saved_selection: 0,
            saved_page_start: 0,
            focus_tabs: false,
            tab_cursor: 0,
            position: String::new(),
            picker_open: false,
            picker_mask: initial_mask,
            picker_cursor: 0,
            picker_from_tabs: false,
            pinned: Vec::new(),
            book_pins: Vec::new(),
            deleted_paths: Vec::new(),
            sheet: None,
            entered_from_overview: false,
            overview_group: 0,
            opening: true,
            catalog_pending: false,
            refresh_job: None,
            progress_stage: String::from("Checking the SD card"),
            progress_percent: None,
            progress_flush_due: false,
            pending_reason: PendingReason::Initial,
        };
        #[cfg(feature = "inspect")]
        let library = {
            let mut library = library;
            library.finish_opening();
            library
        };
        library
    }

    fn finish_opening(&mut self) {
        if !self.opening {
            return;
        }
        self.opening = false;
        let mut buf = [0u8; 64];
        let n = device::load_config(&mut buf);
        if n > 0 {
            self.config = Config::parse(&buf[..n as usize]).unwrap_or_default();
        } else {
            self.config = Config::default();
        }
        self.config.sanitize();
        self.picker_mask = self.config.visible;
        self.picker_cursor = self.config.active.min(3) as usize;
        self.order = SortOrder::for_tab(self.config.active, self.config.descending);
        match Catalog::open() {
            Some(catalog) => {
                let cached = catalog.has_cache();
                self.catalog = Some(catalog);
                if cached {
                    self.activate_catalog(true, PendingReason::Initial);
                } else {
                    self.catalog_pending = true;
                    self.refresh_job = None;
                    self.progress_stage = String::from("Checking the SD card");
                    self.progress_percent = None;
                    self.progress_flush_due = true;
                    self.pending_reason = PendingReason::Initial;
                    self.rebuild_rows();
                }
            }
            None => {
                self.catalog_pending = false;
                self.set_problem(
                    "Library storage unavailable",
                    "Could not open the app folder.",
                );
            }
        }
    }

    fn series_available(&self) -> bool {
        self.catalog
            .as_ref()
            .is_some_and(|catalog| self.catalog_pending || catalog.book_count() > 0)
    }

    fn disabled_mask(&self) -> u8 {
        if self.series_available() {
            0
        } else {
            1 << TAB_SERIES
        }
    }

    fn visible_tabs(&self) -> ([u8; TAB_COUNT], usize) {
        let mut mask = Config::sanitize_mask(self.config.visible);
        if !self.series_available() {
            mask &= !(1 << TAB_SERIES);
            if mask == 0 {
                mask = 1 << TAB_RECENT;
            }
        }
        Config::visible_ids(mask)
    }

    fn slot_of_active(&self) -> usize {
        let (ids, count) = self.visible_tabs();
        ids[..count]
            .iter()
            .position(|&id| id == self.config.active)
            .unwrap_or(0)
    }

    fn is_group_tab(&self) -> bool {
        self.order.tab() != TAB_RECENT
    }

    fn set_order(&mut self, recovery: PendingReason) -> bool {
        self.order = SortOrder::for_tab(self.config.active, self.config.descending);
        self.order_perm.clear();
        if self.catalog_pending {
            return true;
        }
        let Some(catalog) = self.catalog.as_ref() else {
            return false;
        };
        let n = catalog.book_count();
        let mut loaded = Vec::new();
        if catalog.load_perm(self.order, n, &mut loaded) {
            self.order_perm = loaded;
            true
        } else {
            self.recover_catalog(recovery);
            false
        }
    }

    fn ordinal_at(&self, row: u16) -> Option<u16> {
        let at = usize::from(row) * 2;
        if at + 2 <= self.order_perm.len() {
            Some(u16::from_le_bytes([
                self.order_perm[at],
                self.order_perm[at + 1],
            ]))
        } else {
            None
        }
    }

    fn load_book(&self, row_pos: usize) -> Option<Book> {
        let row = u16::try_from(row_pos).ok()?;
        let ordinal = self.ordinal_at(row)?;
        self.catalog.as_ref()?.book(ordinal)
    }

    fn loading_progress(&self) -> ProgressModalData<'_> {
        let operation = match self.pending_reason {
            PendingReason::Initial => "Loading",
            PendingReason::Refresh => "Refreshing",
        };
        ProgressModalData {
            operation,
            step: None,
            title: "Bento Library",
            stage: self.progress_stage.as_str(),
            percent: self.progress_percent,
        }
    }

    fn update_refresh_progress(&mut self, job: &device::RefreshJob) {
        let (done, total, label) = job.progress();
        if total == 0 {
            self.progress_stage = String::from("Saving catalogue");
            self.progress_percent = None;
            return;
        }
        let mut stage = String::new();
        stage.push_str(label);
        stage.push(' ');
        config::push_u32(&mut stage, u32::from(done));
        stage.push('/');
        config::push_u32(&mut stage, u32::from(total));
        self.progress_stage = stage;
        self.progress_percent = Some(u32::from(done) * 100 / u32::from(total));
    }

    fn finish_catalog_refresh(&mut self) {
        if !self.catalog_pending {
            return;
        }
        self.progress_flush_due = false;
        let reason = self.pending_reason;
        let outcome = match self.catalog.as_mut() {
            Some(catalog) => catalog.refresh_start(),
            None => Err(()),
        };
        match outcome {
            Err(()) => {
                self.catalog_pending = false;
                self.refresh_job = None;
                self.progress_stage.clear();
                self.progress_percent = None;
                self.progress_flush_due = false;
                self.set_problem("Library scan failed", "Could not read the SD card.");
            }
            Ok(device::RefreshOutcome::Unchanged) => {
                self.catalog_pending = false;
                self.refresh_job = None;
                self.progress_stage.clear();
                self.progress_percent = None;
                self.progress_flush_due = false;
                self.problem.clear();
                self.activate_catalog(false, reason);
            }
            Ok(device::RefreshOutcome::Job(job)) => {
                self.update_refresh_progress(&job);
                self.refresh_job = Some(job);
                self.progress_flush_due = false;
                #[cfg(feature = "inspect")]
                while self.refresh_job.is_some() {
                    self.step_refresh_job();
                }
            }
        }
    }

    fn step_refresh_job(&mut self) {
        self.progress_flush_due = false;
        let Some(mut job) = self.refresh_job.take() else {
            return;
        };
        let drawn_bucket = self.progress_percent.map(|percent| percent / 20);
        loop {
            let result = match (self.catalog.as_mut(), &mut job) {
                (Some(catalog), device::RefreshJob::Sizes(job)) => catalog.step_size_refresh(job),
                (Some(catalog), device::RefreshJob::Rebuild(job)) => catalog.step_rebuild(job),
                _ => Err(()),
            };
            match result {
                Ok(device::RefreshStep::Continue) => {
                    self.update_refresh_progress(&job);
                    let bucket = self.progress_percent.map(|percent| percent / 20);
                    if bucket.is_some_and(|bucket| drawn_bucket.is_none_or(|drawn| bucket > drawn))
                    {
                        self.refresh_job = Some(job);
                        self.progress_flush_due = true;
                        return;
                    }
                }
                Ok(device::RefreshStep::Saving) => {
                    self.refresh_job = Some(job);
                    self.progress_stage.clear();
                    self.progress_stage.push_str("Saving catalogue");
                    self.progress_percent = None;
                    self.progress_flush_due = true;
                    return;
                }
                Ok(device::RefreshStep::Done(changed)) => {
                    self.refresh_job = None;
                    self.catalog_pending = false;
                    self.progress_stage.clear();
                    self.progress_percent = None;
                    self.progress_flush_due = false;
                    self.problem.clear();
                    let reason = self.pending_reason;
                    self.activate_catalog(changed, reason);
                    return;
                }
                Err(()) => {
                    self.refresh_job = None;
                    self.catalog_pending = false;
                    self.progress_stage.clear();
                    self.progress_percent = None;
                    self.progress_flush_due = false;
                    self.set_problem("Library scan failed", "Could not read the SD card.");
                    return;
                }
            }
        }
    }

    /// Rebuilds the screen state from the loaded catalogue (used both for a
    /// cached startup and after a scan/refresh). An unchanged refresh keeps
    /// selection and page_start; a changed tree or initial activation resets.
    fn activate_catalog(&mut self, reset_position: bool, recovery: PendingReason) {
        self.entered_from_overview = false;
        self.overview_group = 0;
        self.load_deleted_paths();
        self.load_pinned();
        self.load_book_pins();
        // Normalise active tab / collapse against the tabs this catalogue
        // allows (Series is hidden for an empty card).
        let (ids, count) = self.visible_tabs();
        if !ids[..count].contains(&self.config.active) {
            self.config.active = ids[0];
        }
        if self.config.active == TAB_RECENT {
            self.config.collapsed = false;
        }
        if !self.set_order(recovery) {
            return;
        }
        if !self.query.is_empty() {
            self.apply_filter();
        } else {
            self.matches.clear();
            self.filter_failed = false;
        }
        if self.config.collapsed && self.is_group_tab() {
            if !self.build_groups(recovery) {
                if self.catalog_pending {
                    return;
                }
                self.config.collapsed = false;
            }
        } else {
            self.config.collapsed = false;
        }
        if reset_position {
            self.selection = 0;
            self.page_start = 0;
        }
        self.rebuild_rows();
    }

    fn recover_catalog(&mut self, reason: PendingReason) {
        if let Some(catalog) = self.catalog.as_mut() {
            catalog.invalidate_cache();
        }
        self.problem.clear();
        self.pending_reason = reason;
        self.refresh_job = None;
        self.progress_stage.clear();
        self.progress_stage.push_str(match reason {
            PendingReason::Initial => "Checking the SD card",
            PendingReason::Refresh => "Checking for changes",
        });
        self.progress_percent = None;
        self.progress_flush_due = true;
        self.catalog_pending = true;
        self.sheet = None;
        self.entered_from_overview = false;
        self.matches.clear();
        self.groups.clear();
        self.filter_failed = false;
        self.rows.clear();
        self.position.clear();
        self.rebuild_rows();
    }

    fn start_refresh(&mut self) {
        if self.picker_open
            || self.sheet.is_some()
            || self.catalog_pending
            || self.catalog.is_none()
        {
            return;
        }
        self.problem.clear();
        self.pending_reason = PendingReason::Refresh;
        self.refresh_job = None;
        self.progress_stage.clear();
        self.progress_stage.push_str("Checking for changes");
        self.progress_percent = None;
        self.progress_flush_due = false;
        self.catalog_pending = true;
        self.matches.clear();
        self.groups.clear();
        self.filter_failed = false;
        self.message.clear();
        self.rows.clear();
        self.position.clear();
        self.rebuild_rows();
    }

    /// Reads the firmware's recent-books store once. Any failure leaves the
    /// recent shelf off. Outside-store recents stay shown and open from the
    /// store's own path; paths deleted by the plugin are filtered out using
    /// the persisted tombstones.
    fn load_pinned(&mut self) {
        self.pinned.clear();
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };
        if catalog.book_count() == 0 {
            return;
        }
        let mut buffer: Vec<u8> = Vec::new();
        if buffer.try_reserve_exact(recents::RECENTS_BUFFER).is_err() {
            return;
        }
        buffer.resize(recents::RECENTS_BUFFER, 0);
        let got = device::load_recents(&mut buffer);
        if got <= 0 {
            return;
        }
        let len = (got as usize).min(buffer.len());
        let entries = recents::parse(&buffer[..len]);
        drop(buffer);
        if entries.is_empty() {
            return;
        }
        let mut kept: Vec<RecentPin> = Vec::new();
        if kept.try_reserve_exact(entries.len()).is_err() {
            return;
        }
        for entry in entries {
            if !self
                .deleted_paths
                .iter()
                .any(|deleted| deleted == &entry.path)
            {
                let series_index = catalog
                    .find_path(&entry.path)
                    .map(|book| book.series_index)
                    .unwrap_or_default();
                kept.push(RecentPin {
                    entry,
                    series_index,
                });
            }
        }
        self.pinned = kept;
    }

    fn load_deleted_paths(&mut self) {
        self.deleted_paths.clear();
        let mut buffer: Vec<u8> = Vec::new();
        if buffer.try_reserve_exact(pins::PINS_BUFFER).is_err() {
            return;
        }
        buffer.resize(pins::PINS_BUFFER, 0);
        let got = device::load_deleted(&mut buffer);
        if got <= 0 {
            return;
        }
        let len = (got as usize).min(buffer.len());
        let mut paths = pins::parse(&buffer[..len]);
        drop(buffer);
        if paths.is_empty() {
            return;
        }
        // A path that is back in the catalogue (re-added book) is no longer a
        // stale tombstone.
        let mut pruned = false;
        if let Some(catalog) = self.catalog.as_ref() {
            paths.retain(|path| {
                if catalog.find_path(path).is_some() {
                    pruned = true;
                    false
                } else {
                    true
                }
            });
        }
        self.deleted_paths = paths;
        if pruned {
            let _ = self.save_deleted_paths();
        }
    }

    fn save_deleted_paths(&self) -> bool {
        let bytes = pins::encode(&self.deleted_paths);
        if !self.deleted_paths.is_empty() && bytes.is_empty() {
            return false;
        }
        device::save_deleted(&bytes)
    }

    /// Loads the plugin-owned pin list from `<app folder>/pins` and resolves
    /// each pinned path's metadata, catalogue membership and progress.
    fn load_book_pins(&mut self) {
        self.book_pins.clear();
        let mut buffer: Vec<u8> = Vec::new();
        if buffer.try_reserve_exact(pins::PINS_BUFFER).is_err() {
            return;
        }
        buffer.resize(pins::PINS_BUFFER, 0);
        let got = device::load_pins(&mut buffer);
        if got <= 0 {
            return;
        }
        let len = (got as usize).min(buffer.len());
        let paths = pins::parse(&buffer[..len]);
        drop(buffer);
        if paths.is_empty() || self.book_pins.try_reserve_exact(paths.len()).is_err() {
            return;
        }
        for path in paths {
            let (recent_title, recent_author, recent_percent) =
                match self.pinned.iter().find(|pin| pin.entry.path == path) {
                    Some(pin) => (
                        pin.entry.title.clone(),
                        pin.entry.author.clone(),
                        pin.entry.percent,
                    ),
                    None => (String::new(), String::new(), -1),
                };
            let api = device::book_progress(path.as_bytes());
            let percent = sheet::progress_percent(api, recent_percent);
            let found = self
                .catalog
                .as_ref()
                .and_then(|catalog| catalog.find_path(&path));
            if let Some(book) = found {
                let title = String::from(book.display_title());
                self.book_pins.push(PinBook {
                    path: book.path,
                    title,
                    author: book.author,
                    series: book.series,
                    series_index: book.series_index,
                    in_catalogue: true,
                    percent,
                    recent_percent,
                });
            } else {
                let title = if recent_title.is_empty() {
                    String::from(path.rsplit('/').next().unwrap_or(""))
                } else {
                    recent_title
                };
                self.book_pins.push(PinBook {
                    path,
                    title,
                    author: recent_author,
                    series: String::new(),
                    series_index: String::new(),
                    in_catalogue: false,
                    percent,
                    recent_percent,
                });
            }
        }
    }

    fn save_book_pins(&self) -> bool {
        let mut paths: Vec<String> = Vec::new();
        if paths.try_reserve_exact(self.book_pins.len()).is_err() {
            return false;
        }
        for pin in &self.book_pins {
            let mut path = String::new();
            if path.try_reserve_exact(pin.path.len()).is_err() {
                return false;
            }
            path.push_str(&pin.path);
            paths.push(path);
        }
        let bytes = pins::encode(&paths);
        if !paths.is_empty() && bytes.is_empty() {
            return false;
        }
        device::save_pins(&bytes)
    }

    fn sections_visible(&self) -> bool {
        if self.catalog.is_none() || !self.problem.is_empty() || self.catalog_pending {
            return false;
        }
        recents::pins_visible(self.order.tab(), self.query.is_empty())
    }

    fn manual_pin_count(&self) -> usize {
        if self.sections_visible() {
            self.book_pins.len()
        } else {
            0
        }
    }

    fn recent_pin_count(&self) -> usize {
        if self.sections_visible() {
            self.pinned.len()
        } else {
            0
        }
    }

    fn pinned_count(&self) -> usize {
        self.manual_pin_count() + self.recent_pin_count()
    }

    fn book_row_count(&self) -> usize {
        let Some(catalog) = self.catalog.as_ref() else {
            return 0;
        };
        if !self.query.is_empty() {
            return if self.filter_failed {
                0
            } else {
                self.matches.len()
            };
        }
        usize::from(catalog.book_count()) + self.pinned_count()
    }

    fn list_count(&self) -> usize {
        if self.catalog.is_none() || !self.problem.is_empty() || self.catalog_pending {
            return 0;
        }
        if !self.query.is_empty() {
            return if self.filter_failed {
                0
            } else {
                self.matches.len()
            };
        }
        if self.config.collapsed {
            return self.groups.len();
        }
        self.book_row_count()
    }

    /// Sort-order row behind a list entry: a search match, a catalogue row
    /// after the pinned Recent section, or the entry itself. `None` for a
    /// pinned Recent row or out of range.
    fn row_pos_for_entry(&self, entry: usize) -> Option<usize> {
        if !self.query.is_empty() {
            return self.matches.get(entry).map(|&row| usize::from(row));
        }
        let pinned = self.pinned_count();
        if pinned > 0 {
            if entry < pinned {
                return None;
            }
            return Some(entry - pinned);
        }
        Some(entry)
    }

    fn can_collapse(&self) -> bool {
        self.problem.is_empty()
            && self.catalog.is_some()
            && !self.catalog_pending
            && self.query.is_empty()
            && !self.config.collapsed
            && self.is_group_tab()
            && self.list_count() > 0
    }

    fn save_config(&self) {
        let encoded = self.config.encode();
        let _ = device::save_config(encoded.as_bytes());
    }

    fn refresh_header(&mut self) {
        self.header_title.clear();
        if self.query.is_empty() {
            self.header_title.push_str("Bento Library");
        } else {
            self.header_title.push('"');
            self.header_title.push_str(&self.query);
            self.header_title.push('"');
        }
    }

    fn update_position(&mut self) {
        let count = self.list_count();
        self.position.clear();
        if count == 0 || !self.problem.is_empty() {
            return;
        }
        config::push_u32(
            &mut self.position,
            (self.selection.min(count - 1) + 1) as u32,
        );
        self.position.push('/');
        config::push_u32(&mut self.position, count as u32);
        self.position.push_str(if self.config.collapsed {
            " groups"
        } else {
            " books"
        });
    }

    fn set_problem(&mut self, heading: &str, explanation: &str) {
        self.problem.clear();
        self.problem.push(String::from(heading));
        self.problem.push(String::from(explanation));
        self.rows.clear();
        self.message.clear();
        self.position.clear();
        self.matches.clear();
        self.groups.clear();
        self.filter_failed = false;
        self.config.collapsed = false;
        self.picker_open = false;
        self.sheet = None;
        self.entered_from_overview = false;
        self.catalog_pending = false;
    }

    fn refresh_status(&mut self) {
        self.message.clear();
        self.position.clear();
        let count = self.list_count();
        if count == 0 {
            if !self.query.is_empty() {
                if self.filter_failed {
                    self.message.push(String::from("Search unavailable"));
                    self.message.push(String::from("Not enough memory"));
                } else {
                    self.message.push(String::from("No books match"));
                    self.message.push(String::from("this search"));
                }
            } else {
                self.message.push(String::from("No books found"));
                self.message
                    .push(String::from("Add books to the card, then tap Refresh."));
            }
            return;
        }
        self.update_position();
    }

    /// Builds the visible window (at most one page) of rows from `page_start`.
    fn rebuild_rows(&mut self) {
        self.message.clear();
        self.position.clear();
        if !self.problem.is_empty() || self.catalog.is_none() {
            self.rows.clear();
            return;
        }
        if self.catalog_pending {
            self.rows.clear();
            match self.pending_reason {
                PendingReason::Initial => {
                    self.message.push(String::from("Loading library"));
                    self.message
                        .push(String::from("Checking the SD card once."));
                    self.message.push(String::from("This can take a minute."));
                }
                PendingReason::Refresh => {
                    self.message.push(String::from("Refreshing library"));
                    self.message
                        .push(String::from("Checking for added or removed books"));
                }
            }
            return;
        }
        let list_count = self.list_count();
        if list_count == 0 {
            self.rows.clear();
            self.refresh_status();
            return;
        }
        if self.selection >= list_count {
            self.selection = list_count - 1;
        }
        if self.page_start >= list_count {
            self.page_start = 0;
        }
        let metrics = self.metrics;
        let list_height = self.list_height;
        let content_width = self.content_width;
        let tab = self.order.tab();
        let collapsed = self.config.collapsed;
        let query_empty = self.query.is_empty();
        let page_start = self.page_start;
        let manual_count = self.manual_pin_count();
        let recent_count = self.recent_pin_count();
        let sections = manual_count + recent_count;
        let matches = &self.matches;
        let pinned = &self.pinned;
        let book_pins = &self.book_pins;
        let row_pos_for = |entry: usize| -> Option<usize> {
            if !query_empty {
                return matches.get(entry).map(|&row| usize::from(row));
            }
            if sections > 0 {
                if entry < sections {
                    return None;
                }
                return Some(entry - sections);
            }
            Some(entry)
        };

        let mut new_rows = core::mem::take(&mut self.rows);
        new_rows.clear();

        let mut used = 0i32;
        if collapsed {
            let mut entry = page_start;
            while entry < list_count {
                let Some(&row_pos) = self.groups.get(entry) else {
                    break;
                };
                let label = match self.load_book(usize::from(row_pos)) {
                    Some(book) => heading_text(tab, &book),
                    None => String::from("#"),
                };
                let title_wrap = metrics.title_wrap(&label, content_width, "", ProgressMark::None);
                let h = metrics.row_height_for(title_wrap.lines, false);
                let gap = if new_rows.is_empty() {
                    0
                } else {
                    metrics.row_gap
                };
                if !new_rows.is_empty() && used + gap + h > list_height {
                    break;
                }
                used += gap + h;
                new_rows.push(Row {
                    entry,
                    heading: None,
                    title: label,
                    subtitle: String::new(),
                    badge: String::new(),
                    badge_mark: ProgressMark::None,
                    group: true,
                    title_wrap,
                    heading_wrap: None,
                });
                entry += 1;
            }
        } else {
            let grouped = tab != TAB_RECENT;
            let mut prev_key: Option<GroupKey> = None;
            if grouped
                && page_start > 0
                && let Some(prev_pos) = row_pos_for(page_start - 1)
                && let Some(book) = self.load_book(prev_pos)
            {
                prev_key = Some(group_key(tab, &book));
            }
            let mut entry = page_start;
            while entry < list_count {
                if entry < manual_count {
                    let Some(pin) = book_pins.get(entry) else {
                        entry += 1;
                        continue;
                    };
                    let title = pin.title.clone();
                    let subtitle = text::series_subtitle(&pin.series_index, &pin.author);
                    let badge = recents::progress_badge(pin.percent).unwrap_or_default();
                    let badge_mark = recents::progress_mark(pin.percent);
                    let heading = if entry == 0 || entry == page_start {
                        Some(String::from("PINNED"))
                    } else {
                        None
                    };
                    let title_wrap = metrics.title_wrap(&title, content_width, &badge, badge_mark);
                    let heading_wrap = heading
                        .as_deref()
                        .map(|label| metrics.heading_wrap(label, content_width));
                    let row_h = metrics.row_height_for(title_wrap.lines, !subtitle.is_empty());
                    let block_h = row_h
                        + if heading.is_some() {
                            metrics.heading_height(heading_wrap.map(|wrap| wrap.lines).unwrap_or(1))
                                + metrics.row_gap
                        } else {
                            0
                        };
                    let gap = if new_rows.is_empty() {
                        0
                    } else {
                        metrics.row_gap
                    };
                    if !new_rows.is_empty() && used + gap + block_h > list_height {
                        break;
                    }
                    used += gap + block_h;
                    new_rows.push(Row {
                        entry,
                        heading,
                        title,
                        subtitle,
                        badge,
                        badge_mark,
                        group: false,
                        title_wrap,
                        heading_wrap,
                    });
                    entry += 1;
                    continue;
                }
                if entry < sections {
                    let Some(pin) = pinned.get(entry - manual_count) else {
                        entry += 1;
                        continue;
                    };
                    let title = if pin.entry.title.is_empty() {
                        String::from(pin.entry.path.rsplit('/').next().unwrap_or(""))
                    } else {
                        pin.entry.title.clone()
                    };
                    let subtitle = text::series_subtitle(&pin.series_index, &pin.entry.author);
                    let badge = recents::progress_badge(pin.entry.percent).unwrap_or_default();
                    let badge_mark = recents::progress_mark(pin.entry.percent);
                    let heading = if entry == manual_count || entry == page_start {
                        Some(String::from("RECENTLY OPENED"))
                    } else {
                        None
                    };
                    let title_wrap = metrics.title_wrap(&title, content_width, &badge, badge_mark);
                    let heading_wrap = heading
                        .as_deref()
                        .map(|label| metrics.heading_wrap(label, content_width));
                    let row_h = metrics.row_height_for(title_wrap.lines, !subtitle.is_empty());
                    let block_h = row_h
                        + if heading.is_some() {
                            metrics.heading_height(heading_wrap.map(|wrap| wrap.lines).unwrap_or(1))
                                + metrics.row_gap
                        } else {
                            0
                        };
                    let gap = if new_rows.is_empty() {
                        0
                    } else {
                        metrics.row_gap
                    };
                    if !new_rows.is_empty() && used + gap + block_h > list_height {
                        break;
                    }
                    used += gap + block_h;
                    new_rows.push(Row {
                        entry,
                        heading,
                        title,
                        subtitle,
                        badge,
                        badge_mark,
                        group: false,
                        title_wrap,
                        heading_wrap,
                    });
                    entry += 1;
                    continue;
                }
                let Some(row_pos) = row_pos_for(entry) else {
                    entry += 1;
                    continue;
                };
                let Some(book) = self.load_book(row_pos) else {
                    entry += 1;
                    continue;
                };
                let title = String::from(book.display_title());
                let subtitle = text::series_subtitle(&book.series_index, &book.author);
                let (key, heading) = match tab {
                    TAB_AUTHOR => (
                        group_key(tab, &book),
                        text::heading_upper(&text::author_heading(&book.author)),
                    ),
                    TAB_SERIES => (
                        group_key(tab, &book),
                        text::heading_upper(&text::series_heading(&book.series)),
                    ),
                    TAB_TITLE => {
                        let key = group_key(tab, &book);
                        let heading = match &key {
                            GroupKey::Initial(initial) => {
                                text::heading_upper(&text::initial_heading(*initial))
                            }
                            _ => String::new(),
                        };
                        (key, heading)
                    }
                    _ => (GroupKey::Initial(0), String::new()),
                };
                // A section that continues onto a new page repeats its heading on top.
                let continues = page_start > 0 && entry == page_start && prev_key.is_some();
                let starts = grouped && (prev_key.as_ref() != Some(&key) || continues);
                let heading = if starts {
                    Some(heading)
                } else if sections > 0 && (entry == sections || entry == page_start) {
                    Some(String::from("RECENTLY ADDED"))
                } else {
                    None
                };
                let badge = String::new();
                let title_wrap =
                    metrics.title_wrap(&title, content_width, &badge, ProgressMark::None);
                let heading_wrap = heading
                    .as_deref()
                    .map(|label| metrics.heading_wrap(label, content_width));
                let row_h = metrics.row_height_for(title_wrap.lines, !subtitle.is_empty());
                let block_h = row_h
                    + if heading.is_some() {
                        metrics.heading_height(heading_wrap.map(|wrap| wrap.lines).unwrap_or(1))
                            + metrics.row_gap
                    } else {
                        0
                    };
                let gap = if new_rows.is_empty() {
                    0
                } else {
                    metrics.row_gap
                };
                if !new_rows.is_empty() && used + gap + block_h > list_height {
                    break;
                }
                used += gap + block_h;
                new_rows.push(Row {
                    entry,
                    heading,
                    title,
                    subtitle,
                    badge,
                    badge_mark: ProgressMark::None,
                    group: false,
                    title_wrap,
                    heading_wrap,
                });
                if grouped {
                    prev_key = Some(key);
                }
                entry += 1;
            }
        }

        self.rows = new_rows;
        self.refresh_status();
    }

    fn reveal_selection(&mut self) {
        let list_count = self.list_count();
        if list_count == 0 {
            self.page_start = 0;
            self.selection = 0;
            self.rebuild_rows();
            return;
        }
        if self.selection >= list_count {
            self.selection = list_count - 1;
        }
        if self.page_start > self.selection {
            self.page_start = self.selection;
        }
        for _ in 0..8192 {
            self.rebuild_rows();
            if !self.problem.is_empty() {
                return;
            }
            let shown = self.rows.len();
            if shown == 0 || self.selection < self.page_start + shown {
                break;
            }
            let next = (self.page_start + shown).min(self.selection);
            if next == self.page_start {
                break;
            }
            self.page_start = next;
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let count = self.list_count();
        if count == 0 {
            return;
        }
        let target = (self.selection as isize + delta).clamp(0, count as isize - 1) as usize;
        if target == self.selection {
            return;
        }
        let window_start = self.page_start;
        let window_end = window_start + self.rows.len();
        let stays_in_window =
            !self.rows.is_empty() && target >= window_start && target < window_end;
        self.selection = target;
        if stays_in_window {
            // Rows do not depend on which one is selected: only the readout
            // and the inverted card move, so no SD reads are needed.
            self.update_position();
            return;
        }
        if self.selection < self.page_start {
            self.page_start = self.selection;
        }
        self.reveal_selection();
    }

    fn page_step(&mut self, direction: isize) {
        if self.picker_open
            || self.sheet.is_some()
            || !self.problem.is_empty()
            || self.catalog.is_none()
            || self.catalog_pending
        {
            return;
        }
        let count = self.list_count();
        if count == 0 {
            return;
        }
        self.focus_tabs = false;
        let step = self.rows.len().max(1) as isize;
        let target =
            (self.selection as isize + direction * step).clamp(0, count as isize - 1) as usize;
        if target == self.selection {
            return;
        }
        self.selection = target;
        self.page_start = target;
        self.reveal_selection();
    }

    /// Loads the cached group-start rows for the active grouped tab. A
    /// corrupt/missing map invalidates the cache and schedules a rescan.
    fn build_groups(&mut self, recovery: PendingReason) -> bool {
        if !self.query.is_empty()
            || self.catalog.is_none()
            || !self.is_group_tab()
            || !self.problem.is_empty()
            || self.catalog_pending
        {
            return false;
        }
        let tab = self.order.tab();
        let descending = self.order.is_descending();
        let Some(catalog) = self.catalog.as_ref() else {
            return false;
        };
        let n = catalog.book_count();
        let mut groups = Vec::new();
        if catalog.load_groups(tab, descending, n, &mut groups) {
            self.groups = groups;
            true
        } else {
            self.recover_catalog(recovery);
            false
        }
    }

    /// One sequential pass over the catalogue shards for the query: title
    /// fold first, then author fold, then series-name fold. Matches are mapped
    /// through the current order's ordinal-to-rank table and sorted by rank,
    /// so result ordering matches the active sort exactly while reading one
    /// shard per eight books instead of one slot per book.
    fn apply_filter(&mut self) {
        self.matches.clear();
        self.filter_failed = false;
        if self.query.is_empty() {
            return;
        }
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };
        let total = usize::from(catalog.book_count());
        if total == 0 {
            return;
        }
        let mut ranks: Vec<u16> = Vec::new();
        if !crate::catalog::build_rank_map(&self.order_perm, catalog.book_count(), &mut ranks) {
            self.filter_failed = true;
            return;
        }
        let mut matches: Vec<u16> = Vec::new();
        if matches.try_reserve_exact(total).is_err() {
            self.filter_failed = true;
            return;
        }
        let needle = text::fold(&self.query).into_bytes();
        let ok = catalog.visit_slots(|ordinal, slot| {
            let Some(book) = SlotView::parse(slot) else {
                return true;
            };
            if !crate::catalog::slot_matches_query(&book, &needle) {
                return true;
            }
            if let Some(&row) = ranks.get(usize::from(ordinal)) {
                matches.push(row);
            }
            true
        });
        if !ok {
            self.filter_failed = true;
            return;
        }
        matches.sort_unstable();
        self.matches = matches;
    }

    fn recent_percent_for_path(&self, path: &str) -> i32 {
        self.pinned
            .iter()
            .find(|pin| pin.entry.path == path)
            .map(|pin| pin.entry.percent)
            .unwrap_or(-1)
    }

    /// The current list entry showing `path`, used to keep the selection on
    /// the same book after pin/unpin changes the Recent sections.
    fn entry_for_path(&self, path: &str) -> Option<usize> {
        if !self.query.is_empty() {
            for (index, &row) in self.matches.iter().enumerate() {
                if self
                    .load_book(usize::from(row))
                    .is_some_and(|book| book.path == path)
                {
                    return Some(index);
                }
            }
            return None;
        }
        let manual = self.manual_pin_count();
        let recent = self.recent_pin_count();
        if manual > 0
            && let Some(index) = self.book_pins.iter().position(|pin| pin.path == path)
        {
            return Some(index);
        }
        if recent > 0
            && let Some(index) = self.pinned.iter().position(|pin| pin.entry.path == path)
        {
            return Some(manual + index);
        }
        let catalog = self.catalog.as_ref()?;
        let ordinal = catalog.find_ordinal(path)?;
        let count = usize::from(catalog.book_count());
        for row in 0..count {
            let row = u16::try_from(row).ok()?;
            if self.ordinal_at(row) == Some(ordinal) {
                return Some(manual + recent + usize::from(row));
            }
        }
        None
    }

    fn sheet_book_from_catalog(&self, book: Book) -> SheetBook {
        let recent_percent = self.recent_percent_for_path(&book.path);
        let title = String::from(book.display_title());
        SheetBook {
            path: book.path,
            title,
            author: book.author,
            series: book.series,
            series_index: book.series_index,
            in_catalogue: true,
            recent_percent,
        }
    }

    /// Builds the sheet's book data for a list entry: catalogue metadata when
    /// stored, otherwise recent-store or filename metadata.
    fn book_for_entry(&self, entry: usize) -> Option<SheetBook> {
        if !self.query.is_empty() {
            let row = usize::from(*self.matches.get(entry)?);
            return Some(self.sheet_book_from_catalog(self.load_book(row)?));
        }
        let manual_count = self.manual_pin_count();
        let recent_count = self.recent_pin_count();
        if entry < manual_count {
            let pin = self.book_pins.get(entry)?;
            return Some(SheetBook {
                path: pin.path.clone(),
                title: pin.title.clone(),
                author: pin.author.clone(),
                series: pin.series.clone(),
                series_index: pin.series_index.clone(),
                in_catalogue: pin.in_catalogue,
                recent_percent: pin.recent_percent,
            });
        }
        if entry < manual_count + recent_count {
            let pin = self.pinned.get(entry - manual_count)?;
            let found = self
                .catalog
                .as_ref()
                .and_then(|catalog| catalog.find_path(&pin.entry.path));
            if let Some(book) = found {
                let mut sheet_book = self.sheet_book_from_catalog(book);
                sheet_book.recent_percent = pin.entry.percent;
                return Some(sheet_book);
            }
            let path = pin.entry.path.clone();
            let title = if pin.entry.title.is_empty() {
                String::from(path.rsplit('/').next().unwrap_or(""))
            } else {
                pin.entry.title.clone()
            };
            return Some(SheetBook {
                path,
                title,
                author: pin.entry.author.clone(),
                series: String::new(),
                series_index: String::new(),
                in_catalogue: false,
                recent_percent: pin.entry.percent,
            });
        }
        let row_pos = self.row_pos_for_entry(entry)?;
        Some(self.sheet_book_from_catalog(self.load_book(row_pos)?))
    }

    fn open_sheet(&mut self, entry: usize) {
        let Some(book) = self.book_for_entry(entry) else {
            return;
        };
        let api = device::book_progress(book.path.as_bytes());
        let percent = sheet::progress_percent(api, book.recent_percent);
        let pinned = self.book_pins.iter().any(|pin| pin.path == book.path);
        let cover_height = sheet::cover_height(self.content_height);
        self.sheet = Some(SheetState {
            book,
            percent,
            pinned,
            kind: SheetKind::Actions,
            cursor: 0,
            cover: None,
            cover_tried: false,
            cover_height,
            error: None,
        });
    }

    fn close_sheet(&mut self) {
        self.sheet = None;
    }

    fn load_sheet_cover(&mut self) {
        let Some(sheet) = self.sheet.as_mut() else {
            return;
        };
        if sheet.cover_tried {
            return;
        }
        sheet.cover_tried = true;
        let height = sheet.cover_height;
        let path = sheet.book.path.clone();
        sheet.cover = device::load_cover(&path, height);
    }

    fn move_sheet_cursor(&mut self, delta: isize) {
        let Some(sheet) = self.sheet.as_mut() else {
            return;
        };
        let count = if sheet.kind == SheetKind::Confirm {
            2
        } else {
            sheet::actions(sheet.book.in_catalogue, sheet.pinned).1
        };
        if count == 0 {
            return;
        }
        let count = count as isize;
        sheet.cursor = (((sheet.cursor as isize + delta) % count + count) % count) as usize;
    }

    fn activate_sheet_cursor(&mut self) {
        let Some(sheet) = self.sheet.as_ref() else {
            return;
        };
        let index = sheet.cursor;
        self.on_sheet_action(index);
    }

    fn on_sheet_action(&mut self, index: usize) {
        let Some(sheet) = self.sheet.as_ref() else {
            return;
        };
        let kind = sheet.kind;
        let in_catalogue = sheet.book.in_catalogue;
        let pinned = sheet.pinned;
        if kind == SheetKind::Confirm {
            if index == 0 {
                if let Some(sheet) = self.sheet.as_mut() {
                    sheet.kind = SheetKind::Actions;
                    sheet.cursor = 0;
                    sheet.error = None;
                }
            } else {
                self.confirm_delete();
            }
            return;
        }
        let (actions, count) = sheet::actions(in_catalogue, pinned);
        if index >= count {
            return;
        }
        match actions[index] {
            Action::Read => self.open_sheet_book(),
            Action::Pin | Action::Unpin => self.toggle_sheet_pin(),
            Action::Delete => {
                if let Some(sheet) = self.sheet.as_mut() {
                    sheet.kind = SheetKind::Confirm;
                    sheet.cursor = 0;
                    sheet.error = None;
                }
            }
            Action::Cancel => self.close_sheet(),
        }
    }

    fn on_sheet_outside(&mut self) {
        let Some(sheet) = self.sheet.as_ref() else {
            return;
        };
        if sheet.kind == SheetKind::Confirm {
            self.on_sheet_action(0);
        } else {
            self.close_sheet();
        }
    }

    fn on_sheet_back(&mut self) {
        self.on_sheet_outside();
    }

    fn sheet_key(&mut self, key: Key) {
        match key {
            Key::Up | Key::Left | Key::PageBack => self.move_sheet_cursor(-1),
            Key::Down | Key::Right | Key::PageForward => self.move_sheet_cursor(1),
            Key::Confirm => self.activate_sheet_cursor(),
            Key::Back => self.on_sheet_back(),
            _ => {}
        }
    }

    fn open_sheet_book(&mut self) {
        let Some(sheet) = self.sheet.as_ref() else {
            return;
        };
        let path = sheet.book.path.clone();
        // open_book ends the app on success: persist the tab, mask,
        // directions and collapse state first.
        self.save_config();
        let result = device::open_book(path.as_bytes());
        if result != 0
            && let Some(sheet) = self.sheet.as_mut()
        {
            sheet.error = Some(String::from("Could not open the book."));
        }
    }

    fn toggle_sheet_pin(&mut self) {
        let Some(sheet) = self.sheet.as_ref() else {
            return;
        };
        let path = sheet.book.path.clone();
        if !recents::is_library_book_file(&path) {
            if let Some(sheet) = self.sheet.as_mut() {
                sheet.error = Some(String::from("This book cannot be pinned."));
            }
            return;
        }
        let pin = PinBook {
            path: path.clone(),
            title: sheet.book.title.clone(),
            author: sheet.book.author.clone(),
            series: sheet.book.series.clone(),
            series_index: sheet.book.series_index.clone(),
            in_catalogue: sheet.book.in_catalogue,
            percent: sheet.percent,
            recent_percent: sheet.book.recent_percent,
        };
        let existing = self.book_pins.iter().position(|kept| kept.path == path);
        if existing.is_none() && self.book_pins.len() >= pins::MAX_PINS {
            if let Some(sheet) = self.sheet.as_mut() {
                sheet.error = Some(String::from("Pin list is full."));
            }
            return;
        }
        let newly_pinned = existing.is_none();
        if let Some(at) = existing {
            self.book_pins.remove(at);
        } else {
            self.book_pins.insert(0, pin.clone());
        }
        if !self.save_book_pins() {
            if newly_pinned {
                self.book_pins.retain(|kept| kept.path != path);
            } else {
                self.book_pins.insert(0, pin);
            }
            if let Some(sheet) = self.sheet.as_mut() {
                sheet.error = Some(String::from("Could not save pins."));
            }
            return;
        }
        if let Some(sheet) = self.sheet.as_mut() {
            sheet.pinned = newly_pinned;
            sheet.error = None;
        }
        if let Some(entry) = self.entry_for_path(&path) {
            self.selection = entry;
            if entry < self.page_start {
                self.page_start = entry;
            }
        }
        self.reveal_selection();
    }

    fn confirm_delete(&mut self) {
        let Some(sheet) = self.sheet.as_ref() else {
            return;
        };
        let path = sheet.book.path.clone();
        // Delete is only ever offered for a catalogue book file path, and is
        // re-validated here before touching the card.
        let allowed =
            sheet.book.in_catalogue && !path.ends_with('/') && recents::is_library_book_file(&path);
        if !allowed {
            if let Some(sheet) = self.sheet.as_mut() {
                sheet.kind = SheetKind::Actions;
                sheet.cursor = 0;
                sheet.error = Some(String::from("This book cannot be deleted."));
            }
            return;
        }
        if device::delete_file(path.as_bytes()) != 0 {
            if let Some(sheet) = self.sheet.as_mut() {
                sheet.kind = SheetKind::Actions;
                sheet.cursor = 0;
                sheet.error = Some(String::from("Could not delete the file."));
            }
            return;
        }
        // Remember the deleted path so stale firmware recent entries for it
        // stay hidden on this and later launches.
        self.deleted_paths.retain(|kept| kept != &path);
        if self.deleted_paths.len() >= pins::MAX_PINS {
            self.deleted_paths.pop();
        }
        let mut owned = String::new();
        if owned.try_reserve_exact(path.len()).is_ok() {
            owned.push_str(&path);
            self.deleted_paths.insert(0, owned);
            let _ = self.save_deleted_paths();
        }
        if self.book_pins.iter().any(|pin| pin.path == path) {
            self.book_pins.retain(|pin| pin.path != path);
            let _ = self.save_book_pins();
        }
        self.pinned.retain(|pin| pin.entry.path != path);
        self.sheet = None;
        self.entered_from_overview = false;
        self.overview_group = 0;
        // Self-heal the catalogue from the changed card tree.
        self.problem.clear();
        self.pending_reason = PendingReason::Refresh;
        self.refresh_job = None;
        self.progress_stage.clear();
        self.progress_stage.push_str("Checking for changes");
        self.progress_percent = None;
        self.progress_flush_due = false;
        self.catalog_pending = true;
        self.matches.clear();
        self.groups.clear();
        self.filter_failed = false;
        self.message.clear();
        self.rows.clear();
        self.position.clear();
        self.rebuild_rows();
    }

    fn select_tab(&mut self, id: u8) {
        let (ids, count) = self.visible_tabs();
        if !ids[..count].contains(&id) {
            return;
        }
        if id == self.config.active {
            self.config.descending ^= 1 << id;
        } else {
            self.config.active = id;
        }
        self.config.descending &= config::ALL_TABS;
        if !self.set_order(PendingReason::Refresh) {
            return;
        }
        self.config.collapsed = false;
        self.entered_from_overview = false;
        self.overview_group = 0;
        self.groups.clear();
        if !self.query.is_empty() {
            self.apply_filter();
        } else {
            self.matches.clear();
            self.filter_failed = false;
        }
        self.selection = 0;
        self.page_start = 0;
        self.save_config();
        self.rebuild_rows();
    }

    fn on_tab_tap(&mut self, id: u8) {
        if self.picker_open
            || self.sheet.is_some()
            || self.catalog_pending
            || !self.problem.is_empty()
            || self.catalog.is_none()
        {
            return;
        }
        let (ids, count) = self.visible_tabs();
        if !ids[..count].contains(&id) {
            return;
        }
        self.select_tab(id);
        if self.focus_tabs
            && let Some(slot) = ids[..count]
                .iter()
                .position(|&tab| tab == self.config.active)
        {
            self.tab_cursor = slot;
        }
    }

    /// Long-press on a Title/Author/Series tab chip: toggle its Groups
    /// overview <-> Books list; on an inactive grouped tab, select it and
    /// show its Groups. Recent has no overview, so long-press does nothing.
    fn on_tab_hold(&mut self, id: u8) {
        if self.picker_open
            || self.sheet.is_some()
            || self.catalog_pending
            || !self.problem.is_empty()
            || self.catalog.is_none()
            || id == TAB_RECENT
            || !self.query.is_empty()
        {
            return;
        }
        let (ids, count) = self.visible_tabs();
        if !ids[..count].contains(&id) {
            return;
        }
        let active_slot = ids[..count]
            .iter()
            .position(|&tab| tab == self.config.active);
        if id != self.config.active {
            self.show_groups_for_tab(id);
        } else if self.config.collapsed {
            self.uncollapse_restore();
        } else {
            self.collapse_to(self.selection);
        }
        if self.focus_tabs {
            let (ids, count) = self.visible_tabs();
            if let Some(slot) = ids[..count]
                .iter()
                .position(|&tab| tab == self.config.active)
            {
                self.tab_cursor = slot;
            } else if let Some(slot) = active_slot {
                self.tab_cursor = slot.min(count);
            }
        }
    }

    fn show_groups_for_tab(&mut self, id: u8) {
        let (ids, count) = self.visible_tabs();
        if !ids[..count].contains(&id) {
            return;
        }
        self.config.active = id;
        self.config.descending &= config::ALL_TABS;
        if !self.set_order(PendingReason::Refresh) {
            return;
        }
        self.config.collapsed = false;
        self.groups.clear();
        self.matches.clear();
        self.filter_failed = false;
        self.selection = 0;
        self.page_start = 0;
        self.entered_from_overview = false;
        self.overview_group = 0;
        self.focus_tabs = false;
        self.saved_selection = 0;
        self.saved_page_start = 0;
        if !self.build_groups(PendingReason::Refresh) || self.groups.is_empty() {
            self.save_config();
            self.rebuild_rows();
            return;
        }
        self.config.collapsed = true;
        self.save_config();
        self.reveal_selection();
    }

    fn open_picker(&mut self) {
        if self.picker_open
            || self.sheet.is_some()
            || self.catalog_pending
            || !self.problem.is_empty()
            || self.catalog.is_none()
        {
            return;
        }
        self.picker_open = true;
        self.picker_mask = Config::sanitize_mask(self.config.visible);
        self.picker_cursor = usize::from(self.config.active.min(3));
        self.picker_from_tabs = self.focus_tabs;
    }

    fn apply_visible_tabs(&mut self, mask: u8) {
        let sanitized = Config::sanitize_mask(mask);
        let previous_active = self.config.active;
        self.config.visible = sanitized;
        let (ids, count) = self.visible_tabs();
        if usize::from(self.config.active) >= TAB_COUNT
            || !ids[..count].contains(&self.config.active)
        {
            self.config.active = ids[0];
        }
        let active_changed = self.config.active != previous_active;
        if !self.set_order(PendingReason::Refresh) {
            return;
        }
        if active_changed {
            self.config.collapsed = false;
            self.entered_from_overview = false;
            self.overview_group = 0;
            self.groups.clear();
            if !self.query.is_empty() {
                self.apply_filter();
            }
            self.selection = 0;
            self.page_start = 0;
        } else if self.config.active == TAB_RECENT {
            self.config.collapsed = false;
            self.entered_from_overview = false;
            self.overview_group = 0;
        }
        self.save_config();
        self.rebuild_rows();
    }

    fn close_picker_apply(&mut self) {
        let mask = self.picker_mask;
        self.picker_open = false;
        self.apply_visible_tabs(mask);
        if self.picker_from_tabs {
            self.focus_tabs = true;
            let (_, count) = self.visible_tabs();
            self.tab_cursor = count;
        } else {
            self.focus_tabs = false;
        }
    }

    fn collapse_to(&mut self, entry: usize) {
        if !self.can_collapse() {
            return;
        }
        self.saved_selection = self.selection;
        self.saved_page_start = self.page_start;
        if !self.build_groups(PendingReason::Refresh) || self.groups.is_empty() {
            return;
        }
        let mut group = 0usize;
        for (index, &start) in self.groups.iter().enumerate() {
            if start as usize <= entry {
                group = index;
            } else {
                break;
            }
        }
        self.config.collapsed = true;
        self.selection = group;
        self.overview_group = group;
        self.entered_from_overview = false;
        self.page_start = 0;
        self.focus_tabs = false;
        self.save_config();
        self.reveal_selection();
    }

    fn expand_group(&mut self, group: usize) {
        if !self.config.collapsed {
            return;
        }
        let Some(&book_row) = self.groups.get(group) else {
            return;
        };
        let entry = book_row as usize;
        self.config.collapsed = false;
        self.groups.clear();
        self.selection = entry;
        self.page_start = entry;
        self.overview_group = group;
        self.entered_from_overview = true;
        self.focus_tabs = false;
        self.save_config();
        self.rebuild_rows();
    }

    /// Back from a group entered from the Groups overview returns to that
    /// overview with the same group selected, instead of exiting.
    fn return_to_overview(&mut self) -> bool {
        if !self.entered_from_overview
            || !self.is_group_tab()
            || !self.query.is_empty()
            || !self.problem.is_empty()
            || self.catalog.is_none()
            || self.catalog_pending
        {
            return false;
        }
        if !self.build_groups(PendingReason::Refresh) || self.groups.is_empty() {
            self.entered_from_overview = false;
            return false;
        }
        self.entered_from_overview = false;
        self.config.collapsed = true;
        self.selection = if self.groups.is_empty() {
            0
        } else {
            self.overview_group.min(self.groups.len() - 1)
        };
        self.page_start = 0;
        self.focus_tabs = false;
        self.save_config();
        self.reveal_selection();
        true
    }

    fn uncollapse_restore(&mut self) {
        if !self.config.collapsed {
            return;
        }
        self.config.collapsed = false;
        self.entered_from_overview = false;
        self.groups.clear();
        self.selection = self.saved_selection;
        self.page_start = self.saved_page_start;
        self.save_config();
        self.reveal_selection();
    }

    fn run_search(&mut self) {
        if self.picker_open
            || self.sheet.is_some()
            || self.catalog_pending
            || !self.problem.is_empty()
            || self.catalog.is_none()
        {
            return;
        }
        let mut buf = [0u8; 64];
        let result = device::ask_search(b"Search", &mut buf);
        if result < 0 {
            return;
        }
        let len = (result as usize).min(buf.len());
        let text = core::str::from_utf8(&buf[..len]).unwrap_or("");
        self.query = String::from(text);
        self.refresh_header();
        let was_collapsed = self.config.collapsed;
        self.config.collapsed = false;
        self.entered_from_overview = false;
        self.overview_group = 0;
        self.groups.clear();
        if was_collapsed {
            self.save_config();
        }
        self.apply_filter();
        self.selection = 0;
        self.page_start = 0;
        self.focus_tabs = false;
        self.rebuild_rows();
    }

    fn clear_search(&mut self) {
        if self.query.is_empty() || self.sheet.is_some() {
            return;
        }
        self.query.clear();
        self.matches.clear();
        self.filter_failed = false;
        self.refresh_header();
        self.selection = 0;
        self.page_start = 0;
        self.rebuild_rows();
    }

    fn on_row_tap(&mut self, entry: usize) {
        if self.picker_open
            || self.sheet.is_some()
            || self.catalog_pending
            || !self.problem.is_empty()
            || self.catalog.is_none()
        {
            return;
        }
        if self.config.collapsed {
            self.expand_group(entry);
            return;
        }
        if entry >= self.list_count() {
            return;
        }
        self.focus_tabs = false;
        self.selection = entry;
        self.update_position();
        self.open_sheet(entry);
    }

    fn key_up(&mut self) {
        if self.focus_tabs {
            let (_, count) = self.visible_tabs();
            let slots = count + 1;
            self.tab_cursor = (self.tab_cursor + slots - 1) % slots;
        } else if self.list_count() == 0 || self.selection == 0 {
            self.focus_tabs = true;
            self.tab_cursor = self.slot_of_active();
        } else {
            self.move_selection(-1);
        }
    }

    fn key_down(&mut self) {
        if self.focus_tabs {
            let (_, count) = self.visible_tabs();
            let slots = count + 1;
            self.tab_cursor = (self.tab_cursor + 1) % slots;
        } else if self.list_count() == 0 {
            self.focus_tabs = true;
            self.tab_cursor = self.slot_of_active();
        } else if self.selection + 1 < self.list_count() {
            self.move_selection(1);
        }
    }

    fn key_confirm(&mut self) {
        let held = Input::long_pressed(Key::Confirm);
        if self.focus_tabs {
            let (ids, count) = self.visible_tabs();
            let slot = self.tab_cursor.min(count);
            if slot == count {
                self.open_picker();
                return;
            }
            let id = ids[slot];
            if held {
                self.on_tab_hold(id);
            } else {
                self.select_tab(id);
                self.focus_tabs = false;
            }
            return;
        }
        let count = self.list_count();
        if count == 0 {
            return;
        }
        let entry = self.selection.min(count - 1);
        if self.config.collapsed {
            self.expand_group(entry);
        } else {
            // Row long-press no longer collapses/expands; Confirm opens the
            // book action sheet like a tap.
            self.on_row_tap(entry);
        }
    }

    fn picker_key(&mut self, key: Key) {
        match key {
            Key::Up | Key::Left | Key::PageBack => {
                self.picker_cursor = (self.picker_cursor + 3) % 4;
            }
            Key::Down | Key::Right | Key::PageForward => {
                self.picker_cursor = (self.picker_cursor + 1) % 4;
            }
            Key::Confirm => {
                let index = self.picker_cursor.min(3);
                self.picker_mask =
                    Config::toggle_visible(self.picker_mask, index, self.disabled_mask());
            }
            Key::Back => self.close_picker_apply(),
            _ => {}
        }
    }

    fn on_key_update(&mut self, key: Key) {
        if self.opening {
            if key == Key::Back {
                dismiss();
            }
            return;
        }
        if self.sheet.is_some() {
            self.sheet_key(key);
            return;
        }
        if self.picker_open {
            self.picker_key(key);
            return;
        }
        if self.catalog_pending {
            if key == Key::Back {
                dismiss();
            }
            return;
        }
        if !self.problem.is_empty() || self.catalog.is_none() {
            if key == Key::Back {
                dismiss();
            }
            return;
        }
        match key {
            Key::Back => {
                if !self.query.is_empty() {
                    self.clear_search();
                } else if self.config.collapsed {
                    self.uncollapse_restore();
                } else if !self.return_to_overview() {
                    dismiss();
                }
            }
            Key::Up | Key::Left | Key::PageBack => self.key_up(),
            Key::Down | Key::Right | Key::PageForward => self.key_down(),
            Key::Confirm => self.key_confirm(),
            _ => {}
        }
    }
}

impl Default for Library {
    fn default() -> Self {
        Library::new()
    }
}

impl Screen for Library {
    type Message = Msg;

    fn title(&self) -> Option<&'static str> {
        Some("Bento Library")
    }

    fn body(&self) -> impl View<Msg> {
        if self.opening || self.catalog_pending {
            let root = if self.opening {
                LoadingRoot::Skeleton(SkeletonView {
                    status: &self.status,
                    inset_top: self.inset_top,
                    measured: Size::ZERO,
                })
            } else {
                LoadingRoot::Progress(ProgressModal {
                    data: self.loading_progress(),
                    measured: Size::ZERO,
                })
            };
            return xpui::Either::First(root);
        }
        let show_tabs = self.problem.is_empty() && self.catalog.is_some() && !self.catalog_pending;
        let searching = !self.query.is_empty();
        let show_refresh = self.catalog.is_some() && !self.catalog_pending && !searching;
        let show_search = show_tabs
            && self
                .catalog
                .as_ref()
                .is_some_and(|catalog| catalog.book_count() > 0);
        let show_gear = show_tabs;
        let (tabs, tab_count) = self.visible_tabs();
        let message: Option<&[String]> = if !self.problem.is_empty() {
            Some(self.problem.as_slice())
        } else if !self.message.is_empty() {
            Some(self.message.as_slice())
        } else {
            None
        };
        let rows: &[Row] = if show_tabs && self.message.is_empty() {
            self.rows.as_slice()
        } else {
            &[]
        };
        let clear_shown = show_tabs && searching;
        let confirm_hint = if self.picker_open {
            "Toggle"
        } else if self.sheet.is_some() || self.focus_tabs || self.config.collapsed {
            "Select"
        } else {
            "Open"
        };
        let page = PageView {
            metrics: self.metrics,
            status: &self.status,
            inset_top: self.inset_top,
            hints_height: self.hints_height,
            title: self.header_title.as_str(),
            show_refresh,
            show_search,
            show_clear: clear_shown,
            show_gear,
            hint: confirm_hint,
            tabs,
            tab_count: if show_tabs { tab_count } else { 0 },
            active_tab: self.config.active,
            descending: self.order.is_descending(),
            tab_focus: show_tabs && self.focus_tabs,
            tab_cursor: self.tab_cursor,
            rows,
            selection: self.selection,
            list_focus: !self.focus_tabs,
            heading_tappable: self.can_collapse(),
            position: if show_tabs {
                self.position.as_str()
            } else {
                ""
            },
            message,
            measured: Size::ZERO,
        };
        let picker = self
            .picker_open
            .then(|| PickerView::new(self.picker_mask, self.disabled_mask(), self.picker_cursor));
        let sheet_view = self.sheet.as_ref().map(|sheet| {
            SheetView::new(Some(SheetData {
                book: &sheet.book,
                percent: sheet.percent,
                pinned: sheet.pinned,
                confirm: sheet.kind == SheetKind::Confirm,
                cursor: sheet.cursor,
                cover: sheet.cover.as_ref(),
                cover_tried: sheet.cover_tried,
                cover_height: sheet.cover_height,
                error: sheet.error.as_deref(),
            }))
        });
        xpui::Either::Second(zstack![page, picker, sheet_view])
    }

    fn update(&mut self, message: Msg) {
        match message {
            Msg::Ignore | Msg::PickerNone => {}
            Msg::Init => self.finish_opening(),
            Msg::Key(key) => self.on_key_update(key),
            Msg::RowTap(entry) => self.on_row_tap(entry),
            Msg::HeadingTap(entry) => {
                if self.sheet.is_none() && self.can_collapse() && entry < self.list_count() {
                    self.collapse_to(entry);
                }
            }
            Msg::TabTap(id) => self.on_tab_tap(id),
            Msg::TabHold(id) => self.on_tab_hold(id),
            Msg::Gear => self.open_picker(),
            Msg::PickerToggle(index) => {
                if self.picker_open {
                    self.picker_mask =
                        Config::toggle_visible(self.picker_mask, index, self.disabled_mask());
                }
            }
            Msg::PickerDone => {
                if self.picker_open {
                    self.close_picker_apply();
                }
            }
            Msg::SheetTap(index) => self.on_sheet_action(index),
            Msg::SheetOutside => self.on_sheet_outside(),
            Msg::Search => self.run_search(),
            Msg::Clear => self.clear_search(),
            Msg::SwipeNext => self.page_step(1),
            Msg::SwipePrev => self.page_step(-1),
            Msg::Refresh => self.start_refresh(),
            Msg::PrepareCatalog => self.finish_catalog_refresh(),
            Msg::RefreshStep => self.step_refresh_job(),
            Msg::LoadCover => self.load_sheet_cover(),
        }
    }

    fn tick(&self) -> Option<Msg> {
        if self.opening {
            return Some(Msg::Init);
        }
        if self.refresh_job.is_some() {
            if self.progress_flush_due {
                flush_painted();
            }
            return Some(Msg::RefreshStep);
        }
        if self.catalog_pending {
            #[cfg(not(feature = "inspect"))]
            if self.progress_flush_due {
                flush_painted();
            }
            return Some(Msg::PrepareCatalog);
        }
        if self.sheet.as_ref().is_some_and(|sheet| !sheet.cover_tried) {
            return Some(Msg::LoadCover);
        }
        None
    }

    fn on_key(&self, key: Key) -> Option<Msg> {
        Some(Msg::Key(key))
    }

    fn on_swipe(&self, direction: SwipeDir) -> Option<Msg> {
        if self.opening || self.picker_open || self.sheet.is_some() || self.catalog_pending {
            return Some(Msg::Ignore);
        }
        match direction {
            SwipeDir::Up => Some(Msg::SwipeNext),
            SwipeDir::Down => Some(Msg::SwipePrev),
            _ => None,
        }
    }
}
