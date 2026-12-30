//! RoundedRaff-styled views for Web Novel Updater: shared status strip and
//! back/title/rule header, book cards with covers and wrapped text, and a
//! book detail page with prominent/bordered actions.

use alloc::string::{String, ToString};
use xpui::{
    Font, Ink, InputMask, Interactions, Node, Point, Rect, Renderer, Seal, Shape, Size, Trigger,
    View,
};

use crate::device::Cover;
use crate::wrap::{ELLIPSIS, TwoLines, wrap_two_lines};
use dessen_ui::geometry::{RectI, rect, rect_i};
use dessen_ui::glyph::outline_rounded;
use dessen_ui::header::{HeaderGeometry, draw_header, header_layout};
use dessen_ui::status::Status;

pub const MARGIN: i32 = 20;
pub const CARD_H: i32 = 132;
pub const CARD_GAP: i32 = 6;
pub const CARD_RADIUS: i32 = 20;
pub const CARD_PAD: i32 = 12;
pub const COVER_H: i32 = 96;
pub const COVER_W: i32 = 72;
pub const BUTTON_H: i32 = 48;
pub const BUTTON_RADIUS: i32 = 20;

#[derive(Clone, Debug, Default)]
pub struct CardData {
    pub title: String,
    pub subtitle: String,
    pub meta: String,
}

fn body_lh() -> i32 {
    Font::ui().line_height().max(1)
}

fn small_lh() -> i32 {
    Font::ui_small().line_height().max(1)
}

pub fn library_capacity(screen_h: i32, inset_top: i32) -> usize {
    let top = header_layout(
        480,
        inset_top,
        Font::ui().bold().text_width("Web Novel Updater"),
        body_lh(),
    )
    .content_top;
    let list_top = top + BUTTON_H + 10;
    let notice_h = small_lh() * 2 + 6;
    let list_bottom = (screen_h - 8 - notice_h).max(list_top);
    let list_h = (list_bottom - list_top).max(0);
    (((list_h + CARD_GAP) / (CARD_H + CARD_GAP)).max(1)) as usize
}

fn wrap(text: &str, max_w: i32, font: Font) -> TwoLines {
    wrap_two_lines(text, max_w, |line| font.text_width(line))
}

fn draw_wrapped(
    origin: Point,
    max_w: i32,
    font: Font,
    line_h: i32,
    text: &str,
    wrap: TwoLines,
    ink: Ink,
) {
    if max_w <= 0 || text.is_empty() {
        return;
    }
    if wrap.lines == 0 {
        Renderer::draw_truncated(Point::new(origin.x, origin.y), text, font, max_w, ink);
        return;
    }
    let first = wrap.first(text);
    if !first.is_empty() {
        Renderer::draw_truncated(Point::new(origin.x, origin.y), first, font, max_w, ink);
    }
    if wrap.lines >= 2 {
        let y2 = origin.y + line_h;
        let second = wrap.second(text);
        let second_w = font.text_width(second);
        if wrap.truncated {
            let ell_w = font.text_width(ELLIPSIS);
            let ell_x = origin.x + second_w.min(max_w);
            if !second.is_empty() && second_w <= max_w {
                Renderer::draw_truncated(Point::new(origin.x, y2), second, font, max_w, ink);
            }
            let room = (origin.x + max_w - ell_x).max(0);
            if room > 0 && ell_w <= room {
                Renderer::draw_truncated(Point::new(ell_x, y2), ELLIPSIS, font, room, ink);
            }
        } else if !second.is_empty() {
            Renderer::draw_truncated(Point::new(origin.x, y2), second, font, max_w, ink);
        }
    }
}

