//! Chapter HTML helpers: XHTML sanitizer, image URL extraction/rewriting and
//! XHTML wrappers, ported from pawchive-inkapp's `lib/htmltext.lua`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::pw::trim_str;
use crate::pw::{PostFile, clean_content};

const VOID_TAGS: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];
const DROP_TAGS: [&str; 5] = ["script", "style", "iframe", "object", "embed"];
const RAW_TAGS: [&str; 2] = ["script", "style"];

pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let code = ch as u32;
        if code < 0x20 && !matches!(code, 9 | 10 | 13) {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn xml_unescape_basic(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn xml_char_ok(v: u32) -> bool {
    v == 9
        || v == 10
        || v == 13
        || (32..=0xD7FF).contains(&v)
        || (0xE000..=0xFFFD).contains(&v)
        || (0x10000..=0x10FFFF).contains(&v)
}

fn clean_numeric_refs(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' && bytes.get(i + 1) == Some(&b'#') {
            if bytes.get(i + 2).is_some_and(|b| *b == b'x' || *b == b'X') {
                let mut at = i + 3;
                while at < bytes.len() && bytes[at].is_ascii_hexdigit() {
                    at += 1;
                }
                if at > i + 3 && bytes.get(at) == Some(&b';') {
                    let digits = &s[i + 3..at];
                    let v = u32::from_str_radix(digits, 16).unwrap_or(u32::MAX);
                    if xml_char_ok(v) {
                        out.push_str("&#x");
                        out.push_str(digits);
                        out.push(';');
                    }
                    i = at + 1;
                    continue;
                }
            } else {
                let mut at = i + 2;
                while at < bytes.len() && bytes[at].is_ascii_digit() {
                    at += 1;
                }
                if at > i + 2 && bytes.get(at) == Some(&b';') {
                    let digits = &s[i + 2..at];
                    let v = digits.parse::<u32>().unwrap_or(u32::MAX);
                    if xml_char_ok(v) {
                        out.push_str("&#");
                        out.push_str(digits);
                        out.push(';');
                    }
                    i = at + 1;
                    continue;
                }
            }
        }
        let ch = s[i..].chars().next().unwrap_or('&');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn fix_amp(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            let mut end = i + 1;
            while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'#') {
                end += 1;
            }
            if end > i + 1 && bytes.get(end) == Some(&b';') {
                let ent = &s[i + 1..end];
                let lower = ent.to_ascii_lowercase();
                let digits = lower.strip_prefix('#');
                let valid = match digits {
                    Some(d) if d.starts_with('x') => {
                        !d[1..].is_empty() && d[1..].bytes().all(|b| b.is_ascii_hexdigit())
                    }
                    Some(d) => !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()),
                    None => matches!(lower.as_str(), "amp" | "lt" | "gt" | "quot" | "apos"),
                };
                if valid {
                    out.push('&');
                    out.push_str(ent);
                    out.push(';');
                    i = end + 1;
                    continue;
                }
            }
            out.push_str("&amp;");
            i += 1;
        } else {
            let ch = s[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn strip_bad_controls(s: &str) -> String {
    s.chars()
        .filter(|ch| {
            let code = *ch as u32;
            !(code < 0x20 && !matches!(code, 9 | 10 | 13))
        })
        .collect()
}

fn clean_text(s: &str) -> String {
    let s = strip_bad_controls(s);
    fix_amp(&clean_numeric_refs(&s))
}

fn clean_attr_value(s: &str) -> String {
    let s = strip_bad_controls(s);
    let s = fix_amp(&clean_numeric_refs(&s));
    s.replace('"', "&quot;").replace('<', "&lt;")
}

fn decode_url_for_check(s: &str) -> String {
    // Numeric refs (semicolon optional), then named entities, then %XX,
    // strip whitespace/controls, lowercase.
    let bytes = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' && bytes.get(i + 1) == Some(&b'#') {
            let (hex, start) = if bytes.get(i + 2).is_some_and(|b| *b == b'x' || *b == b'X') {
                (true, i + 3)
            } else {
                (false, i + 2)
            };
            let mut at = start;
            while at < bytes.len()
                && (if hex {
                    bytes[at].is_ascii_hexdigit()
                } else {
                    bytes[at].is_ascii_digit()
                })
            {
                at += 1;
            }
            if at > start {
                let digits = &s[start..at];
                let value = if hex {
                    u32::from_str_radix(digits, 16).ok()
                } else {
                    digits.parse::<u32>().ok()
                };
                if let Some(v) = value.filter(|v| *v <= 0x7F) {
                    out.push(char::from_u32(v).unwrap_or('?'));
                } else {
                    out.push('?');
                }
                i = at;
                if bytes.get(i) == Some(&b';') {
                    i += 1;
                }
                continue;
            }
        }
        if bytes[i] == b'&' {
            let mut at = i + 1;
            while at < bytes.len() && bytes[at].is_ascii_alphanumeric() {
                at += 1;
            }
            if at > i + 1 && bytes.get(at) == Some(&b';') {
                let name = s[i + 1..at].to_ascii_lowercase();
                let mapped = match name.as_str() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "colon" => Some(':'),
                    "tab" => Some('\t'),
                    "newline" => Some('\n'),
                    "nbsp" => Some(' '),
                    _ => None,
                };
                if let Some(ch) = mapped {
                    out.push(ch);
                } else {
                    out.push('&');
                    out.push_str(&name);
                    out.push(';');
                }
                i = at + 1;
                continue;
            }
        }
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
            let v = (hex(bytes[i + 1]) << 4) | hex(bytes[i + 2]);
            if v < 128 {
                out.push(v as char);
            } else {
                out.push('%');
                out.push(bytes[i + 1] as char);
                out.push(bytes[i + 2] as char);
            }
            i += 3;
            continue;
        }
        let byte = bytes[i];
        if byte >= 127 || byte < 0x20 {
            i += 1;
            continue;
        }
        if byte < 0x80 {
            out.push(byte.to_ascii_lowercase() as char);
            i += 1;
        } else {
            let ch = s[i..].chars().next().unwrap_or('?');
            out.push(ch.to_ascii_lowercase());
            i += ch.len_utf8();
        }
    }
    out
}

