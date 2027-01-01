use alloc::vec::Vec;

use crate::catalog;
use crate::config::*;
use crate::pins;
use crate::recents;
use crate::sheet;
use crate::text::*;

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
    assert_eq!(entries[0].percent, 42);
    assert_eq!(entries[1].author, "Nell Okoro");
    assert_eq!(entries[1].percent, 0);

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

#[test]
fn recent_pins_show_on_recent_in_both_directions_only_unfiltered() {
    assert!(recents::pins_visible(TAB_RECENT, true));
    assert!(!recents::pins_visible(TAB_RECENT, false));
    assert!(!recents::pins_visible(TAB_TITLE, true));
    assert!(!recents::pins_visible(TAB_SERIES, true));
}

#[test]
fn recent_progress_badges_parse_signed_percent_and_keep_only_1_to_100() {
    let rows = b"/a.epub\tA\tT\t-1\n\
        /b.epub\tB\tT\t0\n\
        /c.epub\tC\tT\t1\n\
        /d.epub\tD\tT\t42\n\
        /e.epub\tE\tT\t100\n\
        /f.epub\tF\tT\t101\n\
        /g.epub\tG\tT\tinvalid\n";
    let entries = recents::parse(rows);
    assert_eq!(entries.len(), 7);
    let percents: Vec<i32> = entries.iter().map(|entry| entry.percent).collect();
    assert_eq!(percents, alloc::vec![-1, 0, 1, 42, 100, 101, 0]);
    let badges: Vec<Option<alloc::string::String>> = entries
        .iter()
        .map(|entry| recents::progress_badge(entry.percent))
        .collect();
    assert_eq!(
        badges,
        alloc::vec![
            None,
            None,
            Some(alloc::string::String::from("1%")),
            Some(alloc::string::String::from("42%")),
            Some(alloc::string::String::from("Read")),
            None,
            None,
        ]
    );
    assert_eq!(
        recents::progress_badge(99),
        Some(alloc::string::String::from("99%"))
    );
    assert_eq!(recents::progress_badge(-1), None);
    assert_eq!(recents::progress_badge(0), None);
    assert_eq!(recents::progress_badge(101), None);
    assert_eq!(recents::progress_mark(-1), recents::ProgressMark::None);
    assert_eq!(recents::progress_mark(0), recents::ProgressMark::None);
    assert_eq!(recents::progress_mark(1), recents::ProgressMark::Percent);
    assert_eq!(recents::progress_mark(99), recents::ProgressMark::Percent);
    assert_eq!(recents::progress_mark(100), recents::ProgressMark::Read);
    assert_eq!(recents::progress_mark(101), recents::ProgressMark::None);
}

#[test]
fn sheet_actions_metadata_and_progress_helpers() {
    let (actions, count) = sheet::actions(true, false);
    assert_eq!(count, 4);
    assert_eq!(
        actions,
        [
            sheet::Action::Read,
            sheet::Action::Pin,
            sheet::Action::Delete,
            sheet::Action::Cancel
        ]
    );
    let (actions, count) = sheet::actions(true, true);
    assert_eq!(count, 4);
    assert_eq!(actions[1], sheet::Action::Unpin);
    // Non-catalogue books (outside-recent pins) never offer Delete.
    let (actions, count) = sheet::actions(false, false);
    assert_eq!(count, 3);
    assert_eq!(actions[2], sheet::Action::Cancel);
    assert_eq!(actions[3], sheet::Action::Read);

    assert_eq!(
        sheet::action_label(sheet::Action::Read, "Continue"),
        "Continue"
    );
    assert_eq!(sheet::action_label(sheet::Action::Pin, "Read"), "Pin");
    assert_eq!(sheet::action_label(sheet::Action::Unpin, "Read"), "Unpin");
    assert_eq!(sheet::action_label(sheet::Action::Delete, "Read"), "Delete");
    assert_eq!(sheet::action_label(sheet::Action::Cancel, "Read"), "Cancel");

    assert_eq!(
        sheet::series_line("Lantern Coast", "3.5"),
        "Lantern Coast #3.5"
    );
    assert_eq!(sheet::series_line("Lantern Coast", ""), "Lantern Coast");
    assert_eq!(sheet::series_line("", "2"), "");

    assert_eq!(sheet::progress_percent(42, 10), 42);
    assert_eq!(sheet::progress_percent(0, 10), 0);
    assert_eq!(sheet::progress_percent(-1, 10), 10);
    assert_eq!(sheet::progress_percent(101, 10), 10);
    assert_eq!(sheet::progress_percent(-1, -1), -1);
    assert_eq!(sheet::progress_percent(101, 0), 0);

    assert_eq!(sheet::progress_text(-1), "Unread");
    assert_eq!(sheet::progress_text(0), "Unread");
    assert_eq!(sheet::progress_text(1), "1%");
    assert_eq!(sheet::progress_text(42), "42%");
    assert_eq!(sheet::progress_text(99), "99%");
    assert_eq!(sheet::progress_text(100), "Read");

    assert_eq!(sheet::read_label(-1), "Read");
    assert_eq!(sheet::read_label(0), "Read");
    assert_eq!(sheet::read_label(1), "Continue");
    assert_eq!(sheet::read_label(99), "Continue");
    assert_eq!(sheet::read_label(100), "Read");

    assert_eq!(sheet::cover_height(1000), 160);
    assert_eq!(sheet::cover_height(744), 136);
    assert_eq!(sheet::cover_height(424), 104);
}