fn draw_button(rect: Rect, label: &str, focused: bool) {
    let font = Font::ui().bold();
    let ink = if focused { Ink::White } else { Ink::Black };
    if focused {
        Renderer::fill_shape(rect, Shape::Rounded(BUTTON_RADIUS), Ink::Black);
    } else {
        Renderer::stroke_shape(rect, Shape::Rounded(BUTTON_RADIUS), 2, Ink::Black);
    }
    let room = (rect.width() - 16).max(0);
    let w = font.text_width(label).min(room);
    let x = rect.x() + (rect.width() - w) / 2;
    let y = rect.y() + (rect.height() - font.line_height()).max(0) / 2;
    Renderer::draw_truncated(Point::new(x, y), label, font, room, ink);
    xpui::describe!(
        "button",
        rect,
        label,
        "style" => if focused { "prominent" } else { "bordered" }
    );
}

fn draw_footer(origin: Point, screen_w: i32, screen_h: i32, notice: &str) {
    let small = Font::ui_small();
    let line_h = small.line_height().max(1);
    if notice.is_empty() {
        return;
    }
    let top = screen_h - 8 - (line_h * 2 + 6);
    let x = origin.x + MARGIN;
    let w = (screen_w - 2 * MARGIN).max(0);
    let wrap = wrap(notice, w, small);
    draw_wrapped(
        Point::new(x, origin.y + top + 2),
        w,
        small,
        line_h,
        notice,
        wrap,
        Ink::Black,
    );
}

fn draw_cover(rect: Rect, cover: Option<&Cover>, selected: bool, loading: bool) {
    if rect.width() <= 0 || rect.height() <= 0 {
        return;
    }
    xpui::describe!(
        "image",
        rect,
        "Cover",
        "state" => if cover.is_some() { "ready" } else { "placeholder" }
    );
    Renderer::fill_shape(rect, Shape::Rounded(8), Ink::White);
    if let Some(cover) = cover {
        let x = rect.x() + (rect.width() - cover.width).max(0) / 2;
        let y = rect.y() + (rect.height() - cover.height).max(0) / 2;
        Renderer::draw_image(
            Point::new(x, y),
            &cover.data,
            Size::new(cover.width, cover.height),
        );
    } else {
        let small = Font::ui_small();
        let label = if loading { "Loading" } else { "No cover" };
        let w = small.text_width(label).min((rect.width() - 8).max(0));
        let x = rect.x() + (rect.width() - w).max(0) / 2;
        let y = rect.y() + (rect.height() - small.line_height()).max(0) / 2;
        Renderer::draw_truncated(
            Point::new(x, y),
            label,
            small,
            (rect.width() - 8).max(0),
            Ink::Black,
        );
    }
    Renderer::stroke_shape(
        rect,
        Shape::Rounded(8),
        2,
        if selected { Ink::White } else { Ink::Black },
    );
}

pub struct LibraryView<'a> {
    pub status: &'a Status,
    pub inset_top: i32,
    pub notice: &'a str,
    pub cards: &'a [CardData],
    pub covers: &'a [Option<Cover>],
    pub cover_tried: &'a [bool],
    pub page_start: usize,
    pub focus: usize,
    pub measured: Size,
}

struct LibraryLayout {
    full: Rect,
    header: HeaderGeometry,
    update_all: Rect,
    check_all: Rect,
    cards: Rect,
}

impl LibraryView<'_> {
    fn layout(&self, origin: Point) -> LibraryLayout {
        let w = self.measured.width.max(0);
        let h = self.measured.height.max(0);
        let full = Rect::new(origin.x, origin.y, w, h);
        let title_w = Font::ui().bold().text_width("Web Novel Updater");
        let mut header = header_layout(w, self.inset_top, title_w, body_lh());
        header.status = shift(header.status, origin);
        header.header = shift(header.header, origin);
        header.arrow = shift(header.arrow, origin);
        header.back_target = shift(header.back_target, origin);
        header.title = shift(header.title, origin);
        header.trailing = shift(header.trailing, origin);
        header.rule = shift(header.rule, origin);
        header.content_top += origin.y;
        let content_x = origin.x + MARGIN;
        let content_w = (w - 2 * MARGIN).max(0);
        let gap = 8;
        let btn_w = ((content_w - gap) / 2).max(0);
        let btn_y = header.content_top;
        let update_all = Rect::new(content_x, btn_y, btn_w, BUTTON_H);
        let check_all = Rect::new(
            content_x + btn_w + gap,
            btn_y,
            content_w - btn_w - gap,
            BUTTON_H,
        );
        let list_top = btn_y + BUTTON_H + 10;
        let notice_h = small_lh() * 2 + 6;
        let list_bottom = (origin.y + h - 8 - notice_h).max(list_top);
        let cards = Rect::new(
            content_x,
            list_top,
            content_w,
            (list_bottom - list_top).max(0),
        );
        LibraryLayout {
            full,
            header,
            update_all,
            check_all,
            cards,
        }
    }
}

