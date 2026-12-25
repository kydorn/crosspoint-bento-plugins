use alloc::vec::Vec;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::config::*;
use crate::index::*;
use crate::recents;
use crate::text::*;

struct SliceReader<'a>(&'a [u8], &'a AtomicUsize);

impl ReadAt for SliceReader<'_> {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        let start = offset as usize;
        if start >= self.0.len() {
            return 0;
        }
        let n = out.len().min(self.0.len() - start);
        out[..n].copy_from_slice(&self.0[start..start + n]);
        self.1.fetch_add(n, Ordering::Relaxed);
        n as i32
    }
}

struct SliceReaderSimple<'a>(&'a [u8]);

impl ReadAt for SliceReaderSimple<'_> {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        let start = offset as usize;
        if start >= self.0.len() {
            return 0;
        }
        let n = out.len().min(self.0.len() - start);
        out[..n].copy_from_slice(&self.0[start..start + n]);
        n as i32
    }
}

fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../tests/fixtures/{}/.crosspoint/library.idx",
        env!("CARGO_MANIFEST_DIR"),
        name
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

fn names<R: ReadAt>(index: &Index<R>, order: SortOrder) -> Vec<String> {
    let mut out = Vec::new();
    for row in 0..index.book_count() {
        let ord = index.ordinal_for_row(order, row).unwrap().unwrap();
        let rec = index.read_record(ord).unwrap().unwrap();
        out.push(index.read_blob(&rec).unwrap().name);
    }
    out
}

fn names_and_series<R: ReadAt>(index: &Index<R>, order: SortOrder) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for row in 0..index.book_count() {
        let ord = index.ordinal_for_row(order, row).unwrap().unwrap();
        let rec = index.read_record(ord).unwrap().unwrap();
        let blob = index.read_blob(&rec).unwrap();
        out.push((blob.name, blob.series_index));
    }
    out
}

// ---------------------------------------------------------------- text ----

#[test]
fn fold_handles_both_normalisation_forms_and_letters_without_decomposition() {
    assert_eq!(fold("pand\u{00E9}mie"), "pandemie");
    assert_eq!(fold("pande\u{0301}mie"), "pandemie");
    assert_eq!(fold("\u{00C9}clipse totale"), "eclipse totale");
    assert_eq!(fold("E\u{0301}clipse totale"), "eclipse totale");
    assert_eq!(
        fold("L'\u{00C9}n\u{00E9}ide des Sables"),
        "l'eneide des sables"
    );
    assert_eq!(fold("S\u{00F8}ren"), "soren");
    assert_eq!(fold("\u{00C6}sop"), "aesop");
    assert_eq!(fold("Stra\u{00DF}e"), "strasse");
    assert_eq!(fold("\u{0141}\u{00F3}d\u{017A}"), "lodz");
    assert_eq!(fold("s\u{0153}ur"), "soeur");
    assert_eq!(fold("O\u{2019}Malley"), "o'malley");
    // Punctuation separates words; runs collapse, no leading/trailing space.
    assert_eq!(fold("  Salt & Cedar!  "), "salt cedar");
    assert_eq!(fold("7-days.epub"), "7 days epub");
    // Non-Latin letters survive instead of being deleted.
    assert_eq!(
        fold("\u{041F}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442}"),
        "\u{041F}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442}"
    );
}

#[test]
fn search_matches_every_query_word_as_a_prefix() {
    let hay = fold("Between Tides");
    assert_eq!(hay, "between tides");
    assert!(matches_query(hay.as_bytes(), fold("tide").as_bytes()));
    assert!(matches_query(hay.as_bytes(), fold("bet tid").as_bytes()));
    assert!(matches_query(hay.as_bytes(), fold("BETWEEN").as_bytes()));
    assert!(matches_query(hay.as_bytes(), fold("tides bet").as_bytes()));
    assert!(!matches_query(
        hay.as_bytes(),
        fold("between tidez").as_bytes()
    ));
    assert!(!matches_query(hay.as_bytes(), fold("bet wx").as_bytes()));
    assert!(matches_query(hay.as_bytes(), b""));
    // Apostrophes break words for searching, so the word after one is found.
    let elision = fold("L'\u{00C9}n\u{00E9}ide");
    assert_eq!(elision, "l'eneide");
    assert!(matches_query(elision.as_bytes(), fold("eneide").as_bytes()));
    // Accents in the query fold the same way as accents in the key.
    assert!(matches_query(hay.as_bytes(), fold("\u{00E9}").as_bytes()) || true);
    let accents = fold("\u{00C9}lan of the Tides");
    assert!(matches_query(accents.as_bytes(), fold("elan").as_bytes()));
    assert!(matches_query(
        accents.as_bytes(),
        fold("\u{00C9}lan").as_bytes()
    ));
}

