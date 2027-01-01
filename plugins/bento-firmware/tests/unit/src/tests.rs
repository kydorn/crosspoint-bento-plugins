use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use dessen_data::json::stream::*;

use crate::config::*;
use crate::online::*;

struct TrackingRead<'a> {
    bytes: &'a [u8],
    max_request: AtomicU32,
    calls: AtomicU32,
}

impl ReadAt for TrackingRead<'_> {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        self.max_request
            .fetch_max(out.len() as u32, Ordering::Relaxed);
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

struct EndlessSpaces;

impl ReadAt for EndlessSpaces {
    fn read_at(&self, _offset: u32, out: &mut [u8]) -> i32 {
        out.fill(b' ');
        out.len() as i32
    }
}

fn fixture(relative: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../tests/fixtures/{}",
        env!("CARGO_MANIFEST_DIR"),
        relative
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

#[test]
fn device_list_has_all_site_ids_and_labels() {
    let ids: Vec<&str> = DEVICES.iter().map(|device| device.id).collect();
    assert_eq!(
        ids,
        [
            "x4",
            "x4pro",
            "x4c",
            "sticky",
            "papermono",
            "metalio",
            "eego_a4",
            "picco",
            "ws397",
            "onepage"
        ]
    );
    for device in &DEVICES {
        assert!(!device.label.is_empty());
        assert_eq!(
            device_index(device.id).map(|i| DEVICES[i].id),
            Some(device.id)
        );
    }
    assert_eq!(
        DEVICES[device_index("x4pro").unwrap()].label,
        "Xteink X4 Pro"
    );
    assert!(device_index("x5").is_none());
    assert_eq!(Config::default().device, "x4");
    assert_eq!(Config::default().dest_dir, "/");
}

#[test]
fn device_detection_maps_hardware_fingerprints_and_leaves_ambiguous_ones_unknown() {
    let hw = |panel: (u16, u16),
              insets: (u16, u16, u16, u16),
              has_touch: bool,
              has_psram: bool,
              frontlight: Option<bool>| Hardware {
        panel_width: panel.0,
        panel_height: panel.1,
        inset_top: insets.0,
        inset_right: insets.1,
        inset_bottom: insets.2,
        inset_left: insets.3,
        orientation: 0,
        has_touch,
        has_psram,
        frontlight,
    };
    assert_eq!(
        detect_device(&hw((480, 800), (9, 7, 3, 7), true, true, Some(true))),
        Some("x4pro")
    );
    assert_eq!(
        detect_device(&hw((480, 800), (9, 7, 3, 7), true, true, Some(false))),
        Some("papermono")
    );
    assert_eq!(
        detect_device(&hw((480, 800), (9, 7, 3, 7), false, true, None)),
        Some("x4c")
    );
    assert_eq!(
        detect_device(&hw((480, 800), (9, 3, 3, 3), true, true, Some(true))),
        Some("picco")
    );
    assert_eq!(
        detect_device(&hw((480, 800), (9, 3, 3, 3), false, true, None)),
        Some("ws397")
    );
    assert_eq!(
        detect_device(&hw((480, 800), (0, 0, 0, 0), false, true, None)),
        Some("onepage")
    );
    assert_eq!(
        detect_device(&hw((480, 800), (9, 3, 3, 3), false, false, None)),
        Some("x4")
    );
    assert_eq!(
        detect_device(&hw((528, 792), (9, 3, 3, 3), false, false, None)),
        Some("x4")
    );
    assert_eq!(
        detect_device(&hw((552, 768), (24, 8, 16, 8), true, true, Some(false))),
        Some("eego_a4")
    );
    assert_eq!(
        detect_device(&hw((552, 768), (24, 8, 16, 8), true, true, None)),
        Some("eego_a4")
    );
    // Sticky and Metalio E-Ink 4 expose identical facts to a dessen app.
    assert_eq!(
        detect_device(&hw((480, 800), (9, 3, 3, 3), true, true, None)),
        None
    );
    assert_eq!(
        detect_device(&hw((480, 800), (0, 0, 0, 0), true, true, Some(true))),
        None
    );

    // A rotated X4 Pro reports landscape dimensions and rotated insets.
    let rotated = Hardware {
        panel_width: 800,
        panel_height: 480,
        inset_top: 7,
        inset_right: 9,
        inset_bottom: 7,
        inset_left: 3,
        orientation: 1,
        has_touch: true,
        has_psram: true,
        frontlight: Some(true),
    };
    assert_eq!(detect_device(&rotated), Some("x4pro"));
}

#[test]
fn config_parses_old_shape_serializes_and_falls_back() {
    let old = br#"{
  "device": "x4pro",
  "dest_dir": "/firmware"
}"#;
    let config = Config::parse(old).unwrap();
    assert_eq!(config.device, "x4pro");
    assert_eq!(config.dest_dir, "/firmware");
    let encoded = config.encode();
    assert_eq!(
        encoded,
        "{\n  \"device\": \"x4pro\",\n  \"dest_dir\": \"/firmware\"\n}"
    );
    assert_eq!(Config::parse(encoded.as_bytes()), Some(config));

    // Unknown device and invalid folder fall back to defaults, unknown keys are ignored.
    let fallback = Config::parse(
        br#"{"device":"unknown","dest_dir":"/../bad","extra":{"nested":[true,null,3]}}"#,
    )
    .unwrap();
    assert_eq!(fallback, Config::default());
    assert_eq!(Config::parse(b""), None);
    assert_eq!(Config::parse(b"not json"), None);
    assert_eq!(Config::parse(br#"{"device":"x4"}"#).unwrap().device, "x4");
    assert_eq!(
        Config::parse(br#"{"device":"x4","dest_dir":"firmware/"}"#)
            .unwrap()
            .dest_dir,
        "/firmware"
    );
}

#[test]
fn folder_validation_and_path_join() {
    assert_eq!(validate_dest_dir(""), Ok(String::from("/")));
    assert_eq!(validate_dest_dir("   "), Ok(String::from("/")));
    assert_eq!(
        validate_dest_dir(" firmware "),
        Ok(String::from("/firmware"))
    );
    assert_eq!(
        validate_dest_dir("/Firmware/"),
        Ok(String::from("/Firmware"))
    );
    assert_eq!(validate_dest_dir("//"), Ok(String::from("/")));
    assert_eq!(validate_dest_dir("a/b/"), Ok(String::from("/a/b")));
    assert_eq!(
        validate_dest_dir("/a//b"),
        Err("Folder path has an empty name.")
    );
    assert_eq!(
        validate_dest_dir("/a/../b"),
        Err("Folder must not contain \"..\".")
    );
    assert_eq!(
        validate_dest_dir("../x"),
        Err("Folder must not contain \"..\".")
    );
    assert_eq!(
        validate_dest_dir("/a/./b"),
        Err("Folder must not contain \".\".")
    );
    assert!(validate_dest_dir("/bad?name").is_err());
    assert!(validate_dest_dir("/bad\\name").is_err());
    assert!(validate_dest_dir("/bad\u{0007}name").is_err());
    let long = format!("/{}", "a".repeat(MAX_DEST_DIR));
    assert!(validate_dest_dir(&long).is_err());

    assert_eq!(dest_path("/", "x.bin"), "/x.bin");
    assert_eq!(dest_path("/firmware", "x.bin"), "/firmware/x.bin");
}

#[test]
fn filenames_are_validated_and_sanitized() {
    assert!(safe_filename("crosspoint-2.1.0-x4pro.bin"));
    assert!(!safe_filename(""));
    assert!(!safe_filename(".."));
    assert!(!safe_filename("."));
    assert!(!safe_filename(".hidden"));
    assert!(!safe_filename("../evil.bin"));
    assert!(!safe_filename("a/b.bin"));
    assert!(!safe_filename("a\\b.bin"));
    assert!(!safe_filename("a\u{0001}b.bin"));
    assert!(!safe_filename("a:b.bin"));
    assert!(!safe_filename("a..b.bin"));
    let long = "a".repeat(MAX_FILENAME + 1);
    assert!(!safe_filename(&long));
    assert_eq!(
        sanitize_filename("bad/name.bin", "crosspoint-x4.bin"),
        "crosspoint-x4.bin"
    );
    assert_eq!(sanitize_filename("good.bin", "fallback.bin"), "good.bin");
}

#[test]
fn json_parser_decodes_escapes_unicode_and_nested_fields() {
    let text = br#"{
        "title": "line\nquote\"slash\\solidus\/tab\t",
        "unicode": "\u00e9 caf\u00e9",
        "nested": {"a": [1, 2, {"b": false}], "nil": null},
        "count": 5350400,
        "enabled": true
    }"#;
    let reader = SliceRead(text);
    let mut parser = Parser::new(&reader);
    let mut title = String::new();
    let mut unicode = String::new();
    let mut count = 0u32;
    let mut enabled = false;
    parser.expect(b'{').unwrap();
    let mut key = [0u8; 32];
    while let Some(len) = parser.next_key(&mut key).unwrap() {
        match &key[..len] {
            b"title" => parser.string(&mut title).unwrap(),
            b"unicode" => parser.string(&mut unicode).unwrap(),
            b"nested" => parser.skip_value().unwrap(),
            b"count" => count = parser.u32().unwrap(),
            b"enabled" => enabled = parser.bool().unwrap(),
            _ => parser.skip_value().unwrap(),
        }
        if parser.end_or_comma().unwrap() {
            break;
        }
    }
    parser.finish().unwrap();
    assert_eq!(title, "line\nquote\"slash\\solidus/tab\t");
    assert_eq!(unicode, "\u{00e9} caf\u{00e9}");
    assert_eq!(count, 5_350_400);
    assert!(enabled);

    let mut capped = String::new();
    Parser::new(&SliceRead(b"\"abcdef\\n\""))
        .string_capped(&mut capped, 4)
        .unwrap();
    assert_eq!(capped, "abcd");
    let mut multi = String::new();
    Parser::new(&SliceRead("\"\u{00e9}\u{00e9}\u{00e9}\"".as_bytes()))
        .string_capped(&mut multi, 4)
        .unwrap();
    assert_eq!(multi, "\u{00e9}\u{00e9}");

    // Truncated and malformed inputs are errors, not panics.
    assert_eq!(
        Parser::new(&SliceRead(b"{\"x\":")).string(&mut String::new()),
        Err(JsonError::Syntax)
    );
    assert_eq!(
        Parser::new(&SliceRead(b"not json")).skip_value(),
        Err(JsonError::Syntax)
    );
    assert_eq!(
        Parser::new(&SliceRead(b"\"\\q\"")).skip_value(),
        Err(JsonError::Syntax)
    );
    // A response past the size cap fails with TooLarge.
    let mut parser = Parser::new(&EndlessSpaces);
    assert_eq!(parser.skip_value(), Err(JsonError::TooLarge));
}

#[test]
fn stable_release_parses_over_chunked_reader_and_matches_device() {
    let bytes = fixture("net/crosspointreader.com/api/release/latest");
    assert!(bytes.len() > CHUNK * 4, "fixture must cross several chunks");
    let reader = TrackingRead {
        bytes: &bytes,
        max_request: AtomicU32::new(0),
        calls: AtomicU32::new(0),
    };
    let channel = parse_meta(&reader, "x4pro", CHANNEL_STABLE)
        .unwrap()
        .channel;
    assert!(channel.available());
    assert_eq!(channel.filename, "crosspoint-9.8.7-x4pro.bin");
    assert_eq!(channel.version, "9.8.7");
    assert_eq!(channel.size, Some(6144));
    assert!(channel.note.is_empty());
    assert!(
        reader.max_request.load(Ordering::Relaxed) as usize <= CHUNK,
        "parser read a whole chunk larger than CHUNK"
    );
    assert!(
        reader.calls.load(Ordering::Relaxed) > 8,
        "parser should have streamed the response in chunks"
    );
    let x4 = parse_meta(&SliceRead(&bytes), "x4", CHANNEL_STABLE)
        .unwrap()
        .channel;
    assert_eq!(x4.filename, "crosspoint-9.8.7-x4.bin");
    assert_eq!(x4.size, Some(4096));
    let none = parse_meta(&SliceRead(&bytes), "metalio", CHANNEL_STABLE)
        .unwrap()
        .channel;
    assert!(!none.available());
    assert_eq!(
        none.note,
        "No stable build for this device in the latest release."
    );
    assert_eq!(
        parse_meta(&SliceRead(b"{\"tag\":\"x\""), "x4", CHANNEL_STABLE).unwrap_err(),
        JsonError::Syntax
    );
}

#[test]
fn rc_parses_and_handles_disabled_missing_and_version_fallback() {
    let bytes = fixture("net/crosspointreader.com/api/rc/info");
    let rc = parse_meta(&SliceRead(&bytes), "x4", CHANNEL_RC)
        .unwrap()
        .channel;
    assert!(rc.available());
    assert_eq!(rc.filename, "crosspoint-9.8.7rc02-x4.bin");
    assert_eq!(rc.version, "9.8.7rc02");
    assert_eq!(rc.size, Some(5120));
    let other = parse_meta(&SliceRead(&bytes), "picco", CHANNEL_RC)
        .unwrap()
        .channel;
    assert!(!other.available());
    assert_eq!(other.note, "No release candidate for this device.");

    let disabled = br#"{"enabled":false,"release":{"assets":[{"name":"a.bin","devices":["x4"]}]}}"#;
    let off = parse_meta(&SliceRead(disabled), "x4", CHANNEL_RC)
        .unwrap()
        .channel;
    assert!(!off.available());
    assert_eq!(off.note, "No release candidate is available right now.");
    let missing = parse_meta(&SliceRead(br#"{"enabled":true}"#), "x4", CHANNEL_RC)
        .unwrap()
        .channel;
    assert_eq!(missing.note, "No release candidate is available right now.");
    let fallback = parse_meta(
        &SliceRead(
            br#"{"enabled":true,"release":{"name":"fallback-name","assets":[{"name":"a.bin","devices":["x4"]}]}}"#,
        ),
        "x4",
        CHANNEL_RC,
    )
    .unwrap()
    .channel;
    assert_eq!(fallback.version, "fallback-name");
    assert_eq!(fallback.filename, "a.bin");
}

#[test]
fn changelog_spans_skip_empty_entries_and_cover_the_rest() {
    let text = "one\nmeta\n\ntwo\n\ntriple";
    let spans = changelog_spans(text);
    assert_eq!(spans, alloc::vec![(0, 8), (10, 13), (15, 21)]);
    for &(start, end) in &spans {
        assert!(!text[start..end].is_empty());
    }
    assert!(changelog_spans("").is_empty());
    assert!(changelog_spans("\n\n").is_empty());
    assert_eq!(changelog_spans("a"), alloc::vec![(0, 1)]);
}

#[test]
fn nightly_parses_changelog_ignores_pending_build_and_names_file() {
    let bytes = fixture("net/crosspointreader.com/api/build/latest");
    let reader = TrackingRead {
        bytes: &bytes,
        max_request: AtomicU32::new(0),
        calls: AtomicU32::new(0),
    };
    let result = parse_meta(&reader, "x4pro", CHANNEL_NIGHTLY).unwrap();
    assert!(result.channel.available());
    assert_eq!(
        result.channel.filename,
        "crosspoint-20261225-bc9d22c-x4pro.bin"
    );
    assert_eq!(result.channel.version, "9.8.7-dev+bc9d22c");
    assert_eq!(result.channel.size, None);
    assert_eq!(result.summary, "Fabricated nightly summary.");
    assert_eq!(result.changelog.matches("\n\n").count() + 1, 40);
    assert!(result.changelog.starts_with(
        "feat: fabricated nightly item 0\nbc9d22c6 \u{00B7} 2026-12-25 \u{00B7} Test Author 0\n\n"
    ));
    assert!(!result.changelog.contains("nested must be ignored"));
    assert!(reader.max_request.load(Ordering::Relaxed) as usize <= CHUNK);

    let not_offered = parse_meta(&SliceRead(&bytes), "unknown", CHANNEL_NIGHTLY).unwrap();
    assert!(!not_offered.channel.available());
    assert_eq!(
        not_offered.channel.note,
        "Nightly builds are not offered for this device yet."
    );
    // The top-level changelog is still parsed for an unavailable nightly.
    assert_eq!(not_offered.changelog.matches("\n\n").count() + 1, 40);

    let failed = parse_meta(
        &SliceRead(
            br#"{"status":"error","buildDate":"2026-12-25T00:00:00Z","changelog":[{"message":"m","hash":"abcdef1234","date":"2026-12-25T00:00:00Z"}]}"#,
        ),
        "x4",
        CHANNEL_NIGHTLY,
    )
    .unwrap();
    assert!(!failed.channel.available());
    assert_eq!(failed.channel.note, "Nightly info unavailable right now.");
    assert_eq!(failed.summary, "");
    assert_eq!(failed.changelog, "m\nabcdef1 \u{00B7} 2026-12-25");

    let summarized = parse_meta(
        &SliceRead(br#"{"status":"success","buildDate":"2026-01-02T03:04:05Z","summary":"Hello nightly."}"#),
        "x4",
        CHANNEL_NIGHTLY,
    )
    .unwrap();
    assert_eq!(summarized.summary, "Hello nightly.");

    let dev = parse_meta(
        &SliceRead(
            br#"{"status":"success","buildDate":"2026-01-02T03:04:05Z","version":"","changelog":[]}"#,
        ),
        "x4",
        CHANNEL_NIGHTLY,
    )
    .unwrap();
    assert_eq!(dev.channel.filename, "crosspoint-20260102-dev-x4.bin");
    assert_eq!(dev.channel.version, "dev");

    // A malicious commit short cannot escape the download folder.
    let evil = parse_meta(
        &SliceRead(
            br#"{"status":"success","buildDate":"2026-01-02T03:04:05Z","commitShort":"../../x"}"#,
        ),
        "x4",
        CHANNEL_NIGHTLY,
    )
    .unwrap();
    assert_eq!(evil.channel.filename, "crosspoint-x4.bin");
}

#[test]
fn error_notes_and_sizes_are_human_readable() {
    assert_eq!(fetch_error_note(-6), "Could not check: cancelled.");
    assert_eq!(
        fetch_error_note(-5),
        "Could not check: server refused the request."
    );
    assert_eq!(
        fetch_error_note(-2),
        "Could not check: network or HTTP error."
    );
    assert_eq!(
        fetch_error_note(-3),
        "Could not check: response is too large."
    );
    assert_eq!(fetch_error_note(-42), "Could not check: error -42.");
    assert_eq!(
        json_error_note(JsonError::Syntax),
        "Could not check: invalid response."
    );
    assert_eq!(
        json_error_note(JsonError::TooLarge),
        "Could not check: response is too large."
    );
    assert_eq!(
        wifi_error_note(-4),
        "Could not check: no saved Wi-Fi network."
    );
    assert_eq!(
        wifi_error_note(-2),
        "Could not check: could not connect to Wi-Fi."
    );
    assert_eq!(format_size(128), "128 B");
    assert_eq!(format_size(4096), "4 KB");
    assert_eq!(format_size(5_350_400), "5.1 MB");
    // Shared decimal formatter handles ten-digit values (old 9-divisor
    // helper stopped at 8 digits).
    let mut big = String::new();
    push_u32(&mut big, 1_000_000_000);
    assert_eq!(big, "1000000000");
    big.clear();
    push_u32(&mut big, u32::MAX);
    assert_eq!(big, "4294967295");
}

#[test]
fn wrapped_line_spans_word_hard_and_long_word_breaks() {
    let measure = |line: &str| line.chars().count() as i32 * 10;
    let text = "alpha beta gamma\ndelta";
    let spans = wrapped_line_spans(text, 100, measure);
    let lines: Vec<&str> = spans
        .iter()
        .map(|line| &text[line.start as usize..line.end as usize])
        .collect();
    assert_eq!(lines, ["alpha beta", "gamma", "delta"]);
    assert_eq!(spans[0].width, 100);

    let long = "abcdefghij";
    let spans = wrapped_line_spans(long, 40, measure);
    let lines: Vec<&str> = spans
        .iter()
        .map(|line| &long[line.start as usize..line.end as usize])
        .collect();
    assert_eq!(lines, ["abcd", "efgh", "ij"]);
}
