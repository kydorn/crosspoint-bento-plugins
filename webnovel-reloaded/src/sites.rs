//! Pure parsers for Royal Road, Scribble Hub and AO3 check/update pages.
//! They mirror the selectors the CrossPoint Web Novel Reloaded plugin uses.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::dom::{
    find_all, find_by_class, find_by_id, find_element, hidden_classes_from_styles,
    remove_by_classes, remove_hidden, resolve_url, text_of,
};
use crate::json::{Key, Kind, Reader};
use crate::pw::trim;

pub const RR: &str = "https://www.royalroad.com";
pub const SH: &str = "https://www.scribblehub.com";
pub const AO: &str = "https://archiveofourown.org";
pub const PW: &str = "https://pawchive.pw";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnlineChapter {
    pub id: String,
    pub title: String,
    pub url: String,
    /// Pawchive posts carry their text in the feed JSON; other sites fetch
    /// the chapter URL.
    pub content_file: Option<String>,
    pub image_url: Option<String>,
    pub published: String,
}

#[derive(Clone, Debug, Default)]
pub struct ShPage {
    pub chapters: Vec<OnlineChapter>,
    pub total: Option<u32>,
    pub status: Option<String>,
}

pub fn pick_status(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for word in [
        "ongoing",
        "completed",
        "hiatus",
        "dropped",
        "stub",
        "inactive",
    ] {
        if lower.contains(word) {
            return Some(word.to_ascii_uppercase());
        }
    }
    None
}

fn digits_at(text: &str, prefix: &str) -> Option<String> {
    let at = text.find(prefix)? + prefix.len();
    let rest = &text[at..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    if end == 0 {
        None
    } else {
        Some(rest[..end].to_string())
    }
}

// ------------------------------------------------------------------ Royal Road

fn extract_json_array(script: &str) -> Option<&str> {
    let pos = script.find("window.chapters")?;
    let eq = script[pos..].find('=')? + pos;
    let start = script[eq..].find('[')? + eq;
    let bytes = script.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'[' {
            depth += 1;
        } else if b == b']' {
            depth -= 1;
            if depth == 0 {
                return Some(&script[start..=i]);
            }
        }
        i += 1;
    }
    None
}

fn parse_rr_script_chapters(script: &str) -> Option<Vec<OnlineChapter>> {
    let json = extract_json_array(script)?;
    let bytes = json.as_bytes();
    let mut window = [0u8; 32];
    let mut reader = Reader::new(bytes, &mut window);
    if !reader.array() {
        return None;
    }
    let mut rows: Vec<(Option<u32>, OnlineChapter)> = Vec::new();
    let mut key = Key::new();
    while reader.next_item() {
        if !reader.object() {
            continue;
        }
        let mut id = String::new();
        let mut title = String::new();
        let mut url = String::new();
        let mut order = None;
        while reader.next_key(&mut key) {
            match key.bytes() {
                b"id" => read_value(&mut reader, &mut id, 64),
                b"title" => read_value(&mut reader, &mut title, 1024),
                b"url" => read_value(&mut reader, &mut url, 1024),
                b"order" => {
                    if reader.kind() == Kind::Number {
                        order = reader.integer();
                    } else {
                        reader.skip();
                    }
                }
                _ => reader.skip(),
            }
        }
        if id.is_empty() {
            continue;
        }
        rows.push((
            order,
            OnlineChapter {
                id,
                title: if title.trim().is_empty() {
                    "Chapter".to_string()
                } else {
                    title.trim().to_string()
                },
                url: if url.is_empty() {
                    url.clone()
                } else {
                    resolve_url(&url, RR)
                },
                content_file: None,
                image_url: None,
                published: String::new(),
            },
        ));
    }
    if reader.failed() {
        return None;
    }
    if !rows.is_empty() && rows.iter().all(|(order, _)| order.is_some()) {
        rows.sort_by_key(|(order, _)| *order);
    }
    Some(rows.into_iter().map(|(_, chapter)| chapter).collect())
}

fn read_value<S: crate::json::Source>(reader: &mut Reader<'_, S>, out: &mut String, max: usize) {
    out.clear();
    if reader.kind() == Kind::String || reader.kind() == Kind::Number {
        reader.text(out, max);
    } else {
        reader.skip();
    }
}

/// Chapter list from a Royal Road fiction page.
pub fn parse_rr_chapters(html: &str) -> Vec<OnlineChapter> {
    let mut at = 0usize;
    while let Some(script) = find_element(html, at, |tag| tag.is("script")) {
        at = script.end;
        if let Some(chapters) = parse_rr_script_chapters(script.inner) {
            if !chapters.is_empty() {
                return chapters;
            }
        }
    }
    let mut out = Vec::new();
    for row in find_all(html, 0, |tag| tag.is("tr")) {
        let Some(anchor) = find_element(row.inner, 0, |tag| {
            tag.is("a")
                && tag
                    .attr("href")
                    .is_some_and(|href| href.contains("/chapter/"))
        }) else {
            continue;
        };
        let href = row
            .tag
            .attr("data-url")
            .filter(|value| !value.is_empty())
            .or_else(|| anchor.tag.attr("href"))
            .unwrap_or_default();
        let Some(id) = digits_at(&href, "/chapter/") else {
            continue;
        };
        let title = text_of(anchor.inner);
        out.push(OnlineChapter {
            id,
            title: if title.is_empty() {
                "Chapter".to_string()
            } else {
                title
            },
            url: resolve_url(&href, RR),
            content_file: None,
            image_url: None,
            published: String::new(),
        });
    }
    out
}