fn shift(r: RectI, origin: Point) -> RectI {
    RectI::new(r.x + origin.x, r.y + origin.y, r.w, r.h)
}

impl Node<crate::screens::Msg> for LibraryView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        Renderer::fill_shape(layout.full, Shape::Rect, Ink::White);
        draw_header(&layout.header, self.status, "Web Novel Updater");
        draw_button(layout.update_all, "Update all", self.focus == 0);
        draw_button(layout.check_all, "Check all", self.focus == 1);

        if self.cards.is_empty() {
            let small = Font::ui_small();
            let card = layout.cards;
            outline_rounded(
                rect_i(card.x(), card.y(), card.width(), card.height().min(180)),
                CARD_RADIUS,
                2,
                Ink::Black,
                Ink::White,
            );
            let title = "No books yet";
            let lines = [
                "Download books with the Web Novels card in",
                "CrossPoint's File Transfer page, then update here.",
            ];
            let title_font = Font::ui().bold();
            let w = (card.width() - 32).max(0);
            let total = title_font.line_height() + 8 + small.line_height() * lines.len() as i32;
            let mut y = card.y() + (card.height().min(180) - total).max(0) / 2;
            let tw = title_font.text_width(title).min(w);
            Renderer::draw_truncated(
                Point::new(card.x() + (card.width() - tw) / 2, y),
                title,
                title_font,
                w,
                Ink::Black,
            );
            y += title_font.line_height() + 8;
            for line in lines {
                let lw = small.text_width(line).min(w);
                Renderer::draw_truncated(
                    Point::new(card.x() + (card.width() - lw) / 2, y),
                    line,
                    small,
                    w,
                    Ink::Black,
                );
                y += small.line_height().max(1);
            }
        } else {
            let capacity =
                ((layout.cards.height() + CARD_GAP) / (CARD_H + CARD_GAP)).max(1) as usize;
            let start = self.page_start.min(self.cards.len());
            let mut y = layout.cards.y();
            for (offset, index) in (start..self.cards.len()).take(capacity).enumerate() {
                let card = &self.cards[index];
                let focused = self.focus == 2 + index;
                let rect = Rect::new(layout.cards.x(), y, layout.cards.width(), CARD_H);
                let ink = if focused { Ink::White } else { Ink::Black };
                if focused {
                    Renderer::fill_shape(rect, Shape::Rounded(CARD_RADIUS), Ink::Black);
                    xpui::describe!("selected", rect, "");
                } else {
                    outline_rounded(
                        rect_i(rect.x(), rect.y(), rect.width(), rect.height()),
                        CARD_RADIUS,
                        2,
                        Ink::Black,
                        Ink::White,
                    );
                }
                let cover_rect = Rect::new(
                    rect.x() + CARD_PAD,
                    rect.y() + (CARD_H - COVER_H) / 2,
                    COVER_W,
                    COVER_H,
                );
                draw_cover(
                    cover_rect,
                    self.covers.get(index).and_then(|c| c.as_ref()),
                    focused,
                    !self.cover_tried.get(index).copied().unwrap_or(true),
                );
                let text_x = cover_rect.right() + 12;
                let text_w = (rect.right() - CARD_PAD - text_x).max(0);
                let title_font = Font::ui().bold();
                let small = Font::ui_small();
                let small_bold = small.bold();
                let title_wrap = wrap(&card.title, text_w, title_font);
                let sub_wrap = wrap(&card.subtitle, text_w, small);
                let title_h = body_lh() * i32::from(title_wrap.lines.max(1));
                let sub_h = small_lh() * i32::from(sub_wrap.lines.max(1));
                let block_h = title_h + 2 + sub_h + 2 + small_lh();
                let mut ty = rect.y() + (CARD_H - block_h).max(0) / 2;
                draw_wrapped(
                    Point::new(text_x, ty),
                    text_w,
                    title_font,
                    body_lh(),
                    &card.title,
                    title_wrap,
                    ink,
                );
                ty += title_h + 2;
                draw_wrapped(
                    Point::new(text_x, ty),
                    text_w,
                    small,
                    small_lh(),
                    &card.subtitle,
                    sub_wrap,
                    ink,
                );
                ty += sub_h + 2;
                Renderer::draw_truncated(
                    Point::new(text_x, ty),
                    &card.meta,
                    small_bold,
                    text_w,
                    ink,
                );
                xpui::describe!(
                    "row",
                    rect,
                    card.title.as_str(),
                    "subtitle" => card.subtitle.as_str(),
                    "meta" => card.meta.as_str(),
                    "selected" => if focused { "yes" } else { "no" }
                );
                y += CARD_H + CARD_GAP;
                let _ = offset;
                if y + CARD_H > layout.cards.bottom() {
                    break;
                }
            }
        }
        draw_footer(
            origin,
            layout.full.width(),
            layout.full.height(),
            self.notice,
        );
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<crate::screens::Msg>) {
        use crate::screens::Msg;
        let layout = self.layout(origin);
        out.declare(
            rect(layout.header.back_target),
            InputMask::TAP,
            Trigger::Back,
        );
        out.declare(
            layout.update_all,
            InputMask::TAP,
            Trigger::Message(Msg::UpdateAll),
        );
        out.declare(
            layout.check_all,
            InputMask::TAP,
            Trigger::Message(Msg::CheckAll),
        );
        if self.cards.is_empty() {
            return;
        }
        let capacity = ((layout.cards.height() + CARD_GAP) / (CARD_H + CARD_GAP)).max(1) as usize;
        let start = self.page_start.min(self.cards.len());
        let mut y = layout.cards.y();
        for index in start..self.cards.len().min(start + capacity) {
            let rect = Rect::new(layout.cards.x(), y, layout.cards.width(), CARD_H);
            out.declare(rect, InputMask::TAP, Trigger::Message(Msg::OpenBook(index)));
            y += CARD_H + CARD_GAP;
        }
    }
}

