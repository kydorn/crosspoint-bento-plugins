//! Pushed Reading Stats screen: full custom chrome instead of a
//! `NavigationScreen` top bar, so the shared status line sits at the same
//! native top coordinates as Bento Home and the back arrow + title row follows
//! underneath. Content is drawn by `StatsView`; its own lazy 96 px current-book
//! cover load runs in `tick`.

use alloc::string::String;
use xpui::{Font, Screen, View};

use crate::adapter::CurrentBook;
use crate::device::{self, Cover};
use crate::layout::Metrics;
use crate::stats_view::{MsgStats, StatsState, StatsView};
use crate::text::Status;

pub struct StatsScreen {
    state: StatsState,
    current: Option<CurrentBook>,
    date_label: String,
    clock_valid: bool,
    status: Status,
    inset_top: i32,
    cover: Option<Cover>,
    cover_tried: bool,
}

impl StatsScreen {
    pub fn new(
        state: StatsState,
        current: Option<CurrentBook>,
        date_label: String,
        clock_valid: bool,
        status: Status,
        inset_top: i32,
    ) -> StatsScreen {
        StatsScreen {
            state,
            current,
            date_label,
            clock_valid,
            status,
            inset_top,
            cover: None,
            cover_tried: false,
        }
    }
}

impl Screen for StatsScreen {
    type Message = MsgStats;

    fn body(&self) -> impl View<MsgStats> {
        let metrics = Metrics::new(
            0,
            0,
            Font::ui().line_height().max(1),
            Font::ui_small().line_height().max(1),
        )
        .with_inset_top(self.inset_top);
        StatsView {
            metrics,
            state: &self.state,
            current: self.current.as_ref(),
            cover: self.cover.as_ref(),
            cover_tried: self.cover_tried,
            date_label: self.date_label.as_str(),
            clock_valid: self.clock_valid,
            status: &self.status,
            measured: xpui::Size::ZERO,
        }
    }

    fn update(&mut self, message: MsgStats) {
        match message {
            MsgStats::LoadCover => {
                if self.cover_tried {
                    return;
                }
                self.cover_tried = true;
                if let Some(book) = self.current.as_ref() {
                    self.cover = device::load_cover(&book.path, 96);
                }
            }
        }
    }

    fn tick(&self) -> Option<MsgStats> {
        if self.current.is_some() && !self.cover_tried {
            Some(MsgStats::LoadCover)
        } else {
            None
        }
    }

    fn title(&self) -> Option<&'static str> {
        Some("Reading stats")
    }
}
