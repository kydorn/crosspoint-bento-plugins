//! Tiny HTML tag scanner for the site parsers: enough to find elements by
//! tag/id/class, read attributes, take text and remove hidden elements. Not a
//! general HTML parser; everything here is pure and host-tested.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

#[derive(Clone, Debug)]
pub struct Tag<'a> {
    pub name: &'a str,
    pub attrs: &'a str,
    pub closing: bool,
    pub self_close: bool,
    pub start: usize,
    pub end: usize,
}

impl<'a> Tag<'a> {
    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    pub fn attr(&self, name: &str) -> Option<String> {
        attr_from(self.attrs, name)
    }

    pub fn has_class(&self, class: &str) -> bool {
        has_class_token(self.attrs, class)
    }

    pub fn has_id(&self, id: &str) -> bool {
        self.attr("id")
            .is_some_and(|value| value.eq_ignore_ascii_case(id))
    }
}

pub fn next_tag(html: &str, from: usize) -> Option<Tag<'_>> {
    let bytes = html.as_bytes();
    let mut at = from;
    while at < bytes.len() {
        let lt = html[at..].find('<')? + at;
        if html[lt..].starts_with("<!--") {
            at = html[lt + 4..]
                .find("-->")
                .map_or(bytes.len(), |end| lt + 4 + end + 3);
            continue;
        }
        let mut p = lt + 1;
        if p >= bytes.len() {
            return None;
        }
        if bytes[p] == b'!' || bytes[p] == b'?' {
            at = html[p..].find('>').map_or(bytes.len(), |end| p + end + 1);
            continue;
        }
        let closing = bytes[p] == b'/';
        if closing {
            p += 1;
        }
        while p < bytes.len() && bytes[p].is_ascii_whitespace() {
            p += 1;
        }
        let name_start = p;
        while p < bytes.len()
            && (bytes[p].is_ascii_alphanumeric() || matches!(bytes[p], b'-' | b':' | b'_'))
        {
            p += 1;
        }
        if p == name_start {
            at = lt + 1;
            continue;
        }
        let name = &html[name_start..p];
        let attrs_start = p;
        let mut quote = None;
        let mut gt = None;
        while p < bytes.len() {
            let c = bytes[p];
            if let Some(q) = quote {
                if c == q {
                    quote = None;
                }
            } else if c == b'"' || c == b'\'' {
                quote = Some(c);
            } else if c == b'>' {
                gt = Some(p);
                break;
            }
            p += 1;
        }
        let Some(gt) = gt else {
            return None;
        };
        let attrs_raw = &html[attrs_start..gt];
        let mut attrs = attrs_raw.trim();
        let mut self_close = false;
        if let Some(stripped) = attrs.strip_suffix('/') {
            self_close = true;
            attrs = stripped.trim_end();
        }
        return Some(Tag {
            name,
            attrs,
            closing,
            self_close,
            start: lt,
            end: gt + 1,
        });
    }
    None
}

pub fn is_void(name: &str) -> bool {
    VOID.iter().any(|v| v.eq_ignore_ascii_case(name))
}

#[derive(Clone, Debug)]
pub struct Element<'a> {
    pub tag: Tag<'a>,
    pub inner: &'a str,
    pub end: usize,
}

pub fn find_element<'a, F>(html: &'a str, from: usize, pred: F) -> Option<Element<'a>>
where
    F: Fn(&Tag<'a>) -> bool,
{
    let mut at = from;
    while let Some(tag) = next_tag(html, at) {
        at = tag.end;
        if tag.closing || !pred(&tag) {
            continue;
        }
        if tag.self_close || is_void(&tag.name) {
            return Some(Element {
                inner: "",
                end: tag.end,
                tag,
            });
        }
        let mut depth = 1usize;
        let mut scan = tag.end;
        while let Some(next) = next_tag(html, scan) {
            scan = next.end;
            if !next.is(tag.name) {
                continue;
            }
            if next.closing {
                depth -= 1;
                if depth == 0 {
                    return Some(Element {
                        inner: &html[tag.end..next.start],
                        end: next.end,
                        tag,
                    });
                }
            } else if !next.self_close && !is_void(&next.name) {
                depth += 1;
            }
        }
        return Some(Element {
            inner: &html[tag.end..],
            end: html.len(),
            tag,
        });
    }
    None
}

pub fn find_all<'a, F>(html: &'a str, from: usize, pred: F) -> Vec<Element<'a>>
where
    F: Fn(&Tag<'a>) -> bool,
{
    let mut out = Vec::new();
    let mut at = from;
    while let Some(element) = find_element(html, at, &pred) {
        if element.end <= at {
            break;
        }
        at = element.end;
        out.push(element);
    }
    out
}

pub fn find_by_id<'a>(html: &'a str, id: &str) -> Option<Element<'a>> {
    find_element(html, 0, |tag| tag.has_id(id))
}

