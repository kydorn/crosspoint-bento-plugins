//! Foreground check/update jobs for books created by the CrossPoint Web
//! Novels browser plugin (`/.webnovels/library.json` and its EPUBs).
//! Everything runs on stock develop firmware: network fetches through
//! `fetch_to_sd`, EPUB rebuilt in memory and replaced with `dsn_fs_write`, and
//! reading position restored directly or via the `reader.open` event fallback.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::epub::{self, BuildInfo, ChapterRef, EpubInfo};
use crate::error::Error;
use crate::feed;
use crate::html;
use crate::library::{Book, Range};
use crate::progress_restore;
use crate::pw::{self, Num};
use crate::session::{Session, error_text};
use crate::sites::{self, OnlineChapter};
use crate::sys::{self, Fail, FileSource};
use crate::urls;
use crate::zip::{Crc32, MemorySink, StoredZip, ZipArchive};

const PW_API: &str = "https://pawchive.pw/api/v1";
const PW_PAGE: usize = 50;
const PW_MAX_PAGES: usize = 200;

#[cfg(not(feature = "inspect"))]
const EPUB_MEMORY_CAP: usize = 2_350_000;
#[cfg(feature = "inspect")]
const EPUB_MEMORY_CAP: usize = 360_000;
#[cfg(not(feature = "inspect"))]
const WORKING_RESERVE: usize = 750_000;
#[cfg(feature = "inspect")]
const WORKING_RESERVE: usize = 130_000;
const CHAPTER_MAX: usize = 1_500_000;
const FETCH_HTML_MAX: usize = 2_500_000;
const MAX_IMAGE_BYTES: usize = 2_000_000;
const PW_LIST_MAX: usize = 512 * 1024;
const PW_DETAIL_MAX: usize = 1_800_000;

#[derive(Clone, Debug)]
pub enum JobError {
    Cancelled,
    Message(String),
}

impl JobError {
    pub fn message(&self) -> String {
        match self {
            JobError::Cancelled => "Cancelled".to_string(),
            JobError::Message(text) => text.clone(),
        }
    }
}

fn fail<T>(text: impl Into<String>) -> Result<T, JobError> {
    Err(JobError::Message(text.into()))
}

impl From<Fail> for JobError {
    fn from(fail: Fail) -> JobError {
        match fail {
            Fail::Cancelled => JobError::Cancelled,
            other => JobError::Message(other.message()),
        }
    }
}

pub struct JobProgress {
    pub operation: &'static str,
    pub book_index: usize,
    pub book_total: usize,
    pub title: String,
    pub stage: String,
    pub percent: u32,
    book_base: u32,
    book_span: u32,
    phase_base: u32,
    phase_span: u32,
}

impl JobProgress {
    fn new(operation: &'static str) -> Self {
        JobProgress {
            operation,
            book_index: 0,
            book_total: 1,
            title: String::new(),
            stage: String::new(),
            percent: 0,
            book_base: 0,
            book_span: 100,
            phase_base: 0,
            phase_span: 100,
        }
    }

    fn raw(&mut self, percent: u32, stage: &str) {
        self.percent = percent.min(100);
        self.stage = stage.to_string();
    }

    fn begin_book(&mut self, index: usize, total: usize, title: &str) {
        let total = total.max(1);
        self.book_index = index;
        self.book_total = total;
        self.title = title.to_string();
        self.book_base = (index as u32).saturating_mul(100) / total as u32;
        let end = ((index + 1) as u32).saturating_mul(100) / total as u32;
        self.book_span = end.saturating_sub(self.book_base).max(1);
        self.phase_base = 0;
        self.phase_span = 100;
    }

    fn phase(&mut self, start: u32, end: u32) {
        self.phase_base = start;
        self.phase_span = end.saturating_sub(start).max(1);
    }

    fn report(&mut self, fraction: u32, stage: &str) {
        let in_book = self.phase_base + self.phase_span * fraction.min(100) / 100;
        self.percent = (self.book_base + self.book_span * in_book.min(100) / 100).min(100);
        self.stage = stage.to_string();
    }
}

fn core_err(context: &str, error: Error) -> JobError {
    JobError::Message(format!("{context}: {}", error_text(error)))
}

fn wait_wifi() -> Result<(), JobError> {
    sys::connect_wifi().map_err(JobError::from)
}

