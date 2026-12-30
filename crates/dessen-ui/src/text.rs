//! Small pure text/date helpers shared by apps: decimal formatting without
//! `format!`, greeting/date labels from the device clock, progress and count
//! wording.

use alloc::string::String;

use dessen_data::reading::{self, BooksMetric};

pub use dessen_data::fmt::push_u32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Clock {
    /// Parses `dsn_clock_t`'s 8 bytes (u16 LE year, then month, day, hour,
    /// minute, second, weekday). Requires the call to have succeeded and a
    /// plausible civil date (year >= 2000, month 1..12, day 1..31, time valid).
    pub fn from_bytes(bytes: &[u8; 8], call_ok: bool) -> Option<Clock> {
        if !call_ok {
            return None;
        }
        let clock = Clock {
            year: u16::from_le_bytes([bytes[0], bytes[1]]),
            month: bytes[2],
            day: bytes[3],
            hour: bytes[4],
            minute: bytes[5],
        };
        clock.valid().then_some(clock)
    }

    pub fn valid(&self) -> bool {
        (2000..=9999).contains(&self.year)
            && (1..=12).contains(&self.month)
            && (1..=31).contains(&self.day)
            && self.hour < 24
            && self.minute < 60
    }

    pub fn day(&self) -> Option<i32> {
        reading::day_from_clock(i32::from(self.year), self.month, self.day)
    }

    pub fn greeting(&self) -> &'static str {
        greeting_for_hour(self.hour)
    }

    pub fn date_label(&self) -> String {
        match self.day() {
            Some(day) => date_label(day),
            None => String::new(),
        }
    }
}

pub fn greeting_for_hour(hour: u8) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        18..=20 => "Good evening",
        _ => "Good night",
    }
}

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn weekday_label(day: i32) -> &'static str {
    WEEKDAYS[usize::from(reading::weekday_from_days(day))]
}

/// "Mon 24 Nov" from a local day number.
pub fn date_label(day: i32) -> String {
    let (_, month, date) = reading::civil_from_days(day);
    let mut out = String::new();
    out.push_str(weekday_label(day));
    out.push(' ');
    push_u32(&mut out, u32::from(date));
    out.push(' ');
    out.push_str(MONTHS[usize::from(month.saturating_sub(1)).min(11)]);
    out
}

/// Fallible copy for card-controlled strings; `None` degrades the caller
/// instead of aborting on allocation failure.
pub fn copy_string(text: &str) -> Option<String> {
    let mut out = String::new();
    out.try_reserve_exact(text.len()).ok()?;
    out.push_str(text);
    Some(out)
}

/// Fixed-size stack text buffer for render-time labels: no heap allocation
/// and never aborts under memory pressure. Text that does not fit is
/// truncated at a character boundary.
pub struct Buf<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Buf<N> {
    pub fn new() -> Buf<N> {
        Buf {
            bytes: [0u8; N],
            len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn push_char(&mut self, ch: char) {
        let mut tmp = [0u8; 4];
        let encoded = ch.encode_utf8(&mut tmp);
        let bytes = encoded.as_bytes();
        if self.len + bytes.len() <= N {
            self.bytes[self.len..self.len + bytes.len()].copy_from_slice(bytes);
            self.len += bytes.len();
        }
    }

    pub fn push_str(&mut self, text: &str) {
        for ch in text.chars() {
            self.push_char(ch);
        }
    }

    pub fn push_u32(&mut self, mut value: u32) {
        let mut digits = [0u8; 10];
        let mut len = 0usize;
        if value == 0 {
            self.push_char('0');
            return;
        }
        while value > 0 {
            digits[len] = b'0' + (value % 10) as u8;
            value /= 10;
            len += 1;
        }
        for i in (0..len).rev() {
            self.push_char(char::from(digits[i]));
        }
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }

    pub fn progress(&mut self, percent: i32) {
        self.clear();
        if percent >= 100 {
            self.push_str("Read");
        } else if percent < 0 {
            self.push_str("—");
        } else {
            self.push_u32(percent as u32);
            self.push_char('%');
        }
    }

    /// Compact duration for the reading-pulse zones: under an hour uses
    /// `N min`; whole hours use `Nh`; otherwise `Nh Nm` (e.g. `5h 18m`).
    pub fn duration_minutes(&mut self, minutes: u32) {
        self.clear();
        self.push_duration_minutes(minutes);
    }

    /// Appends the compact duration without clearing the buffer (for the
    /// reading-pulse accessible description).
    pub fn push_duration_minutes(&mut self, minutes: u32) {
        if minutes < 60 {
            self.push_u32(minutes);
            self.push_str(" min");
        } else {
            let hours = minutes / 60;
            let mins = minutes % 60;
            self.push_u32(hours);
            self.push_char('h');
            if mins > 0 {
                self.push_char(' ');
                self.push_u32(mins);
                self.push_char('m');
            }
        }
    }

    pub fn approx_books(&mut self, metric: &BooksMetric) {
        self.clear();
        match metric {
            BooksMetric::Books { count, overflow } => {
                self.push_str("About ");
                if *overflow {
                    self.push_str("64+");
                } else {
                    self.push_u32(u32::from(*count));
                }
                self.push_str(" books");
            }
            BooksMetric::WorthTenths(tenths) => {
                self.push_u32(tenths / 10);
                self.push_char('.');
                self.push_char(char::from(b'0' + (tenths % 10) as u8));
            }
        }
    }
}

impl<const N: usize> Default for Buf<N> {
    fn default() -> Self {
        Buf::new()
    }
}

/// Filled width for a progress bar inside `width` pixels; unknown/none is 0.
pub fn progress_fill(percent: i32, width: i32) -> i32 {
    if !(0..=100).contains(&percent) || width <= 0 {
        return 0;
    }
    width * percent / 100
}

pub fn day_word(days: u32) -> &'static str {
    if days == 1 { "day" } else { "days" }
}

/// Ellipsis appended when a wrapped title is truncated to its two-line budget.
pub const ELLIPSIS: &str = "\u{2026}";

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

#[cfg(test)]
mod tests {
    use super::*;
    use dessen_data::reading::days_from_civil;

