use alloc::string::ToString;
use alloc::vec;

use crate::epub::{self, BuildInfo, ChapterRef};
use crate::library::{Library, Range};
use crate::progress::{Progress, spine_map, spine_of};
use crate::pw::Num;
use crate::zip::{MemorySink, StoredZip, ZipArchive};

#[test]
fn library_roundtrip_preserves_custom_title_cover_and_progress_meta() {
    let json = br#"{
      "pw-patreon-123-2f0f4b53": {
        "title": "My Custom Title", "siteTitle": "Test Novel", "author": "TestAuthor",
        "url": "https://pawchive.pw/api/v1/patreon/user/123?q=Test%20Novel",
        "file": "Test Novel.epub", "dir": "/Books", "source": "pw",
        "status": "ONGOING", "chapters": 2, "online": 3, "genres": ["Fantasy"],
        "coverUrl": "", "range": {"from": 1, "to": null},
        "customTitle": "My Custom Title", "customCover": true, "thumb": 2,
        "customSeries": "My Series", "customSeriesNumber": "2.5",
        "checked": "2026-01-02T00:00:00Z", "ids": ["pw1", "pw2"],
        "chNums": [1, 2.5], "hasCover": true, "size": 3986, "newCount": 1
      }
    }"#;
    let lib = Library::from_json(json).unwrap();
    assert_eq!(lib.books.len(), 1);
    let book = &lib.books[0];
    assert_eq!(book.id, "pw-patreon-123-2f0f4b53");
    assert_eq!(book.display_title(), "My Custom Title");
    assert_eq!(book.custom_title.as_deref(), Some("My Custom Title"));
    assert!(book.custom_cover);
    assert_eq!(book.custom_series.as_deref(), Some("My Series"));
    assert_eq!(book.custom_series_number.as_deref(), Some("2.5"));
    assert_eq!(book.thumb, 2);
    assert_eq!(book.range, Some(Range { from: 1, to: None }));
    assert_eq!(book.ids, vec!["pw1".to_string(), "pw2".to_string()]);
    assert_eq!(
        book.ch_nums,
        vec![
            Some(Num::parse("1").unwrap()),
            Some(Num::parse("2.5").unwrap())
        ]
    );
    assert!(book.has_meta);
    assert_eq!(book.new_count, 1);
    let out = lib.to_json();
    let again = Library::from_json(out.as_bytes()).unwrap();
    let b2 = &again.books[0];
    assert_eq!(b2.title, book.title);
    assert_eq!(b2.site_title, book.site_title);
    assert_eq!(b2.custom_title, book.custom_title);
    assert_eq!(b2.custom_cover, book.custom_cover);
    assert_eq!(b2.custom_series, book.custom_series);
    assert_eq!(b2.custom_series_number, book.custom_series_number);
    assert_eq!(b2.thumb, book.thumb);
    assert_eq!(b2.range, book.range);
    assert_eq!(b2.ids, book.ids);
    assert_eq!(b2.ch_nums, book.ch_nums);
    assert_eq!(b2.has_cover, book.has_cover);
    assert_eq!(b2.size, book.size);
    assert_eq!(b2.new_count, book.new_count);
    assert_eq!(b2.checked, book.checked);
}

#[test]
fn legacy_library_record_has_no_meta() {
    let json = br#"{"id1":{"title":"Test","url":"https://www.royalroad.com/fiction/1/x","file":"Test.epub","dir":"/Books"}}"#;
    let lib = Library::from_json(json).unwrap();
    assert_eq!(lib.books.len(), 1);
    assert!(!lib.books[0].has_meta);
    assert_eq!(lib.books[0].source, "rr");
}