fn sh_headers<'a>(referer: &'a str) -> [(&'static str, &'a str); 2] {
    [
        (
            "Accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        ),
        ("Referer", referer),
    ]
}

/// Fetch a URL to `_fetch.tmp` in the app folder and return up to `max`
/// bytes. The temp file is deleted either way.
fn fetch_bytes(
    url: &str,
    headers: &[(&str, &str)],
    max: usize,
    progress: &mut JobProgress,
    fraction: u32,
    stage: &str,
) -> Result<Vec<u8>, JobError> {
    progress.report(fraction, stage);
    let path = sys::app_path("_fetch.tmp");
    sys::delete_file(&path);
    let result = sys::fetch_to_sd(url, "_fetch.tmp", headers);
    let out = match result {
        Ok(_) => sys::read_file_capped(&path, max).map_err(|code| {
            if code == -3 {
                JobError::Message(format!("The page was larger than the {} byte limit", max))
            } else {
                JobError::Message("Could not read the fetched page".into())
            }
        }),
        Err(error) => Err(JobError::from(error)),
    };
    sys::delete_file(&path);
    out
}

fn fetch_text(
    url: &str,
    headers: &[(&str, &str)],
    max: usize,
    progress: &mut JobProgress,
    fraction: u32,
    stage: &str,
) -> Result<String, JobError> {
    let bytes = fetch_bytes(url, headers, max, progress, fraction, stage)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

// ------------------------------------------------------------- site fetch

struct OnlineResult {
    chapters: Vec<OnlineChapter>,
    status: Option<String>,
    total: Option<u32>,
    partial: bool,
}

fn chapters_in_range(chapters: &[OnlineChapter], range: Option<Range>) -> Vec<OnlineChapter> {
    let Some(range) = range else {
        return chapters.to_vec();
    };
    let from = Num::from_int(range.from.max(1));
    if let Some(to) = range.to {
        if Num::from_int(to) < from {
            return Vec::new();
        }
    }
    let nums: Vec<Option<Num>> = chapters.iter().map(|c| pw::chapter_num(&c.title)).collect();
    let numbered = nums.iter().filter(|n| n.is_some()).count();
    let mut out = Vec::new();
    if numbered * 2 < chapters.len() {
        let first = range.from.max(1) as usize;
        let last = range
            .to
            .map_or(chapters.len(), |to| to as usize)
            .min(chapters.len());
        if first <= last {
            for index in (first - 1)..last {
                if let Some(chapter) = chapters.get(index) {
                    out.push(chapter.clone());
                }
            }
        }
        return out;
    }
    for (index, chapter) in chapters.iter().enumerate() {
        let position = Num::from_int((index + 1) as u32);
        let num = nums[index];
        let in_from = match num {
            Some(n) => n >= from,
            None => position >= from,
        };
        let in_to = match range.to {
            Some(to) => {
                let to = Num::from_int(to);
                match num {
                    Some(n) => n <= to,
                    None => position <= to,
                }
            }
            None => true,
        };
        if in_from && in_to {
            out.push(chapter.clone());
        }
    }
    out
}

fn update_can_stop_nums(nums: &[Option<Num>], range: Option<Range>) -> bool {
    let Some(range) = range else {
        return true;
    };
    let present: Vec<u32> = nums.iter().filter_map(|n| n.map(Num::floor)).collect();
    if present.is_empty() {
        return false;
    }
    let from = range.from.max(1);
    let min = *present.iter().min().unwrap_or(&0);
    let max = *present.iter().max().unwrap_or(&0);
    if min > from || range.to.is_some_and(|to| max < to) {
        return false;
    }
    if let Some(to) = range.to {
        for n in from..=to {
            if !present.contains(&n) {
                return false;
            }
        }
    }
    true
}

fn update_can_stop(titles: &[String], range: Option<Range>) -> bool {
    let nums: Vec<Option<Num>> = titles.iter().map(|t| pw::chapter_num(t)).collect();
    update_can_stop_nums(&nums, range)
}

fn fetch_online(
    book: &Book,
    known: Option<&[String]>,
    spool_content: bool,
    progress: &mut JobProgress,
) -> Result<OnlineResult, JobError> {
    match book.source.as_str() {
        "sh" => fetch_sh(book, known, progress),
        "ao" => fetch_ao(book, known, progress),
        "pw" => fetch_pw(book, known, spool_content, progress),
        _ => fetch_rr(book, progress),
    }
}

fn fetch_rr(book: &Book, progress: &mut JobProgress) -> Result<OnlineResult, JobError> {
    let url = if book.url.is_empty() {
        return fail("This book has no Royal Road link");
    } else {
        &book.url
    };
    let referer = format!("{}/", sites::RR);
    let headers = sh_headers(&referer);
    let html = fetch_text(
        url,
        &headers,
        FETCH_HTML_MAX,
        progress,
        10,
        "Reading Royal Road",
    )?;
    let chapters = sites::parse_rr_chapters(&html);
    if chapters.is_empty() {
        return fail("No chapters found on the Royal Road page");
    }
    let status = sites::parse_rr_status(&html);
    let total = chapters.len() as u32;
    Ok(OnlineResult {
        chapters,
        status,
        total: Some(total),
        partial: false,
    })
}

fn fetch_sh(
    book: &Book,
    known: Option<&[String]>,
    progress: &mut JobProgress,
) -> Result<OnlineResult, JobError> {
    let url = sites::sh_series_url(&book.url);
    let referer = format!("{}/", sites::SH);
    let html = fetch_text(
        &url,
        &sh_headers(&referer),
        FETCH_HTML_MAX,
        progress,
        5,
        "Reading Scribble Hub",
    )?;
    let first = sites::parse_sh_page(&html);
    if first.chapters.is_empty() {
        return fail("No chapters found on the Scribble Hub series page");
    }
    let reached = |list: &[OnlineChapter]| {
        known.is_some_and(|have| list.iter().any(|c| have.iter().any(|id| id == &c.id)))
    };
    let mut newest_first: Vec<OnlineChapter> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let add = |list: Vec<OnlineChapter>,
               newest: &mut Vec<OnlineChapter>,
               seen: &mut Vec<String>|
     -> bool {
        let mut any = false;
        for chapter in list {
            if seen.iter().any(|id| id == &chapter.id) {
                continue;
            }
            seen.push(chapter.id.clone());
            newest.push(chapter);
            any = true;
        }
        any
    };
    add(first.chapters.clone(), &mut newest_first, &mut seen);
    let mut partial = reached(&first.chapters);
    let total = first.total;
    let per_page = first.chapters.len().max(1) as u32;
    let mut page = 1u32;
    while !partial && total.is_none_or(|t| (newest_first.len() as u32) < t) {
        page += 1;
        if page > 100 {
            break;
        }
        let toc_url = format!("{url}?toc={page}");
        let toc_html = fetch_text(
            &toc_url,
            &sh_headers(&url),
            FETCH_HTML_MAX,
            progress,
            (page.saturating_sub(1) * 10 + 10).min(80),
            "Reading Scribble Hub",
        )?;
        let list = sites::parse_sh_toc(&toc_html);
        if list.is_empty() {
            break;
        }
        let hit = reached(&list);
        if !add(list, &mut newest_first, &mut seen) {
            break;
        }
        if hit {
            partial = true;
        }
        if total.is_some_and(|t| t <= newest_first.len() as u32) {
            break;
        }
        let _ = per_page;
    }
    newest_first.reverse();
    let total_value = total.unwrap_or(newest_first.len() as u32);
    Ok(OnlineResult {
        chapters: newest_first,
        status: first.status,
        total: Some(total_value),
        partial,
    })
}

fn fetch_ao(
    book: &Book,
    known: Option<&[String]>,
    progress: &mut JobProgress,
) -> Result<OnlineResult, JobError> {
    let work_url = sites::ao_work_url(&book.url);
    let adult_url = sites::ao_adult(&work_url);
    let ao_referer = format!("{}/", sites::AO);
    let ao_headers = sh_headers(&ao_referer);
    let work_html = fetch_text(
        &adult_url,
        &ao_headers,
        FETCH_HTML_MAX,
        progress,
        10,
        "Reading AO3",
    )?;
    let status = sites::parse_ao_status(&work_html);
    let work_id = sites::ao_work_id(&book.url).unwrap_or_default();
    let mut chapters = Vec::new();
    if sites::ao_has_chapter_list(&work_html) {
        let nav_url = sites::ao_adult(&format!("{work_url}/navigate"));
        let nav_html = fetch_text(
            &nav_url,
            &ao_headers,
            FETCH_HTML_MAX,
            progress,
            25,
            "Reading AO3 chapters",
        )?;
        chapters = sites::parse_ao_chapters(&nav_html, &book.url);
    }
    if chapters.is_empty() {
        let id = format!("ao-w{work_id}");
        let title = if !book.site_title.is_empty() {
            book.site_title.clone()
        } else if let Some(title) = sites::parse_ao_title_page(&work_html) {
            title
        } else {
            "Chapter 1".to_string()
        };
        chapters.push(OnlineChapter {
            id,
            title,
            url: adult_url,
            content_file: None,
            image_url: None,
            published: String::new(),
        });
    } else if let Some(have) = known {
        let one_id = format!("ao-w{work_id}");
        if have.iter().any(|id| id == &one_id) && !have.iter().any(|id| id == &chapters[0].id) {
            chapters[0].id = one_id;
        }
    }
    let total = chapters.len() as u32;
    Ok(OnlineResult {
        chapters,
        status,
        total: Some(total),
        partial: false,
    })
}

fn pw_list_url(service: &str, creator: &str, series: &str, offset: u32) -> String {
    let mut url = format!("{}/{service}/user/{creator}", sites::PW);
    let mut params = Vec::new();
    if !series.is_empty() {
        params.push(format!("q={}", urls::encode(series)));
    }
    if offset > 0 {
        params.push(format!("o={offset}"));
    }
    if !params.is_empty() {
        url.push('?');
        url.push_str(&params.join("&"));
    }
    url
}

fn pw_detail_url(service: &str, user: &str, id: &str) -> String {
    format!("{PW_API}/{service}/user/{user}/post/{id}")
}

struct PwPage {
    chapters: Vec<OnlineChapter>,
    reached_known: bool,
    raw_count: usize,
}

#[allow(clippy::too_many_arguments)]
fn fetch_pw_page(
    service: &str,
    creator: &str,
    series: &str,
    unnamed: bool,
    known: Option<&[String]>,
    spool: bool,
    page: u32,
    progress: &mut JobProgress,
) -> Result<PwPage, JobError> {
    let offset = (page.saturating_sub(1) as usize * PW_PAGE) as u32;
    let url = pw_list_url(service, creator, series, offset);
    let referer = format!("{}/", sites::PW);
    let headers = sh_headers(&referer);
    let path = sys::app_path("_tmp_feed.html");
    sys::delete_file(&path);
    progress.report(10, "Downloading");
    if let Err(error) = sys::fetch_to_sd(&url, "_tmp_feed.html", &headers) {
        sys::delete_file(&path);
        return Err(JobError::from(error));
    }
    progress.report(25, "Reading");
    let bytes = match sys::read_file_capped(&path, PW_LIST_MAX) {
        Ok(bytes) => bytes,
        Err(code) => {
            sys::delete_file(&path);
            return Err(if code == -3 {
                JobError::Message(format!(
                    "The page was larger than the {} byte limit",
                    PW_LIST_MAX
                ))
            } else {
                JobError::Message("Could not read the fetched page".into())
            });
        }
    };
    sys::delete_file(&path);
    let page_html = String::from_utf8_lossy(&bytes).into_owned();
    let Some(posts) = pw::parse_listing_page(&page_html) else {
        return fail("Could not read the Pawchive post list");
    };
    let raw_count = posts.len();
    let mut window = vec![0u8; 32 * 1024];
    let mut seen: Vec<String> = Vec::new();
    let mut chapters: Vec<OnlineChapter> = Vec::new();
    let mut reached_known = false;
    for post in posts {
        if post.id.is_empty() || seen.iter().any(|id| id == &post.id) {
            continue;
        }
        seen.push(post.id.clone());
        let name = pw::series_of(&post.title);
        let mine = if unnamed {
            name.is_empty()
        } else {
            pw::same_series(&name, series)
        };
        if !mine {
            continue;
        }
        let chapter_id = format!("pw{}", post.id);
        if known.is_some_and(|ids| ids.iter().any(|id| id == &chapter_id)) {
            reached_known = true;
            break;
        }
        let post_service = if post.service.is_empty() {
            service.to_string()
        } else {
            post.service.clone()
        };
        let post_user = if post.user.is_empty() {
            creator.to_string()
        } else {
            post.user.clone()
        };
        let mut content_file = None;
        let mut image_url = None;
        if spool {
            let detail_url = pw_detail_url(&post_service, &post_user, &post.id);
            let detail_headers = [("Accept", "application/json")];
            let detail_bytes = fetch_bytes(
                &detail_url,
                &detail_headers,
                PW_DETAIL_MAX,
                progress,
                55,
                "Fetching chapter",
            )?;
            let detail = match feed::parse_post_document(&detail_bytes[..], &mut window) {
                Ok(Some(detail)) => detail,
                Ok(None) => return fail("Could not read the Pawchive chapter"),
                Err(error) => return Err(core_err("Could not read the Pawchive chapter", error)),
            };
            if pw::is_blank_content(&detail.content) {
                if let Some(file) = detail.file.as_ref() {
                    image_url = pw::post_file_urls(file).into_iter().next();
                }
            }
            if !detail.content.is_empty() {
                let file_name = format!("_tmp_post_{}.html", urls::fnv1a(&post.id));
                if sys::write_file(&sys::app_path(&file_name), detail.content.as_bytes()) != 0 {
                    return fail("Could not save chapter content to the card");
                }
                content_file = Some(file_name);
            }
        }
        chapters.push(OnlineChapter {
            id: chapter_id,
            title: pw::chapter_title(&post.title),
            url: urls::chapter_url(&post_service, &post_user, &post.id),
            content_file,
            image_url,
            published: post.published.clone(),
        });
    }
    chapters.sort_by(|a, b| a.published.cmp(&b.published));
    Ok(PwPage {
        chapters,
        reached_known,
        raw_count,
    })
}

fn fetch_pw(
    book: &Book,
    known: Option<&[String]>,
    spool: bool,
    progress: &mut JobProgress,
) -> Result<OnlineResult, JobError> {
    let Some(reference) = urls::parse_ref(&book.url) else {
        return fail("This book does not have a Pawchive series link");
    };
    let series = reference.series.unwrap_or_default();
    let unnamed = series.is_empty();
    let mut all: Vec<OnlineChapter> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut partial = false;
    for page in 0..PW_MAX_PAGES {
        let result = fetch_pw_page(
            &reference.service,
            &reference.creator,
            &series,
            unnamed,
            known,
            spool,
            page as u32 + 1,
            progress,
        )?;
        for chapter in result.chapters {
            if !seen.iter().any(|id| id == &chapter.id) {
                seen.push(chapter.id.clone());
                all.push(chapter);
            }
        }
        if result.reached_known {
            partial = true;
            break;
        }
        if result.raw_count < PW_PAGE {
            break;
        }
    }
    all.sort_by(|a, b| a.published.cmp(&b.published));
    Ok(OnlineResult {
        chapters: all,
        status: Some("ONGOING".to_string()),
        total: None,
        partial,
    })
}

// --------------------------------------------------------- chapter spooling

struct NewImage {
    name: String,
    temp: String,
    size: u32,
    crc: u32,
}

struct SpoolCtx {
    base_url: String,
    old_image_names: Vec<String>,
    new_images: Vec<NewImage>,
    image_url_to_name: Vec<(String, String)>,
    image_counter: u32,
}

fn fetch_image(ctx: &mut SpoolCtx, url: &str) -> Option<String> {
    if url.is_empty() || url.starts_with("data:") {
        return None;
    }
    if let Some((_, name)) = ctx.image_url_to_name.iter().find(|(u, _)| u == url) {
        return Some(name.clone());
    }
    let headers = [
        (
            "Accept",
            "image/avif,image/webp,image/png,image/jpeg,*/*;q=0.8",
        ),
        ("Referer", ctx.base_url.as_str()),
    ];
    let path = sys::app_path("_fetch.tmp");
    sys::delete_file(&path);
    if sys::fetch_to_sd(url, "_fetch.tmp", &headers).is_err() {
        sys::delete_file(&path);
        return None;
    }
    let Ok(bytes) = sys::read_file_capped(&path, MAX_IMAGE_BYTES) else {
        sys::delete_file(&path);
        return None;
    };
    sys::delete_file(&path);
    let Some(ext) = html::image_ext_from_data(&bytes) else {
        return None;
    };
    let name = format!("img-{}.{}", urls::fnv1a(url), ext);
    ctx.image_url_to_name.push((url.to_string(), name.clone()));
    if ctx.old_image_names.iter().any(|n| n == &name)
        || ctx.new_images.iter().any(|img| img.name == name)
    {
        return Some(name);
    }
    let temp = format!("_tmp_img_{}.bin", ctx.image_counter);
    ctx.image_counter += 1;
    if sys::write_file(&sys::app_path(&temp), &bytes) != 0 {
        return None;
    }
    let mut crc = Crc32::new();
    crc.update(&bytes);
    ctx.new_images.push(NewImage {
        name: name.clone(),
        temp,
        size: bytes.len() as u32,
        crc: crc.finish(),
    });
    Some(name)
}

fn clean_fragment(raw: &str) -> String {
    let cleaned = pw::clean_content(raw);
    html::sanitize_xhtml(&cleaned)
}

fn spool_chapter(
    ctx: &mut SpoolCtx,
    book: &Book,
    chapter: &OnlineChapter,
    index: usize,
    progress: &mut JobProgress,
) -> Result<String, JobError> {
    let raw: String;
    let mut fallback_image: Option<String> = None;
    match book.source.as_str() {
        "pw" => {
            if let Some(file) = &chapter.content_file {
                let bytes =
                    sys::read_file_capped(&sys::app_path(file), CHAPTER_MAX).map_err(|code| {
                        if code == -3 {
                            JobError::Message(format!(
                                "Chapter \"{}\" is larger than the {CHAPTER_MAX}-byte limit",
                                chapter.title
                            ))
                        } else {
                            JobError::Message("Could not read the saved chapter content".into())
                        }
                    })?;
                raw = String::from_utf8_lossy(&bytes).into_owned();
                if raw.trim().is_empty() {
                    fallback_image = chapter.image_url.clone();
                }
                sys::delete_file(&sys::app_path(file));
            } else {
                raw = String::new();
                fallback_image = chapter.image_url.clone();
            }
        }
        _ => {
            let referer = if book.source == "sh" {
                sites::sh_series_url(&book.url)
            } else {
                ctx.base_url.clone()
            };
            let headers = sh_headers(&referer);
            let page = fetch_text(
                &chapter.url,
                &headers,
                FETCH_HTML_MAX,
                progress,
                50,
                "Fetching chapter",
            )?;
            let body = match book.source.as_str() {
                "sh" => sites::parse_sh_chapter_body(&page),
                "ao" => sites::parse_ao_chapter_body(&page),
                _ => sites::parse_rr_chapter_body(&page),
            };
            raw = body.unwrap_or_default();
        }
    }
    let body_html;
    if raw.trim().is_empty() && fallback_image.is_some() {
        let url = fallback_image.unwrap_or_default();
        match fetch_image(ctx, &url) {
            Some(name) => body_html = format!("<p><img src=\"images/{name}\" alt=\"\"/></p>"),
            None => body_html = "<p></p>".to_string(),
        }
    } else if raw.trim().is_empty() {
        body_html = "<p></p>".to_string();
    } else {
        let sanitized = clean_fragment(&raw);
        let image_urls = html::collect_images(&sanitized, &ctx.base_url);
        let mut mapping: Vec<(String, String)> = Vec::new();
        for url in image_urls {
            if let Some(name) = fetch_image(ctx, &url) {
                mapping.push((url, name));
            }
        }
        let base = ctx.base_url.clone();
        body_html = html::rewrite_images(&sanitized, &base, |url| {
            mapping
                .iter()
                .find(|(u, _)| u == url)
                .map(|(_, name)| name.clone())
        });
    }
    let xhtml = epub::chapter_page(&chapter.title, &body_html);
    let temp = format!("_tmp_ch_{index}.xhtml");
    if sys::write_file(&sys::app_path(&temp), xhtml.as_bytes()) != 0 {
        return fail("Could not save the chapter to the card");
    }
    Ok(temp)
}

fn cleanup_temps() {
    let dir = sys::app_dir();
    for entry in sys::list_names(&dir) {
        if entry.starts_with("_tmp_") || entry == "_fetch.tmp" {
            sys::delete_file(&format!("{dir}/{entry}"));
        }
    }
}

// --------------------------------------------------------------- book updates

fn actual_book_path(book: &Book) -> String {
    sys::resolve_book_path(book.folder(), &book.file)
}

fn open_archive(book: &Book) -> Result<(String, u32, ZipArchive<FileSource>, EpubInfo), JobError> {
    let actual = actual_book_path(book);
    let Some(size) = sys::file_size(&actual) else {
        return fail(format!("Existing EPUB missing: {}", book.file));
    };
    let archive = ZipArchive::open(FileSource::new(&actual), size).map_err(|e| {
        JobError::Message(format!(
            "Existing EPUB unreadable ({}): {}",
            book.file,
            error_text(e)
        ))
    })?;
    let info = epub::read_info(&archive).map_err(|e| {
        JobError::Message(format!(
            "Existing EPUB has no readable Web Novel Reloaded metadata ({}): {}",
            book.file,
            error_text(e)
        ))
    })?;
    Ok((actual, size, archive, info))
}

fn have_ids(book: &Book) -> Result<Vec<String>, JobError> {
    if book.has_meta {
        return Ok(book.ids.clone());
    }
    let (_actual, _size, _archive, info) = open_archive(book)?;
    Ok(info.chapters.iter().map(|c| c.id.clone()).collect())
}

fn have_titles(book: &Book) -> Result<Vec<String>, JobError> {
    if book.has_meta && !book.ch_nums.is_empty() {
        return Ok(book
            .ch_nums
            .iter()
            .map(|_| String::new())
            .collect::<Vec<_>>());
    }
    let (_actual, _size, _archive, info) = open_archive(book)?;
    Ok(info.chapters.iter().map(|c| c.title.clone()).collect())
}

fn online_count(book: &Book, result: &OnlineResult, missing: u32) -> u32 {
    match result.total {
        Some(total) => total,
        None if result.partial => book.partial_online(missing),
        None => result.chapters.len() as u32,
    }
}

fn used_files(book: &Book) -> Vec<String> {
    book.ids.iter().map(|id| format!("ch-{id}.xhtml")).collect()
}

fn new_file_name(id: &str, used: &mut Vec<String>) -> String {
    let safe: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut name = format!("ch-{safe}.xhtml");
    let mut n = 2;
    while used.iter().any(|f| f == &name) {
        name = format!("ch-{safe}-{n}.xhtml");
        n += 1;
    }
    used.push(name.clone());
    name
}

fn book_order(site: &[OnlineChapter], have: &[ChapterRef]) -> Vec<ChapterRef> {
    let online: Vec<String> = site.iter().map(|c| c.id.clone()).collect();
    let mut after: Vec<(String, Vec<ChapterRef>)> = Vec::new();
    let mut anchor = String::new();
    for chapter in have {
        if online.iter().any(|id| id == &chapter.id) {
            anchor = chapter.id.clone();
            continue;
        }
        push_after(&mut after, &anchor, chapter.clone());
    }
    let mut out: Vec<ChapterRef> = after
        .iter()
        .find(|(key, _)| key.is_empty())
        .map(|(_, list)| list.clone())
        .unwrap_or_default();
    for chapter in site {
        if let Some(found) = have.iter().find(|h| h.id == chapter.id) {
            out.push(found.clone());
            if let Some((_, list)) = after.iter().find(|(key, _)| *key == chapter.id) {
                out.extend(list.iter().cloned());
            }
        }
    }
    out
}

fn push_after(after: &mut Vec<(String, Vec<ChapterRef>)>, anchor: &str, chapter: ChapterRef) {
    if let Some((_, list)) = after.iter_mut().find(|(key, _)| key == anchor) {
        list.push(chapter);
    } else {
        after.push((anchor.to_string(), vec![chapter]));
    }
}

#[derive(Clone, PartialEq, Eq)]
enum TaskFlow {
    Continue,
    Done(String),
}

enum CheckStage {
    Open,
    Fetch,
    Save,
}

struct CheckTask {
    session: &'static Session,
    book: Book,
    old_info: Option<EpubInfo>,
    ids: Vec<String>,
    nums: Vec<Option<Num>>,
    missing: u32,
    changed: bool,
    stage: CheckStage,
}

impl CheckTask {
    fn new(session: &'static Session, book: Book) -> CheckTask {
        CheckTask {
            session,
            book,
            old_info: None,
            ids: Vec::new(),
            nums: Vec::new(),
            missing: 0,
            changed: false,
            stage: CheckStage::Open,
        }
    }

    fn prepare_progress(&self, progress: &mut JobProgress) {
        match self.stage {
            CheckStage::Open => {
                progress.phase(0, 10);
                progress.report(
                    0,
                    if self.book.has_meta {
                        "Using library cache"
                    } else {
                        "Opening EPUB"
                    },
                );
            }
            CheckStage::Fetch => {
                progress.phase(10, 90);
                progress.report(5, "Checking feed");
            }
            CheckStage::Save => {
                progress.phase(90, 100);
                if self.changed {
                    progress.report(0, "Saving library");
                } else {
                    progress.report(100, "Up to date");
                }
            }
        }
    }

    fn step(&mut self, progress: &mut JobProgress) -> Result<TaskFlow, JobError> {
        match self.stage {
            CheckStage::Open => {
                let old_info = if self.book.has_meta {
                    None
                } else {
                    let (_actual, _size, _archive, info) = open_archive(&self.book)?;
                    Some(info)
                };
                self.ids = if let Some(info) = &old_info {
                    info.chapters.iter().map(|c| c.id.clone()).collect()
                } else {
                    self.book.ids.clone()
                };
                self.nums = if let Some(info) = &old_info {
                    info.chapters
                        .iter()
                        .map(|c| pw::chapter_num(&c.title))
                        .collect()
                } else {
                    self.book.ch_nums.clone()
                };
                self.old_info = old_info;
                self.stage = CheckStage::Fetch;
                Ok(TaskFlow::Continue)
            }
            CheckStage::Fetch => {
                let can_stop = update_can_stop_nums(&self.nums, self.book.range);
                let known = if can_stop && !self.ids.is_empty() {
                    Some(self.ids.as_slice())
                } else {
                    None
                };
                let result = fetch_online(&self.book, known, false, progress)?;
                let wanted = chapters_in_range(&result.chapters, self.book.range);
                let missing = wanted
                    .iter()
                    .filter(|c| !self.ids.iter().any(|id| id == &c.id))
                    .count() as u32;
                let now = sys::now_iso();
                let status = result
                    .status
                    .clone()
                    .unwrap_or_else(|| self.book.status.clone());
                let online = online_count(&self.book, &result, missing);
                let changed = {
                    let mut library = self.session.library.borrow_mut();
                    let record = library.find_mut(&self.book.id).ok_or_else(|| {
                        JobError::Message("Book not found in library.json".into())
                    })?;
                    let mut changed = false;
                    if record.status != status {
                        record.status = status;
                        changed = true;
                    }
                    if record.online != online {
                        record.online = online;
                        changed = true;
                    }
                    if record.new_count != missing {
                        record.new_count = missing;
                        changed = true;
                    }
                    if let Some(info) = &self.old_info {
                        record.ids = info.chapters.iter().map(|c| c.id.clone()).collect();
                        record.ch_nums = info
                            .chapters
                            .iter()
                            .map(|c| pw::chapter_num(&c.title))
                            .collect();
                        record.has_meta = true;
                        if record.chapters == 0 {
                            record.chapters = info.chapters.len() as u32;
                        }
                        changed = true;
                    }
                    record.checked = now;
                    changed
                };
                self.missing = missing;
                self.changed = changed;
                self.stage = CheckStage::Save;
                Ok(TaskFlow::Continue)
            }
            CheckStage::Save => {
                if self.changed {
                    self.session.save_library().map_err(JobError::Message)?;
                }
                let message = if self.missing > 0 {
                    format!(
                        "{}: {} new {}",
                        self.book.display_title(),
                        self.missing,
                        if self.missing == 1 {
                            "chapter"
                        } else {
                            "chapters"
                        }
                    )
                } else {
                    format!("{}: up to date", self.book.display_title())
                };
                Ok(TaskFlow::Done(message))
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UpdateStage {
    Open,
    Fetch,
    Prepare,
    Spool,
    Build,
    Save,
}

struct UpdateTask {
    session: &'static Session,
    book: Book,
    stage: UpdateStage,
    actual: String,
    old_size: u32,
    old_archive: Option<ZipArchive<FileSource>>,
    old_info: EpubInfo,
    old_ids: Vec<String>,
    old_nums: Vec<Option<Num>>,
    online_chapters: Vec<OnlineChapter>,
    online_partial: bool,
    status: String,
    online_value: u32,
    missing: Vec<OnlineChapter>,
    ordered: Vec<ChapterRef>,
    old_cover: Option<String>,
    old_cover_base: Option<String>,
    old_image_names: Vec<String>,
    ctx: Option<SpoolCtx>,
    chapter_temps: Vec<(String, String)>,
    spool_index: usize,
    new_size: u32,
    new_has_cover: bool,
    empty_update: bool,
    empty_changed: bool,
}

impl UpdateTask {
    fn new(session: &'static Session, book: Book) -> UpdateTask {
        UpdateTask {
            session,
            book,
            stage: UpdateStage::Open,
            actual: String::new(),
            old_size: 0,
            old_archive: None,
            old_info: EpubInfo::default(),
            old_ids: Vec::new(),
            old_nums: Vec::new(),
            online_chapters: Vec::new(),
            online_partial: false,
            status: String::new(),
            online_value: 0,
            missing: Vec::new(),
            ordered: Vec::new(),
            old_cover: None,
            old_cover_base: None,
            old_image_names: Vec::new(),
            ctx: None,
            chapter_temps: Vec::new(),
            spool_index: 0,
            new_size: 0,
            new_has_cover: false,
            empty_update: false,
            empty_changed: false,
        }
    }

    fn prepare_progress(&self, progress: &mut JobProgress) {
        match self.stage {
            UpdateStage::Open => {
                progress.phase(0, 10);
                progress.report(
                    0,
                    if self.book.has_meta {
                        "Using library cache"
                    } else {
                        "Opening EPUB"
                    },
                );
            }
            UpdateStage::Fetch => {
                progress.phase(10, 50);
                progress.report(20, "Fetching feed");
            }
            UpdateStage::Prepare => {
                progress.phase(50, 55);
                progress.report(0, "Preparing chapters");
            }
            UpdateStage::Spool => {
                progress.phase(55, 80);
                let total = self.missing.len().max(1) as u32;
                let fraction = (self.spool_index as u32).saturating_mul(100) / total;
                progress.report(
                    fraction,
                    &format!(
                        "Preparing chapter {}/{}",
                        self.spool_index + 1,
                        self.missing.len()
                    ),
                );
            }
            UpdateStage::Build => {
                progress.phase(80, 95);
                progress.report(5, "Building EPUB");
            }
            UpdateStage::Save => {
                if self.empty_update {
                    progress.phase(90, 100);
                    if self.empty_changed {
                        progress.report(0, "Saving library");
                    } else {
                        progress.report(100, "Up to date");
                    }
                } else {
                    progress.phase(95, 100);
                    progress.report(0, "Saving library");
                }
            }
        }
    }

    fn step(&mut self, progress: &mut JobProgress) -> Result<TaskFlow, JobError> {
        match self.stage {
            UpdateStage::Open => {
                if self.book.has_meta {
                    self.old_ids = self.book.ids.clone();
                    self.old_nums = self.book.ch_nums.clone();
                    self.stage = UpdateStage::Fetch;
                    return Ok(TaskFlow::Continue);
                }
                let (actual, old_size, archive, info) = open_archive(&self.book)?;
                self.actual = actual;
                self.old_size = old_size;
                self.old_archive = Some(archive);
                self.old_info = info;
                self.old_ids = self
                    .old_info
                    .chapters
                    .iter()
                    .map(|c| c.id.clone())
                    .collect();
                let old_titles: Vec<String> = self
                    .old_info
                    .chapters
                    .iter()
                    .map(|c| c.title.clone())
                    .collect();
                self.old_nums = old_titles.iter().map(|t| pw::chapter_num(t)).collect();
                self.stage = UpdateStage::Fetch;
                Ok(TaskFlow::Continue)
            }
            UpdateStage::Fetch => {
                let can_stop = update_can_stop_nums(&self.old_nums, self.book.range);
                let known = if can_stop && !self.old_ids.is_empty() {
                    Some(self.old_ids.as_slice())
                } else {
                    None
                };
                let online = fetch_online(&self.book, known, true, progress)?;
                let wanted = chapters_in_range(&online.chapters, self.book.range);
                let missing: Vec<OnlineChapter> = wanted
                    .iter()
                    .filter(|c| !self.old_ids.iter().any(|id| id == &c.id))
                    .cloned()
                    .collect();
                let now = sys::now_iso();
                let status = online
                    .status
                    .clone()
                    .unwrap_or_else(|| self.book.status.clone());
                let online_value = online_count(&self.book, &online, missing.len() as u32);
                self.online_partial = online.partial;
                self.online_chapters = online.chapters;
                self.status = status;
                self.online_value = online_value;
                self.missing = missing;
                if self.missing.is_empty() {
                    self.empty_update = true;
                    let online_now = online_value.max(self.book.chapters);
                    let chapters_now = self.old_ids.len() as u32;
                    let old_ids = core::mem::take(&mut self.old_ids);
                    let old_nums = core::mem::take(&mut self.old_nums);
                    let changed = {
                        let mut library = self.session.library.borrow_mut();
                        let record = library.find_mut(&self.book.id).ok_or_else(|| {
                            JobError::Message("Book not found in library.json".into())
                        })?;
                        let mut changed = false;
                        if record.status != self.status {
                            record.status = self.status.clone();
                            changed = true;
                        }
                        if record.online != online_now {
                            record.online = online_now;
                            changed = true;
                        }
                        if record.new_count != 0 {
                            record.new_count = 0;
                            changed = true;
                        }
                        if record.ids != old_ids {
                            record.ids = old_ids;
                            changed = true;
                        }
                        if record.ch_nums != old_nums {
                            record.ch_nums = old_nums;
                            changed = true;
                        }
                        if !record.has_meta {
                            record.has_meta = true;
                            changed = true;
                        }
                        if record.chapters != chapters_now {
                            record.chapters = chapters_now;
                            changed = true;
                        }
                        record.checked = now;
                        changed
                    };
                    self.empty_changed = changed;
                    self.stage = UpdateStage::Save;
                } else {
                    self.empty_update = false;
                    if self.old_archive.is_none() {
                        let (actual, old_size, archive, info) = open_archive(&self.book)?;
                        self.actual = actual;
                        self.old_size = old_size;
                        self.old_archive = Some(archive);
                        self.old_info = info;
                    }
                    self.stage = UpdateStage::Prepare;
                }
                Ok(TaskFlow::Continue)
            }
            UpdateStage::Prepare => {
                let mut used = used_files(&self.book);
                let mut new_refs: Vec<ChapterRef> = Vec::new();
                for chapter in &self.missing {
                    let file = new_file_name(&chapter.id, &mut used);
                    new_refs.push(ChapterRef {
                        id: chapter.id.clone(),
                        title: chapter.title.clone(),
                        file,
                    });
                }
                let mut have_refs = self.old_info.chapters.clone();
                have_refs.extend(new_refs.iter().cloned());
                let order_site: Vec<OnlineChapter> = if self.online_partial {
                    let mut list: Vec<OnlineChapter> = self
                        .old_info
                        .chapters
                        .iter()
                        .map(|c| OnlineChapter {
                            id: c.id.clone(),
                            title: c.title.clone(),
                            url: String::new(),
                            content_file: None,
                            image_url: None,
                            published: String::new(),
                        })
                        .collect();
                    for chapter in &self.online_chapters {
                        if !self.old_ids.iter().any(|id| id == &chapter.id) {
                            list.push(chapter.clone());
                        }
                    }
                    list
                } else {
                    self.online_chapters.clone()
                };
                let mut site_order = order_site;
                for chapter in &self.missing {
                    if !site_order.iter().any(|c| c.id == chapter.id) {
                        site_order.push(chapter.clone());
                    }
                }
                let ordered = book_order(&site_order, &have_refs);
                let ordered: Vec<ChapterRef> = ordered
                    .into_iter()
                    .filter(|c| {
                        self.old_ids.iter().any(|id| id == &c.id)
                            || new_refs.iter().any(|n| n.id == c.id)
                    })
                    .collect();
                let old_archive = self.old_archive.as_ref().unwrap();
                let old_cover = epub::find_cover_name(old_archive);
                let old_cover_base = old_cover
                    .as_ref()
                    .and_then(|name| name.strip_prefix("OEBPS/"))
                    .map(|name| name.to_string());
                let old_image_names: Vec<String> = old_archive
                    .entries
                    .iter()
                    .filter_map(|entry| entry.name.strip_prefix("OEBPS/"))
                    .filter(|name| name.starts_with("images/"))
                    .map(|name| name.to_string())
                    .collect();
                let base_url = match self.book.source.as_str() {
                    "sh" => format!("{}/", sites::SH),
                    "ao" => format!("{}/", sites::AO),
                    "pw" => format!("{}/", sites::PW),
                    _ => format!("{}/", sites::RR),
                };
                self.ctx = Some(SpoolCtx {
                    base_url,
                    old_image_names: old_image_names.clone(),
                    new_images: Vec::new(),
                    image_url_to_name: Vec::new(),
                    image_counter: 0,
                });
                self.ordered = ordered;
                self.old_cover = old_cover;
                self.old_cover_base = old_cover_base;
                self.old_image_names = old_image_names;
                self.chapter_temps.clear();
                self.spool_index = 0;
                self.stage = UpdateStage::Spool;
                Ok(TaskFlow::Continue)
            }
            UpdateStage::Spool => {
                let index = self.spool_index;
                if index >= self.missing.len() {
                    self.stage = UpdateStage::Build;
                    return Ok(TaskFlow::Continue);
                }
                let temp = {
                    let ctx = self.ctx.as_mut().unwrap();
                    spool_chapter(ctx, &self.book, &self.missing[index], index, progress)?
                };
                self.chapter_temps
                    .push((self.missing[index].id.clone(), temp));
                self.spool_index += 1;
                if self.spool_index >= self.missing.len() {
                    self.stage = UpdateStage::Build;
                }
                Ok(TaskFlow::Continue)
            }
            UpdateStage::Build => {
                let old_archive = self.old_archive.as_ref().unwrap();
                let old_cover = &self.old_cover;
                let old_cover_base = &self.old_cover_base;
                let old_image_names = &self.old_image_names;
                let old_info = &self.old_info;
                let ordered = &self.ordered;
                let ctx = self.ctx.as_ref().unwrap();
                let chapter_temps = &self.chapter_temps;
                let old_cover_mime = old_cover_base.as_deref().map(epub::mime_of_name);

                let mut new_cover: Option<(String, String, String, u32, u32)> = None;
                if old_cover.is_none()
                    && !self.book.cover_url.is_empty()
                    && self.book.cover_url.starts_with("http")
                {
                    let headers = [
                        ("Accept", "image/png,image/jpeg,*/*;q=0.8"),
                        ("Referer", ctx.base_url.as_str()),
                    ];
                    let path = sys::app_path("_fetch.tmp");
                    sys::delete_file(&path);
                    if sys::fetch_to_sd(&self.book.cover_url, "_fetch.tmp", &headers).is_ok() {
                        if let Ok(bytes) = sys::read_file_capped(&path, MAX_IMAGE_BYTES) {
                            if let Some(ext) = html::image_ext_from_data(&bytes) {
                                if matches!(ext, "jpg" | "png") {
                                    let name = format!("cover.{ext}");
                                    let temp = "_tmp_cover.bin".to_string();
                                    if sys::write_file(&sys::app_path(&temp), &bytes) == 0 {
                                        let mut crc = Crc32::new();
                                        crc.update(&bytes);
                                        new_cover = Some((
                                            name.clone(),
                                            html::image_mime(ext)
                                                .unwrap_or("image/jpeg")
                                                .to_string(),
                                            temp,
                                            bytes.len() as u32,
                                            crc.finish(),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    sys::delete_file(&path);
                }
                let cover_base: Option<String> = old_cover_base
                    .clone()
                    .or_else(|| new_cover.as_ref().map(|(name, _, _, _, _)| name.clone()));
                let cover_mime: Option<&'static str> = if old_cover.is_some() {
                    old_cover_mime
                } else {
                    new_cover
                        .as_ref()
                        .map(|(name, _, _, _, _)| epub::mime_of_name(name))
                };
                let new_has_cover = cover_base.is_some();
                let description = epub::read_description(old_archive);
                let updated = sys::now_iso();
                let author = if !self.book.author.is_empty() {
                    self.book.author.clone()
                } else {
                    old_info.author.clone()
                };
                let series = self
                    .book
                    .custom_series
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(old_info.series.as_str());
                let series_number = if series.is_empty() {
                    ""
                } else {
                    self.book
                        .custom_series_number
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(old_info.series_number.as_str())
                };
                let build_info = BuildInfo {
                    id: &self.book.id,
                    title: self.book.display_title(),
                    author: &author,
                    series,
                    series_number,
                    status: &self.status,
                    url: &self.book.url,
                    source_name: self.book.source_label(),
                    updated: &updated,
                    genres: &self.book.genres,
                    description_html: &description,
                    range: self.book.range,
                    custom_cover: self.book.custom_cover || old_info.custom_cover,
                    cover: cover_base.as_deref().zip(cover_mime),
                };
                let mut image_names: Vec<String> = old_image_names.clone();
                for image in &ctx.new_images {
                    let name = format!("images/{}", image.name);
                    if !image_names.contains(&name) {
                        image_names.push(name);
                    }
                }
                let free = crate::HEAP.largest_free();
                let cap = EPUB_MEMORY_CAP.min(free.saturating_sub(WORKING_RESERVE));
                if cap < 256 * 1024 {
                    cleanup_temps();
                    return fail(
                        "Not enough free memory to build the EPUB. Close other apps and try again.",
                    );
                }
                let mut sink = match MemorySink::new(cap) {
                    Ok(sink) => sink,
                    Err(_) => {
                        cleanup_temps();
                        return fail("Not enough free memory to build the EPUB.");
                    }
                };
                let built = (|| -> Result<u32, JobError> {
                    let mut zip = StoredZip::new(&mut sink);
                    epub::write_generated_entries(&mut zip, &build_info, ordered, &image_names)
                        .map_err(|e| core_err("EPUB build failed", e))?;
                    if let Some(old_cover_name) = old_cover {
                        let entry = old_archive
                            .entry(old_cover_name)
                            .ok_or_else(|| JobError::Message("Old cover entry missing".into()))?;
                        old_archive
                            .copy_entry(entry, &mut zip, None)
                            .map_err(|e| core_err("Could not copy old cover", e))?;
                    } else if let Some((name, _, temp, size, crc)) = &new_cover {
                        let path = sys::app_path(temp);
                        let source = FileSource::new(&path);
                        zip.add_known(&format!("OEBPS/{name}"), *size, *crc, &mut |at, out| {
                            use crate::zip::ReadAt;
                            source.read_at(at, out)
                        })
                        .map_err(|e| core_err("Could not add cover", e))?;
                    }
                    for entry in &old_archive.entries {
                        if entry.name.starts_with("OEBPS/images/") {
                            old_archive
                                .copy_entry(entry, &mut zip, None)
                                .map_err(|e| core_err("Could not copy old image", e))?;
                        }
                    }
                    for image in &ctx.new_images {
                        let entry_name = format!("OEBPS/images/{}", image.name);
                        if zip.has_entry(&entry_name) {
                            continue;
                        }
                        let path = sys::app_path(&image.temp);
                        let source = FileSource::new(&path);
                        zip.add_known(&entry_name, image.size, image.crc, &mut |at, out| {
                            use crate::zip::ReadAt;
                            source.read_at(at, out)
                        })
                        .map_err(|e| core_err("Could not add chapter image", e))?;
                    }
                    for chapter in ordered {
                        let entry_name = format!("OEBPS/{}", chapter.file);
                        if let Some(old) = old_info.chapters.iter().find(|c| c.id == chapter.id) {
                            let entry = old_archive
                                .entry(&format!("OEBPS/{}", old.file))
                                .ok_or_else(|| {
                                    JobError::Message(format!(
                                        "Existing chapter entry missing: {}",
                                        old.file
                                    ))
                                })?;
                            old_archive
                                .copy_entry(entry, &mut zip, None)
                                .map_err(|e| core_err("Could not copy old chapter", e))?;
                        } else if let Some((_, temp)) =
                            chapter_temps.iter().find(|(id, _)| id == &chapter.id)
                        {
                            let bytes = sys::read_file_capped(&sys::app_path(temp), CHAPTER_MAX)
                                .map_err(|_| {
                                    JobError::Message("Could not read the saved chapter".into())
                                })?;
                            zip.add_bytes(&entry_name, &bytes)
                                .map_err(|e| core_err("Could not add chapter", e))?;
                        } else {
                            return fail(format!(
                                "Missing chapter \"{}\" in the build input",
                                chapter.title
                            ));
                        }
                    }
                    zip.finish()
                        .map_err(|e| core_err("Could not finish the EPUB", e))?;
                    Ok(0)
                })();
                if let Err(error) = built {
                    cleanup_temps();
                    return Err(error);
                }
                let bytes = sink.buffer();
                let new_size = bytes.len() as u32;
                if let Err(error) = ZipArchive::open(bytes.as_slice(), new_size)
                    .and_then(|archive| epub::verify_epub(&archive))
                {
                    cleanup_temps();
                    return Err(core_err("Built EPUB failed verification", error));
                }
                let new_ids: Vec<String> = ordered.iter().map(|c| c.id.clone()).collect();
                let captured = progress_restore::capture_old(&self.actual, Some(self.old_size));
                let (progress_data, clippings) = progress_restore::remap_captured(
                    &captured,
                    Some(&self.old_ids),
                    old_cover.is_some(),
                    &new_ids,
                    new_has_cover,
                );
                if sys::write_file(&self.actual, &bytes) != 0 {
                    drop(bytes);
                    cleanup_temps();
                    return fail("Could not write the updated EPUB (card error)");
                }
                drop(bytes);
                let _ = progress_restore::seed_after_replace(
                    &self.actual,
                    self.book.folder(),
                    &self.book.file,
                    new_size,
                    captured.old_cache.clone(),
                    progress_data,
                    clippings,
                    captured.clippings_deleted.clone(),
                );
                cleanup_temps();
                self.new_size = new_size;
                self.new_has_cover = new_has_cover;
                self.stage = UpdateStage::Save;
                Ok(TaskFlow::Continue)
            }
            UpdateStage::Save => {
                if self.empty_update {
                    if self.empty_changed {
                        self.session.save_library().map_err(JobError::Message)?;
                    }
                    return Ok(TaskFlow::Done(format!(
                        "{}: up to date",
                        self.book.display_title()
                    )));
                }
                let ch_nums: Vec<Option<Num>> = self
                    .ordered
                    .iter()
                    .map(|c| pw::chapter_num(&c.title))
                    .collect();
                let new_ids: Vec<String> = self.ordered.iter().map(|c| c.id.clone()).collect();
                {
                    let mut library = self.session.library.borrow_mut();
                    let record = library.find_mut(&self.book.id).ok_or_else(|| {
                        JobError::Message("Book not found in library.json".into())
                    })?;
                    record.status = self.status.clone();
                    record.online = self.online_value.max(record.chapters);
                    record.chapters = self.ordered.len() as u32;
                    record.new_count = 0;
                    record.checked = sys::now_iso();
                    record.ids = new_ids;
                    record.ch_nums = ch_nums;
                    record.has_cover = self.new_has_cover;
                    record.size = self.new_size;
                    record.has_meta = true;
                }
                self.session.save_library().map_err(JobError::Message)?;
                Ok(TaskFlow::Done(format!(
                    "Updated {}: +{} {} ({} total)",
                    self.book.display_title(),
                    self.missing.len(),
                    if self.missing.len() == 1 {
                        "chapter"
                    } else {
                        "chapters"
                    },
                    self.ordered.len()
                )))
            }
        }
    }
}

#[allow(clippy::large_enum_variant)]
enum BookTask {
    Check(CheckTask),
    Update(UpdateTask),
}

impl BookTask {
    fn prepare_progress(&self, progress: &mut JobProgress) {
        match self {
            BookTask::Check(task) => task.prepare_progress(progress),
            BookTask::Update(task) => task.prepare_progress(progress),
        }
    }

    fn step(&mut self, progress: &mut JobProgress) -> Result<TaskFlow, JobError> {
        match self {
            BookTask::Check(task) => task.step(progress),
            BookTask::Update(task) => task.step(progress),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobKind {
    CheckBook,
    UpdateBook,
    CheckAll,
    UpdateAll,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobPhase {
    Connect,
    RunCurrent,
}

pub struct Job {
    session: &'static Session,
    kind: JobKind,
    books: Vec<Book>,
    index: usize,
    current: Option<BookTask>,
    progress: JobProgress,
    phase: JobPhase,
    updated: u32,
    added: u32,
    checked: u32,
    total_new: u32,
    failed: Vec<String>,
    current_before_chapters: u32,
    outcome: Option<Result<String, JobError>>,
}

impl Job {
    fn new(
        session: &'static Session,
        kind: JobKind,
        books: Vec<Book>,
        operation: &'static str,
    ) -> Job {
        let mut progress = JobProgress::new(operation);
        progress.raw(0, "Connecting to Wi-Fi");
        Job {
            session,
            kind,
            books,
            index: 0,
            current: None,
            progress,
            phase: JobPhase::Connect,
            updated: 0,
            added: 0,
            checked: 0,
            total_new: 0,
            failed: Vec::new(),
            current_before_chapters: 0,
            outcome: None,
        }
    }

    pub fn check_book(session: &'static Session, book_id: &str) -> Job {
        let book = session.library.borrow().find(book_id).cloned();
        Job::new(
            session,
            JobKind::CheckBook,
            book.into_iter().collect(),
            "Checking",
        )
    }

    pub fn update_book(session: &'static Session, book_id: &str) -> Job {
        let book = session.library.borrow().find(book_id).cloned();
        Job::new(
            session,
            JobKind::UpdateBook,
            book.into_iter().collect(),
            "Updating",
        )
    }

    pub fn check_all(session: &'static Session) -> Job {
        let books = session.library.borrow().books.clone();
        Job::new(session, JobKind::CheckAll, books, "Checking")
    }

    pub fn update_all(session: &'static Session) -> Job {
        let books = session.library.borrow().books.clone();
        Job::new(session, JobKind::UpdateAll, books, "Updating")
    }

    pub fn progress(&self) -> &JobProgress {
        &self.progress
    }

    pub fn is_done(&self) -> bool {
        self.outcome.is_some()
    }

    pub fn finish(self) -> Result<String, JobError> {
        self.outcome
            .unwrap_or_else(|| Err(JobError::Message("Job did not finish".into())))
    }

    fn start_book(&mut self) {
        let book = self.books[self.index].clone();
        self.current_before_chapters = self
            .session
            .library
            .borrow()
            .find(&book.id)
            .map_or(book.chapters, |b| b.chapters);
        self.progress
            .begin_book(self.index, self.books.len(), book.display_title());
        let task = match self.kind {
            JobKind::CheckBook | JobKind::CheckAll => {
                BookTask::Check(CheckTask::new(self.session, book))
            }
            JobKind::UpdateBook | JobKind::UpdateAll => {
                BookTask::Update(UpdateTask::new(self.session, book))
            }
        };
        task.prepare_progress(&mut self.progress);
        self.current = Some(task);
        self.phase = JobPhase::RunCurrent;
    }

    fn record_done(&mut self) {
        match self.kind {
            JobKind::CheckAll => {
                let count = self
                    .session
                    .library
                    .borrow()
                    .find(&self.books[self.index].id)
                    .map_or(0, |b| b.new_count);
                self.total_new += count;
                self.checked += 1;
            }
            JobKind::UpdateAll => {
                let after = self
                    .session
                    .library
                    .borrow()
                    .find(&self.books[self.index].id)
                    .map_or(self.current_before_chapters, |b| b.chapters);
                self.added += after.saturating_sub(self.current_before_chapters);
                self.updated += 1;
            }
            _ => {}
        }
    }

    fn finish_all(&mut self) {
        let fail_text = if self.failed.is_empty() {
            String::new()
        } else {
            format!("; {} failed: {}", self.failed.len(), self.failed.join("; "))
        };
        let result = match self.kind {
            JobKind::CheckAll => Ok(format!(
                "{} {} checked — {} new {}{fail_text}",
                self.checked,
                if self.checked == 1 { "book" } else { "books" },
                self.total_new,
                if self.total_new == 1 {
                    "chapter"
                } else {
                    "chapters"
                }
            )),
            JobKind::UpdateAll => Ok(format!(
                "Updated {} {} — {} new {}{fail_text}",
                self.updated,
                if self.updated == 1 { "book" } else { "books" },
                self.added,
                if self.added == 1 {
                    "chapter"
                } else {
                    "chapters"
                }
            )),
            _ => Err(JobError::Message("Job failed".into())),
        };
        self.outcome = Some(result);
    }

    fn handle_error(&mut self, error: JobError) {
        cleanup_temps();
        let single = matches!(self.kind, JobKind::CheckBook | JobKind::UpdateBook);
        let cancelled = matches!(error, JobError::Cancelled);
        if single {
            self.outcome = Some(Err(error));
            return;
        }
        if cancelled {
            self.outcome = Some(Err(JobError::Cancelled));
            return;
        }
        let title = self
            .books
            .get(self.index)
            .map(|book| book.display_title().to_string())
            .unwrap_or_default();
        self.failed.push(format!("{title}: {}", error.message()));
        self.current = None;
        self.index += 1;
        if self.index >= self.books.len() {
            self.finish_all();
        } else {
            self.start_book();
        }
    }

    pub fn step(&mut self) {
        if self.outcome.is_some() {
            return;
        }
        match self.phase {
            JobPhase::Connect => {
                if let Err(error) = wait_wifi() {
                    self.outcome = Some(Err(error));
                    return;
                }
                cleanup_temps();
                if self.books.is_empty() {
                    let result = if matches!(self.kind, JobKind::CheckBook | JobKind::UpdateBook) {
                        Err(JobError::Message("Book not found in library.json".into()))
                    } else {
                        Ok("No books in library.json".to_string())
                    };
                    self.outcome = Some(result);
                    return;
                }
                self.index = 0;
                self.start_book();
            }
            JobPhase::RunCurrent => {
                sys::present_progress();
                let result = {
                    let progress = &mut self.progress;
                    self.current.as_mut().map(|task| task.step(progress))
                };
                match result {
                    Some(Ok(TaskFlow::Continue)) => {
                        if let Some(task) = self.current.as_ref() {
                            task.prepare_progress(&mut self.progress);
                        }
                    }
                    Some(Ok(TaskFlow::Done(message))) => {
                        let single = matches!(self.kind, JobKind::CheckBook | JobKind::UpdateBook);
                        self.current = None;
                        if single {
                            self.outcome = Some(Ok(message));
                            return;
                        }
                        self.record_done();
                        self.index += 1;
                        if self.index >= self.books.len() {
                            self.finish_all();
                        } else {
                            self.start_book();
                        }
                    }
                    Some(Err(error)) => self.handle_error(error),
                    None => self.finish_all(),
                }
            }
        }
    }
}

pub fn open_in_reader(session: &Session, book_id: &str) {
    let book = session.library.borrow().find(book_id).cloned();
    if let Some(book) = book {
        let path = actual_book_path(&book);
        let _ = progress_restore::restore_book_if_ready(&path);
        sys::open_book(&path);
    }
}
