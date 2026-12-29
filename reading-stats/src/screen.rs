//! The root Reading Stats screen: loads the shared reading log/cache once at
//! startup (inspect builds can hold the loading frame), draws the shared
//! status+back/title/rule chrome and StatsView with two top-level pages
//! (Overview and Reading days), and exits the app on Back (always, including
//! from Reading days; tabs are not modal).

use alloc::string::String;
use xpui::{Font, Key, Renderer, Screen, Size, View, dismiss};

use dessen_data::reading::LogLoad;

use crate::device;
use crate::heat::DaysView;
use crate::layout::{Metrics, PAGE_OVERVIEW, PAGE_READING_DAYS};
use crate::text;
use crate::views::{Msg, StatsState, StatsView};

pub struct StatsScreen {
    metrics: Metrics,
    state: StatsState,
    date_label: String,
    clock_valid: bool,
    status: text::Status,
    page: u8,
    days: DaysView,
}

impl Default for StatsScreen {
    fn default() -> Self {
        StatsScreen::new()
    }
}

impl StatsScreen {
    pub fn new() -> StatsScreen {
        let size = Renderer::screen_size();
        let inset_top = device::inset_top();
        let metrics = Metrics::new(
            size.width,
            size.height,
            Font::ui().line_height().max(1),
            Font::ui_small().line_height().max(1),
        )
        .with_inset_top(inset_top);
        let clock = device::load_clock();
        let clock_valid = clock.is_some();
        let date_label = clock.map(|clock| clock.date_label()).unwrap_or_default();
        let status = device::load_status(clock);
        let state = if device::loading_hold_requested() {
            StatsState::Loading
        } else {
            let today = clock.and_then(|clock| clock.day());
            match device::load_stats(today) {
                LogLoad::Empty => StatsState::Empty,
                LogLoad::Unavailable => StatsState::Unavailable,
                LogLoad::Ready(summary) => StatsState::Ready(summary),
            }
        };
        StatsScreen {
            metrics,
            state,
            date_label,
            clock_valid,
            status,
            page: PAGE_OVERVIEW,
            days: DaysView::new(),
        }
    }

    fn ready_today(&self) -> Option<i32> {
        match &self.state {
            StatsState::Ready(summary) => Some(summary.today),
            _ => None,
        }
    }

    fn on_key(&mut self, key: Key) {
        if key == Key::Back {
            // Root app: Back exits from either page (tabs are not modal).
            dismiss();
            return;
        }
        let Some(today) = self.ready_today() else {
            return;
        };
        match key {
            // Button-key page switching (testable as p/n): Up = Overview,
            // Down = Reading days.
            Key::Up => self.page = PAGE_OVERVIEW,
            Key::Down => self.page = PAGE_READING_DAYS,
            // Left/Right switch top-level pages on Overview and step the
            // Month / 3 months / Year range (or Year page) on Reading days,
            // clamped at the range bounds.
            Key::Left | Key::PageBack => {
                if self.page == PAGE_READING_DAYS {
                    self.days.prev(today);
                } else {
                    self.page = PAGE_OVERVIEW;
                }
            }
            Key::Right | Key::PageForward => {
                if self.page == PAGE_READING_DAYS {
                    self.days.next(today);
                } else {
                    self.page = PAGE_READING_DAYS;
                }
            }
            _ => {}
        }
    }
}

impl Screen for StatsScreen {
    type Message = Msg;

    fn title(&self) -> Option<&'static str> {
        Some("Reading stats")
    }

    fn body(&self) -> impl View<Msg> {
        StatsView {
            metrics: self.metrics,
            state: &self.state,
            date_label: &self.date_label,
            clock_valid: self.clock_valid,
            page: self.page,
            days: self.days,
            status: &self.status,
            measured: Size::ZERO,
        }
    }

    fn update(&mut self, message: Msg) {
        if let Msg::Key(key) = message {
            self.on_key(key);
            return;
        }
        let Some(today) = self.ready_today() else {
            return;
        };
        match message {
            Msg::Tab(page) => self.page = page.min(PAGE_READING_DAYS),
            Msg::Range(range) => {
                if self.page == PAGE_READING_DAYS {
                    self.days.set_range(range);
                }
            }
            Msg::Prev => {
                if self.page == PAGE_READING_DAYS {
                    self.days.prev(today);
                }
            }
            Msg::Next => {
                if self.page == PAGE_READING_DAYS {
                    self.days.next(today);
                }
            }
            Msg::Key(_) => {}
        }
    }

    fn on_key(&self, key: Key) -> Option<Msg> {
        Some(Msg::Key(key))
    }
}
