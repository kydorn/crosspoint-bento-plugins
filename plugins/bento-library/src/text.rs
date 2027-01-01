//! Text normalisation for the Library: folding, search matching and the
//! headings the shelf shows. Ported from CrossPoint's LibraryText.cpp so the
//! app groups and searches a card the way the firmware's Library does.
//!
//! Pure functions over UTF-8: no device calls, so the unit tests build them on
//! the computer as well as in the app.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// Fold case and strip diacritics for matching and sorting. Punctuation turns
/// into a single space, except the apostrophes, which survive so `O'Brien`
/// stays one word for sorting and becomes a word break for searching.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;

    for ch in text.chars() {
        let cp = ch as u32;
        if is_mark(cp) {
            continue;
        }
        if let Some(mapped) = explicit_mapping(cp) {
            emit(&mut out, &mut pending_space, mapped);
            continue;
        }
        if let Some(mapped) = latin_base(cp) {
            emit(&mut out, &mut pending_space, mapped);
            continue;
        }
        if cp < 0x80 {
            let byte = cp as u8;
            if byte.is_ascii_alphanumeric() {
                let lower = byte.to_ascii_lowercase() as char;
                if pending_space && !out.is_empty() {
                    out.push(' ');
                }
                pending_space = false;
                out.push(lower);
            } else if !out.is_empty() {
                pending_space = true;
            }
            continue;
        }
        if is_unicode_letter_or_number(cp) {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            out.push(ch);
        } else if !out.is_empty() {
            pending_space = true;
        }
    }
    out
}

fn emit(out: &mut String, pending_space: &mut bool, mapped: &str) {
    if *pending_space && !out.is_empty() {
        out.push(' ');
    }
    *pending_space = false;
    out.push_str(mapped);
}

/// Letters with no canonical decomposition, plus the apostrophes, kept.
fn explicit_mapping(cp: u32) -> Option<&'static str> {
    Some(match cp {
        0x00D8 | 0x00F8 => "o",  // Ø ø
        0x00C6 | 0x00E6 => "ae", // Æ æ
        0x0152 | 0x0153 => "oe", // Œ œ
        0x00DF => "ss",          // ß
        0x0141 | 0x0142 => "l",  // Ł ł
        0x00D0 | 0x00F0 => "d",  // Ð ð
        0x0110 | 0x0111 => "d",  // Đ đ
        0x00DE | 0x00FE => "th", // Þ þ
        0x0131 => "i",           // ı
        0x0027 | 0x2019 | 0x2018 => "'",
        _ => return None,
    })
}

/// Canonical decomposition of the Latin letters likely to appear on a card,
/// reduced to ASCII bases. Accented precomposed (NFC) and decomposed (NFD + a
/// dropped combining mark) text both end up here, so the two forms agree.
fn latin_base(cp: u32) -> Option<&'static str> {
    Some(match cp {
        0x00C0..=0x00C5 | 0x00E0..=0x00E5 => "a",
        0x00C7 | 0x00E7 => "c",
        0x00C8..=0x00CB | 0x00E8..=0x00EB => "e",
        0x00CC..=0x00CF | 0x00EC..=0x00EF => "i",
        0x00D1 | 0x00F1 => "n",
        0x00D2..=0x00D6 | 0x00F2..=0x00F6 => "o",
        0x00D9..=0x00DC | 0x00F9..=0x00FC => "u",
        0x00DD | 0x00FD | 0x00FF => "y",
        // Latin Extended-A
        0x0100..=0x0105 => "a",
        0x0106..=0x010D => "c",
        0x010E..=0x010F => "d",
        0x0112..=0x011B => "e",
        0x011C..=0x0123 => "g",
        0x0124..=0x0127 => "h",
        0x0128..=0x0130 => "i",
        0x0132..=0x0133 => "ij",
        0x0134..=0x0135 => "j",
        0x0136..=0x0138 => "k",
        0x0139..=0x0140 => "l",
        0x0143..=0x014B => "n",
        0x014C..=0x0151 => "o",
        0x0154..=0x0159 => "r",
        0x015A..=0x0161 => "s",
        0x0162..=0x0167 => "t",
        0x0168..=0x0173 => "u",
        0x0174..=0x0175 => "w",
        0x0176..=0x0178 => "y",
        0x0179..=0x017E => "z",
        0x017F => "s",
        _ => return None,
    })
}

