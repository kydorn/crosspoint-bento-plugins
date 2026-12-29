//! Small pure text/date/status helpers shared by the app and its host unit
//! tests: decimal formatting without `format!`, greeting/date labels from the
//! device clock, progress and count wording.

use alloc::string::String;

use dessen_data::reading::{self, BooksMetric};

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

    pub fn optional_count_left(&mut self, shown: usize, total: usize) {
        self.clear();
        self.push_u32(shown as u32);
        self.push_str(" of ");
        self.push_u32(total as u32);
        self.push_str(" optional shown");
    }
}

/// Structured home status line: 24-hour clock and optional battery charge.
/// Unknown battery hides both percent and glyph; an invalid/unset clock leaves
/// the left slot blank.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub time: Option<(u8, u8)>,
    pub battery: Option<u8>,
    /// External power is charging the battery (native header bolt overlay).
    pub charging: bool,
}

/// 1-bit battery glyph geometry: 16x12 body outline plus a 2x6 terminal nub
/// (18 px total). The label sits left of the glyph with a 4 px gap.
pub const BATTERY_BODY_W: i32 = 16;
pub const BATTERY_BODY_H: i32 = 12;
pub const BATTERY_NUB_W: i32 = 2;
pub const BATTERY_NUB_H: i32 = 6;
pub const BATTERY_TOTAL_W: i32 = BATTERY_BODY_W + BATTERY_NUB_W;
pub const BATTERY_CAVITY_INSET: i32 = 2;
pub const BATTERY_GAP: i32 = 4;

/// Native solid fill width inside the battery cavity (floored, like
/// `batteryIndicator`): 0 stays empty, 100 fills it.
pub fn battery_fill_width(percent: u8, cavity_w: i32) -> i32 {
    if cavity_w <= 0 {
        return 0;
    }
    let p = i32::from(percent.min(100));
    ((cavity_w * p) / 100).clamp(0, cavity_w)
}

impl Status {
    /// Writes "HH:MM" (24h) and returns false when the clock is unset/invalid.
    pub fn time_text(&self, out: &mut Buf<8>) -> bool {
        out.clear();
        let Some((hour, minute)) = self.time else {
            return false;
        };
        if hour >= 24 || minute >= 60 {
            return false;
        }
        if hour < 10 {
            out.push_char('0');
        }
        out.push_u32(u32::from(hour));
        out.push_char(':');
        if minute < 10 {
            out.push_char('0');
        }
        out.push_u32(u32::from(minute));
        true
    }

    /// Writes "NN%" and returns false when the battery is unknown.
    pub fn battery_text(&self, out: &mut Buf<8>) -> bool {
        out.clear();
        let Some(percent) = self.battery else {
            return false;
        };
        out.push_u32(u32::from(percent.min(100)));
        out.push_char('%');
        true
    }

    pub fn battery_fill(&self, cavity_w: i32) -> i32 {
        match self.battery {
            Some(percent) => {
                let mut fill = battery_fill_width(percent, cavity_w);
                if self.charging && cavity_w > 0 {
                    // Native charging reserve keeps the bolt legible over the
                    // fill: cavity/2 + boltHalf + 1.
                    let min = (cavity_w / 2 + 4).min(cavity_w);
                    fill = fill.max(min);
                }
                fill
            }
            None => 0,
        }
    }
}

/// Horizontal room left for the battery percent label in a status area after
/// the clock text (6 px gap) and the right-aligned glyph cluster.
pub fn status_label_room(area_w: i32, time_w: i32) -> i32 {
    (area_w - time_w - 6 - BATTERY_TOTAL_W - BATTERY_GAP).max(0)
}

/// Left edge of a battery label of `label_w` px right-aligned before the glyph.
pub fn status_label_x(area_x: i32, area_w: i32, label_w: i32) -> i32 {
    area_x + area_w - BATTERY_TOTAL_W - BATTERY_GAP - label_w
}

/// Short display labels for the built-ins and real plugins whose full label
/// does not fit the narrow device font in tabs, tiles, rows or preview chips.
/// The full label stays in inspect descriptions and on wider fonts.
pub fn compact_label(label: &str) -> Option<&'static str> {
    match label {
        "Recently Added" => Some("Added"),
        "File Transfer" => Some("Transfer"),
        "Reading Stats" => Some("Stats"),
        "File Explorer" => Some("Files"),
        "Firmware Downloader" => Some("Firmware"),
        _ => None,
    }
}

