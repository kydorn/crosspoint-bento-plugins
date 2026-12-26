//! The Library screen: state, row/group/search logic over the plugin-owned
//! catalogue, input and the XPUI `Screen` implementation. The firmware's
//! LibraryListActivity is the model: same tabs, sort directions, grouping,
//! collapse behaviour, search and subtitle conventions, minus delete and
//! rebuild in this version.

use alloc::string::String;
use alloc::vec::Vec;
use xpui::{
    BarButton, Hint, Input, Key, NavigationScreen, Popup, Screen, ShownPopup, Size, SwipeDir, View,
    dismiss,
};

use crate::catalog::{Book, SortOrder};
use crate::config::{self, Config, TAB_AUTHOR, TAB_COUNT, TAB_RECENT, TAB_SERIES, TAB_TITLE};
use crate::device::{self, Catalog};
use crate::recents::{self, RecentEntry};
use crate::text;
use crate::views::{Metrics, PageView, PickerView, Row, clear_glyph, refresh_glyph, search_glyph};

#[derive(Clone, Debug)]
pub enum Msg {
    Key(Key),
    RowTap(usize),
    RowHold(usize),
    HeadingTap(usize),
    TabTap(u8),
    Gear,
    PickerToggle(usize),
    PickerDone,
    PickerNone,
    Search,
    Clear,
    SwipeNext,
    SwipePrev,
    Refresh,
    PrepareCatalog,
    Ignore,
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
    /// shown pinned at the top of the descending Recent shelf.
    pinned: Vec<RecentEntry>,
    /// Descending Recent rows whose catalogue entries are replaced by pins.
    overlap_rows: Vec<u16>,
    /// The first frame paints the loading state, then `tick` runs the SD walk
    /// and rebuilds the catalogue if paths changed.
    catalog_pending: bool,
}