fn is_mark(cp: u32) -> bool {
    matches!(cp,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x05BF | 0x05C1..=0x05C2
        | 0x05C4..=0x05C5 | 0x05C7 | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670
        | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7..=0x06E8 | 0x06EA..=0x06ED
        | 0x08D3..=0x08FF | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF
        | 0xFE20..=0xFE2F)
}

const NUMBER_RANGES: &[(u32, u32)] = &[
    (0x0660, 0x0669),
    (0x06F0, 0x06F9),
    (0x0966, 0x096F),
    (0xFF10, 0xFF19),
];

const LETTER_RANGES: &[(u32, u32)] = &[
    (0x00AA, 0x00AA),
    (0x00B5, 0x00B5),
    (0x00BA, 0x00BA),
    (0x00C0, 0x02AF),
    (0x0370, 0x03FF),
    (0x0400, 0x0481),
    (0x048A, 0x052F),
    (0x0531, 0x0556),
    (0x0560, 0x0588),
    (0x05D0, 0x05EA),
    (0x05EF, 0x05F2),
    (0x0620, 0x064A),
    (0x066E, 0x066F),
    (0x0671, 0x06D3),
    (0x06E5, 0x06E6),
    (0x0750, 0x077F),
    (0x08A0, 0x08C9),
    (0x10A0, 0x10FF),
    (0x1E00, 0x1FFF),
    (0x3041, 0x3096),
    (0x30A1, 0x30FA),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xAC00, 0xD7FF),
    (0xF900, 0xFAFF),
    (0xFB1D, 0xFB4F),
    (0xFB50, 0xFDF9),
    (0xFE70, 0xFEFC),
    (0x20000, 0x2EBEF),
    (0x30000, 0x323AF),
];

fn in_ranges(cp: u32, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().any(|&(lo, hi)| cp >= lo && cp <= hi)
}

pub fn is_unicode_letter(cp: u32) -> bool {
    if cp < 0x80 {
        return (cp as u8).is_ascii_alphabetic();
    }
    if is_mark(cp)
        || in_ranges(cp, NUMBER_RANGES)
        || matches!(
            cp,
            0x00D7 | 0x00F7 | 0x0374 | 0x0375 | 0x037E | 0x0387 | 0x03F6
        )
    {
        return false;
    }
    in_ranges(cp, LETTER_RANGES)
}

fn is_unicode_letter_or_number(cp: u32) -> bool {
    is_unicode_letter(cp) || in_ranges(cp, NUMBER_RANGES)
}

/// The heading initial of a folded sort key: its first letter, or 0 for a
/// number, punctuation or empty key (`#` in the shelf).
pub fn folded_group_initial(folded: &[u8]) -> u32 {
    if folded.is_empty() {
        return 0;
    }
    let (cp, _) = decode_utf8(folded).unwrap_or((0, 0));
    if cp != 0 && is_unicode_letter(cp) {
        cp
    } else {
        0
    }
}

fn decode_utf8(bytes: &[u8]) -> Option<(u32, usize)> {
    let lead = *bytes.first()?;
    let (len, init) = match lead {
        0x00..=0x7F => return Some((lead as u32, 1)),
        0xC2..=0xDF => (2, (lead & 0x1F) as u32),
        0xE0..=0xEF => (3, (lead & 0x0F) as u32),
        0xF0..=0xF4 => (4, (lead & 0x07) as u32),
        _ => return None,
    };
    if bytes.len() < len {
        return None;
    }
    let mut cp = init;
    for &byte in &bytes[1..len] {
        if byte & 0xC0 != 0x80 {
            return None;
        }
        cp = (cp << 6) | (byte & 0x3F) as u32;
    }
    Some((cp, len))
}

/// "A".."Z" or "#" for the Title tab's headings.
pub fn initial_heading(initial: u32) -> String {
    let mut out = String::new();
    if initial == 0 {
        out.push('#');
    } else if let Some(ch) = char::from_u32(initial) {
        if ch.is_ascii_lowercase() {
            out.push(ch.to_ascii_uppercase());
        } else {
            out.push(ch);
        }
    } else {
        out.push('#');
    }
    out
}