/// Maximum custom shortcut-label length in UTF-8 bytes.
pub const MAX_LABEL_BYTES: usize = 32;

/// Result of the firmware text-input prompt for a shortcut rename.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabelInput {
    /// Cancel/error/too-long/invalid input: keep the current label.
    Unchanged,
    /// Empty/whitespace input resets to the built-in default name.
    Reset,
    /// A validated trimmed display label.
    Set(String),
}

/// Validates a custom shortcut label: non-empty, trimmed, <= 32 UTF-8 bytes
/// and no control characters.
pub fn valid_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= MAX_LABEL_BYTES
        && label.trim() == label
        && !label.chars().any(char::is_control)
}

/// Interprets the firmware text-input result without trusting its length:
/// negative/cancelled or malformed/long/control input leaves the label
/// unchanged; empty/whitespace input resets to default; otherwise trimmed
/// valid UTF-8 becomes the custom label.
pub fn interpret_label_input(result: i32, bytes: &[u8]) -> LabelInput {
    if result < 0 {
        return LabelInput::Unchanged;
    }
    let len = (result as usize).min(bytes.len());
    let Ok(raw) = core::str::from_utf8(&bytes[..len]) else {
        return LabelInput::Unchanged;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return LabelInput::Reset;
    }
    if !valid_label(trimmed) {
        return LabelInput::Unchanged;
    }
    match copy_string(trimmed) {
        Some(label) => LabelInput::Set(label),
        None => LabelInput::Unchanged,
    }
}

/// Builds the firmware keyboard prompt: current display name plus the
/// built-in default for empty-input reset.
pub fn label_prompt(current: &str, default: &str) -> Buf<128> {
    let mut buf = Buf::<128>::new();
    buf.push_str("Rename ");
    buf.push_str(current);
    if current == default {
        buf.push_str(" (blank resets)");
    } else {
        buf.push_str(" (blank = ");
        buf.push_str(default);
        buf.push_char(')');
    }
    buf
}

pub fn push_u32(out: &mut String, value: u32) {
    let mut digits = [0u8; 10];
    let mut len = 0usize;
    let mut n = value;
    if n == 0 {
        out.push('0');
        return;
    }
    while n > 0 {
        digits[len] = b'0' + (n % 10) as u8;
        n /= 10;
        len += 1;
    }
    for i in (0..len).rev() {
        out.push(char::from(digits[i]));
    }
}

/// Filled width for a progress bar inside `width` pixels; unknown/none is 0.
/// Formats a catalogue series for shelf subtitles: trims the stored series
/// name, treats an empty string or "Standalone" as no series, and appends the
/// volume index as ` · Book N` unless the series text already carries a
/// ` · Book …` marker. Fallible (`None` only on allocation failure).
pub fn series_text(series: &str, index: &str) -> Option<String> {
    let series = series.trim_matches(|c: char| c.is_ascii_whitespace());
    if series.is_empty() || series.eq_ignore_ascii_case("standalone") {
        return Some(String::new());
    }
    let index = index.trim_matches(|c: char| c.is_ascii_whitespace());
    if index.is_empty() || has_book_marker(series) {
        return copy_string(series);
    }
    let len = series.len().checked_add(9)?.checked_add(index.len())?;
    let mut out = String::new();
    out.try_reserve_exact(len).ok()?;
    out.push_str(series);
    out.push_str(" · Book ");
    out.push_str(index);
    Some(out)
}

fn has_book_marker(series: &str) -> bool {
    let bytes = series.as_bytes();
    let mut i = 0usize;
    while i + 7 <= bytes.len() {
        let word_book = bytes[i] == 0xC2
            && bytes[i + 1] == 0xB7
            && bytes[i + 2] == b' '
            && (bytes[i + 3] | 32) == b'b'
            && (bytes[i + 4] | 32) == b'o'
            && (bytes[i + 5] | 32) == b'o'
            && (bytes[i + 6] | 32) == b'k';
        if word_book {
            let after = bytes.get(i + 7).copied();
            if after.is_none()
                || after == Some(b' ')
                || after.is_some_and(|byte| byte.is_ascii_digit())
            {
                return true;
            }
        }
        i += 1;
    }
    false
}

pub fn progress_fill(percent: i32, width: i32) -> i32 {
    if !(0..=100).contains(&percent) || width <= 0 {
        return 0;
    }
    width * percent / 100
}