impl View<crate::screens::Msg> for LibraryView<'_> {
    fn body(self) -> impl View<crate::screens::Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<crate::screens::Msg> {
        self
    }
}

pub struct BookDetail {
    pub id: String,
    pub title: String,
    pub author: String,
    pub source: String,
    pub status: String,
    pub site_title: String,
    pub chapters: u32,
    pub online: u32,
    pub file: String,
    pub path: String,
    pub range: Option<String>,
    pub custom_title: bool,
    pub custom_cover: bool,
    pub new_count: u32,
    pub pending: bool,
    pub size: u32,
}

pub struct BookView<'a> {
    pub status: &'a Status,
    pub inset_top: i32,
    pub notice: &'a str,
    pub book: &'a BookDetail,
    pub cover: Option<&'a Cover>,
    pub cover_loading: bool,
    pub focus: usize,
    pub measured: Size,
}

struct BookLayout {
    full: Rect,
    header: HeaderGeometry,
    cover: Rect,
    info: Rect,
    details: Rect,
    update: Rect,
    check: Rect,
    open: Rect,
}

impl BookView<'_> {
    fn layout(&self, origin: Point) -> BookLayout {
        let w = self.measured.width.max(0);
        let h = self.measured.height.max(0);
        let full = Rect::new(origin.x, origin.y, w, h);
        let title_w = Font::ui().bold().text_width("Book");
        let mut header = header_layout(w, self.inset_top, title_w, body_lh());
        header.status = shift(header.status, origin);
        header.header = shift(header.header, origin);
        header.arrow = shift(header.arrow, origin);
        header.back_target = shift(header.back_target, origin);
        header.title = shift(header.title, origin);
        header.trailing = shift(header.trailing, origin);
        header.rule = shift(header.rule, origin);
        header.content_top += origin.y;
        let content_x = origin.x + MARGIN;
        let content_w = (w - 2 * MARGIN).max(0);
        let cover_h = if h >= 620 { 144 } else { 104 };
        let cover_w = cover_h * 3 / 4;
        let cover = Rect::new(content_x, header.content_top, cover_w, cover_h);
        let info_x = cover.right() + 14;
        let info = Rect::new(
            info_x,
            header.content_top,
            (content_x + content_w - info_x).max(0),
            cover_h,
        );
        let notice_h = small_lh() * 2 + 6;
        let notice_top = origin.y + h - 8 - notice_h;
        let open = Rect::new(content_x, notice_top - 8 - BUTTON_H, content_w, BUTTON_H);
        let gap = 8;
        let btn_w = ((content_w - gap) / 2).max(0);
        let btn_y = open.y() - gap - BUTTON_H;
        let update = Rect::new(content_x, btn_y, btn_w, BUTTON_H);
        let check = Rect::new(
            content_x + btn_w + gap,
            btn_y,
            content_w - btn_w - gap,
            BUTTON_H,
        );
        let details_top = header.content_top + cover_h + 12;
        let details = Rect::new(
            content_x,
            details_top,
            content_w,
            (btn_y - 8 - details_top).max(0),
        );
        BookLayout {
            full,
            header,
            cover,
            info,
            details,
            update,
            check,
            open,
        }
    }
}

