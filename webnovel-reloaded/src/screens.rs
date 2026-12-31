//! Screens for Webnovels Reloaded: a RoundedRaff library of book cards with
//! covers, a book detail page with Update/Check/Open actions, and the small
//! reopen screen used by the `reader.open` position-restore event.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;

use xpui::{Key, Renderer, Screen, Size, SwipeDir, View, dismiss};

use crate::device::{self, Cover};
use crate::jobs::{self, JobError};
use crate::library::Book;
use crate::progress_restore;
use crate::session::Session;
use crate::sys;
use crate::views::{BookDetail, BookView, CardData, LibraryView, ReopenView, SkeletonView};
use dessen_ui::progress::{ProgressModal, ProgressModalData, ProgressStep};
use dessen_ui::status::Status;

#[derive(Clone, Debug)]
pub enum Msg {
    UpdateAll,
    CheckAll,
    OpenBook(usize),
    Update,
    Check,
    OpenReader,
    Key(Key),
    Swipe(SwipeDir),
    Init,
    JobStep,
    LoadCover,
    ReopenBack,
    OpenReopenBook,
}

fn job_notice(result: Result<String, JobError>) -> String {
    match result {
        Ok(message) => message,
        Err(JobError::Cancelled) => "Cancelled".into(),
        Err(JobError::Message(error)) => format!("Error: {error}"),
    }
}

fn actual_path(book: &Book) -> String {
    sys::resolve_book_path(book.folder(), &book.file)
}

fn card_for(book: &Book) -> CardData {
    let subtitle = if book.author.is_empty() {
        book.source_label().to_string()
    } else {
        format!("{} · {}", book.author, book.source_label())
    };
    let mut meta = format!(
        "{} {} · {} online",
        book.chapters,
        if book.chapters == 1 {
            "chapter"
        } else {
            "chapters"
        },
        book.online
    );
    if book.new_count > 0 {
        meta = format!("{meta} · +{} new", book.new_count);
    }
    CardData {
        title: book.display_title().to_string(),
        subtitle,
        meta,
    }
}

fn detail_for(book: &Book) -> BookDetail {
    let path = actual_path(book);
    let pending = progress_restore::has_pending(&path);
    let range = book.range.map(|r| {
        format!(
            "{}–{}",
            r.from,
            r.to.map_or_else(|| "latest".to_string(), |t| t.to_string())
        )
    });
    BookDetail {
        id: book.id.clone(),
        title: book.title.clone(),
        author: book.author.clone(),
        source: book.source_label().to_string(),
        status: book.status.clone(),
        site_title: book.site_title.clone(),
        chapters: book.chapters,
        online: book.online,
        file: book.file.clone(),
        path,
        range,
        custom_title: book.custom_title.is_some(),
        custom_cover: book.custom_cover,
        new_count: book.new_count,
        pending,
        size: book.size,
    }
}

pub struct WebNovelScreen {
    session: &'static Session,
    status: Status,
    inset_top: i32,
    screen_w: i32,
    screen_h: i32,
    books: Vec<Book>,
    cards: Vec<CardData>,
    covers: Vec<Option<Cover>>,
    cover_tried: Vec<bool>,
    page_start: usize,
    focus: usize,
    book_return_focus: usize,
    in_book: bool,
    book_id: String,
    detail: Option<BookDetail>,
    book_cover: Option<Cover>,
    book_cover_tried: bool,
    loading: bool,
    job: Option<jobs::Job>,
    notice: String,
}

impl WebNovelScreen {
    pub fn new(session: &'static Session) -> WebNovelScreen {
        let size = Renderer::screen_size();
        let inset_top = device::inset_top();
        let clock = device::load_clock();
        let status = device::load_status(clock);
        let screen = WebNovelScreen {
            session,
            status,
            inset_top,
            screen_w: size.width.max(0),
            screen_h: size.height.max(0),
            books: Vec::new(),
            cards: Vec::new(),
            covers: Vec::new(),
            cover_tried: Vec::new(),
            page_start: 0,
            focus: 0,
            book_return_focus: 0,
            in_book: false,
            book_id: String::new(),
            detail: None,
            book_cover: None,
            book_cover_tried: false,
            loading: true,
            job: None,
            notice: session.notice.borrow().clone(),
        };
        #[cfg(feature = "inspect")]
        let screen = {
            let mut screen = screen;
            screen.finish_loading();
            screen
        };
        screen
    }