pub fn parse_rr_status(html: &str) -> Option<String> {
    for label in find_all(html, 0, |tag| tag.has_class("label")) {
        let text = text_of(label.inner);
        if let Some(status) = pick_status(&text) {
            let upper = text.trim().to_ascii_uppercase();
            if [
                "ONGOING",
                "COMPLETED",
                "HIATUS",
                "STUB",
                "DROPPED",
                "INACTIVE",
            ]
            .iter()
            .any(|s| *s == upper)
            {
                return Some(upper);
            }
            return Some(status);
        }
    }
    None
}

pub fn parse_rr_chapter_body(html: &str) -> Option<String> {
    let hidden = hidden_classes_from_styles(html);
    let body = find_element(html, 0, |tag| {
        tag.has_class("chapter-inner") || tag.has_class("chapter-content")
    })?;
    Some(remove_hidden(body.inner, &hidden))
}

// --------------------------------------------------------------- Scribble Hub

pub fn sh_series_url(url: &str) -> String {
    let base = url.split(['?', '#']).next().unwrap_or(url);
    let Some(id) = digits_at(base, "/series/") else {
        return url.to_string();
    };
    let after = base
        .find("/series/")
        .map_or("", |at| &base[at + 8 + id.len()..]);
    let slug = after
        .trim_start_matches('/')
        .split('/')
        .next()
        .unwrap_or("")
        .trim();
    if slug.is_empty() {
        format!("{SH}/series/{id}/")
    } else {
        format!("{SH}/series/{id}/{slug}/")
    }
}

fn sh_toc_links(html: &str) -> Vec<OnlineChapter> {
    let mut out = Vec::new();
    for anchor in find_all(html, 0, |tag| tag.is("a") && tag.has_class("toc_a")) {
        let Some(href) = anchor.tag.attr("href") else {
            continue;
        };
        let Some(id) = digits_at(&href, "/chapter/") else {
            continue;
        };
        let title = text_of(anchor.inner);
        out.push(OnlineChapter {
            id: format!("sh{id}"),
            title: if title.is_empty() {
                "Chapter".to_string()
            } else {
                title
            },
            url: resolve_url(&href, SH),
            content_file: None,
            image_url: None,
            published: String::new(),
        });
    }
    out
}

pub fn parse_sh_toc(html: &str) -> Vec<OnlineChapter> {
    sh_toc_links(html)
}

pub fn parse_sh_page(html: &str) -> ShPage {
    let chapters = sh_toc_links(html);
    let total = find_by_class(html, "cnt_toc").and_then(|el| {
        let digits: String = text_of(el.inner)
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        digits.parse::<u32>().ok().filter(|n| *n > 0)
    });
    let mut status = None;
    for el in find_all(html, 0, |tag| {
        tag.has_class("fic_stats")
            || tag.has_class("rnd_stats")
            || tag.has_class("copyright")
            || tag.has_class("widget_fic_similar")
            || tag
                .attr("class")
                .is_some_and(|c| c.to_ascii_lowercase().contains("status"))
    }) {
        if let Some(found) = pick_status(&text_of(el.inner)) {
            status = Some(found);
            break;
        }
    }
    if status.is_none() {
        let text = text_of(html);
        if let Some(pos) = text.to_ascii_lowercase().find("status") {
            let tail = &text[pos..text.len().min(pos + 40)];
            status = pick_status(tail);
        }
    }
    ShPage {
        chapters,
        total,
        status,
    }
}

pub fn parse_sh_chapter_body(html: &str) -> Option<String> {
    let body = find_by_id(html, "chp_raw").or_else(|| find_by_class(html, "fic_row"))?;
    let mut inner = remove_by_classes(
        body.inner,
        &["wi_authornotes", "wi_news", "p-avatar-wrap", "spdiv"],
    );
    // Old next/previous separators.
    loop {
        let found = find_element(&inner, 0, |tag| tag.is("p"));
        let Some(p) = found else {
            break;
        };
        if text_of(p.inner).trim() == "<-->" {
            inner.replace_range(p.tag.start..p.end, "");
        } else {
            let mut next = p.end;
            let mut removed = false;
            while let Some(other) = find_element(&inner, next, |tag| tag.is("p")) {
                if text_of(other.inner).trim() == "<-->" {
                    inner.replace_range(other.tag.start..other.end, "");
                    removed = true;
                    break;
                }
                next = other.end;
            }
            if !removed {
                break;
            }
        }
    }
    Some(inner)
}

// ------------------------------------------------------------------------ AO3

pub fn ao_work_id(url: &str) -> Option<String> {
    digits_at(url, "/works/")
}