impl Node<crate::screens::Msg> for BookView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }

    fn size(&self) -> Size {
        self.measured
    }

    fn render(&self, origin: Point) {
        let layout = self.layout(origin);
        Renderer::fill_shape(layout.full, Shape::Rect, Ink::White);
        draw_header(&layout.header, self.status, "Book");
        draw_cover(layout.cover, self.cover, false, self.cover_loading);

        let body_font = Font::ui().bold();
        let small = Font::ui_small();
        let small_bold = small.bold();
        let info = layout.info;
        let mut y = info.y();
        let title_wrap = wrap(&self.book.title, info.width(), body_font);
        draw_wrapped(
            Point::new(info.x(), y),
            info.width(),
            body_font,
            body_lh(),
            &self.book.title,
            title_wrap,
            Ink::Black,
        );
        y += body_lh() * i32::from(title_wrap.lines.max(1)) + 2;
        let author_line = if self.book.author.is_empty() {
            self.book.source.clone()
        } else {
            alloc::format!("{} · {}", self.book.author, self.book.source)
        };
        let author_wrap = wrap(&author_line, info.width(), small);
        draw_wrapped(
            Point::new(info.x(), y),
            info.width(),
            small,
            small_lh(),
            &author_line,
            author_wrap,
            Ink::Black,
        );
        y += small_lh() * i32::from(author_wrap.lines.max(1)) + 2;
        if self.book.custom_title && self.book.site_title != self.book.title {
            let site = alloc::format!("Site title: {}", self.book.site_title);
            let site_wrap = wrap(&site, info.width(), small);
            draw_wrapped(
                Point::new(info.x(), y),
                info.width(),
                small,
                small_lh(),
                &site,
                site_wrap,
                Ink::Black,
            );
            y += small_lh() * i32::from(site_wrap.lines.max(1)) + 2;
        }
        let status_line = alloc::format!("{} · {} online", self.book.status, self.book.online);
        Renderer::draw_truncated(
            Point::new(info.x(), y),
            &status_line,
            small_bold,
            info.width(),
            Ink::Black,
        );

        // Details block: starts below both the cover and the wrapped info
        // block, and is clipped above the bottom actions so long titles or
        // authors never overlap it.
        let info_bottom = y + small_bold.line_height();
        let details_top = layout.cover.bottom().max(info_bottom) + 12;
        let details_bottom = layout.update.y() - 8;
        let details = Rect::new(
            layout.details.x(),
            details_top,
            layout.details.width(),
            (details_bottom - details_top).max(0),
        );
        Renderer::clip(details);
        let mut dy = details.y();
        let line = |text: &String, dy: &mut i32| {
            let wrap = wrap(text, details.width(), small);
            draw_wrapped(
                Point::new(details.x(), *dy),
                details.width(),
                small,
                small_lh(),
                text,
                wrap,
                Ink::Black,
            );
            *dy += small_lh() * i32::from(wrap.lines.max(1)) + 2;
        };
        line(
            &alloc::format!(
                "In book: {} {} · {}",
                self.book.chapters,
                if self.book.chapters == 1 {
                    "chapter"
                } else {
                    "chapters"
                },
                self.book.file
            ),
            &mut dy,
        );
        line(
            &if self.book.custom_cover {
                "Cover: your custom cover (kept on update)".into()
            } else {
                "Cover: site/generated cover (kept on update)".into()
            },
            &mut dy,
        );
        if let Some(range) = &self.book.range {
            line(&alloc::format!("Range: {range}"), &mut dy);
        }
        line(&alloc::format!("Path: {}", self.book.path), &mut dy);
        if self.book.new_count > 0 {
            line(
                &alloc::format!(
                    "{} new {} found",
                    self.book.new_count,
                    if self.book.new_count == 1 {
                        "chapter"
                    } else {
                        "chapters"
                    }
                ),
                &mut dy,
            );
        }
        if self.book.pending {
            let pending =
                String::from("Position pending: open the book once, then reopen the app.");
            let wrap_p = wrap(&pending, details.width(), small_bold);
            draw_wrapped(
                Point::new(details.x(), dy),
                details.width(),
                small_bold,
                small_lh(),
                &pending,
                wrap_p,
                Ink::Black,
            );
        }
        Renderer::clear_clip();

        draw_button(layout.update, "Update", self.focus == 0);
        draw_button(layout.check, "Check", self.focus == 1);
        draw_button(layout.open, "Open in reader", self.focus == 2);
        draw_footer(
            origin,
            layout.full.width(),
            layout.full.height(),
            self.notice,
        );
    }

    fn interactions(&mut self, origin: Point, out: &mut Interactions<crate::screens::Msg>) {
        use crate::screens::Msg;
        let layout = self.layout(origin);
        out.declare(
            rect(layout.header.back_target),
            InputMask::TAP,
            Trigger::Back,
        );
        out.declare(layout.update, InputMask::TAP, Trigger::Message(Msg::Update));
        out.declare(layout.check, InputMask::TAP, Trigger::Message(Msg::Check));
        out.declare(
            layout.open,
            InputMask::TAP,
            Trigger::Message(Msg::OpenReader),
        );
    }
}