    fn finish_loading(&mut self) {
        sys::write_device_json();
        self.session.load_library();
        let startup = progress_restore::startup_restore();
        if !startup.notice.is_empty() {
            self.session.set_notice(startup.notice);
        }
        self.notice = self.session.notice.borrow().clone();
        self.loading = false;
        self.reload_books();
        if let Some(path) = startup.reopen {
            sys::open_book(&path);
        }
    }

    fn capacity(&self) -> usize {
        crate::views::library_capacity(self.screen_h, self.inset_top)
    }

    fn reload_books(&mut self) {
        self.books = self.session.library.borrow().books.clone();
        self.cards = self.books.iter().map(card_for).collect();
        self.covers = vec![None; self.books.len()];
        self.cover_tried = vec![false; self.books.len()];
        if self.books.is_empty() {
            self.page_start = 0;
            self.focus = 0;
        } else {
            let max_start =
                ((self.books.len().saturating_sub(1)) / self.capacity()) * self.capacity();
            if self.page_start > max_start {
                self.page_start = max_start;
            }
            let max_focus = 2 + self.books.len() - 1;
            if self.focus > max_focus {
                self.focus = max_focus;
            }
        }
        #[cfg(feature = "inspect")]
        self.load_visible_covers();
    }

    #[cfg(feature = "inspect")]
    fn load_visible_covers(&mut self) {
        let cap = self.capacity();
        let end = (self.page_start + cap).min(self.books.len());
        for index in self.page_start..end {
            if !self.cover_tried[index] {
                self.cover_tried[index] = true;
                let path = actual_path(&self.books[index]);
                let size = self.books[index].size;
                self.covers[index] = device::load_cover_cached(&path, crate::views::COVER_H, size);
            }
        }
    }

    fn load_next_cover(&mut self) {
        let cap = self.capacity();
        let end = (self.page_start + cap).min(self.books.len());
        for index in self.page_start..end {
            if !self.cover_tried[index] {
                self.cover_tried[index] = true;
                let path = actual_path(&self.books[index]);
                let size = self.books[index].size;
                self.covers[index] = device::load_cover_cached(&path, crate::views::COVER_H, size);
                return;
            }
        }
    }

    fn cover_pending(&self) -> bool {
        if self.in_book {
            return self.detail.is_some() && !self.book_cover_tried;
        }
        let cap = self.capacity();
        let end = (self.page_start + cap).min(self.books.len());
        (self.page_start..end).any(|index| !self.cover_tried[index])
    }

    fn refresh_detail(&mut self) {
        let book = self.session.library.borrow().find(&self.book_id).cloned();
        if let Some(book) = book {
            self.detail = Some(book_detail(&book));
        } else {
            self.detail = None;
            self.in_book = false;
        }
    }

    fn open_book(&mut self, index: usize) {
        let Some(book) = self.books.get(index).cloned() else {
            return;
        };
        self.book_id = book.id.clone();
        self.in_book = true;
        self.book_return_focus = index;
        self.focus = 0;
        self.notice.clear();
        self.session.set_notice("");
        self.detail = Some(detail_for(&book));
        self.book_cover_tried = false;
        self.book_cover = None;
        #[cfg(feature = "inspect")]
        self.load_book_cover();
    }

    fn load_book_cover(&mut self) {
        if self.book_cover_tried {
            return;
        }
        self.book_cover_tried = true;
        if let Some(detail) = &self.detail {
            let height = if self.screen_h >= 620 { 144 } else { 104 };
            self.book_cover = device::load_cover_cached(&detail.path, height, detail.size);
        }
    }

    fn back(&mut self) {
        if self.loading {
            dismiss();
        } else if self.in_book {
            self.in_book = false;
            self.detail = None;
            self.book_cover = None;
            self.book_cover_tried = false;
            self.reload_books();
            self.focus = (2 + self.book_return_focus).min(self.focus_max());
            if self.focus >= 2 {
                let index = self.focus - 2;
                let cap = self.capacity();
                if index < self.page_start {
                    self.page_start = index;
                } else if index >= self.page_start + cap {
                    self.page_start = index + 1 - cap;
                }
            }
            #[cfg(feature = "inspect")]
            self.load_visible_covers();
            self.notice.clear();
            self.session.set_notice("");
        } else {
            dismiss();
        }
    }