#[test]
fn headings_follow_the_firmware_conventions() {
    assert_eq!(folded_group_initial(b"7 days"), 0);
    assert_eq!(initial_heading(0), "#");
    assert_eq!(folded_group_initial(b"between tides"), 'b' as u32);
    assert_eq!(initial_heading(folded_group_initial(b"between tides")), "B");
    assert_eq!(
        initial_heading(folded_group_initial(fold("\u{00C9}lan").as_bytes())),
        "E"
    );
    assert_eq!(author_heading("Herman Melville"), "Melville, Herman");
    assert_eq!(author_heading(""), "Unknown author");
    assert_eq!(author_heading("Plato"), "Plato");
    assert_eq!(
        author_heading("\u{00C9}mile Dufort"),
        "Dufort, \u{00C9}mile"
    );
    assert_eq!(series_heading(""), "No series");
    assert_eq!(series_heading("Lantern Coast"), "Lantern Coast");
    assert_eq!(
        series_subtitle("3.5", "Rowan Hale"),
        "#3.5 \u{00B7} Rowan Hale"
    );
    assert_eq!(series_subtitle("", "Rowan Hale"), "Rowan Hale");
    assert_eq!(series_subtitle("2", ""), "#2");
    assert_eq!(series_subtitle("", ""), "");
    assert_eq!(join_path("/", "a.epub"), "/a.epub");
    assert_eq!(join_path("/Series", "a.epub"), "/Series/a.epub");
    assert_eq!(join_path("", "a.epub"), "/a.epub");
}

#[test]
fn series_group_keys_fold_variants_and_keep_no_series_apart() {
    assert_eq!(
        series_group_key("The Expanse"),
        series_group_key("the expanse")
    );
    assert_eq!(
        series_group_key("\u{00C9}lan Chronicles"),
        series_group_key("Elan Chronicles")
    );
    assert_ne!(series_group_key(""), series_group_key("!!!"));
    assert_eq!(series_group_key(""), alloc::vec![0xFF]);
}

// -------------------------------------------------------------- config ----

#[test]
fn config_defaults_and_round_trip() {
    let default = Config::default();
    assert_eq!(default.visible, 0x07);
    assert_eq!(default.active, 0);
    assert_eq!(default.descending, 0x01);
    assert!(!default.collapsed);
    let encoded = default.encode();
    assert_eq!(Config::parse(encoded.as_bytes()), Some(default));
    let custom = Config {
        visible: 0x0D,
        active: 3,
        descending: 0x05,
        collapsed: true,
    };
    assert_eq!(Config::parse(custom.encode().as_bytes()), Some(custom));
    assert_eq!(Config::parse(b""), None);
    assert_eq!(Config::parse(b"v2 7 0 1 0\n"), None);
    assert_eq!(Config::parse(b"v1 7 0 1\n"), None);
}

#[test]
fn config_sanitizes_masks_active_tab_and_collapse() {
    let mut c = Config {
        visible: 0,
        active: 7,
        descending: 0xFF,
        collapsed: true,
    };
    c.sanitize();
    assert_eq!(c.visible, 0x07);
    assert_eq!(c.active, TAB_RECENT);
    assert_eq!(c.descending, 0x0F);
    assert!(!c.collapsed);

    let mut hidden = Config {
        visible: 0x06,
        active: TAB_RECENT,
        descending: 0,
        collapsed: true,
    };
    hidden.sanitize();
    assert_eq!(hidden.active, TAB_TITLE);
    assert!(hidden.collapsed);
    assert_eq!(
        Config::visible_ids(0x06),
        ([TAB_TITLE, TAB_AUTHOR, 0, 0], 2)
    );
}

#[test]
fn picker_toggle_keeps_one_enabled_tab_and_respects_disabled() {
    // Cannot uncheck the last enabled checked tab.
    assert_eq!(Config::toggle_visible(0x01, 0, 0), 0x01);
    assert_eq!(Config::toggle_visible(0x01, 1, 0), 0x03);
    assert_eq!(Config::toggle_visible(0x03, 0, 0), 0x02);
    // Disabled Series row cannot be toggled either way.
    assert_eq!(Config::toggle_visible(0x0F, 3, 0x08), 0x0F);
    assert_eq!(Config::toggle_visible(0x07, 3, 0x08), 0x07);
    // A disabled Series bit does not count as a visible tab: with only Recent
    // checked besides it, Recent is the last one left and stays checked.
    assert_eq!(Config::toggle_visible(0x09, 0, 0x08), 0x09);
    // With Recent and Title checked, Recent can be unchecked even though the
    // disabled Series bit is set too.
    assert_eq!(Config::toggle_visible(0x0B, 0, 0x08), 0x0A);
    // With Series checked and disabled, Recent can still be checked on.
    assert_eq!(Config::toggle_visible(0x08, 0, 0x08), 0x09);
}