impl View<crate::screens::Msg> for BookView<'_> {
    fn body(self) -> impl View<crate::screens::Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<crate::screens::Msg> {
        self
    }
}

pub struct ProgressModalView<'a> {
    pub progress: &'a crate::jobs::JobProgress,
    pub measured: Size,
}

impl Node<crate::screens::Msg> for ProgressModalView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }
    fn size(&self) -> Size {
        self.measured
    }
    fn render(&self, origin: Point) {
        let w = self.measured.width.max(0);
        let h = self.measured.height.max(0);
        let full = Rect::new(origin.x, origin.y, w, h);
        Renderer::scrim(full);
        let card_w = (w - 48).clamp(280, 520).min(w);
        let card_h = 248.min(h);
        let card = Rect::new(
            origin.x + (w - card_w) / 2,
            origin.y + (h - card_h) / 2,
            card_w,
            card_h,
        );
        Renderer::fill_shape(card, Shape::Rounded(20), Ink::White);
        Renderer::stroke_shape(card, Shape::Rounded(20), 2, Ink::Black);
        let pad = 24;
        let x = card.x() + pad;
        let inner_w = (card.width() - 2 * pad).max(0);
        let small = Font::ui_small();
        let small_bold = small.bold();
        let body = Font::ui().bold();
        let mut y = card.y() + 26;
        let p = self.progress;
        let eyebrow = if p.book_total > 1 {
            alloc::format!(
                "{} · Book {} of {}",
                p.operation,
                p.book_index + 1,
                p.book_total
            )
        } else {
            p.operation.to_string()
        };
        Renderer::draw_truncated(Point::new(x, y), &eyebrow, small_bold, inner_w, Ink::Black);
        y += small_lh() + 8;
        let title_wrap = wrap(&p.title, inner_w, body);
        draw_wrapped(
            Point::new(x, y),
            inner_w,
            body,
            body_lh(),
            &p.title,
            title_wrap,
            Ink::Black,
        );
        y += body_lh() * 2 + 8;
        let pct_text = alloc::format!("{}%", p.percent.min(100));
        let stage_w = (inner_w - body.text_width(&pct_text) - 12).max(0);
        Renderer::draw_truncated(Point::new(x, y), &p.stage, small_bold, stage_w, Ink::Black);
        let pct_w = body.text_width(&pct_text);
        Renderer::draw_truncated(
            Point::new(x + inner_w - pct_w, y - 6),
            &pct_text,
            body,
            inner_w,
            Ink::Black,
        );
        y += small_lh() + 14;
        let track = Rect::new(x, y, inner_w, 14);
        Renderer::fill_shape(track, Shape::Rounded(7), Ink::White);
        Renderer::stroke_shape(track, Shape::Rounded(7), 2, Ink::Black);
        let fill_w = (inner_w - 6) * i32::try_from(p.percent.min(100)).unwrap_or(100) / 100;
        if fill_w > 0 {
            Renderer::fill_shape(
                Rect::new(track.x() + 3, track.y() + 3, fill_w, 8),
                Shape::Rounded(4),
                Ink::Black,
            );
        }
        xpui::describe!(
            "progress",
            track,
            &p.stage,
            "percent" => alloc::format!("{}", p.percent.min(100)).as_str()
        );
    }
    fn interactions(&mut self, _origin: Point, _out: &mut Interactions<crate::screens::Msg>) {}
}