/// The Author tab's heading: the display name with its last word moved in
/// front ("Melville, Herman"), or "Unknown author".
pub fn author_heading(author: &str) -> String {
    if author.is_empty() {
        return String::from("Unknown author");
    }
    if let Some(last_space) = author.rfind(' ')
        && last_space + 1 < author.len()
    {
        let mut out = String::with_capacity(author.len() + 2);
        out.push_str(&author[last_space + 1..]);
        out.push_str(", ");
        out.push_str(&author[..last_space]);
        return out;
    }
    String::from(author)
}

/// The Series tab's heading.
pub fn series_heading(series: &str) -> String {
    if series.is_empty() {
        String::from("No series")
    } else {
        String::from(series)
    }
}

/// A group heading as the shelf draws it: ASCII letters uppercased, other
/// characters untouched, so a heading reads as a label rather than a title.
pub fn heading_upper(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        out.push(if ch.is_ascii_lowercase() {
            ch.to_ascii_uppercase()
        } else {
            ch
        });
    }
    out
}

/// Stable key for one Series group: the folded name, or a sentinel shared by
/// every book without one. Not valid UTF-8 for the sentinel, so it is bytes.
pub fn series_group_key(series: &str) -> Vec<u8> {
    if series.is_empty() {
        vec![0xFF]
    } else {
        fold(series).into_bytes()
    }
}

/// One Series row's subtitle: "#3.5 · Author", dropping the number for an
/// unnumbered volume and the separator when only one side is present.
pub fn series_subtitle(number: &str, author: &str) -> String {
    let mut out = String::new();
    if !number.is_empty() {
        out.push('#');
        out.push_str(number);
    }
    if !author.is_empty() {
        if !out.is_empty() {
            out.push_str(" \u{00B7} ");
        }
        out.push_str(author);
    }
    out
}

/// The ellipsis a cut line ends with.
pub const ELLIPSIS: &str = "\u{2026}";

/// Byte ranges of up to two wrapped lines in the source text. Ranges are
/// computed once with the caller's measured widths, so drawing and layout
/// allocate nothing and agree on line counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TwoLines {
    pub first: (usize, usize),
    pub second: (usize, usize),
    pub lines: u8,
    pub truncated: bool,
}

impl TwoLines {
    pub fn first<'a>(&self, text: &'a str) -> &'a str {
        &text[self.first.0..self.first.1]
    }

    pub fn second<'a>(&self, text: &'a str) -> &'a str {
        if self.lines < 2 {
            return "";
        }
        &text[self.second.0..self.second.1]
    }
}

fn is_line_break(byte: u8) -> bool {
    byte == b' ' || byte == b'\n' || byte == b'\t'
}

fn next_char_len(text: &str, at: usize) -> usize {
    text.as_bytes()
        .get(at)
        .map(|byte| {
            if *byte < 0x80 {
                1
            } else {
                text[at..].chars().next().map(char::len_utf8).unwrap_or(1)
            }
        })
        .unwrap_or(0)
}

/// Longest byte prefix of `text` whose measured width is at most `width`, on a
/// character boundary. Width <= 0 yields 0.
fn fit_prefix<M: Fn(&str) -> i32>(text: &str, width: i32, measure: &M) -> usize {
    if width <= 0 || text.is_empty() {
        return 0;
    }
    let whole = measure(text);
    if whole <= width {
        return text.len();
    }
    let (mut low, mut fitted, mut high) = (0usize, 0usize, text.len());
    while low < high {
        let mut mid = low + (high - low).div_ceil(2);
        while mid < text.len() && !text.is_char_boundary(mid) {
            mid += 1;
        }
        let measured = if mid == text.len() {
            whole
        } else {
            measure(&text[..mid])
        };
        if measured <= width {
            low = mid;
            fitted = mid;
        } else {
            if mid == 0 {
                break;
            }
            high = mid - 1;
            while high > 0 && !text.is_char_boundary(high) {
                high -= 1;
            }
        }
    }
    fitted
}

fn trim_end_breaks(text: &str, start: usize, end: usize) -> usize {
    let bytes = text.as_bytes();
    let mut end = end;
    while end > start && is_line_break(bytes[end - 1]) {
        end -= 1;
    }
    end
}