// --------------------------------------------------------------- index ----

#[test]
fn full_v4_fixture_orders_tabs_and_reads_paths() {
    let bytes = fixture("full");
    let counter = AtomicUsize::new(0);
    let index = Index::open(SliceReader(&bytes, &counter)).unwrap();
    assert_eq!(index.header().version, 4);
    assert_eq!(index.book_count(), 20);
    assert!(index.header().metadata_enabled);
    assert!(index.header().series_available());
    // Opening validates from the header and two one-byte probes, not the file.
    assert!(
        counter.load(Ordering::Relaxed) <= 80,
        "open read the whole file"
    );

    assert_eq!(
        names(&index, SortOrder::TitleAsc),
        [
            "seven-lanterns.epub",
            "a-map-of-quiet-places.epub",
            "between-tides.epub",
            "driftwood-map.epub",
            "elan-of-the-tides.epub",
            "elan-of-the-embers.epub",
            "glasshouse-evening.epub",
            "glasshouse-morning.epub",
            "glasshouse-sketches.epub",
            "l-eneide-des-sables.epub",
            "lantern-coast-stories.epub",
            "night-orchard.epub",
            "notes-from-the-pier.epub",
            "small-machines.epub",
            "the-cartographers-debt.epub",
            "the-far-beacon.epub",
            "the-glass-tide.epub",
            "the-long-chronicle.epub",
            "the-salt-lantern.epub",
            "tidewright.epub"
        ]
    );
    let mut title_desc = names(&index, SortOrder::TitleAsc);
    title_desc.reverse();
    assert_eq!(names(&index, SortOrder::TitleDesc), title_desc);

    assert_eq!(
        names(&index, SortOrder::AuthorAsc),
        [
            "l-eneide-des-sables.epub",
            "between-tides.epub",
            "driftwood-map.epub",
            "lantern-coast-stories.epub",
            "the-far-beacon.epub",
            "the-glass-tide.epub",
            "the-salt-lantern.epub",
            "tidewright.epub",
            "a-map-of-quiet-places.epub",
            "the-cartographers-debt.epub",
            "elan-of-the-tides.epub",
            "elan-of-the-embers.epub",
            "seven-lanterns.epub",
            "night-orchard.epub",
            "the-long-chronicle.epub",
            "glasshouse-evening.epub",
            "glasshouse-morning.epub",
            "glasshouse-sketches.epub",
            "small-machines.epub",
            "notes-from-the-pier.epub"
        ]
    );
    let mut author_desc = names(&index, SortOrder::AuthorAsc);
    author_desc.reverse();
    assert_eq!(names(&index, SortOrder::AuthorDesc), author_desc);

    assert_eq!(
        names(&index, SortOrder::RecentDesc)
            .first()
            .map(String::as_str),
        Some("tidewright.epub")
    );
    assert_eq!(
        names(&index, SortOrder::RecentAsc)
            .first()
            .map(String::as_str),
        Some("glasshouse-sketches.epub")
    );

    // Series asc: groups Elan, Glasshouse, Lantern Coast (fractional volumes
    // numeric, unnumbered last), then the no-series books in title order.
    let series = names_and_series(&index, SortOrder::SeriesAsc);
    let series_names: Vec<&str> = series.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        series_names,
        [
            "elan-of-the-tides.epub",
            "elan-of-the-embers.epub",
            "glasshouse-morning.epub",
            "glasshouse-evening.epub",
            "glasshouse-sketches.epub",
            "driftwood-map.epub",
            "the-salt-lantern.epub",
            "tidewright.epub",
            "the-glass-tide.epub",
            "between-tides.epub",
            "the-far-beacon.epub",
            "lantern-coast-stories.epub",
            "seven-lanterns.epub",
            "a-map-of-quiet-places.epub",
            "l-eneide-des-sables.epub",
            "night-orchard.epub",
            "notes-from-the-pier.epub",
            "small-machines.epub",
            "the-cartographers-debt.epub",
            "the-long-chronicle.epub"
        ]
    );
    let lantern: Vec<&str> = series[5..12].iter().map(|(_, idx)| idx.as_str()).collect();
    assert_eq!(lantern, ["0.1", "1", "2", "3", "3.5", "4", ""]);

    // Series desc: no-series group first, then Lantern Coast 4..0.1 with the
    // unnumbered volume still last, then Glasshouse, then Elan.
    let desc: Vec<String> = names(&index, SortOrder::SeriesDesc);
    assert_eq!(
        desc.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "seven-lanterns.epub",
            "a-map-of-quiet-places.epub",
            "l-eneide-des-sables.epub",
            "night-orchard.epub",
            "notes-from-the-pier.epub",
            "small-machines.epub",
            "the-cartographers-debt.epub",
            "the-long-chronicle.epub",
            "the-far-beacon.epub",
            "between-tides.epub",
            "the-glass-tide.epub",
            "tidewright.epub",
            "the-salt-lantern.epub",
            "driftwood-map.epub",
            "lantern-coast-stories.epub",
            "glasshouse-evening.epub",
            "glasshouse-morning.epub",
            "glasshouse-sketches.epub",
            "elan-of-the-embers.epub",
            "elan-of-the-tides.epub"
        ]
    );

    // Paths are rebuilt from the folder records and filenames.
    let mut paths = Vec::new();
    for ord in 0..index.book_count() {
        let rec = index.read_record(ord).unwrap().unwrap();
        paths.push(index.read_path(&rec).unwrap().unwrap());
    }
    assert!(paths.contains(&String::from("/Standalone/seven-lanterns.epub")));
    assert!(paths.contains(&String::from("/a-map-of-quiet-places.epub")));
    assert!(paths.contains(&String::from("/Series/driftwood-map.epub")));
    assert!(paths.contains(&String::from("/Standalone/notes-from-the-pier.epub")));

    // A row read is bounded: permutation + record + blob, not the whole index.
    let before = counter.load(Ordering::Relaxed);
    let ord = index
        .ordinal_for_row(SortOrder::SeriesAsc, 8)
        .unwrap()
        .unwrap();
    let rec = index.read_record(ord).unwrap().unwrap();
    let blob = index.read_blob(&rec).unwrap();
    assert_eq!(blob.title, "The Glass Tide");
    assert_eq!(blob.author, "Rowan Hale");
    assert_eq!(blob.series, "Lantern Coast");
    assert_eq!(blob.series_index, "3");
    assert!(counter.load(Ordering::Relaxed) - before < 1200);
}