impl View<crate::screens::Msg> for ProgressModalView<'_> {
    fn body(self) -> impl View<crate::screens::Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<crate::screens::Msg> {
        self
    }
}

pub struct LoadingView<'a> {
    pub status: &'a Status,
    pub inset_top: i32,
    pub measured: Size,
}

impl Node<crate::screens::Msg> for LoadingView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }
    fn size(&self) -> Size {
        self.measured
    }
    fn render(&self, origin: Point) {
        let w = self.measured.width.max(0);
        let h = self.measured.height.max(0);
        Renderer::fill_shape(Rect::new(origin.x, origin.y, w, h), Shape::Rect, Ink::White);
        let title_w = Font::ui().bold().text_width("Web Novel Updater");
        let mut header = header_layout(w, self.inset_top, title_w, body_lh());
        header.status = shift(header.status, origin);
        header.header = shift(header.header, origin);
        header.arrow = shift(header.arrow, origin);
        header.back_target = shift(header.back_target, origin);
        header.title = shift(header.title, origin);
        header.trailing = shift(header.trailing, origin);
        header.rule = shift(header.rule, origin);
        header.content_top += origin.y;
        draw_header(&header, self.status, "Web Novel Updater");
        let body = Font::ui().bold();
        let small = Font::ui_small();
        let card = Rect::new(origin.x + MARGIN, header.content_top, w - 2 * MARGIN, 128);
        outline_rounded(
            rect_i(card.x(), card.y(), card.width(), card.height()),
            CARD_RADIUS,
            2,
            Ink::Black,
            Ink::White,
        );
        let heading = "Loading library…";
        let hw = body.text_width(heading).min(card.width() - 32);
        Renderer::draw_truncated(
            Point::new(card.x() + (card.width() - hw) / 2, card.y() + 34),
            heading,
            body,
            card.width() - 32,
            Ink::Black,
        );
        let sub = "/.webnovels/library.json";
        let sw = small.text_width(sub).min(card.width() - 32);
        Renderer::draw_truncated(
            Point::new(card.x() + (card.width() - sw) / 2, card.y() + 76),
            sub,
            small,
            card.width() - 32,
            Ink::Black,
        );
    }
    fn interactions(&mut self, origin: Point, out: &mut Interactions<crate::screens::Msg>) {
        let w = self.measured.width.max(0);
        let title_w = Font::ui().bold().text_width("Web Novel Updater");
        let header = header_layout(w, self.inset_top, title_w, body_lh());
        let back = shift(header.back_target, origin);
        out.declare(
            rect(back),
            InputMask::TAP,
            Trigger::Message(crate::screens::Msg::Key(xpui::Key::Back)),
        );
    }
}

