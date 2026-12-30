//! Pure Pawchive title/series/range/grouping/HTML cleanup helpers, ported
//! from pawchive-inkapp's `lib/parser.lua` (itself following the CrossPoint
//! plugin's `pwSeriesOf`/`pwSameSeries`/`pwChapterTitle`/`chapterNum`).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// A chapter/range number as parsed from a title or the range dialog. The
/// site's numbers are normally whole; decimals like "Chapter 88.5" exist.
/// Stored as a fixed decimal (whole + fraction/scale) to keep soft-float out
/// of the RV32IM image.
#[derive(Clone, Copy, Debug)]
pub struct Num {
    pub whole: u32,
    frac: u32,
    scale: u32,
}

impl Num {
    pub const fn from_int(whole: u32) -> Num {
        Num {
            whole,
            frac: 0,
            scale: 1,
        }
    }

    /// Parse `digits[.digits]` (the shape Lua's `%d+%.?%d*` matches).
    pub fn parse(text: &str) -> Option<Num> {
        let bytes = text.as_bytes();
        let mut at = 0;
        let start = at;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        if at == start {
            return None;
        }
        let mut whole: u32 = 0;
        for &byte in &bytes[start..at] {
            whole = whole
                .saturating_mul(10)
                .saturating_add(u32::from(byte - b'0'));
        }
        if at < bytes.len() && bytes[at] == b'.' {
            at += 1;
            let frac_start = at;
            while at < bytes.len() && bytes[at].is_ascii_digit() {
                at += 1;
            }
            let mut frac: u32 = 0;
            let mut scale: u32 = 1;
            for &byte in &bytes[frac_start..at] {
                if scale < 1_000_000_000 {
                    frac = frac
                        .saturating_mul(10)
                        .saturating_add(u32::from(byte - b'0'));
                    scale = scale.saturating_mul(10);
                }
            }
            return Some(Num { whole, frac, scale });
        }
        Some(Num {
            whole,
            frac: 0,
            scale: 1,
        })
    }

    /// Parse the leading numeric token, like Lua's `%d+%.?%d*` at a position.
    fn parse_prefix(text: &str) -> Option<(Num, usize, usize)> {
        let bytes = text.as_bytes();
        let mut at = 0;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        if at == 0 {
            return None;
        }
        let mut end = at;
        if end < bytes.len() && bytes[end] == b'.' {
            end += 1;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
        }
        let num = Num::parse(&text[..end])?;
        Some((num, 0, end))
    }

    pub fn floor(self) -> u32 {
        self.whole
    }

    pub fn is_zero(self) -> bool {
        self.whole == 0 && self.frac == 0
    }

    /// The number as JSON/decimal text, without trailing fractional zeros.
    pub fn decimal_string(self) -> String {
        if self.frac == 0 {
            return self.whole.to_string();
        }
        let mut digits = 0u32;
        let mut scale = self.scale;
        while scale > 1 {
            scale /= 10;
            digits += 1;
        }
        let mut frac = String::new();
        let mut divisor = 10u32.saturating_pow(digits.saturating_sub(1));
        let mut value = self.frac;
        while divisor > 0 {
            let digit = value / divisor;
            value %= divisor;
            frac.push(char::from(b'0' + (digit % 10) as u8));
            divisor /= 10;
        }
        while frac.ends_with('0') {
            frac.pop();
        }
        if frac.is_empty() {
            self.whole.to_string()
        } else {
            format!("{}.{}", self.whole, frac)
        }
    }
}

impl PartialEq for Num {
    fn eq(&self, other: &Num) -> bool {
        self.cmp(other) == core::cmp::Ordering::Equal
    }
}

impl Eq for Num {}

impl PartialOrd for Num {
    fn partial_cmp(&self, other: &Num) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Num {
    fn cmp(&self, other: &Num) -> core::cmp::Ordering {
        match self.whole.cmp(&other.whole) {
            core::cmp::Ordering::Equal => {
                let left = u64::from(self.frac) * u64::from(other.scale);
                let right = u64::from(other.frac) * u64::from(self.scale);
                left.cmp(&right)
            }
            order => order,
        }
    }
}

/// A Pawchive post/chapter, as the feed JSON carries it plus the fields the
/// parser derives.
#[derive(Clone, Debug, Default)]
pub struct Post {
    pub id: String,
    pub user: String,
    pub service: String,
    pub title: String,
    pub published: String,
    pub content: String,
    pub substring: String,
    pub file: Option<PostFile>,
    pub excerpt: String,
    pub chapter_title: String,
    pub num: Option<Num>,
    /// Stable chapter URL/key used by range/partial helpers in tests and by
    /// the app (`chapter_url`).
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PostFile {
    pub path: String,
    pub temp_url: String,
    pub server: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub from: Num,
    pub to: Option<Num>,
}

impl Range {
    pub fn new(from: Option<Num>, to: Option<Num>) -> Option<Range> {
        if from.is_none() && to.is_none() {
            return None;
        }
        Some(Range {
            from: from.unwrap_or_else(|| Num::from_int(1)),
            to,
        })
    }