fn unsafe_url(value: &str) -> bool {
    let s = decode_url_for_check(value);
    s.starts_with("javascript:") || s.starts_with("vbscript:") || s.starts_with("data:")
}

struct Attr {
    name: String,
    value: String,
    has_value: bool,
}

enum ParsedTag {
    Closing(String),
    Open {
        name: String,
        attrs: Vec<Attr>,
        self_close: bool,
    },
}

fn parse_tag(inner: &str) -> Option<ParsedTag> {
    let bytes = inner.as_bytes();
    let len = bytes.len();
    let mut pos = 0;
    let skip = |pos: &mut usize| {
        while *pos < len && bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
    };
    skip(&mut pos);
    let mut closing = false;
    if pos < len && bytes[pos] == b'/' {
        closing = true;
        pos += 1;
        skip(&mut pos);
    }
    if pos >= len || !bytes[pos].is_ascii_alphabetic() {
        return None;
    }
    let start = pos;
    pos += 1;
    while pos < len
        && (bytes[pos].is_ascii_alphanumeric() || matches!(bytes[pos], b'_' | b':' | b'-'))
    {
        pos += 1;
    }
    let name = inner[start..pos].to_ascii_lowercase();
    if closing {
        return Some(ParsedTag::Closing(name));
    }
    let mut attrs = Vec::new();
    let mut self_close = false;
    while pos < len {
        skip(&mut pos);
        if pos >= len {
            break;
        }
        if bytes[pos] == b'/' {
            self_close = true;
            pos += 1;
            continue;
        }
        let an_start = pos;
        while pos < len
            && !bytes[pos].is_ascii_whitespace()
            && !matches!(bytes[pos], b'=' | b'/' | b'>')
        {
            pos += 1;
        }
        if pos == an_start {
            pos += 1;
            continue;
        }
        let aname = inner[an_start..pos].to_string();
        skip(&mut pos);
        let mut aval = String::new();
        let mut has_value = false;
        if pos < len && bytes[pos] == b'=' {
            has_value = true;
            pos += 1;
            skip(&mut pos);
            if pos < len && (bytes[pos] == b'"' || bytes[pos] == b'\'') {
                let quote = bytes[pos];
                pos += 1;
                let val_start = pos;
                while pos < len && bytes[pos] != quote {
                    pos += 1;
                }
                aval = inner[val_start..pos].to_string();
                if pos < len {
                    pos += 1;
                }
            } else {
                let val_start = pos;
                while pos < len {
                    let ch = bytes[pos];
                    if ch.is_ascii_whitespace() {
                        break;
                    }
                    if ch == b'/'
                        && (pos + 1 >= len || {
                            let next = bytes[pos + 1];
                            next.is_ascii_whitespace() || next == b'>'
                        })
                    {
                        break;
                    }
                    pos += 1;
                }
                aval = inner[val_start..pos].to_string();
            }
        }
        attrs.push(Attr {
            name: aname,
            value: aval,
            has_value,
        });
    }
    Some(ParsedTag::Open {
        name,
        attrs,
        self_close,
    })
}