#[test]
fn epub_meta_roundtrip_and_generated_entries() {
    let chapter = ChapterRef {
        id: "pw3".to_string(),
        title: "Chapter 3".to_string(),
        file: "ch-pw3.xhtml".to_string(),
    };
    let chapters = vec![
        ChapterRef {
            id: "pw1".to_string(),
            title: "Chapter 1".to_string(),
            file: "ch-pw1.xhtml".to_string(),
        },
        chapter.clone(),
    ];
    let genres = vec!["Fantasy".to_string()];
    let book = BuildInfo {
        id: "pw-patreon-123-x",
        title: "My Custom Title",
        author: "TestAuthor",
        series: "Test Series",
        series_number: "2.5",
        status: "ONGOING",
        url: "https://pawchive.pw/api/v1/patreon/user/123?q=Test",
        source_name: "Pawchive",
        updated: "2026-01-02T00:00:00Z",
        genres: &genres,
        description_html: "<p>An old description.</p>",
        range: None,
        custom_cover: true,
        cover: Some(("cover.jpg", "image/jpeg")),
    };
    let images = vec!["images/img-abc.jpg".to_string()];
    let mut sink = MemorySink::new(256 * 1024).unwrap();
    {
        let mut zip = StoredZip::new(&mut sink);
        epub::write_generated_entries(&mut zip, &book, &chapters, &images).unwrap();
        zip.add_bytes("OEBPS/cover.jpg", b"FAKECOVER").unwrap();
        zip.add_bytes("OEBPS/ch-pw1.xhtml", b"<html>one</html>")
            .unwrap();
        zip.add_bytes("OEBPS/ch-pw3.xhtml", b"<html>three</html>")
            .unwrap();
        zip.add_bytes("OEBPS/images/img-abc.jpg", b"FAKEIMAGE")
            .unwrap();
        zip.finish().unwrap();
    }
    let bytes = sink.buffer();
    let archive = ZipArchive::open(bytes.as_slice(), bytes.len() as u32).unwrap();
    epub::verify_epub(&archive).unwrap();
    let info = epub::read_info(&archive).unwrap();
    assert_eq!(info.title, "My Custom Title");
    assert_eq!(info.series, "Test Series");
    assert_eq!(info.series_number, "2.5");
    assert!(info.custom_cover);
    assert_eq!(info.chapters, chapters);
    let opf = archive.read_entry_string("OEBPS/content.opf").unwrap();
    assert!(opf.contains("<meta name=\"calibre:series\" content=\"Test Series\"/>"));
    assert!(opf.contains("<meta name=\"calibre:series_index\" content=\"2.5\"/>"));
    assert_eq!(
        archive.read_entry_string("OEBPS/cover.jpg").unwrap(),
        "FAKECOVER"
    );
    assert_eq!(
        epub::find_cover_name(&archive).as_deref(),
        Some("OEBPS/cover.jpg")
    );
    assert_eq!(
        epub::read_description(&archive),
        "<p>An old description.</p>"
    );
    let json = info.to_json();
    let again = epub::EpubInfo::from_json(json.as_bytes()).unwrap();
    assert_eq!(again.title, info.title);
    assert_eq!(again.series, info.series);
    assert_eq!(again.series_number, info.series_number);
    assert_eq!(again.genres, info.genres);
    assert_eq!(again.chapters, info.chapters);
    assert_eq!(again.fiction_id, info.fiction_id);
}

#[test]
fn deflated_epub_fixture_reads_meta_and_cover() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../fixtures/storage/basic/Books/Test Novel.epub"
    );
    let bytes = std::fs::read(path).unwrap();
    let archive = ZipArchive::open(bytes.as_slice(), bytes.len() as u32).unwrap();
    epub::verify_epub(&archive).unwrap();
    let info = epub::read_info(&archive).unwrap();
    assert_eq!(info.title, "My Custom Title");
    assert!(info.custom_cover);
    assert_eq!(info.chapters.len(), 2);
    assert_eq!(info.chapters[0].id, "pw1");
    let page = archive.read_entry_string("OEBPS/ch-pw1.xhtml").unwrap();
    assert!(page.contains("One."));
    assert_eq!(
        epub::read_description(&archive),
        "<p>An old description.</p>"
    );
}

