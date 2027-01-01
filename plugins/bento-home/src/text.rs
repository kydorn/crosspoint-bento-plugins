//! Bento Home's app-specific text helpers; generic text/status primitives are
//! re-exported from dessen-ui. Covers display labels, shortcut-label input
//! validation, series subtitles and path basenames.

use alloc::string::String;

#[allow(unused_imports)]
pub use dessen_ui::status::Status;
pub use dessen_ui::text::{Buf, copy_string};
#[allow(unused_imports)]
pub use dessen_ui::text::{Clock, ELLIPSIS, TwoLines, day_word, progress_fill, wrap_two_lines};

/// Bento-only fixed-buffer wording extension (kept out of the shared crate).
pub trait OptionalCountLeft {
    fn optional_count_left(&mut self, shown: usize, total: usize);
}

impl<const N: usize> OptionalCountLeft for Buf<N> {
    fn optional_count_left(&mut self, shown: usize, total: usize) {
        self.clear();
        self.push_u32(shown as u32);
        self.push_str(" of ");
        self.push_u32(total as u32);
        self.push_str(" optional shown");
    }
}

/// Short display labels for the built-ins and real plugins whose full label
/// does not fit the narrow device font in tabs, tiles, rows or preview chips.
/// The full label stays in inspect descriptions and on wider fonts.
pub fn compact_label(label: &str) -> Option<&'static str> {
    match label {
        "File Transfer" => Some("Transfer"),
        "Bento Library" => Some("Library"),
        "Bento Stats" | "Reading Stats" => Some("Stats"),
        "File Explorer" => Some("Files"),
        "Firmware Downloader" | "Bento Firmware" => Some("Firmware"),
        "Bento Webnovels" => Some("Webnovels"),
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

/// Formats a catalogue series for shelf subtitles: trims the stored series
/// name, treats an empty string or "Standalone" as no series, and appends the
/// volume index as ` · #N` unless the series text already carries a
/// ` · Book …` or ` · #N` marker. Fallible (`None` only on allocation failure).
pub fn series_text(series: &str, index: &str) -> Option<String> {
    let series = series.trim_matches(|c: char| c.is_ascii_whitespace());
    if series.is_empty() || series.eq_ignore_ascii_case("standalone") {
        return Some(String::new());
    }
    let index = index.trim_matches(|c: char| c.is_ascii_whitespace());
    if index.is_empty() || has_volume_marker(series) {
        return copy_string(series);
    }
    let len = series.len().checked_add(5)?.checked_add(index.len())?;
    let mut out = String::new();
    out.try_reserve_exact(len).ok()?;
    out.push_str(series);
    out.push_str(" · #");
    out.push_str(index);
    Some(out)
}

fn has_volume_marker(series: &str) -> bool {
    let bytes = series.as_bytes();
    let mut i = 0usize;
    while i + 2 < bytes.len() {
        if bytes[i] == 0xC2 && bytes[i + 1] == 0xB7 && bytes[i + 2] == b' ' {
            let rest = &bytes[i + 3..];
            if rest.len() >= 4 && rest[..4].eq_ignore_ascii_case(b"book") {
                let after = rest.get(4).copied();
                if after.is_none()
                    || after == Some(b' ')
                    || after.is_some_and(|byte| byte.is_ascii_digit())
                {
                    return true;
                }
            }
            if rest.len() >= 2 && rest[0] == b'#' && rest[1].is_ascii_digit() {
                return true;
            }
        }
        i += 1;
    }
    false
}

pub fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dessen_data::reading::{BooksMetric, days_from_civil};
    use dessen_ui::status::{
        BATTERY_BODY_H, BATTERY_GAP, BATTERY_TOTAL_W, Status, battery_fill_width,
        status_label_room, status_label_x,
    };
    use dessen_ui::text::{date_label, greeting_for_hour};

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
        assert_eq!(compact_label("Bento Library"), Some("Library"));
        assert_eq!(compact_label("Firmware Downloader"), Some("Firmware"));
        assert_eq!(compact_label("Bento Firmware"), Some("Firmware"));
        assert_eq!(compact_label("Bento Webnovels"), Some("Webnovels"));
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
            Some("Tidefall Saga · #2")
        );
        assert_eq!(
            series_text("Tidefall Saga · Book 2", "2").as_deref(),
            Some("Tidefall Saga · Book 2")
        );
        assert_eq!(
            series_text("Tidefall Saga · #2", "2").as_deref(),
            Some("Tidefall Saga · #2")
        );
        assert_eq!(
            series_text("Tidefall Saga · #12", "2").as_deref(),
            Some("Tidefall Saga · #12")
        );
        assert_eq!(
            series_text("The Book of Dust", "1").as_deref(),
            Some("The Book of Dust · #1")
        );
        assert_eq!(
            series_text("Glasshouse", "1").as_deref(),
            Some("Glasshouse · #1")
        );
        assert_eq!(series_text("Glasshouse", "").as_deref(), Some("Glasshouse"));
        assert_eq!(series_text("Standalone", "").as_deref(), Some(""));
        assert_eq!(series_text(" standalone ", "4").as_deref(), Some(""));
        assert_eq!(series_text("", "2").as_deref(), Some(""));
        assert_eq!(series_text("   ", "").as_deref(), Some(""));
        let long = "A".repeat(240);
        let formatted = series_text(&long, "12").unwrap();
        assert!(formatted.ends_with(" · #12"));
        assert_eq!(formatted.len(), 240 + 5 + 2);
    }
    #[test]
    fn hero_title_and_series_wrap_to_two_lines_with_ellipsis() {
        let measure = |s: &str| s.chars().count() as i32 * 10;
        let one = wrap_two_lines("The Glass Tide", 200, measure);
        assert_eq!(one.lines, 1);
        assert!(!one.truncated);
        let two = wrap_two_lines("Glasshouse Morning and the Long Winter", 200, measure);
        assert_eq!(two.lines, 2);
        assert!(!two.truncated);
        assert!(
            !two.first("Glasshouse Morning and the Long Winter")
                .is_empty()
        );
        assert!(
            !two.second("Glasshouse Morning and the Long Winter")
                .is_empty()
        );
        let long = "The Extraordinarily Long Chronicle of Harbor Lights and Beyond";
        let ell = wrap_two_lines(long, 200, measure);
        assert_eq!(ell.lines, 2);
        assert!(ell.truncated);
        assert_eq!(ELLIPSIS, "\u{2026}");
    }
}
