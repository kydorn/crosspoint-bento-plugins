//! Pawchive identity helpers, ported from pawchive-inkapp's `lib/urls.lua`.

use alloc::format;
use alloc::string::{String, ToString};

pub const BASE_URL: &str = "https://pawchive.pw";
pub const API_BASE: &str = "https://pawchive.pw/api/v1";

fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_ascii_whitespace())
}

pub fn normalize(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut out = String::new();
    for part in lower.split_ascii_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

/// FNV-1a 32-bit, lowercase hex.
pub fn fnv1a_bytes(bytes: &[u8]) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for &byte in bytes {
        h ^= u32::from(byte);
        h = h.wrapping_mul(16_777_619);
    }
    format!("{:08x}", h)
}

pub fn fnv1a(s: &str) -> String {
    fnv1a_bytes(s.as_bytes())
}

pub fn hash(s: &str) -> String {
    fnv1a(s)
}

/// Percent-encode a query value (RFC 3986 unreserved kept; space as %20).
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for &byte in s.as_bytes() {
        let keep = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Decode a query component: '+' is a space, %XX decoded when valid.
pub fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%'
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

use alloc::vec::Vec;

pub fn fiction_id(service: &str, creator: &str, series: &str) -> String {
    format!("pw-{service}-{creator}-{}", fnv1a(&normalize(series)))
}

pub fn chapter_url(service: &str, creator: &str, id: &str) -> String {
    format!("{API_BASE}/{service}/user/{creator}/post/{id}")
}

pub fn web_url(service: &str, creator: &str, series: Option<&str>) -> String {
    let base = format!("{BASE_URL}/{service}/user/{creator}");
    match series {
        Some(series) => format!("{base}?q={}", encode(series)),
        None => base,
    }
}

/// The post id after `/post/` (letters, digits, `_`, `-`).
pub fn post_id(url: &str) -> Option<String> {
    let mut at = 0;
    while let Some(rel) = url[at..].find("/post/") {
        let start = at + rel + 6;
        let rest = &url[start..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or(rest.len());
        if end > 0 {
            return Some(rest[..end].to_string());
        }
        at = start;
    }
    None
}

pub fn chapter_key(url: &str) -> String {
    match post_id(url) {
        Some(id) => format!("pw-post-{id}"),
        None => url.to_string(),
    }
}

pub fn chapter_id(key: &str) -> Option<u32> {
    let (_, digits) = key.rsplit_once(':')?;
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

pub fn has_duplicate_keys(urls: &[String]) -> bool {
    let mut seen: Vec<String> = Vec::new();
    for url in urls {
        let key = chapter_key(url);
        if seen.contains(&key) {
            return true;
        }
        seen.push(key);
    }
    false
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ref {
    pub service: String,
    pub creator: String,
    /// Some("") is an unnamed series; None means creator feed (no ?q=).
    pub series: Option<String>,
}

/// Parse a pawchive.pw creator or API link.
pub fn parse_ref(url: &str) -> Option<Ref> {
    let lower = url.to_ascii_lowercase();
    if !lower.contains("pawchive.pw") {
        return None;
    }
    // Find "pawchive.pw" (case-insensitive) and parse what follows.
    let domain_pos = lower.find("pawchive.pw")?;
    let after = &url[domain_pos + "pawchive.pw".len()..];
    let (is_api, rest) = if let Some(rest) = after.strip_prefix("/api/v1/") {
        (true, rest)
    } else if let Some(rest) = after.strip_prefix('/') {
        (false, rest)
    } else {
        return None;
    };
    let _ = is_api;
    // service = [%a]+
    let bytes = rest.as_bytes();
    let mut at = 0;
    while at < bytes.len() && bytes[at].is_ascii_alphabetic() {
        at += 1;
    }
    if at == 0 {
        return None;
    }
    let service = rest[..at].to_ascii_lowercase();
    let rest = rest.get(at..)?.strip_prefix("/user/")?;
    let bytes = rest.as_bytes();
    let mut at = 0;
    while at < bytes.len()
        && (bytes[at].is_ascii_alphanumeric() || matches!(bytes[at], b'.' | b'_' | b'-'))
    {
        at += 1;
    }
    if at == 0 {
        return None;
    }
    let creator = rest[..at].to_string();
    let tail = &rest[at..];
    if tail.starts_with("/post") || tail.starts_with("/profile") {
        return None;
    }
    let mut series = None;
    if let Some(qpos) = tail.find('?') {
        let mut query = &tail[qpos + 1..];
        if let Some(hash) = query.find('#') {
            query = &query[..hash];
        }
        let mut value = None;
        if let Some(rest) = query.strip_prefix("q=") {
            value = Some(rest.split('&').next().unwrap_or(""));
        } else if let Some(pos) = query.find("&q=") {
            value = Some(query[pos + 3..].split('&').next().unwrap_or(""));
        }
        if let Some(value) = value {
            series = Some(decode(value));
        }
    }
    Some(Ref {
        service,
        creator,
        series,
    })
}

pub fn utf8_truncate(s: &str, max_chars: usize, max_bytes: usize) -> String {
    let mut out = String::new();
    let mut chars = 0;
    for ch in s.chars() {
        let width = ch.len_utf8();
        if chars + 1 > max_chars || out.len() + width > max_bytes {
            break;
        }
        out.push(ch);
        chars += 1;
    }
    out
}

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn clean_name(s: &str) -> String {
    let mut t = String::new();
    let mut last_space = false;
    for ch in s.chars() {
        if ch.is_ascii_control()
            || matches!(
                ch,
                '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '~'
            )
        {
            continue;
        }
        if ch.is_ascii_whitespace() {
            if !last_space {
                t.push(' ');
            }
            last_space = true;
        } else {
            t.push(ch);
            last_space = false;
        }
    }
    let t = t.trim_matches(|c: char| c == '.' || c == ' ');
    let t = utf8_truncate(t, 80, 120);
    let t = t.trim_matches(|c: char| c == '.' || c == ' ');
    if t.is_empty() {
        return "Untitled".to_string();
    }
    if RESERVED.contains(&t.to_ascii_uppercase().as_str()) {
        return format!("{t}_");
    }
    t.to_string()
}

pub fn safe_name(s: &str) -> String {
    clean_name(s)
}

pub fn app_file_safe(s: &str) -> String {
    clean_name(s)
}

pub fn trim_str(s: &str) -> &str {
    trim(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    #[test]
    fn books_and_ids() {
        assert_eq!(normalize("  My   Novel  "), "my novel");
        assert_eq!(normalize(""), "");
        assert_eq!(
            web_url(
                "patreon",
                "62031128",
                Some("Awakening in the Altered World")
            ),
            "https://pawchive.pw/patreon/user/62031128?q=Awakening%20in%20the%20Altered%20World"
        );
        assert_eq!(
            web_url("patreon", "62031128", Some("")),
            "https://pawchive.pw/patreon/user/62031128?q="
        );
        assert_eq!(
            web_url("patreon", "62031128", None),
            "https://pawchive.pw/patreon/user/62031128"
        );
        assert_eq!(
            parse_ref(&web_url("patreon", "62031128", Some("")))
                .unwrap()
                .series,
            Some(String::new())
        );
        let api = chapter_url("patreon", "62031128", "177410290");
        assert_eq!(
            api,
            "https://pawchive.pw/api/v1/patreon/user/62031128/post/177410290"
        );
        assert_eq!(post_id(&api).as_deref(), Some("177410290"));
        assert_eq!(chapter_key(&api), "pw-post-177410290");
        assert_eq!(chapter_id("pw-post-177410290"), None);
        assert_eq!(chapter_id("site:42"), Some(42));
        assert!(has_duplicate_keys(&[
            api.clone(),
            chapter_url("patreon", "62031128", "177410290")
        ]));
        assert!(!has_duplicate_keys(&[
            api.clone(),
            chapter_url("patreon", "62031128", "177410291")
        ]));
        assert!(!has_duplicate_keys(&[]));
    }

    #[test]
    fn refs() {
        let r = parse_ref("https://pawchive.pw/api/v1/patreon/user/62031128?q=Awakening%20in%20the%20Altered%20World&o=50").unwrap();
        assert_eq!(r.service, "patreon");
        assert_eq!(r.creator, "62031128");
        assert_eq!(r.series.as_deref(), Some("Awakening in the Altered World"));
        assert_eq!(
            parse_ref("https://pawchive.pw/patreon/user/62031128?q=Awakening+in+the+Altered+World")
                .unwrap()
                .series
                .as_deref(),
            Some("Awakening in the Altered World")
        );
        assert_eq!(
            parse_ref("pawchive.pw/patreon/user/62031128")
                .unwrap()
                .series,
            None
        );
        assert_eq!(
            parse_ref("https://pawchive.pw/api/v1/patreon/user/65197953?q=")
                .unwrap()
                .series,
            Some(String::new())
        );
        assert!(parse_ref("https://pawchive.pw/patreon/user/1/post/2").is_none());
        assert!(parse_ref("https://pawchive.pw/patreon/user/1/profile").is_none());
        assert_eq!(
            parse_ref("https://PAWCHIVE.PW/patreon/user/62031128?q=x")
                .unwrap()
                .series
                .as_deref(),
            Some("x")
        );
        assert!(parse_ref("https://pawchive.pw/api/v1/posts?q=x").is_none());
        assert!(parse_ref("https://example.com/patreon/user/1?q=x").is_none());
        assert_eq!(
            parse_ref("https://pawchive.pw/patreon/user/1?o=50&q=Two%20Words#frag")
                .unwrap()
                .series
                .as_deref(),
            Some("Two Words")
        );
        assert_eq!(
            parse_ref("https://pawchive.pw/api/v1/patreon/user/1?o=50&q=Two%20Words")
                .unwrap()
                .series
                .as_deref(),
            Some("Two Words")
        );
    }

    #[test]
    fn percent_and_hashes() {
        assert_eq!(
            encode("Awakening in the Altered World"),
            "Awakening%20in%20the%20Altered%20World"
        );
        assert_eq!(
            encode("a+b/c?d=e&f~g_h-i.j"),
            "a%2Bb%2Fc%3Fd%3De%26f~g_h-i.j"
        );
        assert_eq!(encode("café"), "caf%C3%A9");
        assert_eq!(
            decode("Awakening+in%20the%20Altered%20World"),
            "Awakening in the Altered World"
        );
        assert_eq!(decode("%E2%80%94"), "—");
        assert_eq!(
            decode(&encode("Hello World & 転生 — 100%")),
            "Hello World & 転生 — 100%"
        );
        let id1 = fiction_id("patreon", "62031128", "Awakening in the Altered World");
        let id2 = fiction_id("patreon", "62031128", "awakening in the   altered world");
        assert_eq!(id1, id2);
        assert_eq!(
            id1,
            format!(
                "pw-patreon-62031128-{}",
                hash("awakening in the altered world")
            )
        );
        assert_ne!(fiction_id("patreon", "62031128", "Awakening"), id1);
        assert_ne!(
            fiction_id("fanbox", "62031128", "Awakening in the Altered World"),
            id1
        );
        assert_eq!(hash(""), "811c9dc5");
        assert_eq!(hash("awakening in the altered world"), "52424b57");
        assert_eq!(hash("Return of the Runebound Professor"), "71733142");
        assert_eq!(hash("転生した"), "9c0e607c");
        assert_eq!(fnv1a_bytes(&[0, 255, b'a', b'b', b'c']), "afd56440");
    }

    #[test]
    fn safe_names() {
        assert_eq!(safe_name("  My   Novel  "), "My Novel");
        assert_eq!(safe_name("A/B:C*D?\"E<F>G|H~I"), "ABCDEFGHI");
        assert_eq!(safe_name("a\nb\tc"), "abc");
        assert_eq!(safe_name(".hidden book."), "hidden book");
        assert_eq!(safe_name("..."), "Untitled");
        assert_eq!(safe_name(""), "Untitled");
        assert_eq!(safe_name("///"), "Untitled");
        assert_eq!(safe_name(&"a".repeat(100)).chars().count(), 80);
        let cjk = safe_name(&"転".repeat(100));
        assert!(cjk.len() <= 120 && cjk.chars().count() <= 80 && cjk.chars().count() == 40);
        assert_eq!(safe_name("CON"), "CON_");
        assert!(safe_name(&"a".repeat(200)).len() + 5 <= 128);
        assert_eq!(app_file_safe("Book: One?.epub"), "Book One.epub");
        assert_eq!(app_file_safe("~Book~"), "Book");
        assert_eq!(app_file_safe(".hidden"), "hidden");
        assert_eq!(app_file_safe("Trailing . "), "Trailing");
    }
}