#[test]
fn raw_copy_of_deflated_fixture_entries_keeps_them_readable() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../fixtures/storage/basic/Books/Test Novel.epub"
    );
    let bytes = std::fs::read(path).unwrap();
    let old = ZipArchive::open(bytes.as_slice(), bytes.len() as u32).unwrap();
    let mut sink = MemorySink::new(128 * 1024).unwrap();
    {
        let mut zip = StoredZip::new(&mut sink);
        zip.add_bytes("mimetype", b"application/epub+zip").unwrap();
        for name in [
            "META-INF/royalroad.json",
            "OEBPS/ch-pw1.xhtml",
            "OEBPS/cover.jpg",
        ] {
            let entry = old.entry(name).unwrap();
            assert_eq!(entry.method, 8);
            old.copy_entry(entry, &mut zip, None).unwrap();
        }
        zip.finish().unwrap();
    }
    let built = sink.buffer();
    let archive = ZipArchive::open(built.as_slice(), built.len() as u32).unwrap();
    let info = epub::read_info(&archive).unwrap();
    assert_eq!(info.title, "My Custom Title");
    assert!(
        archive
            .read_entry_string("OEBPS/ch-pw1.xhtml")
            .unwrap()
            .contains("One.")
    );
    let cover = archive
        .read_entry(archive.entry("OEBPS/cover.jpg").unwrap())
        .unwrap();
    assert!(cover.starts_with(&[0xFF, 0xD8]));
    assert!(cover.len() > 100);
}

#[test]
fn progress_mapping_with_cover_slot_and_inserted_chapter() {
    let old = spine_of(true, &["pw1", "pw2"]);
    assert_eq!(old, vec!["#cover", "#title", "pw1", "pw2"]);
    let new = spine_of(true, &["pw1", "pw3", "pw2", "pw4"]);
    let map = spine_map(&old, &new);
    assert_eq!(map, vec![0, 1, 2, 4]); // cover/title kept; pw1 -> 2; pw2 -> 4
    let progress = Progress::parse(&[3, 0, 1, 0, 5, 0]).unwrap();
    let remapped = progress
        .remapped(&[3, 0, 1, 0, 5, 0], &|i| map[i as usize])
        .unwrap();
    assert_eq!(u16::from_le_bytes([remapped[0], remapped[1]]), 4);
    // Adding a cover shifts chapter indices by one.
    let no_cover = spine_of(false, &["pw1", "pw2"]);
    let with_cover = spine_of(true, &["pw1", "pw2", "pw3"]);
    assert_eq!(spine_map(&no_cover, &with_cover), vec![1, 2, 3]);
}

#[test]
fn royal_road_site_parsers() {
    // Royal Road window.chapters JSON
    let rr = r#"<script>window.chapters = [
      {"id": 2, "title": "Chapter 2", "url": "/fiction/1/x/chapter/2", "order": 2},
      {"id": 1, "title": "Chapter 1", "url": "/fiction/1/x/chapter/1", "order": 1}
    ];</script>"#;
    let chapters = crate::sites::parse_rr_chapters(rr);
    assert_eq!(chapters.len(), 2);
    assert_eq!(chapters[0].id, "1");
    assert_eq!(
        chapters[1].url,
        "https://www.royalroad.com/fiction/1/x/chapter/2"
    );
    // Royal Road table fallback
    let rr_table = r#"<table><tbody><tr data-url="/fiction/1/x/chapter/9"><td><a href="/fiction/1/x/chapter/9">Ch 9</a></td></tr></tbody></table>"#;
    let rows = crate::sites::parse_rr_chapters(rr_table);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "9");
    assert_eq!(rows[0].title, "Ch 9");
    // Royal Road chapter body drops hidden anti-piracy lines
    let rr_page = r#"<style>.pirate{display:none}</style><div class="chapter-inner chapter-content"><p>Kept.</p><p class="pirate">Drop.</p></div>"#;
    let body = crate::sites::parse_rr_chapter_body(rr_page).unwrap();
    assert!(body.contains("Kept."));
    assert!(!body.contains("Drop."));
}