fn find_raw_close(html: &str, from: usize, tag: &str) -> Option<usize> {
    let lower = html.to_ascii_lowercase();
    let needle = format!("</{tag}");
    let mut at = from;
    while let Some(rel) = lower[at..].find(&needle) {
        let start = at + rel;
        let mut p = start + needle.len();
        while p < lower.len() && lower.as_bytes()[p].is_ascii_whitespace() {
            p += 1;
        }
        if lower.as_bytes().get(p) == Some(&b'>') {
            return Some(p + 1);
        }
        at = start + 1;
    }
    None
}

/// Turn cleaned HTML into well-formed XHTML: balance tags, quote attributes,
/// drop event handlers / javascript URLs, strip XML-illegal chars and refs.
pub fn sanitize_xhtml(html: &str) -> String {
    let html = strip_bad_controls(html);
    let bytes = html.as_bytes();
    let n = bytes.len();
    let mut out = String::with_capacity(html.len());
    let mut stack: Vec<String> = Vec::new();
    let mut i = 0;
    while i < n {
        let Some(rel) = html[i..].find('<') else {
            out.push_str(&clean_text(&html[i..]));
            break;
        };
        let lt = i + rel;
        if lt > i {
            out.push_str(&clean_text(&html[i..lt]));
        }
        let mut j = lt + 1;
        let mut quote: Option<u8> = None;
        while j < n {
            let c = bytes[j];
            if let Some(q) = quote {
                if c == q {
                    quote = None;
                }
            } else if c == b'"' || c == b'\'' {
                quote = Some(c);
            } else if c == b'>' {
                break;
            }
            j += 1;
        }
        if j >= n {
            out.push_str("&lt;");
            out.push_str(&clean_text(&html[lt + 1..]));
            break;
        }
        let inner = &html[lt + 1..j];
        let advance = j + 1;
        match parse_tag(inner) {
            None => {
                out.push_str("&lt;");
                out.push_str(&clean_text(inner));
                out.push_str("&gt;");
            }
            Some(ParsedTag::Closing(name)) => {
                if !name.contains(':') {
                    if let Some(idx) = stack.iter().rposition(|n| *n == name) {
                        while stack.len() >= idx + 1 {
                            if let Some(nm) = stack.pop() {
                                out.push_str("</");
                                out.push_str(&nm);
                                out.push('>');
                            }
                        }
                    }
                }
            }
            Some(ParsedTag::Open {
                name,
                attrs,
                self_close,
            }) => {
                if name.contains(':') {
                    // Namespaced element: drop markers, keep text.
                } else if RAW_TAGS.contains(&name.as_str()) {
                    if !self_close {
                        i = find_raw_close(&html, j + 1, &name).unwrap_or(n);
                        continue;
                    }
                } else if !DROP_TAGS.contains(&name.as_str()) {
                    out.push('<');
                    out.push_str(&name);
                    let mut seen: Vec<String> = Vec::new();
                    for attr in attrs {
                        let an = attr.name.to_ascii_lowercase();
                        if seen.contains(&an) {
                            continue;
                        }
                        seen.push(an.clone());
                        let mut keep = (an
                            .as_bytes()
                            .first()
                            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_'))
                            && an.bytes().all(|b| {
                                b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-')
                            })
                            && !an.contains(':');
                        if keep
                            && (an.starts_with("on")
                                || an == "xmlns"
                                || an == "srcdoc"
                                || an == "srcset")
                        {
                            keep = false;
                        }
                        let val = if attr.has_value {
                            attr.value
                        } else {
                            String::new()
                        };
                        if keep
                            && matches!(
                                an.as_str(),
                                "href" | "src" | "action" | "formaction" | "poster" | "background"
                            )
                            && unsafe_url(&val)
                        {
                            keep = false;
                        }
                        if keep {
                            out.push(' ');
                            out.push_str(&an);
                            out.push_str("=\"");
                            out.push_str(&clean_attr_value(&val));
                            out.push('"');
                        }
                    }
                    if self_close || VOID_TAGS.contains(&name.as_str()) {
                        out.push_str("/>");
                    } else {
                        out.push('>');
                        stack.push(name);
                    }
                }
            }
        }
        i = advance;
    }
    while let Some(name) = stack.pop() {
        out.push_str("</");
        out.push_str(&name);
        out.push('>');
    }
    out
}

pub fn resolve_url(src: &str, base: Option<&str>) -> Option<String> {
    let src = trim_str(src);
    if src.is_empty() {
        return None;
    }
    let lower = src.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(src.to_string());
    }
    if lower.starts_with("//") {
        return Some(format!("https:{src}"));
    }
    if lower.starts_with("data:") {
        return None;
    }
    let base = base.unwrap_or("https://pawchive.pw/");
    let (origin, path) = match base.find("://") {
        Some(scheme_end) => {
            let after = &base[scheme_end + 3..];
            match after.find('/') {
                Some(slash) => (
                    base[..scheme_end + 3 + slash].to_string(),
                    after[slash..].to_string(),
                ),
                None => (base.to_string(), "/".to_string()),
            }
        }
        None => (base.to_string(), "/".to_string()),
    };
    if src.starts_with('/') {
        return Some(format!("{origin}{src}"));
    }
    let dir = match path.rfind('/') {
        Some(at) => &path[..at],
        None => "",
    };
    Some(format!("{origin}{dir}/{src}"))
}