    pub fn ints(from: Option<u32>, to: Option<u32>) -> Option<Range> {
        Range::new(from.map(Num::from_int), to.map(Num::from_int))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub service: String,
    pub creator: String,
    pub series: String,
    pub posts: Vec<Post>,
}

pub fn trim_str(text: &str) -> &str {
    trim(text)
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_ascii_whitespace())
}

pub fn norm(text: &str) -> String {
    let mut out = String::new();
    for part in text.to_ascii_lowercase().split_ascii_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

fn strip_trailing(mut text: &str) -> String {
    loop {
        let before = text;
        text = text.trim_end_matches(|c: char| c.is_ascii_whitespace());
        text = text.trim_end_matches(|c: char| {
            matches!(c, '-' | ':' | ';' | ',' | '|' | '/' | '(' | '[' | '{')
        });
        for sep in ['\u{00b7}', '\u{2013}', '\u{2014}'] {
            if let Some(rest) = text.strip_suffix(sep) {
                text = rest;
            }
        }
        if text == before {
            return text.to_string();
        }
    }
}

const MARKERS: [&str; 12] = [
    "chapter", "chap", "ch", "c", "episode", "ep", "volume", "vol", "part", "pt", "no", "",
];

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
}

/// Byte offset where the earliest chapter marker starts, if any.
fn marker_start(title: &str) -> Option<usize> {
    let lower = title.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut best: Option<usize> = None;
    for marker in MARKERS.iter().filter(|m| !m.is_empty()) {
        let marker = marker.as_bytes();
        let mut pos = 0;
        while pos + marker.len() <= bytes.len() {
            let boundary = pos == 0 || !is_word(bytes[pos - 1]);
            if boundary && &bytes[pos..pos + marker.len()] == marker {
                let mut after = pos + marker.len();
                if after < bytes.len() && matches!(bytes[after], b':' | b'.') {
                    after += 1;
                }
                while after < bytes.len() && bytes[after].is_ascii_whitespace() {
                    after += 1;
                }
                if after < bytes.len() && bytes[after].is_ascii_digit() {
                    best = Some(match best {
                        Some(old) => old.min(pos),
                        None => pos,
                    });
                }
            }
            pos += 1;
        }
    }
    best
}

struct Compact {
    at: usize,
    prefix: String,
    num: Num,
}

fn compact_marker(title: &str) -> Option<Compact> {
    let bytes = title.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() {
        if bytes[pos] == b'B' && (pos == 0 || !is_word(bytes[pos - 1])) {
            let mut at = pos + 1;
            let book_start = at;
            while at < bytes.len() && bytes[at].is_ascii_digit() {
                at += 1;
            }
            if at > book_start && at < bytes.len() && bytes[at] == b'C' {
                let book = &title[book_start..at];
                at += 1;
                while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                    at += 1;
                }
                let ch_start = at;
                while at < bytes.len() && bytes[at].is_ascii_digit() {
                    at += 1;
                }
                if at > ch_start {
                    let after_word = at == bytes.len() || !is_word(bytes[at]);
                    if after_word {
                        let num = Num::parse(&title[ch_start..at])?;
                        if pos > 0 {
                            let tail = &title[at..];
                            let rest = tail.trim_start_matches(|c: char| c.is_ascii_whitespace());
                            let separated = tail.is_empty()
                                || tail
                                    .trim_start_matches(|c: char| c.is_ascii_whitespace())
                                    .starts_with(['-', ':', '.'])
                                || rest.starts_with('\u{2013}')
                                || rest.starts_with('\u{2014}');
                            if !separated {
                                return None;
                            }
                        }
                        return Some(Compact {
                            at: pos,
                            prefix: format!("B{book}C"),
                            num,
                        });
                    }
                }
            }
        }
        pos += 1;
    }
    None
}

/// A search query that is only a compact book code ("B6C", "b6c") names a
/// book, not a chapter. Returns its canonical form, or None for a full code
/// or any other text.
pub fn compact_code(query: &str) -> Option<String> {
    let s = trim(query);
    let bytes = s.as_bytes();
    if bytes.len() >= 3 && (bytes[0] == b'B' || bytes[0] == b'b') {
        let mid = &s[1..s.len() - 1];
        if bytes[bytes.len() - 1] == b'C' || bytes[bytes.len() - 1] == b'c' {
            if !mid.is_empty() && mid.bytes().all(|b| b.is_ascii_digit()) {
                return Some(format!("B{mid}C"));
            }
        }
    }
    None
}

/// The series name a post title carries.
pub fn series_of(title: &str) -> String {
    let t = trim(title);
    let mut s: &str;
    if let Some(cut) = marker_start(t) {
        s = &t[..cut];
    } else if let Some(marker) = compact_marker(t) {
        let before = trim(&t[..marker.at]);
        if before.is_empty() {
            return marker.prefix;
        }
        let series = strip_trailing(before);
        return if !series.is_empty() {
            series
        } else {
            marker.prefix
        };
    } else {
        s = t;
    }
    // A bare number starts the chapter part ("Savage Awakening 670. The End").
    // Lua's pattern is `%d[%d.,:)]*`: it consumes trailing punctuation such
    // as the ")" in "Update (2024) new schedule", which keeps that name whole.
    if let Some(digit_at) = s.find(|c: char| c.is_ascii_digit()) {
        let bytes = s.as_bytes();
        let mut token_end = digit_at + 1;
        while token_end < bytes.len()
            && (bytes[token_end].is_ascii_digit()
                || matches!(bytes[token_end], b'.' | b',' | b':' | b')'))
        {
            token_end += 1;
        }
        let token = &s[digit_at..token_end];
        let after = trim(&s[token_end..]);
        let ends_punct = token.ends_with('.') || token.ends_with(':');
        let starts_alpha = after
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_alphabetic());
        if ends_punct || !starts_alpha {
            let bare = strip_trailing(&s[..digit_at]);
            if bare.len() > 1 {
                s = &s[..digit_at];
            } else {
                s = t;
            }
        }
    }
    strip_trailing(s)
}

fn utf8_chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

/// Damerau-Levenshtein (optimal string alignment) over characters.
fn edit_distance(a: &[char], b: &[char]) -> usize {
    let n = b.len();
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut prev2: Vec<usize> = Vec::new();
    for i in 1..=a.len() {
        let mut cur = alloc::vec![0usize; n + 1];
        cur[0] = i;
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(prev2[j - 2] + 1);
            }
            cur[j] = v;
        }
        prev2 = prev;
        prev = cur;
    }
    prev[n]
}

/// Two edits are the same series when close enough; scales with length.
pub fn same_series(a: &str, b: &str) -> bool {
    let x = norm(a);
    let y = norm(b);
    if x == y {
        return true;
    }
    let cx = utf8_chars(&x);
    let cy = utf8_chars(&y);
    let len = cx.len().max(cy.len());
    if cx.len().abs_diff(cy.len()) > 4 {
        return false;
    }
    let d = edit_distance(&cx, &cy);
    // d <= len * 0.1 (integer comparison, avoiding floats)
    (d * 10 <= len) || (d == 1 && len >= 4)
}

fn strip_leading_space_and_dashes(s: &str) -> &str {
    let s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let s = s.strip_prefix('\u{2013}').map_or(s, |rest| {
        rest.trim_start_matches(|c: char| c.is_ascii_whitespace())
    });
    s.strip_prefix('\u{2014}').map_or(s, |rest| {
        rest.trim_start_matches(|c: char| c.is_ascii_whitespace())
    })
}

