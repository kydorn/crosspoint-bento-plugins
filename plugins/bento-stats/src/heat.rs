//! Pure reading-days calendar and range math: calendar month pages, 13-week
//! windows (3 months) and a 12-month year summary of monthly buckets,
//! Monday-first grids, reading-day counts, clamped arrow availability and the
//! 371-day packed ring levels. No device calls; host-tested.

use dessen_data::reading::{
    RING_DAYS, ReadingDays, civil_from_days, days_from_civil, weekday_from_days,
};

pub const GRID_MAX_ROWS: usize = 13;
pub const GRID_COLS: usize = 7;
pub const RANGES: [&str; 3] = ["Month", "3 months", "Year"];
pub const WEEKDAY_LABELS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
#[allow(dead_code)]
pub const LEGEND_DESCRIPTION: &str = "0 / under 15 min / 15-44 min / 45+ min";
#[allow(dead_code)]
pub const LEGEND_DESCRIPTION_YEAR: &str =
    "0 / 1-7 reading days / 8-19 reading days / 20+ reading days";

pub const RANGE_MONTH: u8 = 0;
pub const RANGE_THREE_MONTHS: u8 = 1;
pub const RANGE_YEAR: u8 = 2;
pub const THREE_MAX_BACK: u8 = 3;
pub const YEAR_BUCKETS: usize = 12;

/// Monday-first weekday index: 0 = Monday .. 6 = Sunday.
pub fn monday_index(day: i32) -> usize {
    usize::from((weekday_from_days(day) + 6) % 7)
}

/// Monday of the week containing `day`.
pub fn week_start(day: i32) -> i32 {
    day - monday_index(day) as i32
}

/// Oldest day present in the 371-day ring for anchor `today`.
pub fn oldest_ring_day(today: i32) -> i32 {
    today - (RING_DAYS as i32 - 1)
}

/// Month index (year*12 + month-1) for calendar arithmetic.
pub fn month_index(year: i32, month: u8) -> i32 {
    year * 12 + i32::from(month.clamp(1, 12)) - 1
}

/// Shifts a civil (year, month) by `delta` months (month clamped 1..=12).
pub fn add_months(year: i32, month: u8, delta: i32) -> (i32, u8) {
    let total = month_index(year, month) + delta;
    (total.div_euclid(12), (total.rem_euclid(12) + 1) as u8)
}

/// First day number of a calendar month.
pub fn month_start(year: i32, month: u8) -> i32 {
    days_from_civil(year, i32::from(month.clamp(1, 12)), 1)
}

/// Days in a calendar month.
pub fn month_days(year: i32, month: u8) -> i32 {
    let m = month.clamp(1, 12);
    let (ny, nm) = add_months(year, m, 1);
    month_start(ny, nm) - month_start(year, m)
}

/// Civil (year, month, day) of a day number.
pub fn civil(day: i32) -> (i32, u8, u8) {
    civil_from_days(day)
}