fn attr_src(tag: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let bytes = tag.as_bytes();
    let lbytes = lower.as_bytes();
    let mut at = 1;
    while at + 2 < lbytes.len() {
        if lbytes[at] == b's'
            && lbytes.get(at + 1) == Some(&b'r')
            && lbytes.get(at + 2) == Some(&b'c')
            && (at == 1 || lbytes[at - 1].is_ascii_whitespace())
        {
            let mut p = at + 3;
            while p < lbytes.len() && lbytes[p].is_ascii_whitespace() {
                p += 1;
            }
            if lbytes.get(p) == Some(&b'=') {
                p += 1;
                while p < lbytes.len() && lbytes[p].is_ascii_whitespace() {
                    p += 1;
                }
                let value = if p < bytes.len() && (bytes[p] == b'"' || bytes[p] == b'\'') {
                    let quote = bytes[p];
                    p += 1;
                    let start = p;
                    while p < bytes.len() && bytes[p] != quote {
                        p += 1;
                    }
                    &tag[start..p]
                } else {
                    let start = p;
                    while p < bytes.len() && !bytes[p].is_ascii_whitespace() && bytes[p] != b'>' {
                        p += 1;
                    }
                    &tag[start..p]
                };
                let value = value.strip_suffix('/').unwrap_or(value);
                return Some(xml_unescape_basic(value));
            }
        }
        at += 1;
    }
    None
}

