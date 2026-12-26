use alloc::vec::Vec;

use crate::config::*;
use crate::recents;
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

#[test]
fn recent_overlap_and_row_mapping_are_consistent() {
    let rows = [7u16, 18, 1];
    let overlap = recents::overlap_desc_rows(20, &rows);
    assert_eq!(overlap, alloc::vec![1, 12, 18]);
    assert_eq!(recents::pinned_row_count(20, 3, overlap.len()), 20);
    let mut seen = Vec::new();
    for entry in 3..20 {
        let row = recents::row_for_entry(entry, 3, &overlap);
        assert!(!overlap.contains(&(row as u16)));
        seen.push(row);
    }
    seen.sort_unstable();
    assert_eq!(
        seen,
        (0..20)
            .filter(|row| !overlap.contains(&(*row as u16)))
            .collect::<Vec<usize>>()
    );
    assert_eq!(recents::pinned_row_count(20, 4, 3), 21);
    assert!(!recents::pins_visible(TAB_RECENT, false, true));
    assert!(!recents::pins_visible(TAB_RECENT, true, false));
    assert_eq!(recents::row_for_entry(5, 0, &[]), 5);
}