/// Maximum previous-month steps allowed for `today`: the month containing the
/// oldest ring day.
pub fn max_month_back(today: i32) -> u8 {
    let (ty, tm, _) = civil(today);
    let (oy, om, _) = civil(oldest_ring_day(today));
    let diff = month_index(ty, tm) - month_index(oy, om);
    diff.clamp(0, 255) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarGrid {
    pub rows: usize,
    /// Heat level by [week row][Monday..Sunday] col; `None` for blank/omitted
    /// cells (outside the displayed month/window, before the ring or future).
    pub levels: [[Option<u8>; GRID_COLS]; GRID_MAX_ROWS],
    /// Monday day number of each displayed row (0..rows).
    pub row_days: [Option<i32>; GRID_MAX_ROWS],
    /// Days with level > 0 inside the displayed window/ring/non-future cells.
    pub count: u32,
    pub start_day: i32,
    pub end_day: i32,
    pub prev: bool,
    pub next: bool,
    /// Month title fields (set for Month grids; start month for range grids).
    pub year: i32,
    pub month: u8,
}

fn blank_grid() -> CalendarGrid {
    CalendarGrid {
        rows: 0,
        levels: [[None; GRID_COLS]; GRID_MAX_ROWS],
        row_days: [None; GRID_MAX_ROWS],
        count: 0,
        start_day: 0,
        end_day: 0,
        prev: false,
        next: false,
        year: 0,
        month: 1,
    }
}

fn cell_level(read_days: &ReadingDays, today: i32, day: i32) -> Option<u8> {
    if day > today || day < oldest_ring_day(today) {
        return None;
    }
    let days_ago = (today - day) as usize;
    Some(read_days.level_days_ago(days_ago))
}

/// Calendar month containing today shifted back by `back` months (clamped to
/// the oldest month allowed by the ring). Leading/trailing, future and
/// out-of-ring cells are `None`; 4..=6 rows.
pub fn month_grid(read_days: &ReadingDays, today: i32, back: u8) -> CalendarGrid {
    let back = back.min(max_month_back(today));
    let (ty, tm, _) = civil(today);
    let (year, month) = add_months(ty, tm, -i32::from(back));
    let first = month_start(year, month);
    let days = month_days(year, month);
    let last = first + days - 1;
    let grid_first = week_start(first);
    let last_monday = week_start(last);
    let rows = ((last_monday - grid_first) / 7 + 1).clamp(1, 6) as usize;
    let mut grid = blank_grid();
    grid.rows = rows;
    grid.start_day = first;
    grid.end_day = last;
    grid.year = year;
    grid.month = month;
    grid.prev = back < max_month_back(today);
    grid.next = back > 0;
    for (r, row_slot) in grid.row_days.iter_mut().take(rows).enumerate() {
        let row_start = grid_first + r as i32 * 7;
        *row_slot = Some(row_start);
        for c in 0..GRID_COLS {
            let day = row_start + c as i32;
            if day < first || day > last {
                continue;
            }
            if let Some(level) = cell_level(read_days, today, day) {
                grid.levels[r][c] = Some(level);
                if level > 0 {
                    grid.count += 1;
                }
            }
        }
    }
    grid
}

/// 13-week window ending with the week containing today (back=0 latest),
/// stepping back by 13 weeks (clamped 0..=3, four full windows inside the
/// ring). 13 week rows x 7 Monday-first day columns.
pub fn three_month_grid(read_days: &ReadingDays, today: i32, back: u8) -> CalendarGrid {
    let back = back.min(THREE_MAX_BACK);
    let start = week_start(today) - (i32::from(back) * 13 + 12) * 7;
    let mut grid = blank_grid();
    grid.rows = GRID_MAX_ROWS;
    grid.start_day = start;
    grid.end_day = start + (GRID_MAX_ROWS as i32 - 1) * 7 + 6;
    let (sy, sm, _) = civil(start);
    grid.year = sy;
    grid.month = sm;
    grid.prev = back < THREE_MAX_BACK;
    grid.next = back > 0;
    fill_week_rows(read_days, today, &mut grid, start);
    grid
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthBucket {
    pub month: u8,
    /// `None` for a future month or one entirely outside the 371-day ring.
    pub level: Option<u8>,
    pub reading_days: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct YearGrid {
    pub year: i32,
    pub buckets: [MonthBucket; YEAR_BUCKETS],
    pub count: u32,
    pub prev: bool,
    pub next: bool,
}

/// Maximum previous-year steps allowed for `today`: the year containing the
/// oldest ring day.
pub fn max_year_back(today: i32) -> u8 {
    let (ty, _, _) = civil(today);
    let (oy, _, _) = civil(oldest_ring_day(today));
    (ty - oy).clamp(0, 255) as u8
}

/// Monthly bucket density based on how many days were read that month.
pub fn bucket_level(reading_days: u32) -> u8 {
    if reading_days == 0 {
        0
    } else if reading_days <= 7 {
        1
    } else if reading_days <= 19 {
        2
    } else {
        3
    }
}

/// Calendar year shifted back by `back` years (clamped to the oldest year
/// allowed by the ring), summarized as 12 monthly buckets.
pub fn year_grid(read_days: &ReadingDays, today: i32, back: u8) -> YearGrid {
    let back = back.min(max_year_back(today));
    let (ty, _, _) = civil(today);
    let year = ty - i32::from(back);
    let mut buckets = [MonthBucket {
        month: 1,
        level: None,
        reading_days: 0,
    }; YEAR_BUCKETS];
    let mut count = 0;
    for m in 1..=12u8 {
        let first = month_start(year, m);
        let last = first + month_days(year, m) - 1;
        let mut valid_days = 0;
        let mut reading_days = 0;
        for day in first..=last {
            if let Some(level) = cell_level(read_days, today, day) {
                valid_days += 1;
                if level > 0 {
                    reading_days += 1;
                }
            }
        }
        let level = (valid_days > 0).then(|| bucket_level(reading_days));
        buckets[usize::from(m - 1)] = MonthBucket {
            month: m,
            level,
            reading_days,
        };
        count += reading_days;
    }
    YearGrid {
        year,
        buckets,
        count,
        prev: back < max_year_back(today),
        next: back > 0,
    }
}

fn fill_week_rows(read_days: &ReadingDays, today: i32, grid: &mut CalendarGrid, start: i32) {
    for r in 0..GRID_MAX_ROWS {
        let row_start = start + r as i32 * 7;
        grid.row_days[r] = Some(row_start);
        for c in 0..GRID_COLS {
            let day = row_start + c as i32;
            if let Some(level) = cell_level(read_days, today, day) {
                grid.levels[r][c] = Some(level);
                if level > 0 {
                    grid.count += 1;
                }
            }
        }
    }
}

/// Reading-days page state: range selector plus independent clamped offsets
/// for Month (months back), 3 months (13-week windows back) and Year (years
/// back, 0 = current year).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DaysView {
    pub range: u8,
    pub month_back: u8,
    pub three_back: u8,
    pub year_back: u8,
}

impl Default for DaysView {
    fn default() -> Self {
        DaysView::new()
    }
}

impl DaysView {
    pub const fn new() -> DaysView {
        DaysView {
            range: RANGE_MONTH,
            month_back: 0,
            three_back: 0,
            year_back: 0,
        }
    }

    pub fn set_range(&mut self, range: u8) {
        self.range = range.min(RANGE_YEAR);
    }

    /// Previous (older) range step: Month climbs months back, 3 months steps
    /// its 13-week window back, Year moves to the previous year; clamped at
    /// the oldest allowed value.
    pub fn prev(&mut self, today: i32) {
        match self.range {
            RANGE_MONTH => {
                if self.month_back < max_month_back(today) {
                    self.month_back += 1;
                }
            }
            RANGE_THREE_MONTHS => {
                if self.three_back < THREE_MAX_BACK {
                    self.three_back += 1;
                }
            }
            _ => {
                if self.year_back < max_year_back(today) {
                    self.year_back += 1;
                }
            }
        }
    }

    /// Next (newer) range step; clamped at the current/latest value.
    pub fn next(&mut self, _today: i32) {
        match self.range {
            RANGE_MONTH => {
                if self.month_back > 0 {
                    self.month_back -= 1;
                }
            }
            RANGE_THREE_MONTHS => {
                if self.three_back > 0 {
                    self.three_back -= 1;
                }
            }
            _ => {
                if self.year_back > 0 {
                    self.year_back -= 1;
                }
            }
        }
    }

    pub fn prev_allowed(&self, today: i32) -> bool {
        match self.range {
            RANGE_MONTH => self.month_back < max_month_back(today),
            RANGE_THREE_MONTHS => self.three_back < THREE_MAX_BACK,
            _ => self.year_back < max_year_back(today),
        }
    }

    pub fn next_allowed(&self, _today: i32) -> bool {
        match self.range {
            RANGE_MONTH => self.month_back > 0,
            RANGE_THREE_MONTHS => self.three_back > 0,
            _ => self.year_back > 0,
        }
    }

    /// Calendar grid for Month / 3 months; not used for the Year bucket view.
    pub fn calendar_grid(&self, read_days: &ReadingDays, today: i32) -> CalendarGrid {
        match self.range {
            RANGE_MONTH => month_grid(read_days, today, self.month_back),
            _ => three_month_grid(read_days, today, self.three_back),
        }
    }

    /// 12-month Year summary.
    pub fn year_grid(&self, read_days: &ReadingDays, today: i32) -> YearGrid {
        year_grid(read_days, today, self.year_back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dessen_data::reading::{Tally, days_from_civil};

    fn fixture_days() -> (ReadingDays, i32) {
        let today = days_from_civil(2025, 11, 24);
        let mut tally = Tally::new(Some(today));
        let line = |day: i32, secs: u32| {
            alloc::format!(
                "{{\"doc\":\"a\",\"start\":{},\"secs\":{secs},\"tz\":0,\"from\":0,\"to\":10}}",
                i64::from(day) * 86_400 + 3600
            )
        };
        // Nov 21-24 2025: 20/30/60/45 min -> levels 2/2/3/3.
        assert!(tally.feed_line(line(today, 45 * 60).as_bytes()));
        assert!(tally.feed_line(line(today - 1, 60 * 60).as_bytes()));
        assert!(tally.feed_line(line(today - 2, 30 * 60).as_bytes()));
        assert!(tally.feed_line(line(today - 3, 20 * 60).as_bytes()));
        // Oct 10-14 2025: five 10-min level-1 days.
        for d in 10..=14 {
            let day = days_from_civil(2025, 10, d);
            assert!(tally.feed_line(line(day, 10 * 60).as_bytes()));
        }
        // Nov 25 2024: oldest-page level-1 day.
        let old = days_from_civil(2024, 11, 25);
        assert!(tally.feed_line(line(old, 10 * 60).as_bytes()));
        (tally.summary().unwrap().read_days, today)
    }

    #[test]
    fn month_grid_calendar_rows_levels_count_and_clamping() {
        let (days, today) = fixture_days();
        assert_eq!(monday_index(today), 0); // 2025-11-24 Monday
        assert_eq!(max_month_back(today), 12);
        assert_eq!(oldest_ring_day(today), days_from_civil(2024, 11, 19));

        // Current month November 2025: 5 Monday-start rows, today level 3,
        // future days omitted, count = Nov 21..24 = 4.
        let nov = month_grid(&days, today, 0);
        assert_eq!(nov.rows, 5);
        assert_eq!(nov.year, 2025);
        assert_eq!(nov.month, 11);
        assert_eq!(nov.start_day, days_from_civil(2025, 11, 1));
        assert_eq!(nov.end_day, days_from_civil(2025, 11, 30));
        assert_eq!(nov.count, 4);
        assert!(nov.prev && !nov.next);
        assert_eq!(nov.row_days[0], Some(days_from_civil(2025, 10, 27)));
        // Today is Monday of row 4 col 0; Tue..Sun of that row are future.
        assert_eq!(nov.levels[4][0], Some(3));
        assert_eq!(nov.levels[4][1], None);
        assert_eq!(nov.levels[3][6], Some(3)); // Sunday Nov 23
        assert_eq!(nov.levels[3][5], Some(2)); // Saturday Nov 22
        assert_eq!(nov.levels[3][4], Some(2)); // Friday Nov 21
        assert_eq!(nov.levels[3][3], Some(0)); // Nov 20 unread
        // Leading/trailing cells outside November are blank.
        assert_eq!(nov.levels[0][0], None); // Oct 27
        assert_eq!(nov.levels[4][6], None); // Nov 30 future/trailing

        // Previous month October 2025: five level-1 days Oct 10-14.
        let oct = month_grid(&days, today, 1);
        assert_eq!((oct.year, oct.month), (2025, 10));
        assert_eq!(oct.count, 5);
        assert!(oct.prev && oct.next);
        assert_eq!(oct.row_days[0], Some(days_from_civil(2025, 9, 29)));
        let level1 = oct
            .levels
            .iter()
            .take(oct.rows)
            .flatten()
            .filter(|&&level| level == Some(1))
            .count();
        assert_eq!(level1, 5);

        // Oldest allowed month November 2024: days before the ring (Nov 1-18)
        // are blank, Nov 19-30 are in range, Nov 25 is level 1.
        let old = month_grid(&days, today, 255); // clamps to back 12
        assert_eq!((old.year, old.month), (2024, 11));
        assert!(!old.prev && old.next);
        assert_eq!(old.count, 1);
        let target = days_from_civil(2024, 11, 18);
        let mut found_18 = false;
        let mut found_19 = false;
        let mut found_25 = false;
        for r in 0..old.rows {
            let start = old.row_days[r].unwrap();
            for (c, level) in old.levels[r].iter().enumerate().take(GRID_COLS) {
                let d = start + c as i32;
                if d == target {
                    found_18 = true;
                    assert_eq!(*level, None);
                }
                if d == target + 1 {
                    found_19 = true;
                    assert_eq!(*level, Some(0));
                }
                if d == days_from_civil(2024, 11, 25) {
                    found_25 = true;
                    assert_eq!(*level, Some(1));
                }
            }
        }
        assert!(found_18 && found_19 && found_25);
    }

    #[test]
    fn three_month_and_year_bucket_grids_and_clamping() {
        let (days, today) = fixture_days();
        // September 1 2025 is a Monday; 13 weeks end Sunday November 30 2025.
        let latest = three_month_grid(&days, today, 0);
        assert_eq!(latest.rows, 13);
        assert_eq!(latest.start_day, days_from_civil(2025, 9, 1));
        assert_eq!(latest.end_day, days_from_civil(2025, 11, 30));
        assert_eq!(latest.count, 9); // Nov 21-24 (4) + Oct 10-14 (5)
        assert!(latest.prev && !latest.next);
        assert_eq!(latest.row_days[12], Some(week_start(today)));
        // Current week row: Monday today level 3, Tue..Sun future blank.
        assert_eq!(latest.levels[12][0], Some(3));
        assert_eq!(latest.levels[12][1], None);
        assert_eq!(latest.levels[11][6], Some(3)); // Sunday Nov 23

        // 3-month windows clamp at back=3 (oldest full 13-week window, Dec 2
        // 2024 - Mar 2 2025); no reading days in this fixture's window.
        let oldest = three_month_grid(&days, today, 9);
        assert_eq!(oldest.start_day, days_from_civil(2024, 12, 2));
        assert_eq!(oldest.end_day, days_from_civil(2025, 3, 2));
        assert!(!oldest.prev && oldest.next);
        assert_eq!(oldest.count, 0);

        // Year is 12 monthly buckets of the calendar year, not a paginated
        // 13-week grid: current 2025 has Nov 4 + Oct 5 reading days.
        assert_eq!(max_year_back(today), 1);
        let y25 = year_grid(&days, today, 0);
        assert_eq!(y25.year, 2025);
        assert_eq!(y25.count, 9);
        assert!(y25.prev && !y25.next);
        assert_eq!(y25.buckets[9].month, 10);
        assert_eq!(y25.buckets[9].reading_days, 5);
        assert_eq!(y25.buckets[9].level, Some(1));
        assert_eq!(y25.buckets[10].month, 11);
        assert_eq!(y25.buckets[10].reading_days, 4);
        assert_eq!(y25.buckets[10].level, Some(1));
        assert_eq!(y25.buckets[0].reading_days, 0);
        assert_eq!(y25.buckets[0].level, Some(0));
        // December 2025 is entirely in the future -> blank bucket.
        assert_eq!(y25.buckets[11].level, None);

        // Previous year 2024 is partial in the 371-day ring: only Nov 19-Dec
        // 31 are available, with the Nov 25 2024 reading day counted once.
        let y24 = year_grid(&days, today, 9);
        assert_eq!(y24.year, 2024);
        assert_eq!(y24.count, 1);
        assert!(!y24.prev && y24.next);
        assert_eq!(y24.buckets[0].level, None);
        assert_eq!(y24.buckets[10].level, Some(1));
        assert_eq!(y24.buckets[10].reading_days, 1);
        assert_eq!(y24.buckets[11].level, Some(0));

        // Monthly bucket thresholds: 0 / 1-7 / 8-19 / 20+ reading days.
        assert_eq!(
            [
                bucket_level(0),
                bucket_level(1),
                bucket_level(7),
                bucket_level(8),
                bucket_level(19),
                bucket_level(20)
            ],
            [0, 1, 1, 2, 2, 3]
        );
    }

    #[test]
    fn days_view_state_clamps_all_ranges() {
        let (_days, today) = fixture_days();
        let mut v = DaysView::new();
        assert_eq!(v.range, RANGE_MONTH);
        assert_eq!((v.month_back, v.three_back, v.year_back), (0, 0, 0));
        assert!(v.prev_allowed(today) && !v.next_allowed(today));
        v.prev(today);
        assert_eq!(v.month_back, 1);
        assert!(v.next_allowed(today));
        v.next(today);
        assert_eq!(v.month_back, 0);
        v.next(today);
        assert_eq!(v.month_back, 0); // clamped at current

        v.set_range(RANGE_THREE_MONTHS);
        assert_eq!(v.range, RANGE_THREE_MONTHS);
        for expected in 1..=3 {
            v.prev(today);
            assert_eq!(v.three_back, expected);
        }
        v.prev(today);
        assert_eq!(v.three_back, THREE_MAX_BACK);
        assert!(!v.prev_allowed(today));
        for _ in 0..5 {
            v.next(today);
        }
        assert_eq!(v.three_back, 0);
        assert!(!v.next_allowed(today));

        v.set_range(RANGE_YEAR);
        assert_eq!(v.year_back, 0);
        assert!(v.prev_allowed(today) && !v.next_allowed(today));
        for _ in 0..5 {
            v.prev(today);
        }
        assert_eq!(v.year_back, max_year_back(today));
        assert!(!v.prev_allowed(today));
        for _ in 0..5 {
            v.next(today);
        }
        assert_eq!(v.year_back, 0);
        assert!(!v.next_allowed(today));

        assert_eq!(RANGES, ["Month", "3 months", "Year"]);
        assert_eq!(WEEKDAY_LABELS[0], "Mon");
        assert_eq!(WEEKDAY_LABELS[6], "Sun");
        assert!(LEGEND_DESCRIPTION.contains("under 15 min"));
        assert!(LEGEND_DESCRIPTION_YEAR.contains("1-7 reading days"));
    }
}