fn find_img_tags(html: &str) -> Vec<(usize, usize)> {
    let lower = html.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(rel) = lower[at..].find("<img") {
        let start = at + rel;
        if bytes
            .get(start + 4)
            .is_some_and(|b| b.is_ascii_alphabetic())
        {
            at = start + 4;
            continue;
        }
        let Some(gt) = lower[start..].find('>') else {
            break;
        };
        spans.push((start, start + gt + 1));
        at = start + gt + 1;
    }
    spans
}

pub fn collect_images(html: &str, base_url: &str) -> Vec<String> {
    let mut list = Vec::new();
    for (start, end) in find_img_tags(html) {
        if let Some(raw) = attr_src(&html[start..end]) {
            if let Some(url) = resolve_url(&raw, Some(base_url)) {
                if !list.contains(&url) {
                    list.push(url);
                }
            }
        }
    }
    list
}

/// mapping URL -> image file name under images/ (None drops the img).
pub fn rewrite_images<F>(html: &str, base_url: &str, mut mapping: F) -> String
where
    F: FnMut(&str) -> Option<String>,
{
    let mut out = String::with_capacity(html.len());
    let mut at = 0;
    for (start, end) in find_img_tags(html) {
        out.push_str(&html[at..start]);
        let raw = attr_src(&html[start..end]);
        let url = raw.and_then(|raw| resolve_url(&raw, Some(base_url)));
        if let Some(url) = url {
            if let Some(name) = mapping(&url) {
                out.push_str("<img src=\"images/");
                out.push_str(&xml_escape(&name));
                out.push_str("\" alt=\"\"/>");
            }
        }
        at = end;
    }
    out.push_str(&html[at..]);
    out
}

pub fn image_mime(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        _ => None,
    }
}

pub fn image_ext_from_data(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) || head.starts_with(&[0xFF, 0xD8]) {
        return Some("jpg");
    }
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        return Some("gif");
    }
    None
}

pub fn chapter_xhtml(title: &str, body_html: &str) -> String {
    let t = xml_escape(title);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"en\" lang=\"en\">\n<head><title>{t}</title></head>\n<body>\n<h1>{t}</h1>\n{body_html}\n</body>\n</html>\n"
    )
}

pub fn mime_of_name(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    image_mime(ext).unwrap_or("application/octet-stream")
}

/// A picture-only post's fallback body from a fetched image name.
pub fn picture_body(image_name: &str) -> String {
    format!(
        "<p><img src=\"images/{}\" alt=\"\"/></p>",
        xml_escape(image_name)
    )
}