pub fn find_by_class<'a>(html: &'a str, class: &str) -> Option<Element<'a>> {
    find_element(html, 0, |tag| tag.has_class(class))
}

pub fn find_by_class_in<'a>(html: &'a str, from: usize, class: &str) -> Option<Element<'a>> {
    find_element(html, from, |tag| tag.has_class(class))
}

fn attr_from(attrs: &str, wanted: &str) -> Option<String> {
    let bytes = attrs.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        while at < bytes.len() && (bytes[at].is_ascii_whitespace() || bytes[at] == b'/') {
            at += 1;
        }
        let start = at;
        while at < bytes.len()
            && !bytes[at].is_ascii_whitespace()
            && !matches!(bytes[at], b'=' | b'/' | b'>')
        {
            at += 1;
        }
        if at == start {
            at += 1;
            continue;
        }
        let name = &attrs[start..at];
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let mut value = String::new();
        if at < bytes.len() && bytes[at] == b'=' {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            if at < bytes.len() && (bytes[at] == b'"' || bytes[at] == b'\'') {
                let quote = bytes[at];
                at += 1;
                let vstart = at;
                while at < bytes.len() && bytes[at] != quote {
                    at += 1;
                }
                value = decode_entities(&attrs[vstart..at]);
                if at < bytes.len() {
                    at += 1;
                }
            } else {
                let vstart = at;
                while at < bytes.len() && !bytes[at].is_ascii_whitespace() && bytes[at] != b'>' {
                    at += 1;
                }
                value = decode_entities(&attrs[vstart..at]);
            }
        }
        if name.eq_ignore_ascii_case(wanted) {
            return Some(value);
        }
    }
    None
}