/// The chapter title: the post title without its series name, however that
/// name was spelled in the title.
pub fn chapter_title(title: &str) -> String {
    let t = trim(title);
    let name = series_of(t);
    if name.is_empty() {
        return t.to_string();
    }
    let at = t.to_ascii_lowercase().find(&name.to_ascii_lowercase());
    let Some(at) = at else {
        return t.to_string();
    };
    if !t.is_char_boundary(at + name.len()) {
        return t.to_string();
    }
    let rest = trim(&t[at + name.len()..]);
    let bracket = rest
        .trim_start_matches(|c: char| {
            c.is_ascii_whitespace()
                || matches!(c, '-' | '\u{2013}' | '\u{2014}' | ':' | ';' | ',' | '.')
        })
        .starts_with(['(', '[', '{']);
    let mut rest = rest.trim_start_matches(|c: char| {
        c.is_ascii_whitespace()
            || matches!(
                c,
                '-' | '\u{2013}' | '\u{2014}' | ':' | ';' | ',' | '.' | '(' | '[' | '{'
            )
    });
    if bracket {
        rest = rest.trim_end_matches(|c: char| matches!(c, ')' | ']' | '}' | ' ' | '\t'));
    }
    if rest.is_empty() {
        t.to_string()
    } else {
        rest.to_string()
    }
}

/// The chapter number a title carries.
pub fn chapter_num(title: &str) -> Option<Num> {
    let t = trim(title);
    let lower = t.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    for marker in ["chapter", "chap", "ch"] {
        let marker_bytes = marker.as_bytes();
        let mut pos = 0;
        while pos + marker_bytes.len() <= bytes.len() {
            let boundary = pos == 0 || !is_word(bytes[pos - 1]);
            if boundary && &bytes[pos..pos + marker_bytes.len()] == marker_bytes {
                let mut at = pos + marker_bytes.len();
                if at < bytes.len() && bytes[at] == b'.' {
                    at += 1;
                }
                while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                    at += 1;
                }
                if at < bytes.len() && bytes[at] == b'#' {
                    at += 1;
                }
                while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                    at += 1;
                }
                if let Some((num, _, _)) = Num::parse_prefix(&lower[at..]) {
                    return Some(num);
                }
            }
            pos += 1;
        }
    }
    if let Some(c) = compact_marker(t) {
        return Some(c.num);
    }
    // A chapter title already stripped of its series can start with its
    // number: "72 - Broken, Unbowed", "670. The Final Fight".
    let trimmed = t.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        let bytes = trimmed.as_bytes();
        let mut at = 0;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        if at < bytes.len() && bytes[at] == b'.' {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_digit() {
                at += 1;
            }
        }
        let end = at;
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let delim = at == bytes.len()
            || matches!(bytes[at], b'-' | b':' | b'.' | b')' | b']')
            || trimmed[at..].starts_with('\u{2013}')
            || trimmed[at..].starts_with('\u{2014}');
        if delim {
            return Num::parse(&trimmed[..end]);
        }
    }
    None
}

/// Chapters a range picks by site chapter number, falling back to positions
/// when most titles have no number.
pub fn chapters_in_range(chapters: &[Post], range: Option<Range>) -> Vec<Post> {
    let Some(range) = range else {
        return chapters.to_vec();
    };
    let from = if range.from.is_zero() {
        Num::from_int(1)
    } else {
        range.from
    };
    if let Some(to) = range.to {
        if to < from {
            return Vec::new();
        }
    }
    let nums: Vec<Option<Num>> = chapters.iter().map(|c| chapter_num(&c.title)).collect();
    let numbered = nums.iter().filter(|n| n.is_some()).count();
    let mut out = Vec::new();
    if numbered * 2 < chapters.len() {
        let first = from.floor().max(1) as usize;
        let last = range
            .to
            .map_or(chapters.len(), |to| to.floor() as usize)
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
            Some(to) => match num {
                Some(n) => n <= to,
                None => position <= to,
            },
            None => true,
        };
        if in_from && in_to {
            out.push(chapter.clone());
        }
    }
    out
}

/// Partial download marker: the whole count when the selection leaves
/// chapters after it, else None.
pub fn partial_of<F>(chapters: &[Post], selected_urls: &[String], url_key: F) -> Option<u32>
where
    F: Fn(&str) -> String,
{
    let newest = chapters.last()?;
    let newest_key = url_key(&newest.url);
    for url in selected_urls {
        if url_key(url) == newest_key {
            return None;
        }
    }
    Some(chapters.len() as u32)
}

/// Chapters after the last selected one.
pub fn chapters_after<F>(chapters: &[Post], selected_urls: &[String], url_key: F) -> Vec<Post>
where
    F: Fn(&str) -> String,
{
    let selected: Vec<String> = selected_urls.iter().map(|u| url_key(u)).collect();
    let mut last = 0usize;
    for (index, chapter) in chapters.iter().enumerate() {
        if selected.iter().any(|key| *key == url_key(&chapter.url)) {
            last = index + 1;
        }
    }
    chapters.iter().skip(last).cloned().collect()
}

/// URLs of `wanted` not in `delivered`, in order.
pub fn remaining_urls<F>(wanted: &[String], delivered: &[String], url_key: F) -> Vec<String>
where
    F: Fn(&str) -> String,
{
    let have: Vec<String> = delivered.iter().map(|u| url_key(u)).collect();
    wanted
        .iter()
        .filter(|url| !have.iter().any(|key| *key == url_key(url)))
        .cloned()
        .collect()
}

/// Whether a partial book stays partial after a rebuild.
pub fn partial_after_rebuild<F>(
    partial_of: Option<u32>,
    queued_urls: Option<&[String]>,
    delivered_urls: &[String],
    intended_urls: &[String],
    url_key: F,
) -> Option<u32>
where
    F: Fn(&str) -> String + Copy,
{
    let partial = partial_of?;
    if let Some(queued) = queued_urls {
        if !queued.is_empty() && remaining_urls(queued, delivered_urls, url_key).is_empty() {
            return None;
        }
    }
    if remaining_urls(intended_urls, delivered_urls, url_key).is_empty() {
        return None;
    }
    Some(partial)
}

/// The last `count` chapters, floor of a decimal count.
pub fn last_chapters(chapters: &[Post], count: Num) -> Vec<Post> {
    let count = count.floor();
    if count == 0 {
        return Vec::new();
    }
    let count = count as usize;
    let first = chapters.len().saturating_sub(count);
    chapters[first..].to_vec()
}