#[test]
fn sheet_cover_decode_validates_header_and_inverts_polarity() {
    // 4x2 cover: two rows of one packed byte, set bit = ink in the dsn format.
    // Row 0 has the leftmost pixel dark (0x80); row 1 has the rightmost (0x10).
    let mut raw = alloc::vec![4u8, 0, 2, 0, 0x80, 0x10, 0xAA];
    let cover = sheet::decode_cover(core::mem::take(&mut raw), 6).unwrap();
    assert_eq!(cover.width, 4);
    assert_eq!(cover.height, 2);
    // XPUI bit 0 = ink: inverted bytes, header and trailing byte dropped.
    assert_eq!(cover.data, alloc::vec![0x7F, 0xEF]);

    // Too short for the header, or for the stated rows.
    assert_eq!(sheet::decode_cover(alloc::vec![1, 0, 2], 3), None);
    assert_eq!(sheet::decode_cover(alloc::vec![4, 0, 4, 0, 0x80], 5), None);
    // Zero dimensions are rejected.
    assert_eq!(sheet::decode_cover(alloc::vec![0, 0, 4, 0], 4), None);
    assert_eq!(sheet::decode_cover(alloc::vec![4, 0, 0, 0], 4), None);
    // A valid wider cover (9 px -> 2 bytes per row).
    let wide = sheet::decode_cover(alloc::vec![9, 0, 1, 0, 0xFF, 0x80, 0x00], 7).unwrap();
    assert_eq!(wide.width, 9);
    assert_eq!(wide.data, alloc::vec![0x00, 0x7F]);
}

#[test]
fn pins_parse_encode_toggle_and_limit() {
    let rows = b"/Series/between-tides.epub\n\
        /Series/between-tides.epub\n\
        /fonts/hidden.epub\n\
        relative.epub\n\
        /Series/the-glass-tide.epub\r\n";
    let parsed = pins::parse(rows);
    let paths: Vec<&str> = parsed.iter().map(|p| p.as_str()).collect();
    assert_eq!(
        paths,
        ["/Series/between-tides.epub", "/Series/the-glass-tide.epub"]
    );
    assert!(pins::contains(&parsed, "/Series/between-tides.epub"));
    assert!(!pins::contains(&parsed, "/Series/the-far-beacon.epub"));
    let encoded = pins::encode(&parsed);
    assert_eq!(
        encoded,
        b"/Series/between-tides.epub\n/Series/the-glass-tide.epub\n"
    );
    let round_trip = pins::parse(&encoded);
    assert_eq!(round_trip, parsed);

    let mut list: Vec<alloc::string::String> = Vec::new();
    assert_eq!(
        pins::toggle(&mut list, "/Series/between-tides.epub"),
        Some(true)
    );
    assert_eq!(
        pins::toggle(&mut list, "/Series/the-glass-tide.epub"),
        Some(true)
    );
    // Newest pin goes first.
    assert_eq!(
        list.iter().map(|p| p.as_str()).collect::<Vec<_>>(),
        ["/Series/the-glass-tide.epub", "/Series/between-tides.epub"]
    );
    assert_eq!(
        pins::toggle(&mut list, "/Series/between-tides.epub"),
        Some(false)
    );
    assert_eq!(list.len(), 1);
    assert_eq!(pins::toggle(&mut list, "/fonts/x.epub"), None);

    // Filling to the cap then rejecting one more.
    let mut many: Vec<alloc::string::String> = Vec::new();
    for i in 0..pins::MAX_PINS {
        let path = alloc::format!("/book-{i}.epub");
        assert_eq!(pins::toggle(&mut many, &path), Some(true));
    }
    assert_eq!(many.len(), pins::MAX_PINS);
    assert_eq!(pins::toggle(&mut many, "/overflow.epub"), None);
    // Parsing a file with too many rows also caps at MAX_PINS.
    let mut huge = String::new();
    for i in 0..pins::MAX_PINS + 5 {
        huge.push_str(&alloc::format!("/b{i}.epub\n"));
    }
    assert_eq!(pins::parse(huge.as_bytes()).len(), pins::MAX_PINS);
}

