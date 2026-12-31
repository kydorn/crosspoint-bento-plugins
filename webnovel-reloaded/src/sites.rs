//! Pure parsers for Royal Road check/update pages.
//! They mirror the selectors the CrossPoint Webnovels Reloaded plugin uses.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::dom::{
    find_all, find_element, hidden_classes_from_styles, remove_hidden, resolve_url, text_of,
};
use crate::json::{Key, Kind, Reader};
use crate::pw::trim;

pub const RR: &str = "https://www.royalroad.com";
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

// -------------------------------------------------------------------- helpers

pub fn trim_title(text: &str) -> String {
    trim(text).to_string()
}