pub fn has_class_token(attrs: &str, class: &str) -> bool {
    let bytes = attrs.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let nstart = at;
        while at < bytes.len() && !bytes[at].is_ascii_whitespace() && bytes[at] != b'=' {
            at += 1;
        }
        if nstart == at {
            at += 1;
            continue;
        }
        let name = &attrs[nstart..at];
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        if at < bytes.len() && bytes[at] == b'=' {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            if at < bytes.len() && (bytes[at] == b'"' || bytes[at] == b'\'') {
                let q = bytes[at];
                let vstart = at + 1;
                let mut vend = vstart;
                while vend < bytes.len() && bytes[vend] != q {
                    vend += 1;
                }
                if name.eq_ignore_ascii_case("class") {
                    let value = decode_entities(&attrs[vstart..vend]);
                    if value
                        .split_ascii_whitespace()
                        .any(|t| t.eq_ignore_ascii_case(class))
                    {
                        return true;
                    }
                }
                at = (vend + 1).min(bytes.len());
            } else {
                let vstart = at;
                while at < bytes.len() && !bytes[at].is_ascii_whitespace() {
                    at += 1;
                }
                if name.eq_ignore_ascii_case("class") {
                    let value = decode_entities(&attrs[vstart..at]);
                    if value
                        .split_ascii_whitespace()
                        .any(|t| t.eq_ignore_ascii_case(class))
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn decode_entities(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'&' {
            let ch = text[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        if let Some(semi) = text[i..].find(';') {
            if semi <= 12 {
                let ent = &text[i + 1..i + semi];
                let decoded =
                    if let Some(hex) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
                        u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                    } else if let Some(dec) = ent.strip_prefix('#') {
                        dec.parse::<u32>().ok().and_then(char::from_u32)
                    } else {
                        match ent.to_ascii_lowercase().as_str() {
                            "amp" => Some('&'),
                            "lt" => Some('<'),
                            "gt" => Some('>'),
                            "quot" => Some('"'),
                            "apos" => Some('\''),
                            "nbsp" => Some(' '),
                            "hellip" => Some('\u{2026}'),
                            "mdash" => Some('\u{2014}'),
                            "ndash" => Some('\u{2013}'),
                            "rsquo" => Some('\u{2019}'),
                            "lsquo" => Some('\u{2018}'),
                            "rdquo" => Some('\u{201d}'),
                            "ldquo" => Some('\u{201c}'),
                            _ => None,
                        }
                    };
                if let Some(ch) = decoded {
                    out.push(ch);
                    i += semi + 1;
                    continue;
                }
            }
        }
        out.push('&');
        i += 1;
    }
    out
}

pub fn text_of(html: &str) -> String {
    let bytes = html.as_bytes();
    let mut out = String::new();
    let mut at = 0usize;
    let mut skip_until: Option<(usize, &str)> = None;
    while at < bytes.len() {
        if let Some((depth, name)) = skip_until.as_mut() {
            let Some(tag) = next_tag(html, at) else {
                break;
            };
            at = tag.end;
            if tag.is(name) {
                if tag.closing {
                    *depth = depth.saturating_sub(1);
                    if *depth == 0 {
                        skip_until = None;
                    }
                } else if !tag.self_close {
                    *depth += 1;
                }
            }
            continue;
        }
        let Some(lt) = html[at..].find('<') else {
            out.push_str(&decode_entities(&html[at..]));
            break;
        };
        let abs = at + lt;
        if abs > at {
            out.push_str(&decode_entities(&html[at..abs]));
        }
        let Some(tag) = next_tag(html, abs) else {
            break;
        };
        at = tag.end;
        if !tag.closing && (tag.is("script") || tag.is("style")) && !tag.self_close {
            skip_until = Some((1, if tag.is("script") { "script" } else { "style" }));
        }
        out.push(' ');
    }
    let mut collapsed = String::new();
    for word in out.split_ascii_whitespace() {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }
    collapsed
}

/// Remove every element whose class includes one of `classes`.
pub fn remove_by_classes(html: &str, classes: &[&str]) -> String {
    let mut out = html.to_string();
    loop {
        let found = find_element(&out, 0, |tag| {
            classes.iter().any(|class| tag.has_class(class))
        });
        let Some(element) = found else {
            break;
        };
        if element.end <= element.tag.start {
            break;
        }
        out.replace_range(element.tag.start..element.end, "");
    }
    out
}

/// Remove every element with `style="...display:none..."` or one of the
/// extra class names (Royal Road's anti-piracy lines).
pub fn remove_hidden(html: &str, hidden_classes: &[String]) -> String {
    let mut out = html.to_string();
    loop {
        let found = find_element(&out, 0, |tag| {
            let style_hidden = tag.attr("style").is_some_and(|style| {
                let compact: String = style
                    .chars()
                    .filter(|c| !c.is_ascii_whitespace())
                    .collect::<String>()
                    .to_ascii_lowercase();
                compact.contains("display:none")
            });
            style_hidden || hidden_classes.iter().any(|class| tag.has_class(class))
        });
        let Some(element) = found else {
            break;
        };
        if element.end <= element.tag.start {
            break;
        }
        out.replace_range(element.tag.start..element.end, "");
    }
    out
}

/// Class names hidden by `display:none` rules in `<style>` blocks.
pub fn hidden_classes_from_styles(html: &str) -> Vec<String> {
    let mut classes = Vec::new();
    let mut at = 0usize;
    while let Some(style) = find_element(html, at, |tag| tag.is("style")) {
        at = style.end;
        let css = style.inner;
        let bytes = css.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'.' {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric()
                        || bytes[end] == b'_'
                        || bytes[end] == b'-')
                {
                    end += 1;
                }
                if end > start {
                    if let Some(open) = css[end..].find('{') {
                        if let Some(close) = css[end + open..].find('}') {
                            let rule = &css[end + open + 1..end + open + close];
                            let compact: String = rule
                                .chars()
                                .filter(|c| !c.is_ascii_whitespace())
                                .collect::<String>()
                                .to_ascii_lowercase();
                            if compact.contains("display:none") {
                                let class = css[start..end].to_string();
                                if !classes.contains(&class) {
                                    classes.push(class);
                                }
                            }
                        }
                    }
                }
            }
            i += 1;
        }
    }
    classes
}

/// Absolute URL from a relative href/src (http, //, /root, relative).
pub fn resolve_url(href: &str, base: &str) -> String {
    let href = href.trim();
    if href.is_empty() {
        return String::new();
    }
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return href.to_string();
    }
    if lower.starts_with("//") {
        return format!("https:{href}");
    }
    let scheme_end = base.find("://").map_or(0, |i| i + 3);
    let origin_end = base[scheme_end..]
        .find('/')
        .map_or(base.len(), |i| scheme_end + i);
    let origin = &base[..origin_end];
    if href.starts_with('/') {
        return format!("{origin}{href}");
    }
    let path = &base[origin_end..];
    let dir = match path.rfind('/') {
        Some(at) => &path[..=at],
        None => "/",
    };
    format!("{origin}{dir}{href}")
}

pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            let hex = |b: u8| -> u8 {
                match b {
                    b'0'..=b'9' => b - b'0',
                    b'a'..=b'f' => b - b'a' + 10,
                    _ => b - b'A' + 10,
                }
            };
            out.push((hex(bytes[i + 1]) << 4) | hex(bytes[i + 2]));
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