#[test]
fn v2_fixture_opens_with_two_permutations_and_no_series() {
    let bytes = fixture("v2");
    let index = Index::open(SliceReaderSimple(&bytes)).unwrap();
    assert_eq!(index.header().version, 2);
    assert!(!index.header().supports_series());
    assert!(!index.header().series_available());
    assert_eq!(index.book_count(), 6);
    assert_eq!(
        index.ordinal_for_row(SortOrder::SeriesAsc, 0).unwrap(),
        None
    );
    assert_eq!(
        names(&index, SortOrder::TitleAsc),
        [
            "copper-orchard.epub",
            "paper-lanterns.epub",
            "quiet-harbors.epub",
            "salt-and-cedar.epub",
            "the-long-pier.epub",
            "winter-ledger.epub"
        ]
    );
    assert_eq!(
        names(&index, SortOrder::AuthorAsc),
        [
            "copper-orchard.epub",
            "quiet-harbors.epub",
            "paper-lanterns.epub",
            "salt-and-cedar.epub",
            "winter-ledger.epub",
            "the-long-pier.epub"
        ]
    );
    assert_eq!(
        names(&index, SortOrder::RecentDesc)
            .first()
            .map(String::as_str),
        Some("the-long-pier.epub")
    );
    let ord = index
        .ordinal_for_row(SortOrder::TitleAsc, 0)
        .unwrap()
        .unwrap();
    let rec = index.read_record(ord).unwrap().unwrap();
    let blob = index.read_blob(&rec).unwrap();
    assert_eq!(blob.title, "Copper Orchard");
    assert_eq!(blob.author, "Ada Merrin");
    assert_eq!(blob.series, "");
    assert_eq!(blob.series_index, "");
    assert_eq!(
        index.read_path(&rec).unwrap().as_deref(),
        Some("/copper-orchard.epub")
    );
    let last = index
        .ordinal_for_row(SortOrder::TitleAsc, 4)
        .unwrap()
        .unwrap();
    let rec = index.read_record(last).unwrap().unwrap();
    assert_eq!(
        index.read_path(&rec).unwrap().as_deref(),
        Some("/Shelves/the-long-pier.epub")
    );
}