/// Collect image URLs from a post's `content` after clean+sanitize, or from
/// its file fallback for picture-only posts.
pub fn chapter_image_urls(raw_html: &str, file: Option<&PostFile>) -> Vec<String> {
    if crate::pw::is_blank_content(raw_html) {
        if let Some(file) = file {
            return crate::pw::post_file_urls(file);
        }
        return Vec::new();
    }
    let cleaned = sanitize_xhtml(&clean_content(raw_html));
    collect_images(&cleaned, "https://pawchive.pw/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_messy_html() {
        let messy = "<p>unclosed <b><i>bold</b></i><p class=foo>text <img src=x/> & <script>bad</script><a href=\"javascript:alert(1)\" onclick=\"x()\">link</a> &#1; &#0; <br>";
        let clean = sanitize_xhtml(messy);
        assert_eq!(sanitize_xhtml(&clean), clean, "idempotent");
        assert!(!clean.contains("<script"));
        assert!(!clean.contains("javascript:"));
        assert!(!clean.contains("onclick"));
        assert!(clean.contains("class=\"foo\""));
        assert!(clean.contains("src=\"x\""));
        assert!(clean.contains("<br/>"));
        assert_eq!(clean.matches("<p>").count(), 1);
        assert_eq!(clean.matches("<p").count(), 2);
    }

    #[test]
    fn sanitize_hardening() {
        let dirty = [
            "<p id=\"one\" id=\"two\" class=\"k\" 1bad=\"x\" good=\"ok\">a</p>",
            "<p foo:bar=\"unbound\" xmlns:foo=\"urn:x\" xml:lang=\"en\" xlink:href=\"https://x\">b</p>",
            "<x:widget attr=\"1\">inside</x:widget>",
            "<a href=\"java&#115;cript:alert(1)\">e1</a>",
            "<a href=\"&#106;avascript&#x3a;alert(1)\">e2</a>",
            "<a href=\" java&#9;script:alert(1)\">e3</a>",
            "<a href=\"data:text/html,<script>alert(1)</script>\">e4</a>",
            "<img src=\"jav&#97;script:alert(1)\" alt=\"x\"/>",
            "<a href=\"https://example.com/?a=1&amp;b=2\" title=\"a<b\">ok</a>",
            "<p>before<script>SECRET1<b>bold</b></script>after</p>",
            "<style>body{SECRET2}</style>",
            "<p>tail<script>SECRET3 unclosed",
        ]
        .concat();
        let out = sanitize_xhtml(&dirty);
        let clean2 = sanitize_xhtml(&out);
        assert_eq!(clean2, out, "idempotent");
        assert_eq!(out.matches("id=\"one\"").count(), 1);
        assert!(!out.contains("id=\"two\""));
        assert!(!out.contains("1bad"));
        assert!(out.contains("good=\"ok\""));
        assert!(!out.contains("foo:bar"));
        assert!(!out.contains("xmlns"));
        assert!(!out.contains("xlink"));
        assert!(!out.contains("x:widget"));
        assert!(out.contains("inside"));
        assert!(!out.to_ascii_lowercase().contains("javascript"));
        assert!(!out.contains("java&#115;"));
        assert!(!out.contains("&#106;avascript"));
        assert!(!out.contains("jav&#97;script"));
        assert!(!out.to_ascii_lowercase().contains("data:text/html"));
        assert!(!out.to_ascii_lowercase().contains("srcdoc"));
        assert!(!out.contains("SECRET1"));
        assert!(!out.contains("SECRET2"));
        assert!(!out.contains("SECRET3"));
        assert!(out.contains("before") && out.contains("after") && out.contains("tail"));
        assert!(out.contains("title=\"a&lt;b\""));
        assert!(out.contains("href=\"https://example.com/?a=1&amp;b=2\""));
    }

    #[test]
    fn images_and_urls() {
        assert_eq!(
            resolve_url("https://img/x.png", Some("https://pawchive.pw/")),
            Some("https://img/x.png".into())
        );
        assert_eq!(
            resolve_url("//img/x.png", Some("https://pawchive.pw/")),
            Some("https://img/x.png".into())
        );
        assert_eq!(
            resolve_url("/a.png", Some("https://pawchive.pw/patreon/user/1")),
            Some("https://pawchive.pw/a.png".into())
        );
        assert_eq!(
            resolve_url("pic.png", Some("https://pawchive.pw/a/b")),
            Some("https://pawchive.pw/a/pic.png".into())
        );
        assert_eq!(resolve_url("data:image/png;base64,x", None), None);
        let html =
            "<p><img src=\"https://img.pawchive.pw/a.png\"/><img src='b.png'><img src=x></p>";
        let urls = collect_images(html, "https://pawchive.pw/");
        assert_eq!(urls.len(), 3);
        assert_eq!(urls[0], "https://img.pawchive.pw/a.png");
        assert_eq!(urls[1], "https://pawchive.pw/b.png");
        let rewritten = rewrite_images(html, "https://pawchive.pw/", |url| {
            if url.ends_with("a.png") {
                Some("img-1.png".into())
            } else {
                None
            }
        });
        assert_eq!(rewritten, "<p><img src=\"images/img-1.png\" alt=\"\"/></p>");
        assert_eq!(image_ext_from_data(&[0xFF, 0xD8, 0xFF]), Some("jpg"));
        assert_eq!(image_ext_from_data(b"\x89PNG\r\n\x1a\n"), Some("png"));
        assert_eq!(image_ext_from_data(b"GIF89a"), Some("gif"));
        assert_eq!(image_ext_from_data(b"<html>"), None);
        assert_eq!(image_mime("jpeg"), Some("image/jpeg"));
    }
}