    #[test]
    fn greeting_boundaries() {
        for (hour, expected) in [
            (0, "Good night"),
            (4, "Good night"),
            (5, "Good morning"),
            (11, "Good morning"),
            (12, "Good afternoon"),
            (17, "Good afternoon"),
            (18, "Good evening"),
            (20, "Good evening"),
            (21, "Good night"),
            (23, "Good night"),
        ] {
            assert_eq!(greeting_for_hour(hour), expected, "hour {hour}");
        }
    }

    #[test]
    fn clock_parse_date_and_weekday() {
        let clock = Clock {
            year: 2025,
            month: 11,
            day: 24,
            hour: 16,
            minute: 0,
        };
        assert!(clock.valid());
        assert_eq!(clock.greeting(), "Good afternoon");
        assert_eq!(clock.date_label(), "Mon 24 Nov");
        assert_eq!(weekday_label(days_from_civil(1970, 1, 1)), "Thu");
        assert_eq!(date_label(days_from_civil(2025, 11, 24)), "Mon 24 Nov");
        let mut bytes = [0u8; 8];
        bytes[0..2].copy_from_slice(&2025u16.to_le_bytes());
        bytes[2] = 11;
        bytes[3] = 24;
        bytes[4] = 16;
        assert_eq!(Clock::from_bytes(&bytes, true), Some(clock));
        assert_eq!(Clock::from_bytes(&bytes, false), None);
        assert_eq!(Clock::from_bytes(&[0u8; 8], true), None);
        let bad = Clock { hour: 24, ..clock };
        assert!(!bad.valid());
        assert_eq!(copy_string("abc").as_deref(), Some("abc"));
    }

    #[test]
    fn duration_formatting_boundaries() {
        let mut buf = Buf::<32>::new();
        for (minutes, expected) in [
            (0u32, "0 min"),
            (45, "45 min"),
            (59, "59 min"),
            (60, "1h"),
            (65, "1h 5m"),
            (318, "5h 18m"),
            (599, "9h 59m"),
            (600, "10h"),
        ] {
            buf.duration_minutes(minutes);
            assert_eq!(buf.as_str(), expected, "{minutes} min");
        }
    }

    #[test]
    fn progress_books_and_truncation() {
        let mut buf = Buf::<64>::new();
        buf.progress(100);
        assert_eq!(buf.as_str(), "Read");
        buf.progress(37);
        assert_eq!(buf.as_str(), "37%");
        buf.progress(-1);
        assert_eq!(buf.as_str(), "—");
        assert_eq!(progress_fill(50, 200), 100);
        assert_eq!(progress_fill(-1, 200), 0);
        buf.approx_books(&BooksMetric::Books {
            count: 3,
            overflow: false,
        });
        assert_eq!(buf.as_str(), "About 3 books");
        buf.approx_books(&BooksMetric::Books {
            count: 64,
            overflow: true,
        });
        assert_eq!(buf.as_str(), "About 64+ books");
        buf.approx_books(&BooksMetric::WorthTenths(16));
        assert_eq!(buf.as_str(), "1.6");
        buf.approx_books(&BooksMetric::WorthTenths(105));
        assert_eq!(buf.as_str(), "10.5");
        assert_eq!(day_word(1), "day");
        assert_eq!(day_word(2), "days");
        let mut tiny = Buf::<4>::new();
        tiny.push_str("aébc");
        assert_eq!(tiny.as_str(), "aéb");
    }
}