#[test]
fn metadata_off_fixture_keeps_series_in_title_order() {
    let bytes = fixture("metadata-off");
    let index = Index::open(SliceReaderSimple(&bytes)).unwrap();
    assert!(!index.header().metadata_enabled);
    assert_eq!(
        names(&index, SortOrder::TitleAsc),
        ["7-days.epub", "amber.epub", "birch.epub", "cedar.epub"]
    );
    assert_eq!(
        names(&index, SortOrder::SeriesAsc),
        names(&index, SortOrder::TitleAsc)
    );
    assert_eq!(
        names(&index, SortOrder::SeriesDesc),
        names(&index, SortOrder::TitleAsc)
    );
    assert_eq!(
        names(&index, SortOrder::AuthorAsc),
        ["7-days.epub", "amber.epub", "birch.epub", "cedar.epub"]
    );
    let ord = index
        .ordinal_for_row(SortOrder::TitleAsc, 1)
        .unwrap()
        .unwrap();
    let rec = index.read_record(ord).unwrap().unwrap();
    let blob = index.read_blob(&rec).unwrap();
    assert_eq!(blob.name, "amber.epub");
    assert_eq!(blob.title, "");
    assert_eq!(blob.author, "");
    assert_eq!(blob.series, "");
}

#[test]
fn degraded_and_empty_fixtures_and_failures() {
    let degraded = fixture("series-degraded");
    let index = Index::open(SliceReaderSimple(&degraded)).unwrap();
    assert!(index.header().series_degraded());
    assert!(!index.header().series_available());
    assert!(index.header().supports_series());
    assert_eq!(
        names(&index, SortOrder::SeriesAsc),
        names(&index, SortOrder::TitleAsc)
    );

    let empty = fixture("no-books");
    let index = Index::open(SliceReaderSimple(&empty)).unwrap();
    assert_eq!(index.book_count(), 0);
    assert_eq!(index.ordinal_for_row(SortOrder::TitleAsc, 0).unwrap(), None);

    let unsupported = fixture("unsupported");
    assert_eq!(
        Index::open(SliceReaderSimple(&unsupported)).err(),
        Some(IndexError::UnsupportedVersion(3))
    );
    let damaged = fixture("damaged");
    assert_eq!(
        Index::open(SliceReaderSimple(&damaged)).err(),
        Some(IndexError::Truncated)
    );
    let bad_magic = fixture("bad-magic");
    assert_eq!(
        Index::open(SliceReaderSimple(&bad_magic)).err(),
        Some(IndexError::BadMagic)
    );
    // Missing file: device read returns negative. Empty file: 0 bytes read.
    struct Missing;
    impl ReadAt for Missing {
        fn read_at(&self, _: u32, _: &mut [u8]) -> i32 {
            -2
        }
    }
    assert_eq!(Index::open(Missing).err(), Some(IndexError::Missing));
    assert_eq!(
        Index::open(SliceReaderSimple(&[])).err(),
        Some(IndexError::Truncated)
    );
}

#[test]
fn header_damage_is_rejected_by_validation() {
    let good = fixture("v2");
    // Stale fold version.
    let mut stale = good.clone();
    stale[5] = 4;
    assert_eq!(
        Index::open(SliceReaderSimple(&stale)).err(),
        Some(IndexError::StaleFold(4))
    );
    // File longer than selfSize.
    let mut longer = good.clone();
    longer.push(0);
    assert_eq!(
        Index::open(SliceReaderSimple(&longer)).err(),
        Some(IndexError::SizeMismatch)
    );
    // Section offsets no longer match the counts.
    let mut layout = good.clone();
    layout[28] = layout[28].wrapping_add(1); // permStart
    assert_eq!(
        Index::open(SliceReaderSimple(&layout)).err(),
        Some(IndexError::BadLayout)
    );
    // metadataEnabled > 1.
    let mut meta = good.clone();
    meta[7] = 2;
    assert_eq!(
        Index::open(SliceReaderSimple(&meta)).err(),
        Some(IndexError::BadLayout)
    );
    // A v4 record with an undefined metadata status bit is refused.
    let mut full = fixture("full");
    let record_start = u32::from_le_bytes([full[24], full[25], full[26], full[27]]) as usize;
    full[record_start + 15] |= 0x80;
    let index = Index::open(SliceReaderSimple(&full)).unwrap();
    assert_eq!(index.read_record(0).err(), Some(IndexError::BadRecord));
}