impl Library {
    pub fn new() -> Library {
        let metrics = Metrics::measure();
        let content = NavigationScreen::<Msg>::content_size();
        let list_height =
            (content.height - metrics.tab_h - metrics.list_gap - metrics.position_h).max(0);

        let mut buf = [0u8; 64];
        let n = device::load_config(&mut buf);
        let mut config = if n > 0 {
            Config::parse(&buf[..n as usize]).unwrap_or_default()
        } else {
            Config::default()
        };
        config.sanitize();

        let initial_mask = config.visible;
        let mut library = Library {
            catalog: None,
            config,
            problem: Vec::new(),
            message: Vec::new(),
            header_title: String::from("Library"),
            metrics,
            list_height,
            order: SortOrder::for_tab(config.active, config.descending),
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
            picker_cursor: config.active.min(3) as usize,
            picker_from_tabs: false,
            pinned: Vec::new(),
            overlap_rows: Vec::new(),
            catalog_pending: true,
        };

        match Catalog::open() {
            Some(catalog) => {
                let cached = catalog.has_cache();
                library.catalog = Some(catalog);
                if cached {
                    library.catalog_pending = false;
                    library.activate_catalog(true);
                } else {
                    library.rebuild_rows();
                }
            }
            None => {
                library.catalog_pending = false;
                library.set_problem(
                    "Library storage unavailable",
                    "Could not open the app folder.",
                );
            }
        }
        library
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

    fn set_order(&mut self) -> bool {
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
            self.set_problem(
                "Library data unreadable",
                "Reopen the app to rebuild the catalogue.",
            );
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

    fn resolve_path(&self, row_pos: usize) -> Option<String> {
        self.load_book(row_pos).map(|book| book.path)
    }

    fn finish_catalog_refresh(&mut self) {
        if !self.catalog_pending {
            return;
        }
        let mut progress_popup: Option<ShownPopup<'static, ()>> = None;
        let ok = match self.catalog.as_mut() {
            Some(catalog) => catalog.refresh(|done, total| {
                let mut message = String::from("Reading books ");
                config::push_u32(&mut message, u32::from(done));
                message.push('/');
                config::push_u32(&mut message, u32::from(total));
                let percent = if total == 0 {
                    100
                } else {
                    u32::from(done) * 100 / u32::from(total)
                };
                message.push_str(" (");
                config::push_u32(&mut message, percent);
                message.push_str("%)");
                if let Some(popup) = progress_popup.as_mut() {
                    popup.message(message);
                } else {
                    progress_popup = Some(Popup::new(message).show());
                }
            }),
            None => false,
        };
        drop(progress_popup);
        self.catalog_pending = false;
        if !ok {
            self.set_problem("Library scan failed", "Could not read the SD card.");
            return;
        }
        self.activate_catalog(true);
    }

    /// Rebuilds the screen state from the loaded catalogue (used both for a
    /// cached startup and after a scan/refresh).
    fn activate_catalog(&mut self, reset_position: bool) {
        self.load_pinned();
        // Normalise active tab / collapse against the tabs this catalogue
        // allows (Series is hidden for an empty card).
        let (ids, count) = self.visible_tabs();
        if !ids[..count].contains(&self.config.active) {
            self.config.active = ids[0];
        }
        if self.config.active == TAB_RECENT {
            self.config.collapsed = false;
        }
        if !self.set_order() {
            return;
        }
        if !self.query.is_empty() {
            self.apply_filter();
        } else {
            self.matches.clear();
            self.filter_failed = false;
        }
        if self.config.collapsed && self.is_group_tab() {
            if !self.build_groups() {
                self.config.collapsed = false;
            }
        } else {
            self.config.collapsed = false;
        }
        if reset_position || self.config.collapsed {
            self.selection = 0;
            self.page_start = 0;
        }
        self.rebuild_rows();
    }

    fn start_refresh(&mut self) {
        if self.picker_open
            || self.catalog_pending
            || !self.problem.is_empty()
            || self.catalog.is_none()
        {
            return;
        }
        self.catalog_pending = true;
        self.message.clear();
        self.rows.clear();
        self.position.clear();
        self.rebuild_rows();
    }

    /// Reads the firmware's recent-books store once and resolves which
    /// catalogue rows its entries replace. Any failure leaves the overlay off.
    fn load_pinned(&mut self) {
        self.pinned.clear();
        self.overlap_rows.clear();
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };
        let book_count = catalog.book_count();
        if book_count == 0 {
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
        let mut hashes: Vec<u64> = Vec::new();
        if hashes.try_reserve_exact(entries.len()).is_err() {
            return;
        }
        for entry in &entries {
            hashes.push(crate::catalog::path_hash(&entry.path));
        }
        let mut rows: Vec<u16> = Vec::new();
        if rows.try_reserve_exact(entries.len()).is_err() {
            return;
        }
        rows.resize(entries.len(), 0xFFFF);
        if !catalog.arrival_rows_for_hashes(&hashes, &mut rows) {
            return;
        }
        self.overlap_rows = recents::overlap_desc_rows(book_count, &rows);
        self.pinned = entries;
    }

    fn pinned_count(&self) -> usize {
        if self.catalog.is_none() || !self.problem.is_empty() || self.catalog_pending {
            return 0;
        }
        if recents::pins_visible(
            self.order.tab(),
            self.order.is_descending(),
            self.query.is_empty(),
        ) {
            self.pinned.len()
        } else {
            0
        }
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
        let pinned = self.pinned_count();
        let overlap = if pinned > 0 {
            self.overlap_rows.len()
        } else {
            0
        };
        recents::pinned_row_count(catalog.book_count(), pinned, overlap)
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

    /// Sort-order row behind a list entry: a search match, a non-pinned
    /// Recent row stepping past replaced rows, or the entry itself. `None`
    /// for a pinned Recent row or out of range.
    fn row_pos_for_entry(&self, entry: usize) -> Option<usize> {
        if !self.query.is_empty() {
            return self.matches.get(entry).map(|&row| usize::from(row));
        }
        let pinned = self.pinned_count();
        if pinned > 0 {
            if entry < pinned {
                return None;
            }
            return Some(recents::row_for_entry(entry, pinned, &self.overlap_rows));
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
            self.header_title.push_str("Library");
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
                self.message.push(String::from("on the SD card"));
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
            self.message.push(String::from("Loading library"));
            self.message
                .push(String::from("Checking the SD card once."));
            self.message.push(String::from("This can take a minute."));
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
        let tab = self.order.tab();
        let collapsed = self.config.collapsed;
        let query_empty = self.query.is_empty();
        let page_start = self.page_start;
        let pinned_count = self.pinned_count();
        let matches = &self.matches;
        let pinned = &self.pinned;
        let overlap = &self.overlap_rows;
        let row_pos_for = |entry: usize| -> Option<usize> {
            if !query_empty {
                return matches.get(entry).map(|&row| usize::from(row));
            }
            if pinned_count > 0 {
                if entry < pinned_count {
                    return None;
                }
                return Some(recents::row_for_entry(entry, pinned_count, overlap));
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
                let h = metrics.row_h_single;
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
                    group: true,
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
                if pinned_count > 0 && entry < pinned_count {
                    let Some(pin) = pinned.get(entry) else {
                        entry += 1;
                        continue;
                    };
                    let title = if pin.title.is_empty() {
                        String::from(pin.path.rsplit('/').next().unwrap_or(""))
                    } else {
                        pin.title.clone()
                    };
                    let subtitle = pin.author.clone();
                    let h = metrics.row_height(&subtitle);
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
                        title,
                        subtitle,
                        group: false,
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
                let (subtitle, key, heading) = match tab {
                    TAB_AUTHOR => (
                        String::new(),
                        group_key(tab, &book),
                        text::heading_upper(&text::author_heading(&book.author)),
                    ),
                    TAB_SERIES => (
                        text::series_subtitle(&book.series_index, &book.author),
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
                        (book.author.clone(), key, heading)
                    }
                    _ => (book.author.clone(), GroupKey::Initial(0), String::new()),
                };
                let starts = grouped && prev_key.as_ref() != Some(&key);
                let heading = if starts { Some(heading) } else { None };
                let row_h = metrics.row_height(&subtitle);
                let block_h = row_h
                    + if heading.is_some() {
                        metrics.heading_h + metrics.row_gap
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
                    group: false,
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

    /// Loads the cached group-start rows for the active grouped tab.
    fn build_groups(&mut self) -> bool {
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
            false
        }
    }

    /// One pass over the current sort order for the query: title fold first,
    /// then author fold, then series-name fold. Matches keep the current sort
    /// order, so a series query returns the whole group.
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
        if self.matches.try_reserve_exact(total).is_err() {
            self.filter_failed = true;
            return;
        }
        let needle = text::fold(&self.query).into_bytes();
        for row in 0..total {
            let Ok(row_u16) = u16::try_from(row) else {
                continue;
            };
            let Some(ordinal) = self.ordinal_at(row_u16) else {
                continue;
            };
            let Some(book) = catalog.book(ordinal) else {
                continue;
            };
            let title_folded = text::fold(book.display_title());
            if text::matches_query(title_folded.as_bytes(), &needle) {
                self.matches.push(row_u16);
                continue;
            }
            let author_folded = text::fold(&book.author);
            if text::matches_query(author_folded.as_bytes(), &needle) {
                self.matches.push(row_u16);
                continue;
            }
            if !book.series.is_empty() {
                let series_folded = text::fold(&book.series);
                if text::matches_query(series_folded.as_bytes(), &needle) {
                    self.matches.push(row_u16);
                }
            }
        }
    }

    fn open_book_row(&mut self, entry: usize) {
        let pinned_count = self.pinned_count();
        if pinned_count > 0 && entry < pinned_count {
            let Some(pin) = self.pinned.get(entry) else {
                return;
            };
            let path = pin.path.clone();
            self.save_config();
            let _ = device::open_book(path.as_bytes());
            return;
        }
        let Some(row_pos) = self.row_pos_for_entry(entry) else {
            return;
        };
        if let Some(path) = self.resolve_path(row_pos) {
            // open_book ends the app on success: persist the tab, mask,
            // directions and collapse state first.
            self.save_config();
            let _ = device::open_book(path.as_bytes());
        }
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
        if !self.set_order() {
            return;
        }
        self.config.collapsed = false;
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

    fn open_picker(&mut self) {
        if self.picker_open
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
        if !self.set_order() {
            return;
        }
        if active_changed {
            self.config.collapsed = false;
            self.groups.clear();
            if !self.query.is_empty() {
                self.apply_filter();
            }
            self.selection = 0;
            self.page_start = 0;
        } else if self.config.active == TAB_RECENT {
            self.config.collapsed = false;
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
        if !self.build_groups() || self.groups.is_empty() {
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
        self.focus_tabs = false;
        self.save_config();
        self.rebuild_rows();
    }

    fn uncollapse_restore(&mut self) {
        if !self.config.collapsed {
            return;
        }
        self.config.collapsed = false;
        self.groups.clear();
        self.selection = self.saved_selection;
        self.page_start = self.saved_page_start;
        self.save_config();
        self.reveal_selection();
    }

    fn run_search(&mut self) {
        if self.picker_open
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
        if self.query.is_empty() {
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
        self.open_book_row(entry);
    }

    fn on_row_hold(&mut self, entry: usize) {
        if self.picker_open
            || self.catalog_pending
            || !self.problem.is_empty()
            || self.catalog.is_none()
        {
            return;
        }
        if self.config.collapsed {
            self.expand_group(entry);
        } else if self.can_collapse() {
            if entry < self.list_count() {
                self.collapse_to(entry);
            }
        } else {
            self.on_row_tap(entry);
        }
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
            self.select_tab(id);
            self.focus_tabs = false;
            return;
        }
        let count = self.list_count();
        if count == 0 {
            return;
        }
        let entry = self.selection.min(count - 1);
        if self.config.collapsed {
            self.expand_group(entry);
        } else if held {
            self.on_row_hold(entry);
        } else {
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
                } else {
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
        Some("Library")
    }

    fn body(&self) -> impl View<Msg> {
        let show_tabs = self.problem.is_empty() && self.catalog.is_some();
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
        let page = PageView {
            metrics: self.metrics,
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
        let clear_shown = show_tabs && !self.query.is_empty();
        let confirm_hint = if self.picker_open {
            "Toggle"
        } else if self.focus_tabs || self.config.collapsed {
            "Select"
        } else {
            "Open"
        };
        let picker = PickerView::new(self.picker_mask, self.disabled_mask(), self.picker_cursor);
        NavigationScreen::new(page)
            .title(self.header_title.as_str())
            .back_button(true)
            .bar_rule(false)
            .toolbar([
                BarButton::new(refresh_glyph, "Refresh", Msg::Refresh).shown(show_tabs),
                BarButton::new(search_glyph, "Search", Msg::Search).shown(show_tabs),
                BarButton::new(clear_glyph, "Clear", Msg::Clear).shown(clear_shown),
            ])
            .button_hints(
                Hint::Standard,
                Hint::text(confirm_hint),
                Hint::Standard,
                Hint::Standard,
            )
            .cover_if(self.picker_open, picker)
    }

    fn update(&mut self, message: Msg) {
        match message {
            Msg::Ignore | Msg::PickerNone => {}
            Msg::Key(key) => self.on_key_update(key),
            Msg::RowTap(entry) => self.on_row_tap(entry),
            Msg::RowHold(entry) => self.on_row_hold(entry),
            Msg::HeadingTap(entry) => {
                if self.can_collapse() && entry < self.list_count() {
                    self.collapse_to(entry);
                }
            }
            Msg::TabTap(id) => self.on_tab_tap(id),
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
            Msg::Search => self.run_search(),
            Msg::Clear => self.clear_search(),
            Msg::SwipeNext => self.page_step(1),
            Msg::SwipePrev => self.page_step(-1),
            Msg::Refresh => self.start_refresh(),
            Msg::PrepareCatalog => self.finish_catalog_refresh(),
        }
    }

    fn tick(&self) -> Option<Msg> {
        self.catalog_pending.then_some(Msg::PrepareCatalog)
    }

    fn on_key(&self, key: Key) -> Option<Msg> {
        Some(Msg::Key(key))
    }

    fn on_swipe(&self, direction: SwipeDir) -> Option<Msg> {
        if self.picker_open || self.catalog_pending {
            return Some(Msg::Ignore);
        }
        match direction {
            SwipeDir::Up => Some(Msg::SwipeNext),
            SwipeDir::Down => Some(Msg::SwipePrev),
            _ => None,
        }
    }
}
