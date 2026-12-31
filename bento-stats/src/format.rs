//! Pure human-readable duration formatting for the totals row: total reading
//! time and average session length (floor minutes, `<1 min` for sub-minute
//! positive values, `0 min` for none).

use dessen_ui::text::Buf;

fn push_duration<const N: usize>(seconds: u64, out: &mut Buf<N>) {
    out.clear();
    if seconds == 0 {
        out.push_str("0 min");
        return;
    }
    let minutes = seconds / 60;
    if minutes == 0 {
        out.push_str("<1 min");
        return;
    }
    let minutes = minutes.min(u64::from(u32::MAX)) as u32;
    out.push_duration_minutes(minutes);
}

/// Total reading time across all valid sessions.
pub fn format_total_time<const N: usize>(total_seconds: u64, out: &mut Buf<N>) {
    push_duration(total_seconds, out);
}

/// Average session length: `total_seconds / sessions.max(1)`, with `0 min`
/// when there are no sessions and `<1 min` for positive sub-minute averages.
pub fn format_avg_session<const N: usize>(total_seconds: u64, sessions: u32, out: &mut Buf<N>) {
    out.clear();
    if sessions == 0 {
        out.push_str("0 min");
        return;
    }
    push_duration(total_seconds / u64::from(sessions), out);
}

const MONTH_FULL: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn month_slot(month: u8) -> usize {
    usize::from(month.clamp(1, 12) - 1)
}

/// "2025" for the Year bucket title.
pub fn format_year<const N: usize>(year: i32, out: &mut Buf<N>) {
    out.clear();
    out.push_u32(year.max(0) as u32);
}

/// "0 days" / "1 day" / "N days" for a Year month bucket.
pub fn format_days_short<const N: usize>(count: u32, out: &mut Buf<N>) {
    out.clear();
    out.push_u32(count);
    out.push_str(if count == 1 { " day" } else { " days" });
}

/// "November 2025" for the calendar month title.
pub fn format_month_year<const N: usize>(year: i32, month: u8, out: &mut Buf<N>) {
    out.clear();
    out.push_str(MONTH_FULL[month_slot(month)]);
    out.push_char(' ');
    out.push_u32(year.max(0) as u32);
}

/// Short range label: "November 2025" (same month), "Sep - Nov 2025" (same
/// year) or "Nov 2024 - Mar 2025" (cross-year), ASCII only.
pub fn format_range_label<const N: usize>(start_day: i32, end_day: i32, out: &mut Buf<N>) {
    let (sy, sm, _) = dessen_data::reading::civil_from_days(start_day);
    let (ey, em, _) = dessen_data::reading::civil_from_days(end_day);
    out.clear();
    if sy == ey && sm == em {
        out.push_str(MONTH_FULL[month_slot(sm)]);
        out.push_char(' ');
        out.push_u32(sy.max(0) as u32);
        return;
    }
    out.push_str(MONTH_SHORT[month_slot(sm)]);
    if sy != ey {
        out.push_char(' ');
        out.push_u32(sy.max(0) as u32);
    }
    out.push_str(" - ");
    out.push_str(MONTH_SHORT[month_slot(em)]);
    out.push_char(' ');
    out.push_u32(ey.max(0) as u32);
}

/// Row label for a Monday week start: "Sep 1".
pub fn format_day_label<const N: usize>(day: i32, out: &mut Buf<N>) {
    let (_, month, date) = dessen_data::reading::civil_from_days(day);
    out.clear();
    out.push_str(MONTH_SHORT[month_slot(month)]);
    out.push_char(' ');
    out.push_u32(u32::from(date));
}

/// "1 Reading Day" / "N Reading Days".
pub fn format_reading_days<const N: usize>(count: u32, out: &mut Buf<N>) {
    out.clear();
    out.push_u32(count);
    out.push_str(" Reading ");
    out.push_str(if count == 1 { "Day" } else { "Days" });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_time_duration_boundaries() {
        let mut buf = Buf::<32>::new();
        for (seconds, expected) in [
            (0u64, "0 min"),
            (30, "<1 min"),
            (59, "<1 min"),
            (60, "1 min"),
            (45 * 60, "45 min"),
            (65 * 60, "1h 5m"),
            (318 * 60, "5h 18m"),
            (92280, "25h 38m"),
        ] {
            format_total_time(seconds, &mut buf);
            assert_eq!(buf.as_str(), expected, "{seconds} s");
        }
    }

    #[test]
    fn avg_session_duration_boundaries() {
        let mut buf = Buf::<32>::new();
        for (total, sessions, expected) in [
            (0u64, 0u32, "0 min"),
            (0, 5, "0 min"),
            (30, 1, "<1 min"),
            (59, 1, "<1 min"),
            (60, 1, "1 min"),
            (1800, 2, "15 min"),
            (12900, 11, "19 min"),
            (92280, 123, "12 min"),
            (30 * 1050, 1050, "<1 min"),
        ] {
            format_avg_session(total, sessions, &mut buf);
            assert_eq!(buf.as_str(), expected, "total={total} sessions={sessions}");
        }
    }

    #[test]
    fn month_range_day_and_count_labels() {
        use dessen_data::reading::days_from_civil;
        let mut buf = Buf::<32>::new();
        format_month_year(2025, 11, &mut buf);
        assert_eq!(buf.as_str(), "November 2025");
        format_year(2025, &mut buf);
        assert_eq!(buf.as_str(), "2025");
        format_days_short(0, &mut buf);
        assert_eq!(buf.as_str(), "0 days");
        format_days_short(1, &mut buf);
        assert_eq!(buf.as_str(), "1 day");
        format_days_short(12, &mut buf);
        assert_eq!(buf.as_str(), "12 days");
        format_range_label(
            days_from_civil(2025, 9, 1),
            days_from_civil(2025, 11, 30),
            &mut buf,
        );
        assert_eq!(buf.as_str(), "Sep - Nov 2025");
        format_range_label(
            days_from_civil(2024, 12, 2),
            days_from_civil(2025, 3, 2),
            &mut buf,
        );
        assert_eq!(buf.as_str(), "Dec 2024 - Mar 2025");
        format_range_label(
            days_from_civil(2025, 11, 1),
            days_from_civil(2025, 11, 30),
            &mut buf,
        );
        assert_eq!(buf.as_str(), "November 2025");
        format_day_label(days_from_civil(2025, 9, 1), &mut buf);
        assert_eq!(buf.as_str(), "Sep 1");
        format_reading_days(4, &mut buf);
        assert_eq!(buf.as_str(), "4 Reading Days");
        format_reading_days(1, &mut buf);
        assert_eq!(buf.as_str(), "1 Reading Day");
    }
}