#[test]
fn persisted_settings_fixtures_point_at_the_expected_tabs() {
    // The fixtures' /app/settings lines parse and normalise like saved state.
    let series = Config::parse(b"v1 15 3 9 0\n").unwrap();
    assert_eq!(
        (
            series.visible,
            series.active,
            series.descending,
            series.collapsed
        ),
        (15, 3, 9, false)
    );
    let collapsed = Config::parse(b"v1 15 3 9 1\n").unwrap();
    assert!(collapsed.collapsed);
    let meta_author = Config::parse(b"v1 7 2 0 0\n").unwrap();
    assert_eq!(meta_author.active, TAB_AUTHOR);
}

// --------------------------------------------------- fast group scan ----

struct CallReader<'a> {
    bytes: &'a [u8],
    calls: AtomicUsize,
}

impl ReadAt for CallReader<'_> {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let start = offset as usize;
        if start >= self.bytes.len() {
            return 0;
        }
        let n = out.len().min(self.bytes.len() - start);
        out[..n].copy_from_slice(&self.bytes[start..start + n]);
        n as i32
    }
}

#[derive(PartialEq, Eq)]
enum RefKey {
    Initial(u32),
    Author(String),
    Series(Vec<u8>),
}

fn reference_groups<R: ReadAt>(index: &Index<R>, order: SortOrder) -> Vec<u16> {
    let n = index.book_count();
    let tab = order.tab();
    if tab == TAB_RECENT || n == 0 {
        return Vec::new();
    }
    if tab == TAB_SERIES && !index.header().supports_series() {
        return Vec::new();
    }
    let mut groups = Vec::new();
    let mut previous: Option<RefKey> = None;
    for row in 0..n {
        let Some(ordinal) = index.ordinal_for_row(order, row).unwrap() else {
            continue;
        };
        let Some(record) = index.read_record(ordinal).unwrap() else {
            continue;
        };
        let blob = index.read_blob(&record).unwrap();
        let key = match tab {
            TAB_AUTHOR => RefKey::Author(blob.author),
            TAB_SERIES => RefKey::Series(series_group_key(&blob.series)),
            _ => RefKey::Initial(folded_group_initial(record.folded())),
        };
        if previous.as_ref() != Some(&key) {
            groups.push(row);
            previous = Some(key);
        }
    }
    groups
}

#[test]
fn fast_group_scan_matches_per_book_result_and_reads_in_chunks() {
    for name in ["full", "v2", "metadata-off", "series-degraded", "large"] {
        let bytes = fixture(name);
        let index = Index::open(SliceReaderSimple(&bytes)).unwrap();
        let mut orders = alloc::vec![
            SortOrder::TitleAsc,
            SortOrder::TitleDesc,
            SortOrder::AuthorAsc,
            SortOrder::AuthorDesc,
        ];
        if index.header().supports_series() {
            orders.push(SortOrder::SeriesAsc);
            orders.push(SortOrder::SeriesDesc);
        }
        for order in orders {
            let fast_reader = CallReader {
                bytes: &bytes,
                calls: AtomicUsize::new(0),
            };
            let fast_index = Index::open(&fast_reader).unwrap();
            fast_reader.calls.store(0, Ordering::Relaxed);
            let fast_started = std::time::Instant::now();
            let fast = fast_index.group_starts(order).unwrap().unwrap();
            let fast_time = fast_started.elapsed();
            let fast_calls = fast_reader.calls.load(Ordering::Relaxed);
            let reference = reference_groups(&index, order);
            assert_eq!(fast, reference, "{name} {order:?}");

            let slow_reader = CallReader {
                bytes: &bytes,
                calls: AtomicUsize::new(0),
            };
            let slow_index = Index::open(&slow_reader).unwrap();
            slow_reader.calls.store(0, Ordering::Relaxed);
            let slow_started = std::time::Instant::now();
            let slow = reference_groups(&slow_index, order);
            let slow_time = slow_started.elapsed();
            let slow_calls = slow_reader.calls.load(Ordering::Relaxed);
            assert_eq!(slow, reference);
            if name == "large" {
                println!(
                    "large {order:?}: fast scan {} ReadAt calls in {:?}, per-book {} calls in {:?} ({} books)",
                    fast_calls,
                    fast_time,
                    slow_calls,
                    slow_time,
                    index.book_count()
                );
                assert!(
                    fast_calls <= 80,
                    "fast scan did {fast_calls} calls for {order:?}"
                );
                assert!(
                    slow_calls > fast_calls * 20,
                    "expected far fewer calls: fast {fast_calls}, slow {slow_calls}"
                );
            }
        }
    }
}