/// Group a creator's posts into the series they belong to, preserving order;
/// the most common series spelling names the book.
pub fn groups(posts: &[Post]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for post in posts {
        if post.id.is_empty() || !seen.contains(&post.id) {
            if !post.id.is_empty() {
                seen.push(post.id.clone());
            }
            let name = series_of(&post.title);
            let mut found = None;
            for (index, group) in out.iter().enumerate() {
                if group.service == post.service
                    && group.creator == post.user
                    && same_series(&group.series, &name)
                {
                    found = Some(index);
                    break;
                }
            }
            let index = match found {
                Some(index) => index,
                None => {
                    out.push(Group {
                        service: post.service.clone(),
                        creator: post.user.clone(),
                        series: name,
                        posts: Vec::new(),
                    });
                    out.len() - 1
                }
            };
            out[index].posts.push(post.clone());
        }
    }
    for group in &mut out {
        let mut names: Vec<(String, usize)> = Vec::new();
        let mut best: Option<(String, usize)> = None;
        for post in &group.posts {
            let name = series_of(&post.title);
            let count = if let Some(entry) = names.iter_mut().find(|(n, _)| *n == name) {
                entry.1 += 1;
                entry.1
            } else {
                names.push((name.clone(), 1));
                1
            };
            if best
                .as_ref()
                .is_none_or(|(_, best_count)| count > *best_count)
            {
                best = Some((name, count));
            }
        }
        if let Some((name, _)) = best {
            group.series = name;
        }
    }
    out
}

/// Walk pages newest first collecting one series, stopping at the first
/// known post.
pub fn scan_series<P>(
    mut next_page: P,
    series: &str,
    known: Option<&[String]>,
    page_size: usize,
) -> (Vec<Post>, bool, Vec<Post>)
where
    P: FnMut(u32) -> Option<Vec<Post>>,
{
    let unnamed = series.is_empty();
    let mut out = Vec::new();
    let mut all = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut partial = false;
    let mut offset: u32 = 0;
    while let Some(posts) = next_page(offset) {
        if posts.is_empty() {
            break;
        }
        let raw_count = posts.len();
        let mut fresh = 0usize;
        for post in posts {
            if !post.id.is_empty() && !seen.contains(&post.id) {
                seen.push(post.id.clone());
                fresh += 1;
                all.push(post.clone());
                let name = series_of(&post.title);
                let mine = if unnamed {
                    name.is_empty()
                } else {
                    same_series(&name, series)
                };
                if mine {
                    if known.is_some_and(|ids| ids.iter().any(|id| *id == post.id)) {
                        partial = true;
                        break;
                    }
                    out.push(post);
                }
            }
        }
        if partial || fresh == 0 || raw_count < page_size {
            break;
        }
        offset += page_size as u32;
    }
    (out, partial, all)
}

/// A post whose text is empty (or only an empty paragraph) is picture-only.
pub fn is_blank_content(html: &str) -> bool {
    if html.to_ascii_lowercase().contains("<img") {
        return false;
    }
    let bytes = html.as_bytes();
    let mut text = String::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'<' {
            if let Some(end) = html[at..].find('>') {
                at += end + 1;
                continue;
            }
        }
        text.push(bytes[at] as char);
        at += 1;
    }
    let s = text.replace("&nbsp;", " ").replace("&#160;", " ");
    s.chars().all(|c| c.is_ascii_whitespace())
}

/// Image URLs a picture-only post carries, tried in order.
pub fn post_file_urls(file: &PostFile) -> Vec<String> {
    let mut urls = Vec::new();
    if !file.path.is_empty() {
        urls.push(format!(
            "https://img.pawchive.pw/thumbnail/data{}",
            file.path
        ));
    }
    if !file.temp_url.is_empty() {
        urls.push(file.temp_url.clone());
    }
    if !file.server.is_empty() && !file.path.is_empty() {
        urls.push(format!("{}{}", file.server, file.path));
    }
    urls
}

/// Plain text of a post excerpt.
pub fn html_to_text(html: &str) -> String {
    let mut s = String::new();
    let bytes = html.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'<' {
            if let Some(end) = html[at..].find('>') {
                s.push(' ');
                at += end + 1;
                continue;
            }
        }
        if bytes[at].is_ascii() {
            s.push(bytes[at] as char);
        } else {
            let ch = html[at..].chars().next().unwrap_or(' ');
            s.push(ch);
            at += ch.len_utf8();
            continue;
        }
        at += 1;
    }
    let mut s = s
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    let mut out = String::new();
    for part in s.split_ascii_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(part);
    }
    s = out;
    trim(&s).to_string()
}

const XHTML_TAGS: [&str; 79] = [
    "a",
    "abbr",
    "article",
    "aside",
    "audio",
    "b",
    "bdi",
    "bdo",
    "blockquote",
    "br",
    "caption",
    "center",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "details",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "font",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "i",
    "img",
    "input",
    "ins",
    "kbd",
    "li",
    "main",
    "mark",
    "nav",
    "ol",
    "p",
    "picture",
    "pre",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "section",
    "small",
    "source",
    "span",
    "strike",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "track",
    "tt",
    "u",
    "ul",
    "var",
    "video",
    "wbr",
];

fn is_void(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn escape_unknown_tags(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        let Some(rel) = s[i..].find('<') else {
            out.push_str(&s[i..]);
            break;
        };
        let at = i + rel;
        out.push_str(&s[i..at]);
        let rest = &s[at + 1..];
        let rb = rest.as_bytes();
        let mut pre_len = 0;
        if rb.first() == Some(&b'/') {
            pre_len = 1;
        }
        if rb.get(pre_len).is_some_and(u8::is_ascii_alphabetic) {
            let mut name_len = pre_len + 1;
            while rb.get(name_len).is_some_and(|b| b.is_ascii_alphanumeric()) {
                name_len += 1;
            }
            let name = &rest[pre_len..name_len];
            let lower = name.to_ascii_lowercase();
            if XHTML_TAGS.contains(&lower.as_str()) {
                out.push('<');
                out.push_str(&rest[..name_len]);
                i = at + 1 + name_len;
                continue;
            }
        }
        out.push_str("&lt;");
        i = at + 1;
    }
    out
}