    fn focus_max(&self) -> usize {
        if self.in_book {
            2
        } else {
            1 + usize::from(!self.books.is_empty()) + self.books.len().saturating_sub(1)
        }
    }

    fn move_focus(&mut self, delta: isize) {
        let max = self.focus_max();
        let next = (self.focus as isize + delta).clamp(0, max as isize) as usize;
        self.focus = next;
        if !self.in_book && self.focus >= 2 {
            let index = self.focus - 2;
            let cap = self.capacity();
            if index < self.page_start {
                self.page_start = index;
            } else if index >= self.page_start + cap {
                self.page_start = index + 1 - cap;
            }
            #[cfg(feature = "inspect")]
            self.load_visible_covers();
        }
    }

    fn page(&mut self, forward: bool) {
        if self.in_book || self.books.is_empty() {
            return;
        }
        let cap = self.capacity();
        let max_start = ((self.books.len().saturating_sub(1)) / cap) * cap;
        let next = if forward {
            (self.page_start + cap).min(max_start)
        } else {
            self.page_start.saturating_sub(cap)
        };
        if next != self.page_start {
            self.page_start = next;
            self.focus = 2 + self.page_start;
            #[cfg(feature = "inspect")]
            self.load_visible_covers();
        }
    }

    fn start_job(&mut self, job: jobs::Job) {
        self.job = Some(job);
        self.notice.clear();
        self.session.set_notice("");
    }

    fn run_update_all(&mut self) {
        self.start_job(jobs::Job::update_all(self.session));
    }

    fn run_check_all(&mut self) {
        self.start_job(jobs::Job::check_all(self.session));
    }

    fn run_update(&mut self) {
        self.start_job(jobs::Job::update_book(self.session, &self.book_id));
    }

    fn run_check(&mut self) {
        self.start_job(jobs::Job::check_book(self.session, &self.book_id));
    }

    fn after_job(&mut self) {
        self.session.set_notice(self.notice.clone());
        if self.in_book {
            self.refresh_detail();
        } else {
            // Preserve covers for unchanged books while refreshing metadata.
            let old_books = core::mem::take(&mut self.books);
            let old_covers = core::mem::take(&mut self.covers);
            let old_tried = core::mem::take(&mut self.cover_tried);
            self.books = self.session.library.borrow().books.clone();
            self.cards = self.books.iter().map(card_for).collect();
            self.covers = vec![None; self.books.len()];
            self.cover_tried = vec![false; self.books.len()];
            for (index, book) in self.books.iter().enumerate() {
                if let Some(prev) = old_books.iter().position(|b| b.id == book.id) {
                    self.covers[index] = old_covers.get(prev).cloned().flatten();
                    self.cover_tried[index] = *old_tried.get(prev).unwrap_or(&false);
                }
            }
            self.page_start = 0;
            self.focus = 0;
        }
    }

    fn activate_focus(&mut self) {
        if self.in_book {
            match self.focus {
                0 => self.run_update(),
                1 => self.run_check(),
                _ => jobs::open_in_reader(self.session, &self.book_id),
            }
        } else {
            match self.focus {
                0 => self.run_update_all(),
                1 => self.run_check_all(),
                _ => self.open_book(self.focus - 2),
            }
        }
    }

    fn handle_key(&mut self, key: Key) {
        match key {
            Key::Back => self.back(),
            Key::Up | Key::Left => self.move_focus(-1),
            Key::Down | Key::Right => self.move_focus(1),
            Key::PageBack => self.page(false),
            Key::PageForward => self.page(true),
            Key::Confirm => self.activate_focus(),
            _ => {}
        }
    }
}

fn book_detail(book: &Book) -> BookDetail {
    detail_for(book)
}

impl Screen for WebNovelScreen {
    type Message = Msg;