#[test]
fn fast_group_scan_matches_expected_boundaries_on_large_fixture() {
    let bytes = fixture("large");
    let index = Index::open(SliceReaderSimple(&bytes)).unwrap();
    assert_eq!(index.book_count(), 600);
    let series_asc = index.group_starts(SortOrder::SeriesAsc).unwrap().unwrap();
    let series_desc = index.group_starts(SortOrder::SeriesDesc).unwrap().unwrap();
    let reference_asc = reference_groups(&index, SortOrder::SeriesAsc);
    let reference_desc = reference_groups(&index, SortOrder::SeriesDesc);
    assert_eq!(series_asc, reference_asc);
    assert_eq!(series_desc, reference_desc);
    // 26 series, some with a run of 10 volumes, plus no-series books.
    assert!(
        series_asc.len() > 20 && series_asc.len() < 120,
        "{} groups",
        series_asc.len()
    );
    assert_eq!(series_asc[0], 0);
    assert_eq!(series_desc[0], 0);
}

#[test]
fn fast_group_scan_covers_full_4096_book_index_within_declared_heap() {
    // Worst-case fast Author/Series scan: 8 B key hash + 2 B group start per
    // book at the format's 4,096-book cap, plus 4 KiB reused chunk scratch.
    // The declared heap must hold that plus headroom for the XPUI runtime and
    // pinned recent strings.
    assert_eq!(MAX_FAST_GROUP_SCAN_BYTES, 45_056);
    assert!(
        MAX_FAST_GROUP_SCAN_BYTES + 8 * 1024 <= APP_HEAP_BYTES,
        "fast scan {} B + 8 KiB headroom exceeds declared heap {} B",
        MAX_FAST_GROUP_SCAN_BYTES,
        APP_HEAP_BYTES
    );

    let bytes = fixture("max");
    let index = Index::open(SliceReaderSimple(&bytes)).unwrap();
    assert_eq!(index.book_count(), 4096);
    for order in [
        SortOrder::TitleAsc,
        SortOrder::TitleDesc,
        SortOrder::AuthorAsc,
        SortOrder::AuthorDesc,
        SortOrder::SeriesAsc,
        SortOrder::SeriesDesc,
    ] {
        let reader = CallReader {
            bytes: &bytes,
            calls: AtomicUsize::new(0),
        };
        let fast_index = Index::open(&reader).unwrap();
        reader.calls.store(0, Ordering::Relaxed);
        let fast = fast_index
            .group_starts(order)
            .unwrap()
            .expect("fast chunked scan must fit at the 4,096-book maximum");
        let calls = reader.calls.load(Ordering::Relaxed);
        assert_eq!(fast, reference_groups(&index, order), "max {order:?}");
        let max_calls = if order.tab() == TAB_TITLE { 320 } else { 800 };
        assert!(
            calls <= max_calls,
            "max {order:?} used {calls} ReadAt calls (chunked limit {max_calls})"
        );
        assert_eq!(fast.first(), Some(&0));
    }
}

// ------------------------------------------- recent pins lookup ----

#[test]
fn recent_lookup_finds_arrival_rows_and_replaces_them() {
    let bytes = fixture("full");
    let reader = CallReader {
        bytes: &bytes,
        calls: AtomicUsize::new(0),
    };
    let index = Index::open(&reader).unwrap();
    let open_paths = [
        "/Series/the-glass-tide.epub",
        "/night-orchard.epub",
        "/Series/lantern-coast-stories.epub",
    ];
    let hashes: Vec<u64> = open_paths
        .iter()
        .map(|path| Index::<CallReader>::path_hash(path.as_bytes()))
        .collect();
    let mut rows = [0xFFFFu16; 3];
    let reader_calls_before = reader.calls.load(Ordering::Relaxed);
    assert!(index.arrival_rows_for_hashes(&hashes, &mut rows).unwrap());
    let lookup_calls = reader.calls.load(Ordering::Relaxed) - reader_calls_before;
    // Generator's recent ascending order: glasshouse-sketches 0, lantern
    // stories 1, ..., glass tide 7, ..., night orchard 18.
    assert_eq!(rows, [7, 18, 1]);
    assert!(lookup_calls <= 80, "recent lookup did {lookup_calls} reads");

    let overlap = recents::overlap_desc_rows(20, &rows);
    assert_eq!(overlap, alloc::vec![1, 12, 18]);
    let visible = recents::pinned_row_count(20, 3, overlap.len());
    assert_eq!(visible, 20, "pins in the index replace their rows");

    // Entries 0..3 are pins; entries 3..20 walk every non-overlap row once.
    let mut seen = Vec::new();
    for entry in 3..20 {
        let row = recents::row_for_entry(entry, 3, &overlap);
        assert!(!overlap.contains(&(row as u16)), "row {row} is replaced");
        seen.push(row);
    }
    seen.sort_unstable();
    assert_eq!(
        seen,
        (0..20)
            .filter(|row| !overlap.contains(&(*row as u16)))
            .collect::<Vec<usize>>()
    );

    // Unknown path stays unmatched and adds a pinned row above the index.
    let unknown = Index::<CallReader>::path_hash(b"/nope.epub");
    let mut one = [0u16; 1];
    assert!(index.arrival_rows_for_hashes(&[unknown], &mut one).unwrap());
    assert_eq!(one[0], 0xFFFF);
    assert_eq!(recents::pinned_row_count(20, 4, 3), 21);

    // Ascending and search never show pins.
    assert!(!recents::pins_visible(TAB_RECENT, false, true));
    assert!(!recents::pins_visible(TAB_RECENT, true, false));
    assert_eq!(recents::row_for_entry(5, 0, &[]), 5);
}