fn escape_ampersands(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        let Some(rel) = s[i..].find('&') else {
            out.push_str(&s[i..]);
            break;
        };
        let at = i + rel;
        out.push_str(&s[i..at]);
        let rest = &s[at + 1..];
        let mut end = 0;
        while end < rest.len()
            && (rest.as_bytes()[end].is_ascii_alphanumeric() || rest.as_bytes()[end] == b'#')
        {
            end += 1;
        }
        if end > 0 && rest.as_bytes().get(end) == Some(&b';') {
            let ent = &rest[..end];
            let lower = ent.to_ascii_lowercase();
            if let Some(dec) = lower.strip_prefix('#') {
                if !dec.is_empty() && dec.bytes().all(|b| b.is_ascii_digit()) {
                    out.push('&');
                    out.push_str(&lower);
                    out.push(';');
                    i = at + 1 + end + 1;
                    continue;
                }
            }
            if let Some(hex) = lower.strip_prefix("#x") {
                if !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    out.push_str("&#x");
                    out.push_str(hex);
                    out.push(';');
                    i = at + 1 + end + 1;
                    continue;
                }
            }
            if matches!(lower.as_str(), "amp" | "lt" | "gt" | "quot" | "apos") {
                out.push('&');
                out.push_str(&lower);
                out.push(';');
                i = at + 1 + end + 1;
                continue;
            }
            if let Some(named) = named_entity(&lower) {
                out.push_str(named);
                i = at + 1 + end + 1;
                continue;
            }
        }
        out.push_str("&amp;");
        i = at + 1;
    }
    out
}

fn named_entity(lower: &str) -> Option<&'static str> {
    match lower {
        "nbsp" => Some("&#160;"),
        "mdash" => Some("&#8212;"),
        "ndash" => Some("&#8211;"),
        "hellip" => Some("&#8230;"),
        "lsquo" => Some("&#8216;"),
        "rsquo" => Some("&#8217;"),
        "ldquo" => Some("&#8220;"),
        "rdquo" => Some("&#8221;"),
        _ => None,
    }
}

/// Clean Pawchive publishing HTML just enough for an XHTML chapter: drop
/// scripts/styles/iframes/comments, escape unknown tags and bare ampersands,
/// self-close void tags. (Then `htmltext::sanitize_xhtml` balances tags.)
pub fn clean_content(html: &str) -> String {
    let mut s = html.to_string();
    // Remove script/style/iframe blocks, case-insensitively, shortest match
    // to the closing tag (Lua `.-` non-greedy). Repeated until none left.
    for tag in ["script", "style", "iframe"] {
        s = remove_blocks(&s, tag);
    }
    // Self-closing script tags and comments.
    s = remove_self_closing(&s, "script");
    s = remove_comments(&s);
    s = escape_unknown_tags(&s);
    s = self_close_void(&s);
    escape_ampersands(&s)
}

fn remove_blocks(s: &str, tag: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let open_prefix = format!("<{tag}");
    let close = format!("</{tag}");
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    while let Some(rel) = lower[at..].find(&open_prefix) {
        let start = at + rel;
        let after_name = start + open_prefix.len();
        // Must be a tag: next char is whitespace, '>', or '/'.
        let next = lower.as_bytes().get(after_name).copied();
        if !matches!(next, Some(b' ' | b'\t' | b'\n' | b'\r' | b'>' | b'/')) {
            out.push_str(&s[at..start + 1]);
            at = start + 1;
            continue;
        }
        let Some(gt) = lower[after_name..].find('>') else {
            out.push_str(&s[at..]);
            return out;
        };
        let open_end = after_name + gt + 1;
        // Find closing tag `</tag` followed by optional whitespace then '>'.
        let mut search = open_end;
        let mut close_end = None;
        while let Some(rel_close) = lower[search..].find(&close) {
            let cstart = search + rel_close;
            let mut p = cstart + close.len();
            while lower
                .as_bytes()
                .get(p)
                .is_some_and(|b| b.is_ascii_whitespace())
            {
                p += 1;
            }
            if lower.as_bytes().get(p) == Some(&b'>') {
                close_end = Some(p + 1);
                break;
            }
            search = cstart + 1;
        }
        out.push_str(&s[at..start]);
        match close_end {
            Some(end) => at = end,
            None => {
                // Unclosed script/style/iframe: drop the rest like Lua's
                // non-greedy match failing does nothing. For script/style the
                // sanitizer drops raw text; keep the rest so sanitizer can.
                out.push_str(&s[start..open_end]);
                at = open_end;
            }
        }
    }
    out.push_str(&s[at..]);
    out
}

fn remove_self_closing(s: &str, tag: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let prefix = format!("<{tag}");
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    while let Some(rel) = lower[at..].find(&prefix) {
        let start = at + rel;
        let after = start + prefix.len();
        let Some(gt) = lower[after..].find('>') else {
            out.push_str(&s[at..]);
            return out;
        };
        let end = after + gt + 1;
        if lower[after..end - 1].trim_end().ends_with('/') {
            out.push_str(&s[at..start]);
            at = end;
        } else {
            out.push_str(&s[at..start + 1]);
            at = start + 1;
        }
    }
    out.push_str(&s[at..]);
    out
}

fn remove_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    while let Some(rel) = s[at..].find("<!--") {
        let start = at + rel;
        out.push_str(&s[at..start]);
        if let Some(end_rel) = s[start + 4..].find("-->") {
            at = start + 4 + end_rel + 3;
        } else {
            return out;
        }
    }
    out.push_str(&s[at..]);
    out
}

fn self_close_void(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            let ch = s[i..].chars().next().unwrap_or('<');
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        // Parse `<name attrs>` where name starts with a letter (Lua pattern
        // `<(%a+)([^>/]*)>`).
        let rest = &s[i + 1..];
        let rb = rest.as_bytes();
        let mut name_len = 0;
        while rb.get(name_len).is_some_and(|b| b.is_ascii_alphabetic()) {
            name_len += 1;
        }
        if name_len == 0 {
            out.push('<');
            i += 1;
            continue;
        }
        let mut end = name_len;
        while end < rb.len() && rb[end] != b'>' && rb[end] != b'/' {
            end += 1;
        }
        if end < rb.len() && rb[end] == b'>' {
            let name = &rest[..name_len];
            let attrs = &rest[name_len..end];
            out.push('<');
            out.push_str(name);
            out.push_str(attrs);
            if is_void(&name.to_ascii_lowercase()) {
                out.push('/');
            }
            out.push('>');
            i += 1 + end + 1;
        } else {
            out.push('<');
            i += 1;
        }
    }
    out
}