    fn title(&self) -> Option<&'static str> {
        Some("Webnovels Reloaded")
    }

    fn body(&self) -> impl View<Msg> {
        if let Some(job) = &self.job {
            let p = job.progress();
            return xpui::Either::First(ProgressModal {
                data: ProgressModalData {
                    operation: p.operation,
                    step: (p.book_total > 1).then_some(ProgressStep {
                        label: "Book",
                        index: p.book_index,
                        total: p.book_total,
                    }),
                    title: &p.title,
                    stage: &p.stage,
                    percent: Some(p.percent),
                },
                measured: Size::ZERO,
            });
        }
        xpui::Either::Second(if self.loading {
            xpui::Either::First(SkeletonView {
                status: &self.status,
                inset_top: self.inset_top,
                measured: Size::ZERO,
            })
        } else {
            xpui::Either::Second(
                if self.in_book
                    && let Some(detail) = &self.detail
                {
                    xpui::Either::First(BookView {
                        status: &self.status,
                        inset_top: self.inset_top,
                        notice: &self.notice,
                        book: detail,
                        cover: self.book_cover.as_ref(),
                        cover_loading: !self.book_cover_tried,
                        focus: self.focus,
                        measured: Size::ZERO,
                    })
                } else {
                    xpui::Either::Second(LibraryView {
                        status: &self.status,
                        inset_top: self.inset_top,
                        notice: &self.notice,
                        cards: &self.cards,
                        covers: &self.covers,
                        cover_tried: &self.cover_tried,
                        page_start: self.page_start,
                        focus: self.focus,
                        measured: Size::ZERO,
                    })
                },
            )
        })
    }

    fn tick(&self) -> Option<Msg> {
        if self.job.as_ref().is_some_and(|job| !job.is_done()) {
            return Some(Msg::JobStep);
        }
        if self.loading {
            return Some(Msg::Init);
        }
        self.cover_pending().then_some(Msg::LoadCover)
    }

    fn update(&mut self, message: Msg) {
        if self.job.is_some() && !matches!(&message, Msg::JobStep) {
            return;
        }
        match message {
            Msg::Init => self.finish_loading(),
            Msg::JobStep => {
                if let Some(job) = self.job.as_mut() {
                    job.step();
                    if job.is_done() {
                        let job = self.job.take().unwrap();
                        let result = job.finish();
                        self.notice = job_notice(result);
                        self.after_job();
                    }
                }
            }
            Msg::UpdateAll => self.run_update_all(),
            Msg::CheckAll => self.run_check_all(),
            Msg::OpenBook(index) => self.open_book(index),
            Msg::Update => self.run_update(),
            Msg::Check => self.run_check(),
            Msg::OpenReader => jobs::open_in_reader(self.session, &self.book_id),
            Msg::Key(key) => self.handle_key(key),
            Msg::Swipe(dir) => match dir {
                SwipeDir::Up => self.page(true),
                SwipeDir::Down => self.page(false),
                _ => {}
            },
            Msg::LoadCover => {
                if self.in_book {
                    self.load_book_cover();
                } else {
                    self.load_next_cover();
                }
            }
            _ => {}
        }
    }

    fn on_key(&self, key: Key) -> Option<Msg> {
        if self.job.is_some() {
            return None;
        }
        Some(Msg::Key(key))
    }

    fn on_swipe(&self, direction: SwipeDir) -> Option<Msg> {
        if self.job.is_some() {
            return None;
        }
        Some(Msg::Swipe(direction))
    }
}

pub struct ReopenScreen {
    path: String,
    status: Status,
    inset_top: i32,
    fired: Cell<bool>,
}

impl ReopenScreen {
    pub fn new(path: String) -> ReopenScreen {
        let inset_top = device::inset_top();
        let clock = device::load_clock();
        let status = device::load_status(clock);
        ReopenScreen {
            path,
            status,
            inset_top,
            fired: Cell::new(false),
        }
    }
}

impl Screen for ReopenScreen {
    type Message = Msg;

    fn title(&self) -> Option<&'static str> {
        Some("Webnovels Reloaded")
    }

    fn body(&self) -> impl View<Msg> {
        ReopenView {
            status: &self.status,
            inset_top: self.inset_top,
            path: &self.path,
            measured: Size::ZERO,
        }
    }

    fn tick(&self) -> Option<Msg> {
        if self.fired.replace(true) {
            None
        } else {
            Some(Msg::OpenReopenBook)
        }
    }

    fn update(&mut self, message: Msg) {
        match message {
            Msg::OpenReopenBook => sys::open_book(&self.path),
            Msg::ReopenBack | Msg::Key(Key::Back) => dismiss(),
            _ => {}
        }
    }

    fn on_key(&self, key: Key) -> Option<Msg> {
        Some(Msg::Key(key))
    }
}