#[test]
fn royal_road_status_and_source_normalization() {
    assert_eq!(
        crate::sites::parse_rr_status(r#"<span class="label">Ongoing</span>"#).as_deref(),
        Some("ONGOING")
    );
    assert_eq!(
        crate::sites::parse_rr_status(r#"<span class="label">Completed</span>"#).as_deref(),
        Some("COMPLETED")
    );
    assert_eq!(
        crate::sites::parse_rr_status(r#"<span class="label">On Hiatus</span>"#).as_deref(),
        Some("HIATUS")
    );
    assert_eq!(
        crate::sites::parse_rr_status(
            r#"<span class="label">Fantasy</span><span class="label">Ongoing</span>"#
        )
        .as_deref(),
        Some("ONGOING")
    );
    assert_eq!(
        crate::sites::parse_rr_status(r#"<span class="label">Fantasy</span>"#),
        None
    );
    assert_eq!(
        crate::library::source_of(
            "https://www.royalroad.com/fiction/501/test-novel?source=webnovel"
        ),
        "rr"
    );
    let json = br#"{"rr-501":{"title":"RR Test","author":"RRAuthor","url":"https://www.royalroad.com/fiction/501/test-novel?source=webnovel","file":"RR Test.epub","dir":"/Books"}}"#;
    let lib = crate::library::Library::from_json(json).unwrap();
    assert_eq!(lib.books[0].source, "rr");
    assert_eq!(lib.books[0].source_label(), "Royal Road");
    assert_eq!(
        lib.books[0].url,
        "https://www.royalroad.com/fiction/501/test-novel?source=webnovel"
    );
    let legacy = br#"{
      "sh-12":{"title":"Old SH","url":"https://www.scribblehub.com/series/12/x/","source":"sh","file":"Old SH.epub","dir":"/Books"},
      "ao-42":{"title":"Old AO","url":"https://archiveofourown.org/works/42","source":"ao","file":"Old AO.epub","dir":"/Books"},
      "pw-1":{"title":"Old PW","url":"https://pawchive.pw/api/v1/patreon/user/1?q=X","source":"pw","file":"Old PW.epub","dir":"/Books"}
    }"#;
    let lib = crate::library::Library::from_json(legacy).unwrap();
    assert_eq!(lib.books.len(), 1);
    assert_eq!(lib.books[0].title, "Old PW");
    assert_eq!(lib.skipped, 2);
}

#[test]
fn filtered_post_parse_skips_unwanted_content() {
    let json = br#"[
      {"id": 1, "title": "Test Novel - Chapter 1", "content": "<p>old</p>"},
      {"id": 2, "title": "Test Novel - Chapter 2", "content": "<p>new</p>"}
    ]"#;
    let mut window = [0u8; 5];
    let mut asked = 0usize;
    let mut kept = 0usize;
    let mut count = 0usize;
    let mut want = |_id: &str, title: &str| -> bool {
        asked += 1;
        title.ends_with("Chapter 2")
    };
    crate::feed::parse_posts_filtered(json.as_slice(), &mut window, &mut want, &mut |post| {
        count += 1;
        if !post.content.is_empty() {
            kept += 1;
            assert_eq!(post.content, "<p>new</p>");
            assert!(post.substring.is_empty());
        }
    })
    .unwrap();
    assert_eq!(count, 2);
    assert_eq!(asked, 2);
    assert_eq!(kept, 1);
}

#[test]
fn partial_online_count_does_not_double_count_checked_chapters() {
    let mut book = crate::library::Book {
        chapters: 81,
        online: 81,
        new_count: 0,
        ..Default::default()
    };
    // First check: one new chapter -> 82 online.
    assert_eq!(book.partial_online(1), 82);
    // After check stored online=82 and new_count=1, update/check again: 82.
    book.online = 82;
    book.new_count = 1;
    assert_eq!(book.partial_online(1), 82);
    // A second new chapter after the last check adds one more -> 83.
    assert_eq!(book.partial_online(2), 83);
    // Partial book with a higher online total keeps it.
    book.chapters = 33;
    book.online = 82;
    book.new_count = 0;
    assert_eq!(book.partial_online(1), 83);
}