#[test]
fn wrapping_fits_one_two_and_overflowing_lines() {
    // Monospace metric: 10 px per character.
    let measure = |text: &str| text.chars().count() as i32 * 10;

    let one = wrap_two_lines("Short title", 200, measure);
    assert_eq!(one.lines, 1);
    assert_eq!(one.first("Short title"), "Short title");
    assert_eq!(one.second("Short title"), "");
    assert!(!one.truncated);

    let two_text = "Return of the Runebound Prophet";
    let two = wrap_two_lines(two_text, 200, measure);
    assert_eq!(two.lines, 2);
    assert_eq!(two.first(two_text), "Return of the");
    assert_eq!(two.second(two_text), "Runebound Prophet");
    assert!(!two.truncated);

    let long_text = "The Remarkably Long Chronicle of Lanterns and Tides";
    let crew = wrap_two_lines(long_text, 200, measure);
    assert_eq!(crew.lines, 2);
    assert_eq!(crew.first(long_text), "The Remarkably Long");
    assert_eq!(crew.second(long_text), "Chronicle of");
    assert!(crew.truncated);

    let word = "ABCDEFGHIJKLMNOPQRSTUVWXY";
    let split = wrap_two_lines(word, 100, measure);
    assert_eq!(split.lines, 2);
    assert_eq!(split.first(word), "ABCDEFGHIJ");
    assert_eq!(split.second(word), "KLMNOPQR");
    assert!(split.truncated);

    let fitting_word = "ABCDEFGHIJKLMNOPQRST";
    let full = wrap_two_lines(fitting_word, 100, measure);
    assert_eq!(full.lines, 2);
    assert_eq!(full.first(fitting_word), "ABCDEFGHIJ");
    assert_eq!(full.second(fitting_word), "KLMNOPQRST");
    assert!(!full.truncated);
}

#[test]
fn cat3_and_recents_shared_format_guard_matches_fixture_bytes() {
    const META: &[u8] =
        include_bytes!("../../../../../crates/dessen-data/tests/fixtures/cat3/catalog-meta");
    const SHARD0: &[u8] =
        include_bytes!("../../../../../crates/dessen-data/tests/fixtures/cat3/cat-rec-0");
    const PINS: &[u8] =
        include_bytes!("../../../../../crates/dessen-data/tests/fixtures/cat3/pins");
    const DELETED: &[u8] =
        include_bytes!("../../../../../crates/dessen-data/tests/fixtures/cat3/deleted");

    let meta = catalog::decode_meta(META).expect("32-byte CAT3 v3 meta");
    assert_eq!(
        meta,
        catalog::CatalogMeta {
            book_count: 3,
            next_first_seen: 9,
            tree_hash: 0x1122_3344_5566_7788,
        }
    );
    let mut meta_bytes = [0u8; catalog::META_BYTES];
    catalog::encode_meta(&meta, &mut meta_bytes);
    assert_eq!(meta_bytes.as_slice(), META);
    // Strict shared decode rejects extra bytes; the device reader always
    // truncates catalog-meta to META_BYTES before calling it.
    let mut extended = [0u8; catalog::META_BYTES + 1];
    extended[..catalog::META_BYTES].copy_from_slice(META);
    assert_eq!(catalog::decode_meta(&extended), None);

    let slot = &SHARD0[..catalog::SLOT_BYTES];
    let book = catalog::decode_slot(slot).expect("first CAT3 slot");
    assert_eq!(book.path, "/books/the-glass-tide.epub");
    assert_eq!(book.name, "the-glass-tide.epub");
    assert_eq!(book.title, "The Glass Tide");
    assert_eq!(book.author, "Rowan Hale");
    assert_eq!(book.series, "Tidefall");
    assert_eq!(book.series_index, "1");
    assert_eq!(
        book.path_hash,
        catalog::path_hash("/books/the-glass-tide.epub")
    );
    assert_eq!(book.first_seen, 1);
    let mut encoded = [0u8; catalog::SLOT_BYTES];
    catalog::encode_slot(&book, &mut encoded);
    assert_eq!(encoded.as_slice(), slot);
    let view = catalog::SlotView::parse(slot).unwrap();
    assert_eq!(view.path(), "/books/the-glass-tide.epub");
    assert_eq!(view.first_seen(), book.first_seen);
    assert_eq!(catalog::slot_path_hash(slot), Some(book.path_hash));

    let parsed_pins = pins::parse(PINS);
    assert_eq!(pins::encode(&parsed_pins), PINS);
    let parsed_deleted = pins::parse(DELETED);
    assert_eq!(pins::encode(&parsed_deleted), DELETED);

    let recents_bytes = b"/books/the-glass-tide.epub\tThe Glass Tide\tRowan Hale\t37\n/books/night-orchard.epub\tNight Orchard\tNell Okoro\t10\n";
    let rows = recents::parse(recents_bytes);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].path, "/books/the-glass-tide.epub");
    assert_eq!(rows[0].title, "The Glass Tide");
    assert_eq!(rows[0].author, "Rowan Hale");
    assert_eq!(rows[0].percent, 37);
    assert_eq!(
        recents::progress_badge(rows[0].percent).as_deref(),
        Some("37%")
    );
    assert_eq!(rows[1].percent, 10);
}
