//! Guard fixture test for the copied fabricated CAT3 and reading-session
//! bytes under `tests/fixtures/` (no repo-root or `../library` paths). If the
//! CAT3 layout or reading log schema changes, refresh these copied bytes and
//! update both the crate and its consumers.

use dessen_data::library::{
    CatalogMeta, MAX_PINS, decode_meta, decode_slot, parse_path_list, parse_recents, path_hash,
};
use dessen_data::reading::{BooksMetric, LogLoad, days_from_civil, read_log};

const META: &[u8] = include_bytes!("fixtures/cat3/catalog-meta");
const SHARD0: &[u8] = include_bytes!("fixtures/cat3/cat-rec-0");
const ORDER: &[u8] = include_bytes!("fixtures/cat3/cat-recent-desc");
const HASHES: &[u8] = include_bytes!("fixtures/cat3/cat-hashes");
const PINS: &[u8] = include_bytes!("fixtures/cat3/pins");
const DELETED: &[u8] = include_bytes!("fixtures/cat3/deleted");
const READING: &[u8] = include_bytes!("fixtures/reading.jsonl");

#[test]
fn guard_catalog_meta_slots_order_hashes_pins_deleted() {
    let meta = decode_meta(META).expect("32-byte CAT3 v3 meta");
    assert_eq!(
        meta,
        CatalogMeta {
            book_count: 3,
            next_first_seen: 9,
            tree_hash: 0x1122334455667788,
        }
    );
    assert_eq!(SHARD0.len(), 3 * 1600);
    let first = decode_slot(&SHARD0[..1600]).expect("slot 0");
    assert_eq!(first.path, "/books/the-glass-tide.epub");
    assert_eq!(first.title, "The Glass Tide");
    assert_eq!(first.author, "Rowan Hale");
    assert_eq!(first.series, "Tidefall");
    assert_eq!(first.series_index, "1");
    assert_eq!(first.path_hash, path_hash("/books/the-glass-tide.epub"));
    let second = decode_slot(&SHARD0[1600..3200]).expect("slot 1");
    assert_eq!(second.title, "Night Orchard");
    assert_eq!(second.author, "Nell Okoro");
    let third = decode_slot(&SHARD0[3200..4800]).expect("slot 2");
    assert_eq!(third.series, "Harbor Lights");

    let order: Vec<u16> = ORDER
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    assert_eq!(order, [2, 0, 1]);

    assert_eq!(HASHES.len(), 30);
    let mut previous = None;
    for record in HASHES.as_chunks::<10>().0 {
        let hash = u64::from_be_bytes(record[..8].try_into().unwrap());
        let ordinal = u16::from_be_bytes([record[8], record[9]]);
        assert!(ordinal < 3);
        assert!(previous.is_none_or(|prev| prev <= hash));
        previous = Some(hash);
    }

    let pins = parse_path_list(PINS);
    assert_eq!(
        pins,
        [
            String::from("/books/the-glass-tide.epub"),
            String::from("/books/night-orchard.epub")
        ]
    );
    let deleted = parse_path_list(DELETED);
    assert_eq!(deleted, [String::from("/books/night-orchard.epub")]);
    assert!(MAX_PINS >= pins.len());
}

#[test]
fn guard_reading_log_streams_to_expected_summary() {
    let today = days_from_civil(2025, 11, 24);
    let mut offset = 0usize;
    let load = read_log(
        &mut |requested, out| {
            offset = requested as usize;
            let end = offset.saturating_add(out.len()).min(READING.len());
            if offset >= READING.len() {
                return 0;
            }
            let n = end - offset;
            out[..n].copy_from_slice(&READING[offset..end]);
            n as i32
        },
        Some(today),
    );
    let LogLoad::Ready(summary) = load else {
        panic!("guard reading log should be valid");
    };
    assert_eq!(summary.minutes_today, 45);
    assert_eq!(summary.week_minutes, 45);
    assert_eq!(summary.daily_avg, 6);
    assert_eq!(summary.streak, 4);
    assert_eq!(summary.best_streak, 5);
    assert_eq!(
        summary.books,
        BooksMetric::Books {
            count: 2,
            overflow: false
        }
    );
    assert_eq!(summary.week_days, [45, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn guard_recents_parser_keeps_rows() {
    let rows = parse_recents(
        b"/books/the-glass-tide.epub\tThe Glass Tide\tRowan Hale\t37\n/books/night-orchard.epub\tNight Orchard\tNell Okoro\t10\n",
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].percent, 37);
    assert_eq!(rows[1].author, "Nell Okoro");
}