pub fn ao_work_url(url: &str) -> String {
    match ao_work_id(url) {
        Some(id) => format!("{AO}/works/{id}"),
        None => url.to_string(),
    }
}

pub fn ao_adult(url: &str) -> String {
    if url.contains("view_adult=true") {
        url.to_string()
    } else if url.contains('?') {
        format!("{url}&view_adult=true")
    } else {
        format!("{url}?view_adult=true")
    }
}

pub fn ao_title(n: u32, name: &str) -> String {
    let mut rest = name.trim();
    let digits_end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    if digits_end > 0 {
        let after = rest[digits_end..].trim_start();
        if let Some(tail) = after.strip_prefix('.') {
            rest = tail.trim_start();
        }
    }
    let prefix = format!("chapter {n}");
    let lower = rest.to_ascii_lowercase();
    if let Some(tail) = lower.strip_prefix(&prefix) {
        let original_tail = &rest[rest.len() - tail.len()..];
        let original_tail = original_tail.trim_start_matches([':', '.', ' ', '\t']);
        rest = original_tail;
    }
    if rest.is_empty() {
        format!("Chapter {n}")
    } else {
        format!("Chapter {n}: {rest}")
    }
}

pub fn parse_ao_chapters(html: &str, work_url: &str) -> Vec<OnlineChapter> {
    let base = ao_work_url(work_url);
    let work_id = ao_work_id(work_url).unwrap_or_default();
    let mut out = Vec::new();
    let mut lists: Vec<_> = find_all(html, 0, |tag| {
        tag.is("ol") && (tag.has_class("chapter") || tag.has_class("index"))
    });
    if lists.is_empty() {
        if let Some(index) = find_by_id(html, "chapter_index") {
            lists.push(index);
        }
    }
    for list in lists {
        let mut chapters = Vec::new();
        for anchor in find_all(list.inner, 0, |tag| {
            tag.is("a")
                && tag
                    .attr("href")
                    .is_some_and(|href| href.contains("/chapters/"))
        }) {
            let Some(href) = anchor.tag.attr("href") else {
                continue;
            };
            let Some(cid) = digits_at(&href, "/chapters/") else {
                continue;
            };
            let title = text_of(anchor.inner);
            let n = chapters.len() as u32 + 1;
            let wid = if work_id.is_empty() {
                digits_at(&href, "/works/").unwrap_or_default()
            } else {
                work_id.clone()
            };
            chapters.push(OnlineChapter {
                id: format!("ao{cid}"),
                title: ao_title(n, &title),
                url: format!("{AO}/works/{wid}/chapters/{cid}?view_adult=true"),
                content_file: None,
                image_url: None,
                published: String::new(),
            });
        }
        if !chapters.is_empty() {
            out = chapters;
            break;
        }
    }
    let _ = base;
    out
}

pub fn parse_ao_status(html: &str) -> Option<String> {
    let chapters = find_by_class(html, "chapters")?;
    let text = text_of(chapters.inner);
    let (done, planned) = parse_counts(&text)?;
    Some(if planned.is_some_and(|p| done >= p) {
        "COMPLETED".to_string()
    } else {
        "ONGOING".to_string()
    })
}

fn parse_counts(text: &str) -> Option<(u32, Option<u32>)> {
    let slash = text.find('/')?;
    let left: String = text[..slash]
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .filter(|c| *c != ',')
        .collect();
    let done = left.parse::<u32>().ok()?;
    let right = text[slash + 1..].trim_start();
    let planned = if right.starts_with('?') {
        None
    } else {
        let digits: String = right
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == ',')
            .filter(|c| *c != ',')
            .collect();
        digits.parse::<u32>().ok()
    };
    Some((done, planned))
}

pub fn ao_has_chapter_list(html: &str) -> bool {
    find_element(html, 0, |tag| {
        (tag.is("li") && tag.has_class("chapter"))
            || tag.has_id("chapter_index")
            || (tag.is("ul") && tag.has_id("chapter_index"))
    })
    .is_some()
}

fn ao_userstuff(html: &str) -> Option<String> {
    let chapters = find_by_id(html, "chapters")?;
    let article = find_element(chapters.inner, 0, |tag| {
        tag.has_class("userstuff") && tag.attr("role").is_some_and(|role| role == "article")
    });
    let element = article
        .or_else(|| find_element(chapters.inner, 0, |tag| tag.has_class("userstuff")))
        .unwrap_or(chapters);
    let cleaned = remove_by_classes(element.inner, &["landmark"]);
    Some(cleaned)
}

pub fn parse_ao_one_shot_body(html: &str) -> Option<String> {
    ao_userstuff(html)
}

pub fn parse_ao_chapter_body(html: &str) -> Option<String> {
    ao_userstuff(html)
}

pub fn parse_ao_title_page(html: &str) -> Option<String> {
    let el = find_element(html, 0, |tag| tag.is("h2") && tag.has_class("title"))?;
    let text = text_of(el.inner);
    if text.is_empty() { None } else { Some(text) }
}

// -------------------------------------------------------------------- helpers

pub fn trim_title(text: &str) -> String {
    trim(text).to_string()
}