pub fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn day_word(days: u32) -> &'static str {
    if days == 1 { "day" } else { "days" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dessen_data::reading::{BooksMetric, days_from_civil};

    #[test]
    fn clock_greeting_and_date() {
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
        assert_eq!(greeting_for_hour(0), "Good night");
        assert_eq!(greeting_for_hour(4), "Good night");
        assert_eq!(greeting_for_hour(5), "Good morning");
        assert_eq!(greeting_for_hour(11), "Good morning");
        assert_eq!(greeting_for_hour(12), "Good afternoon");
        assert_eq!(greeting_for_hour(17), "Good afternoon");
        assert_eq!(greeting_for_hour(18), "Good evening");
        assert_eq!(greeting_for_hour(20), "Good evening");
        assert_eq!(greeting_for_hour(21), "Good night");
        assert_eq!(greeting_for_hour(22), "Good night");
        assert_eq!(greeting_for_hour(23), "Good night");
        let late = Clock {
            hour: 23,
            minute: 51,
            ..clock
        };
        assert_eq!(late.greeting(), "Good night");
        let mut bytes = [0u8; 8];
        bytes[0..2].copy_from_slice(&2025u16.to_le_bytes());
        bytes[2] = 11;
        bytes[3] = 24;
        bytes[4] = 16;
        assert_eq!(Clock::from_bytes(&bytes, true), Some(clock));
        assert_eq!(Clock::from_bytes(&bytes, false), None);
        let zero = [0u8; 8];
        assert_eq!(Clock::from_bytes(&zero, true), None);
        assert_eq!(date_label(days_from_civil(2025, 11, 24)), "Mon 24 Nov");
        assert_eq!(copy_string("abc").as_deref(), Some("abc"));
    }

    #[test]
    fn duration_formatting_boundaries() {
        let mut buf = Buf::<32>::new();
        for (minutes, expected) in [
            (0u32, "0 min"),
            (45, "45 min"),
            (60, "1h"),
            (65, "1h 5m"),
            (318, "5h 18m"),
            (599, "9h 59m"),
        ] {
            buf.duration_minutes(minutes);
            assert_eq!(buf.as_str(), expected);
        }
    }

    #[test]
    fn custom_label_validation_and_prompt() {
        assert!(valid_label("Books"));
        assert!(!valid_label(""));
        assert!(!valid_label(" Books"));
        assert!(!valid_label("Books "));
        assert!(!valid_label("Line\nbreak"));
        assert!(!valid_label("123456789012345678901234567890123"));
        assert!(valid_label("12345678901234567890123456789012"));
        assert_eq!(interpret_label_input(-1, b"Books"), LabelInput::Unchanged);
        assert_eq!(interpret_label_input(0, b""), LabelInput::Reset);
        assert_eq!(interpret_label_input(3, b"   "), LabelInput::Reset);
        assert_eq!(
            interpret_label_input(9, b"  Books  "),
            LabelInput::Set(String::from("Books"))
        );
        assert_eq!(
            interpret_label_input(2, &[0xff, 0xfe]),
            LabelInput::Unchanged
        );
        assert_eq!(
            interpret_label_input(33, &[b'a'; 33]),
            LabelInput::Unchanged
        );
        assert_eq!(interpret_label_input(4, b"a\x01bc"), LabelInput::Unchanged);
        assert_eq!(
            interpret_label_input(99, b"Hi"),
            LabelInput::Set(String::from("Hi"))
        );
        assert_eq!(
            label_prompt("Books", "Library").as_str(),
            "Rename Books (blank = Library)"
        );
        assert_eq!(
            label_prompt("Library", "Library").as_str(),
            "Rename Library (blank resets)"
        );
    }

    #[test]
    fn progress_and_counts() {
        let mut buf = Buf::<64>::new();
        buf.progress(100);
        assert_eq!(buf.as_str(), "Read");
        buf.progress(37);
        assert_eq!(buf.as_str(), "37%");
        buf.progress(-1);
        assert_eq!(buf.as_str(), "—");
        assert_eq!(progress_fill(50, 200), 100);
        assert_eq!(progress_fill(-1, 200), 0);
        buf.optional_count_left(3, 3);
        assert_eq!(buf.as_str(), "3 of 3 optional shown");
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
        assert_eq!(compact_label("File Transfer"), Some("Transfer"));
        assert_eq!(compact_label("Firmware Downloader"), Some("Firmware"));
        assert_eq!(compact_label("Custom Plugin"), None);
        buf.approx_books(&BooksMetric::WorthTenths(16));
        assert_eq!(buf.as_str(), "1.6");
        buf.approx_books(&BooksMetric::WorthTenths(0));
        assert_eq!(buf.as_str(), "0.0");
        buf.approx_books(&BooksMetric::WorthTenths(105));
        assert_eq!(buf.as_str(), "10.5");
        assert_eq!(day_word(1), "day");
        assert_eq!(day_word(2), "days");
        // Truncation stays valid UTF-8.
        let mut tiny = Buf::<4>::new();
        tiny.push_str("aébc");
        assert_eq!(tiny.as_str(), "aéb");
    }

    #[test]
    fn status_time_battery_and_fit() {
        let mut buf = Buf::<8>::new();
        let status = Status {
            time: Some((16, 0)),
            battery: Some(80),
            charging: false,
        };
        assert!(status.time_text(&mut buf));
        assert_eq!(buf.as_str(), "16:00");
        assert!(status.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "80%");
        let early = Status {
            time: Some((7, 5)),
            battery: Some(0),
            charging: false,
        };
        assert!(early.time_text(&mut buf));
        assert_eq!(buf.as_str(), "07:05");
        assert!(early.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "0%");
        let full = Status {
            time: Some((23, 59)),
            battery: Some(100),
            charging: false,
        };
        assert!(full.time_text(&mut buf));
        assert_eq!(buf.as_str(), "23:59");
        assert!(full.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "100%");
        let seven = Status {
            time: None,
            battery: Some(7),
            charging: false,
        };
        assert!(!seven.time_text(&mut buf));
        assert_eq!(buf.as_str(), "");
        assert!(seven.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "7%");
        let unknown = Status::default();
        assert!(!unknown.battery_text(&mut buf));
        assert_eq!(buf.as_str(), "");
        assert_eq!(status.battery_fill(12), 9);
        assert_eq!(unknown.battery_fill(12), 0);
        assert_eq!(early.battery_fill(12), 0);
        assert_eq!(seven.battery_fill(12), 0);
        assert_eq!(full.battery_fill(12), 12);
        assert_eq!(battery_fill_width(150, 12), 12);
        assert_eq!(battery_fill_width(80, 12), 9);
        let charging = Status {
            time: None,
            battery: Some(7),
            charging: true,
        };
        assert_eq!(charging.battery_fill(12), 10);
        // 466 px board minus 2x20 px margins leaves 426 px; a 100% label and
        // clock still fit with ample room and never overlap.
        let content_w = 466 - 40;
        let time_w = 70;
        let label_w = 60;
        assert!(status_label_room(content_w, time_w) >= label_w);
        let label_x = status_label_x(20, content_w, label_w);
        assert!(label_x >= 20 + time_w + 6);
        assert_eq!(
            label_x + label_w + BATTERY_GAP + BATTERY_TOTAL_W,
            20 + content_w
        );
        assert_eq!(BATTERY_TOTAL_W, 18);
        assert_eq!(BATTERY_BODY_H, 12);
    }

    #[test]
    fn series_text_present_absent_standalone_and_index() {
        assert_eq!(
            series_text(" Tidefall Saga ", " 2 ").as_deref(),
            Some("Tidefall Saga · Book 2")
        );
        assert_eq!(
            series_text("Tidefall Saga · Book 2", "2").as_deref(),
            Some("Tidefall Saga · Book 2")
        );
        assert_eq!(
            series_text("The Book of Dust", "1").as_deref(),
            Some("The Book of Dust · Book 1")
        );
        assert_eq!(
            series_text("Glasshouse", "1").as_deref(),
            Some("Glasshouse · Book 1")
        );
        assert_eq!(series_text("Glasshouse", "").as_deref(), Some("Glasshouse"));
        assert_eq!(series_text("Standalone", "").as_deref(), Some(""));
        assert_eq!(series_text(" standalone ", "4").as_deref(), Some(""));
        assert_eq!(series_text("", "2").as_deref(), Some(""));
        assert_eq!(series_text("   ", "").as_deref(), Some(""));
        let long = "A".repeat(240);
        let formatted = series_text(&long, "12").unwrap();
        assert!(formatted.ends_with(" · Book 12"));
        assert_eq!(formatted.len(), 240 + 9 + 2);
    }
}