/// Parse a Pawchive creator/search listing HTML page into post metadata
/// (id, title, published, service, user) without loading chapter content.
/// Returns None when the page is not a listing (for example a Cloudflare
/// challenge).
pub fn parse_listing_page(html: &str) -> Option<Vec<Post>> {
    if !html.contains("post-card") && !html.contains("card-list__items") {
        return None;
    }
    let cards = crate::dom::find_all(html, 0, |tag| {
        tag.is("article") && tag.has_class("post-card")
    });
    let mut out = Vec::new();
    for card in cards {
        let id = card.tag.attr("data-id").unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        let title = crate::dom::find_element(card.inner, 0, |tag| {
            tag.is("header") && tag.has_class("post-card__header")
        })
        .map(|element| crate::dom::text_of(element.inner))
        .unwrap_or_default();
        let published = crate::dom::find_element(card.inner, 0, |tag| {
            tag.is("time") && tag.attr("datetime").is_some()
        })
        .and_then(|element| element.tag.attr("datetime"))
        .map(|value| value.replacen(' ', "T", 1))
        .unwrap_or_default();
        out.push(Post {
            id,
            user: card.tag.attr("data-user").unwrap_or_default(),
            service: card.tag.attr("data-service").unwrap_or_default(),
            title,
            published,
            ..Post::default()
        });
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    fn ch(n: u32) -> Post {
        Post {
            id: n.to_string(),
            url: format!("u{n}"),
            title: format!("Chapter {n}: x"),
            ..Post::default()
        }
    }

    #[test]
    fn listing_page_cards_without_content() {
        let html = r#"<div class="card-list__items">
          <article class="post-card post-card--preview" data-id="179462689" data-service="patreon" data-user="768711">
            <a href="/patreon/user/768711/post/179462689">
              <header class="post-card__header">The Daily Grind - Chapter &amp; 414</header>
              <footer><time class="timestamp" datetime="2026-12-26 19:52:09">2026-12-26</time></footer>
            </a>
          </article>
          <article class="post-card" data-id="178770297" data-service="patreon" data-user="768711">
            <header class="post-card__header">The Daily Grind - Chapter 413</header>
          </article>
        </div>"#;
        let posts = parse_listing_page(html).unwrap();
        assert_eq!(posts.len(), 2);
        assert_eq!(posts[0].id, "179462689");
        assert_eq!(posts[0].service, "patreon");
        assert_eq!(posts[0].user, "768711");
        assert_eq!(posts[0].title, "The Daily Grind - Chapter & 414");
        assert_eq!(posts[0].published, "2026-12-26T19:52:09");
        assert!(posts[0].content.is_empty());
        assert_eq!(posts[1].id, "178770297");
        assert!(parse_listing_page("<html><title>Just a moment...</title></html>").is_none());
    }

    #[test]
    fn series_names() {
        assert_eq!(norm("  My   Novel  "), "my novel");
        assert_eq!(norm(""), "");
        assert_eq!(
            series_of("Awakening in the Altered World — Chapter 96"),
            "Awakening in the Altered World"
        );
        assert_eq!(
            series_of("Awakening in the Altered World— C2"),
            "Awakening in the Altered World"
        );
        assert_eq!(
            series_of("Savage Awakening 670. The Final Fight (III)"),
            "Savage Awakening"
        );
        assert_eq!(series_of("Family(60)"), "Family");
        assert_eq!(
            series_of("Update (2024) new schedule"),
            "Update (2024) new schedule"
        );
        assert_eq!(series_of("Marvel : The Fool, 152-153"), "Marvel : The Fool");
        assert_eq!(
            series_of("One Piece: Fishing System Starting with Tohru! Chapter 166-170"),
            "One Piece: Fishing System Starting with Tohru!"
        );
        assert_eq!(
            series_of("Temporary Workaround for Fanbox Payments (pixivcoban)"),
            "Temporary Workaround for Fanbox Payments (pixivcoban)"
        );
        assert_eq!(
            series_of("Sword Art Online: The 10,001 Player , Chapter 93-94"),
            "Sword Art Online: The 10,001 Player"
        );
        assert_eq!(
            series_of("27 Kasım Canlı Yayın Kaydı"),
            "27 Kasım Canlı Yayın Kaydı"
        );
        assert_eq!(series_of("Chapter 87 : Lessons in Power"), "");
        assert_eq!(series_of("B6C72 - Broken, Unbowed"), "B6C");
        assert_eq!(series_of("B6C 72 - Broken, Unbowed"), "B6C");
        assert_eq!(series_of("B6C72"), "B6C");
        assert_eq!(
            series_of("Book of the Dead B6C72 - Broken"),
            "Book of the Dead"
        );
        assert_eq!(series_of("The B6C72 Protocol"), "The B6C72 Protocol");
        assert_eq!(series_of("AB6C72 - Broken"), "AB6C72 - Broken");
        assert_eq!(series_of("Project B6C72 - Chapter 5"), "Project B6C72");
    }

    #[test]
    fn compact_codes() {
        assert_eq!(compact_code("B6C"), Some("B6C".to_string()));
        assert_eq!(compact_code(" b6c "), Some("B6C".to_string()));
        assert_eq!(compact_code("B6C72"), None);
        assert_eq!(compact_code("B6C 72"), None);
        assert_eq!(compact_code("Book B6C"), None);
        assert_eq!(compact_code(""), None);
    }

    #[test]
    fn typo_series() {
        assert!(same_series(
            "Return of the Runebound Professor",
            "Return of the Runebond Professor"
        ));
        assert!(same_series(
            "Return of the Runebound Professor",
            "Return of the Runeobund Professor"
        ));
        assert!(same_series(
            "Return of the Runebound Professor",
            "Return of the Roonbound Professor"
        ));
        assert!(!same_series(
            "Return of the Runebound Professor",
            "Savage Awakening"
        ));
        assert!(!same_series("Family", "Famine"));
        assert!(same_series("転生した", "転生しろ"));
        assert!(!same_series("転生した", "異世界転生"));
    }

    #[test]
    fn chapter_titles() {
        assert_eq!(
            chapter_title("Awakening in the Altered World — Chapter 96"),
            "Chapter 96"
        );
        assert_eq!(chapter_title("Family(60)"), "60");
        assert_eq!(
            chapter_title("Savage Awakening 670. The Final Fight (III)"),
            "670. The Final Fight (III)"
        );
        assert_eq!(
            chapter_title("Return of the Runeobund Professor - Chapter 952"),
            "Chapter 952"
        );
        assert_eq!(chapter_title("Chapter 3"), "Chapter 3");
        assert_eq!(
            chapter_title("Seed of Hatred, Chapter 2 (Sasuke x Tsunade)"),
            "Chapter 2 (Sasuke x Tsunade)"
        );
        assert_eq!(
            chapter_title("My Novel - Chapter 5 (Part 2)"),
            "Chapter 5 (Part 2)"
        );
        assert_eq!(
            chapter_title("B6C72 - Broken, Unbowed"),
            "72 - Broken, Unbowed"
        );
        assert_eq!(
            chapter_title("B6C 72 - Broken, Unbowed"),
            "72 - Broken, Unbowed"
        );
        assert_eq!(
            chapter_title("Book of the Dead B6C72 - Broken"),
            "B6C72 - Broken"
        );
        assert_eq!(chapter_title("Project B6C72 - Chapter 5"), "Chapter 5");
        assert_eq!(chapter_title("The B6C72 Protocol"), "The B6C72 Protocol");
    }

    #[test]
    fn chapter_numbers() {
        let n = |s: &str| chapter_num(s);
        assert_eq!(n("Chapter 921: Bad Idea"), Some(Num::parse("921").unwrap()));
        assert_eq!(n("Ch. 5"), Some(Num::parse("5").unwrap()));
        assert_eq!(
            n("Chapter 88.5: Interlude"),
            Some(Num::parse("88.5").unwrap())
        );
        assert_eq!(n("Quick Update"), None);
        assert_eq!(
            n("B6C72 - Broken, Unbowed"),
            Some(Num::parse("72").unwrap())
        );
        assert_eq!(
            n("B6C 72 - Broken, Unbowed"),
            Some(Num::parse("72").unwrap())
        );
        assert_eq!(n("Book B6C72 - Broken"), Some(Num::parse("72").unwrap()));
        assert_eq!(n("B6C72"), Some(Num::parse("72").unwrap()));
        assert_eq!(n("The B6C72 Protocol"), None);
        assert_eq!(n("AB6C72 - Broken"), None);
        assert_eq!(
            n("Project B6C72 - Chapter 5"),
            Some(Num::parse("5").unwrap())
        );
    }

    #[test]
    fn ranges_are_chapter_numbers() {
        let list: Vec<Post> = [1, 2, 4, 719, 720, 920, 921, 922, 950, 983]
            .into_iter()
            .map(ch)
            .collect();
        let ids = |v: Vec<Post>| v.iter().map(|c| c.id.clone()).collect::<Vec<_>>().join(",");
        assert_eq!(
            ids(chapters_in_range(&list, Range::ints(Some(921), None))),
            "921,922,950,983"
        );
        assert_eq!(
            ids(chapters_in_range(&list, Range::ints(Some(719), Some(721)))),
            "719,720"
        );
        assert_eq!(ids(chapters_in_range(&list, None)), ids(list.clone()));
        assert_eq!(
            ids(chapters_in_range(&list, Range::ints(Some(5000), None))),
            ""
        );
        let unnumbered = vec![
            Post {
                id: "a".into(),
                title: "Prologue".into(),
                ..Post::default()
            },
            Post {
                id: "b".into(),
                title: "One".into(),
                ..Post::default()
            },
            Post {
                id: "c".into(),
                title: "Two".into(),
                ..Post::default()
            },
        ];
        assert_eq!(
            ids(chapters_in_range(&unnumbered, Range::ints(Some(2), None))),
            "b,c"
        );
        let b6c = vec![
            Post {
                id: "5".into(),
                title: "B6C5 - E".into(),
                ..Post::default()
            },
            Post {
                id: "2".into(),
                title: "B6C2 - B".into(),
                ..Post::default()
            },
            Post {
                id: "1".into(),
                title: "B6C1 - A".into(),
                ..Post::default()
            },
            Post {
                id: "4".into(),
                title: "B6C4 - D".into(),
                ..Post::default()
            },
            Post {
                id: "3".into(),
                title: "B6C3 - C".into(),
                ..Post::default()
            },
        ];
        assert_eq!(
            ids(chapters_in_range(&b6c, Range::ints(Some(1), Some(3)))),
            "2,1,3"
        );
        assert_eq!(
            ids(last_chapters(&list, Num::parse("3").unwrap())),
            "922,950,983"
        );
        assert_eq!(
            ids(last_chapters(&list, Num::parse("3.9").unwrap())),
            "922,950,983"
        );
        assert_eq!(last_chapters(&list, Num::from_int(0)).len(), 0);
        assert_eq!(last_chapters(&list, Num::from_int(99)).len(), list.len());
    }

    #[test]
    fn partial_and_tail_rules() {
        let list: Vec<Post> = [1, 2, 4, 719, 720, 920, 921, 922, 950, 983]
            .into_iter()
            .map(ch)
            .collect();
        let key = |s: &str| s.to_string();
        let sel = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(partial_of(&list, &sel(&["u4", "u719"]), key), Some(10));
        assert_eq!(
            partial_of(&list, &sel(&["u922", "u950", "u983"]), key),
            None
        );
        assert_eq!(partial_of(&list, &sel(&["u950", "u983"]), key), None);
        let all: Vec<String> = list.iter().map(|c| c.url.clone()).collect();
        assert_eq!(partial_of(&list, &all, key), None);
        assert_eq!(partial_of(&list, &[], key), Some(10));
        assert_eq!(
            chapters_after(&list, &sel(&["u4"]), key)
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>()
                .join(","),
            "719,720,920,921,922,950,983"
        );
        assert!(chapters_after(&list, &all, key).is_empty());
        assert_eq!(
            remaining_urls(&sel(&["a", "b", "c"]), &sel(&["a", "c"]), key).len(),
            1
        );
        assert!(remaining_urls(&sel(&["a", "b"]), &sel(&["a", "b"]), key).is_empty());
        assert_eq!(
            partial_after_rebuild(
                Some(10),
                Some(&sel(&["u983"])),
                &sel(&["u983"]),
                &sel(&["u983"]),
                key
            ),
            None
        );
        assert_eq!(
            partial_after_rebuild(
                Some(10),
                Some(&sel(&["u983"])),
                &sel(&["u950"]),
                &sel(&["u983"]),
                key
            ),
            Some(10)
        );
        assert_eq!(
            partial_after_rebuild(Some(10), None, &sel(&["u950"]), &sel(&["u950"]), key),
            None
        );
        assert_eq!(
            partial_after_rebuild(Some(10), None, &sel(&["u950"]), &sel(&["u983"]), key),
            Some(10)
        );
        assert_eq!(
            partial_after_rebuild(None, Some(&sel(&["u983"])), &[], &sel(&["u983"]), key),
            None
        );
    }

    #[test]
    fn groups_and_scans() {
        let posts = vec![
            Post {
                id: "3".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "My Novel — Chapter 2".into(),
                ..Post::default()
            },
            Post {
                id: "2".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "My Novel — Chapter 1".into(),
                ..Post::default()
            },
            Post {
                id: "1".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "My Novle — Chapter 3".into(),
                ..Post::default()
            },
            Post {
                id: "4".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "Other Story, Chapter 1".into(),
                ..Post::default()
            },
            Post {
                id: "5".into(),
                service: "fanbox".into(),
                user: "2".into(),
                title: "My Novel — Chapter 1".into(),
                ..Post::default()
            },
        ];
        let grouped = groups(&posts);
        assert_eq!(grouped.len(), 3);
        assert_eq!(grouped[0].series, "My Novel");
        assert_eq!(grouped[0].posts.len(), 3);
        assert_eq!(grouped[1].series, "Other Story");
        assert_eq!(grouped[2].service, "fanbox");
        let typos = groups(&[
            Post {
                id: "1".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "Return of the Runebound Professor - Chapter 951".into(),
                ..Post::default()
            },
            Post {
                id: "2".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "Return of the Runeobund Professor - Chapter 952".into(),
                ..Post::default()
            },
            Post {
                id: "3".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "Return of the Runebound Professor - Chapter 953".into(),
                ..Post::default()
            },
        ]);
        assert_eq!(typos.len(), 1);
        assert_eq!(typos[0].series, "Return of the Runebound Professor");
        let b6c = groups(&[
            Post {
                id: "3".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "B6C3 - Ruinous Power".into(),
                ..Post::default()
            },
            Post {
                id: "2".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "B6C2 - Platinum Magick".into(),
                ..Post::default()
            },
            Post {
                id: "1".into(),
                service: "patreon".into(),
                user: "1".into(),
                title: "B6C1 - Soul Fall".into(),
                ..Post::default()
            },
        ]);
        assert_eq!(b6c.len(), 1);
        assert_eq!(b6c[0].series, "B6C");

        let pages = |offset: u32| -> Option<Vec<Post>> {
            if offset == 0 {
                Some(vec![
                    Post {
                        id: "6".into(),
                        title: "My Novel — Chapter 6".into(),
                        published: "2026-01-06".into(),
                        ..Post::default()
                    },
                    Post {
                        id: "5".into(),
                        title: "My Novle — Chapter 5".into(),
                        published: "2026-01-05".into(),
                        ..Post::default()
                    },
                    Post {
                        id: "4".into(),
                        title: "Other — Chapter 4".into(),
                        published: "2026-01-04".into(),
                        ..Post::default()
                    },
                ])
            } else if offset == 3 {
                Some(vec![
                    Post {
                        id: "3".into(),
                        title: "My Novel — Chapter 3".into(),
                        published: "2026-01-03".into(),
                        ..Post::default()
                    },
                    Post {
                        id: "2".into(),
                        title: "My Novel — Chapter 2".into(),
                        published: "2026-01-02".into(),
                        ..Post::default()
                    },
                    Post {
                        id: "1".into(),
                        title: "My Novel — Chapter 1".into(),
                        published: "2026-01-01".into(),
                        ..Post::default()
                    },
                ])
            } else {
                Some(vec![])
            }
        };
        let known = vec!["3".to_string()];
        let (found, partial, all) = scan_series(pages, "My Novel", Some(&known), 3);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, "6");
        assert_eq!(found[1].id, 5.to_string());
        assert!(partial);
        assert_eq!(all.len(), 4);
        let (all_found, _, _) = scan_series(pages, "My Novel", None, 3);
        assert_eq!(all_found.len(), 5);
        let (unnamed, _, _) = scan_series(pages, "", None, 3);
        assert!(unnamed.is_empty());
    }

    #[test]
    fn content_helpers() {
        assert!(is_blank_content("<p></p>"));
        assert!(!is_blank_content("<p><img src=\"x\"/></p>"));
        assert_eq!(
            html_to_text("<p>Hello &amp; <em>bye</em></p>"),
            "Hello & bye"
        );
        let file = PostFile {
            server: "https://n1.pawchive.pw".into(),
            path: "/a.png".into(),
            name: "a".into(),
            ..PostFile::default()
        };
        let urls = post_file_urls(&file);
        assert_eq!(urls[0], "https://img.pawchive.pw/thumbnail/data/a.png");
        assert_eq!(urls[1], "https://n1.pawchive.pw/a.png");
        let temp = PostFile {
            temp_url: "https://tmp/x".into(),
            ..file
        };
        let urls = post_file_urls(&temp);
        assert_eq!(urls[0], "https://img.pawchive.pw/thumbnail/data/a.png");
        assert_eq!(urls[1], "https://tmp/x");
        assert_eq!(urls[2], "https://n1.pawchive.pw/a.png");
        assert!(post_file_urls(&PostFile::default()).is_empty());
        let cleaned = clean_content("<p>Garde & Guet << <a href=\"x?a=1&b=2\">Chapter 5</a></p>");
        assert_eq!(
            cleaned,
            "<p>Garde &amp; Guet &lt;&lt; <a href=\"x?a=1&amp;b=2\">Chapter 5</a></p>"
        );
        assert_eq!(
            clean_content("<p>&amp; &lt; &#160; &nbsp;</p>"),
            "<p>&amp; &lt; &#160; &#160;</p>"
        );
        assert_eq!(clean_content("<p>&#X27;</p>"), "<p>&#x27;</p>");
        assert_eq!(
            clean_content("<p>Author &lt;HaremKing&gt; is here</p>"),
            "<p>Author &lt;HaremKing&gt; is here</p>"
        );
        assert_eq!(
            clean_content("<p><HaremKing is here></p>"),
            "<p>&lt;HaremKing is here></p>"
        );
        assert_eq!(clean_content("<p>a<br>b<hr></p>"), "<p>a<br/>b<hr/></p>");
        assert_eq!(clean_content(&cleaned), cleaned);
    }
}
