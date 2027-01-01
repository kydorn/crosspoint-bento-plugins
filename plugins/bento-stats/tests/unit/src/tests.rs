//! Integration-level checks across Bento Stats' pure modules.

use crate::layout::{Metrics, stats_layout};
use crate::text::Buf;
use dessen_ui::geometry::RectI;

#[test]
fn text_buffer_formats_stats_wording() {
    let mut buf = Buf::<40>::new();
    buf.push_u32(318);
    buf.push_char(' ');
    buf.push_str(crate::text::day_word(318));
    assert_eq!(buf.as_str(), "318 days");
    buf.duration_minutes(318);
    assert_eq!(buf.as_str(), "5h 18m");
    buf.duration_minutes(45);
    assert_eq!(buf.as_str(), "45 min");
    assert_eq!(crate::text::day_word(1), "day");
    assert_eq!(crate::text::day_word(2), "days");
    let contents = dessen_data::reading::ReadingSummary {
        clock_valid: true,
        today: dessen_data::reading::days_from_civil(2025, 11, 24),
        streak: 4,
        best_streak: 5,
        minutes_today: 45,
        week_minutes: 45,
        daily_avg: 6,
        week_days: [45, 0, 0, 0, 0, 0, 0],
        books: dessen_data::reading::BooksMetric::Books {
            count: 2,
            overflow: false,
        },
        valid_sessions: 5,
        total_seconds: 2700,
        read_days: dessen_data::reading::ReadingDays::empty(),
    };
    buf.approx_books(&contents.books);
    assert_eq!(buf.as_str(), "About 2 books");
}

#[test]
fn layout_fits_all_480x800_states_and_origin_shifts_rects() {
    let m = Metrics::new(480, 800, 34, 18);
    let a = stats_layout(0, 0, m, 132, 0, true, true);
    let b = stats_layout(10, 20, m, 132, 0, true, true);
    assert!(a.fits);
    assert_eq!(a.bars.bottom(), a.content_bottom);
    assert!(a.bars_track_h > 36);
    assert_eq!(b.bars.x, a.bars.x + 10);
    assert_eq!(b.bars.y, a.bars.y + 20);
    assert_eq!(b.tabs_row.x, a.tabs_row.x + 10);
    assert_eq!(b.header.back_target.x, a.header.back_target.x + 10);
    assert_eq!(b.header.content_top, a.header.content_top + 20);
    for page in [0u8, 1u8] {
        for ready in [true, false] {
            for clock_valid in [true, false] {
                let l = stats_layout(0, 0, m, 132, page, ready, clock_valid);
                assert!(l.fits);
                assert_eq!(l.full, RectI::new(0, 0, 480, 800));
            }
        }
    }
    let days = stats_layout(0, 0, m, 132, 1, true, true);
    assert_eq!(days.days_card.bottom(), days.content_bottom);
    let d = crate::layout::days_layout(days.days_card, 18, 13, true, true, true);
    assert!(d.fits);
    assert!(d.cell >= 26 && d.cell <= 30);
    let y = crate::layout::year_layout(days.days_card, 18, true, true);
    assert!(y.fits);
    assert!(y.bucket >= 48);
}