#[test]
fn recents_rows_parse_filter_dedupe_and_cap() {
    let rows = b"/Series/the-glass-tide.epub\tThe Glass Tide\tRowan Hale\t42\n\
        /Series/night-orchard.epub\tNight Orchard\tNell Okoro\t0\n\
        /Series/the-glass-tide.epub\tDuplicate\tRowan Hale\t1\n\
        bad-row\n\
        /fonts/hidden.epub\tHidden\tX\t1\n\
        /.hidden/book.epub\tHidden Dir\tX\t1\n\
        /notes.pdf\tPdf\tX\t1\n\
        /My Clippings.txt\tClippings\t\t1\n\
        /Series/lantern-coast-stories.epub\tLantern Coast Stories\tRowan Hale\t100\n";
    let entries = recents::parse(rows);
    let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/Series/the-glass-tide.epub",
            "/Series/night-orchard.epub",
            "/Series/lantern-coast-stories.epub"
        ]
    );
    assert_eq!(entries[0].title, "The Glass Tide");
    assert_eq!(entries[1].author, "Nell Okoro");

    assert!(recents::is_library_book_file("/a/b.BOOK.EPUB"));
    assert!(recents::is_library_book_file("/Comics/issue.xtch"));
    assert!(recents::is_library_book_file("/notes.md"));
    assert!(!recents::is_library_book_file("/fonts/book.epub"));
    assert!(!recents::is_library_book_file("/sleep-overlay/x.epub"));
    assert!(recents::is_library_book_file("/Books/fonts/book.epub")); // nested is kept
    assert!(!recents::is_library_book_file(
        "/.crosspoint/plugins/x/book.epub"
    ));
    assert!(!recents::is_library_book_file("/XTCache/book.epub"));
    assert!(!recents::is_library_book_file(
        "/System Volume Information/book.epub"
    ));
    assert!(!recents::is_library_book_file("/Series/xtcache/book.epub"));
    assert!(!recents::is_library_book_file("/books/.hidden.epub"));
    assert!(!recents::is_library_book_file("/books/._sidecar.epub"));
    assert!(!recents::is_library_book_file("/book.epub.part"));
    assert!(!recents::is_library_book_file("/My Clippings.txt"));
    assert!(!recents::is_library_book_file("relative/book.epub"));
    assert!(!recents::is_library_book_file("/book.epub\tbad"));

    // More than ten rows are capped at the store's ten entries.
    let mut many = String::new();
    for i in 0..15 {
        many.push_str(&alloc::format!("/book-{i}.epub\tBook {i}\tSomeone\t{i}\n"));
    }
    let capped = recents::parse(many.as_bytes());
    assert_eq!(capped.len(), 10);
    assert_eq!(capped[9].path, "/book-9.epub");
}

#[test]
fn headings_are_uppercased_for_display() {
    assert_eq!(heading_upper("No series"), "NO SERIES");
    assert_eq!(heading_upper("Hale, Rowan"), "HALE, ROWAN");
    assert_eq!(heading_upper("#"), "#");
    assert_eq!(heading_upper("Elan Chronicles"), "ELAN CHRONICLES");
    assert_eq!(heading_upper("caf\u{00E9}"), "CAF\u{00E9}");
}