impl View<crate::screens::Msg> for LoadingView<'_> {
    fn body(self) -> impl View<crate::screens::Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<crate::screens::Msg> {
        self
    }
}

pub struct ReopenView<'a> {
    pub status: &'a Status,
    pub inset_top: i32,
    pub path: &'a str,
    pub measured: Size,
}

impl Node<crate::screens::Msg> for ReopenView<'_> {
    fn measure(&mut self, available: Size) {
        self.measured = Size::new(available.width.max(0), available.height.max(0));
    }
    fn size(&self) -> Size {
        self.measured
    }
    fn render(&self, origin: Point) {
        let w = self.measured.width.max(0);
        let h = self.measured.height.max(0);
        Renderer::fill_shape(Rect::new(origin.x, origin.y, w, h), Shape::Rect, Ink::White);
        let title_w = Font::ui().bold().text_width("Web Novel Updater");
        let mut header = header_layout(w, self.inset_top, title_w, body_lh());
        header.status = shift(header.status, origin);
        header.header = shift(header.header, origin);
        header.arrow = shift(header.arrow, origin);
        header.back_target = shift(header.back_target, origin);
        header.title = shift(header.title, origin);
        header.trailing = shift(header.trailing, origin);
        header.rule = shift(header.rule, origin);
        header.content_top += origin.y;
        draw_header(&header, self.status, "Web Novel Updater");
        let body = Font::ui().bold();
        let small = Font::ui_small();
        let card = Rect::new(origin.x + MARGIN, header.content_top, w - 2 * MARGIN, 160);
        outline_rounded(
            rect_i(card.x(), card.y(), card.width(), card.height()),
            CARD_RADIUS,
            2,
            Ink::Black,
            Ink::White,
        );
        let heading = "Restoring reading position…";
        let hw = body.text_width(heading).min(card.width() - 32);
        Renderer::draw_truncated(
            Point::new(card.x() + (card.width() - hw) / 2, card.y() + 28),
            heading,
            body,
            card.width() - 32,
            Ink::Black,
        );
        let path = alloc::format!("Reopening {}", self.path);
        let wrap_path = wrap(&path, card.width() - 32, small);
        draw_wrapped(
            Point::new(card.x() + 16, card.y() + 72),
            card.width() - 32,
            small,
            small_lh(),
            &path,
            wrap_path,
            Ink::Black,
        );
        let _ = h;
    }
    fn interactions(&mut self, origin: Point, out: &mut Interactions<crate::screens::Msg>) {
        let w = self.measured.width.max(0);
        let title_w = Font::ui().bold().text_width("Web Novel Updater");
        let header = header_layout(w, self.inset_top, title_w, body_lh());
        out.declare(
            rect(RectI::new(
                header.back_target.x + origin.x,
                header.back_target.y + origin.y,
                header.back_target.w,
                header.back_target.h,
            )),
            InputMask::TAP,
            Trigger::Message(crate::screens::Msg::ReopenBack),
        );
    }
}

impl View<crate::screens::Msg> for ReopenView<'_> {
    fn body(self) -> impl View<crate::screens::Msg> {
        self
    }
    fn lower(self, _: Seal) -> impl Node<crate::screens::Msg> {
        self
    }
}