fn skip_breaks(text: &str, mut at: usize) -> usize {
    let bytes = text.as_bytes();
    while at < bytes.len() && is_line_break(bytes[at]) {
        at += 1;
    }
    at
}

/// Greedy word wrap into at most two measured lines. Line one breaks at the
/// last whole word that fits; an unbroken string is split at the fitted
/// character. The second line is drawn in full when it fits; otherwise it is
/// cut at whole words (or the fitted characters) with room reserved for
/// [`ELLIPSIS`], and `truncated` is set so the caller adds the ellipsis.
pub fn wrap_two_lines<M: Fn(&str) -> i32>(text: &str, max_w: i32, measure: M) -> TwoLines {
    let len = text.len();
    if len == 0 || max_w <= 0 {
        return TwoLines {
            first: (0, 0),
            second: (0, 0),
            lines: 1,
            truncated: false,
        };
    }
    if measure(text) <= max_w {
        return TwoLines {
            first: (0, len),
            second: (len, len),
            lines: 1,
            truncated: false,
        };
    }
    let bytes = text.as_bytes();
    let fit = fit_prefix(text, max_w, &measure);
    let (first_end, next_start) = if fit == 0 {
        let end = next_char_len(text, 0).max(1).min(len);
        (end, end)
    } else if fit < len && is_line_break(bytes[fit]) {
        (trim_end_breaks(text, 0, fit), skip_breaks(text, fit))
    } else if let Some(space) = bytes[..fit].iter().rposition(|&byte| is_line_break(byte)) {
        let trimmed = trim_end_breaks(text, 0, space);
        if trimmed > 0 {
            (trimmed, skip_breaks(text, space))
        } else {
            (fit, fit)
        }
    } else {
        (fit, fit)
    };
    if next_start >= len {
        return TwoLines {
            first: (0, first_end),
            second: (len, len),
            lines: 1,
            truncated: false,
        };
    }
    let rest = &text[next_start..];
    if measure(rest) <= max_w {
        return TwoLines {
            first: (0, first_end),
            second: (next_start, len),
            lines: 2,
            truncated: false,
        };
    }
    let ell_w = measure(ELLIPSIS).max(1);
    let budget = max_w - ell_w - 1;
    if budget <= 0 {
        return TwoLines {
            first: (0, first_end),
            second: (next_start, next_start),
            lines: 2,
            truncated: true,
        };
    }
    let fit2 = fit_prefix(rest, budget, &measure);
    let rest_bytes = rest.as_bytes();
    let second_len = if fit2 == 0 {
        0
    } else if fit2 < rest.len() && is_line_break(rest_bytes[fit2]) {
        trim_end_breaks(rest, 0, fit2)
    } else if let Some(space) = rest_bytes[..fit2]
        .iter()
        .rposition(|&byte| is_line_break(byte))
    {
        let trimmed = trim_end_breaks(rest, 0, space);
        if trimmed > 0 { trimmed } else { fit2 }
    } else {
        fit2
    };
    TwoLines {
        first: (0, first_end),
        second: (next_start, next_start + second_len),
        lines: 2,
        truncated: true,
    }
}

fn is_word_break(byte: u8) -> bool {
    byte == b' ' || byte == b'\''
}

/// Does a folded book key match what has been typed? Both sides are already
/// folded (by [`fold`]); every query word must PREFIX some word of the key.
pub fn matches_query(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut qs = 0;
    while qs < needle.len() {
        while qs < needle.len() && is_word_break(needle[qs]) {
            qs += 1;
        }
        if qs >= needle.len() {
            break;
        }
        let mut qe = qs;
        while qe < needle.len() && !is_word_break(needle[qe]) {
            qe += 1;
        }
        let word = &needle[qs..qe];
        let mut found = false;
        let mut hs = 0;
        while hs < haystack.len() {
            while hs < haystack.len() && is_word_break(haystack[hs]) {
                hs += 1;
            }
            if hs >= haystack.len() {
                break;
            }
            if haystack[hs..].starts_with(word) {
                found = true;
                break;
            }
            while hs < haystack.len() && !is_word_break(haystack[hs]) {
                hs += 1;
            }
        }
        if !found {
            return false;
        }
        qs = qe;
    }
    true
}
