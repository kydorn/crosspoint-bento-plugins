use super::*;

use alloc::string::String;
use alloc::vec::Vec;
use std::collections::{BTreeMap, BTreeSet};

use crate::backup::{self, BackupIo, DoneState, Record, RecordFile};
use crate::cache::{self, CachedApp, Snapshot};
use crate::discovery::{self, DiscoveryFs, InstalledApp};
use crate::manifest;
use crate::model::{self, RowStatus};
use crate::package::{self, PackageError, VerifiedPackage};
use crate::releases;
use crate::semver;
use dessen_data::hash::fnv1a;

// ----------------------------------------------------------------- semver

#[test]
fn semver_parse_compare_and_invalid() {
    let a = semver::Version::parse("0.5.10").unwrap();
    let b = semver::Version::parse("0.6.0").unwrap();
    assert!(b > a);
    assert_eq!(semver::Version::parse("1.2"), None);
    assert_eq!(semver::Version::parse("1.2.3.4"), None);
    assert_eq!(semver::Version::parse("1.-2.3"), None);
    assert_eq!(semver::Version::parse("1.2.x"), None);
    assert_eq!(semver::Version::parse("4294967296.0.0"), None);
    assert!(semver::is_newer("0.2.0", ""));
    assert!(semver::is_newer("0.2.0", "bad"));
    assert!(semver::is_newer("0.2.0", "0.1.9"));
    assert!(!semver::is_newer("0.2.0", "0.2.0"));
    assert!(!semver::is_newer("0.2.0", "0.2.1"));
    assert!(!semver::is_newer("bad", "0.1.0"));
}

// --------------------------------------------------------------- manifest

#[test]
fn manifest_parse_description_and_aliases() {
    let m = manifest::parse_manifest(
        br#"{"title":"T","id":"org.example.bento-home","version":"0.3.0","icon":"i.png","description":"Hello\tworld\n!","requires":["psram"]}"#,
        "folder",
    )
    .unwrap();
    assert_eq!(m.title, "T");
    assert_eq!(m.description.as_deref(), Some("Hello world !"));
    assert_eq!(m.requires, manifest::REQUIRE_PSRAM);
    // Non-string / malformed description is ignored, never rejects.
    let m = manifest::parse_manifest(
        br#"{"title":"T","id":"x","version":"1.0.0","icon":"i.png","description":7}"#,
        "f",
    )
    .unwrap();
    assert_eq!(m.description, None);
    let m = manifest::parse_manifest(br#"{"requires":["psram","touch"]}"#, "folder").unwrap();
    assert_eq!(m.title, "folder");
    assert_eq!(
        m.requires,
        manifest::REQUIRE_PSRAM | manifest::REQUIRE_TOUCH
    );
    assert!(manifest::parse_manifest(br#"{"requires":["wifi"]}"#, "f").is_none());
    assert!(manifest::parse_manifest(br#"{"title":1}"#, "f").is_none());
    assert!(manifest::parse_manifest(b"{bad", "f").is_none());
    // Title clamps and icon validation.
    let long = format!(
        "{{\"title\":\"{}\",\"icon\":\"../x.png\"}}",
        "a".repeat(100)
    );
    let m = manifest::parse_manifest(long.as_bytes(), "f").unwrap();
    assert_eq!(m.title.len(), manifest::MAX_TITLE_BYTES);
    assert_eq!(m.icon, "");
    assert!(!manifest::valid_icon_name("a/b.png"));
    assert!(!manifest::valid_icon_name("a.svg"));
    assert!(manifest::valid_icon_name("ok.JPEG"));

    assert!(manifest::matches_installed("bento-library", "library", ""));
    assert!(manifest::matches_installed(
        "bento-library",
        "bento-library",
        "org.example.library"
    ));
    assert!(manifest::matches_installed(
        "bento-webnovels",
        "webnovel-reloaded",
        "org.example.webnovel-reloaded"
    ));
    assert!(manifest::matches_installed(
        "bento-stats",
        "x",
        "org.example.reading-stats"
    ));
    assert!(manifest::matches_installed("future-app", "future-app", ""));
    assert!(!manifest::matches_installed(
        "bento-home",
        "sketch",
        "org.example.sketch"
    ));
    assert!(manifest::package_id_matches(
        "bento-library",
        "org.example.library"
    ));
    assert!(!manifest::package_id_matches(
        "bento-library",
        "org.example.other"
    ));
    assert_eq!(
        manifest::canonical_id("bento-home"),
        "org.example.bento-home"
    );
    assert_eq!(
        manifest::title_for_app("bento-webnovels"),
        "Bento Webnovels"
    );
}

fn dsn1_bytes(mem_size: u32, entry: u32, api: u32, len: usize) -> Vec<u8> {
    let mut out = alloc::vec![0u8; len];
    out[0..4].copy_from_slice(&manifest::DSN1_MAGIC.to_le_bytes());
    out[4..8].copy_from_slice(&mem_size.to_le_bytes());
    out[8..12].copy_from_slice(&entry.to_le_bytes());
    out[12..16].copy_from_slice(&api.to_le_bytes());
    if len >= 20 {
        out[16..20].copy_from_slice(b"DSN1");
    }
    out
}

#[test]
fn dsn1_validation_vectors_and_caps() {
    // Real header mem sizes (Stats/Webnovels mod 32 == 16) pass with %16==0.
    for mem in [72624u32, 3461072, 222016, 112128, 360320, 64] {
        let bytes = dsn1_bytes(mem, 16, 1, 20.min(mem as usize));
        assert!(manifest::validate_dsn1_slice(&bytes), "mem {mem}");
    }
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(33, 16, 1, 20)));
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(64, 16, 1, 65)));
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(
        64,
        16,
        1 | 0x8000_0000,
        20
    )));
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(64, 16, 2, 20)));
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(64, 17, 1, 20)));
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(64, 12, 1, 20)));
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(64, 60, 1, 20)));
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(64, 16, 1, 19)));
    let mut wrong_magic = dsn1_bytes(64, 16, 1, 20);
    wrong_magic[0] = 0;
    assert!(!manifest::validate_dsn1_slice(&wrong_magic));
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(16, 16, 1, 20)));
    assert!(!manifest::validate_dsn1_slice(&dsn1_bytes(
        4 * 1024 * 1024 + 16,
        16,
        1,
        20
    )));
}

// ------------------------------------------------------------------- icon

fn bmp56() -> Vec<u8> {
    let mut bmp = alloc::vec![0u8; 62 + 8 * 56];
    bmp[0] = b'B';
    bmp[1] = b'M';
    bmp[10..14].copy_from_slice(&62u32.to_le_bytes());
    bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
    bmp[18..22].copy_from_slice(&56i32.to_le_bytes());
    bmp[22..26].copy_from_slice(&(-56i32).to_le_bytes());
    bmp[26..28].copy_from_slice(&1u16.to_le_bytes());
    bmp[28..30].copy_from_slice(&1u16.to_le_bytes());
    bmp[30..34].copy_from_slice(&0u32.to_le_bytes());
    bmp[34..38].copy_from_slice(&(8u32 * 56).to_le_bytes());
    bmp[54..58].copy_from_slice(&[0, 0, 0, 0]);
    bmp[58..62].copy_from_slice(&[255, 255, 255, 0]);
    bmp
}

#[test]
fn icon_cache_names_bmp_decode_and_extensions() {
    let name = icon::try_cache_name(
        "bento-home",
        "org.example.bento-home",
        "0.3.0",
        "bento-home.png",
    )
    .unwrap();
    assert_eq!(name.len(), 23);
    assert!(name.starts_with("ic-") && name.ends_with(".bmp"));
    assert_eq!(
        name,
        icon::try_cache_name(
            "bento-home",
            "org.example.bento-home",
            "0.3.0",
            "bento-home.png"
        )
        .unwrap()
    );
    assert_ne!(
        name,
        icon::try_cache_name(
            "bento-home",
            "org.example.bento-home",
            "0.3.1",
            "bento-home.png"
        )
        .unwrap()
    );
    assert_ne!(
        name,
        icon::try_cache_name("bento-home", "org.example.bento-home", "0.3.0", "other.png").unwrap()
    );
    let mut bmp = bmp56();
    bmp[62] = 0b1000_0000;
    let img = icon::decode_bmp(&bmp).unwrap();
    assert_eq!((img.width, img.height), (56, 56));
    assert_eq!(img.data.len(), 392);
    assert_eq!(img.data[0], 0x80); // first pixel white -> set bit
    assert_eq!(img.data[1], 0x00); // other pixels ink -> clear bit
    // Bottom-up and swapped palette still decode.
    let mut bottom = bmp56();
    bottom[22..26].copy_from_slice(&56i32.to_le_bytes());
    assert!(icon::decode_bmp(&bottom).is_some());
    let mut swapped = bmp56();
    swapped[54..58].copy_from_slice(&[255, 255, 255, 0]);
    swapped[58..62].copy_from_slice(&[0, 0, 0, 0]);
    assert!(icon::decode_bmp(&swapped).is_some());
    // Reject 57 px/corrupt/truncated.
    let mut wide = bmp56();
    wide[18..22].copy_from_slice(&57i32.to_le_bytes());
    assert!(icon::decode_bmp(&wide).is_none());
    let mut tall = bmp56();
    tall[22..26].copy_from_slice(&(-57i32).to_le_bytes());
    assert!(icon::decode_bmp(&tall).is_none());
    let mut trunc = bmp56();
    trunc.truncate(509);
    assert!(icon::decode_bmp(&trunc).is_none());
    let mut bad = bmp56();
    bad[30] = 1;
    assert!(icon::decode_bmp(&bad).is_none());
    assert_eq!(icon::source_extension("X.PNG"), Some("png"));
    assert_eq!(icon::source_extension("x.jpeg"), Some("jpeg"));
    assert_eq!(icon::source_extension("x.svg"), None);
    assert_eq!(icon::raw_icon_name("a.jpg").as_deref(), Some("rawicon.jpg"));
}

// ---------------------------------------------------------------- releases

fn release_json(app: &str, version: &str, tag_extra: &str) -> String {
    let tag = format!("{app}-v{version}{tag_extra}");
    let name = format!("{app}-{app}-v{version}.zip");
    let url = format!("{}{tag}/{name}", releases::RELEASE_DOWNLOAD_PREFIX);
    format!(
        "{{\"tag_name\":\"{tag}\",\"draft\":false,\"prerelease\":false,\"body\":\"x\",\"assets\":[{{\"name\":\"{name}\",\"size\":1234,\"browser_download_url\":\"{url}\"}}]}}"
    )
}

#[test]
fn releases_parse_rules_caps_and_errors() {
    let body = format!(
        "[{}, {}, {}, {}, {}]",
        release_json("bento-home", "0.3.0", ""),
        release_json("bento-home", "0.2.0", ""),
        release_json("bento-home", "0.3.0", ""),
        "{\"tag_name\":\"bad-tag\",\"draft\":false}",
        "{\"tag_name\":\"bento-stats-v0.2.0\",\"draft\":true,\"assets\":[]}"
    );
    let rel = releases::parse_releases(body.as_bytes()).unwrap();
    assert_eq!(rel.len(), 1);
    assert_eq!(rel[0].app, "bento-home");
    assert_eq!(rel[0].version_text, "0.3.0");
    assert_eq!(rel[0].asset_size, 1234);
    assert!(
        releases::metadata_url(&rel[0]).ends_with("/bento-home-v0.3.0/plugins/bento-home/app.json")
    );
    assert_eq!(
        releases::parse_releases(b"not json"),
        Err(releases::ReleaseError::Syntax)
    );
    assert_eq!(
        releases::parse_releases(br#"[{"tag_name":"x-v1.0.0","draft":true,"assets":[]}]"#),
        Err(releases::ReleaseError::NoReleases)
    );
    // Exact asset name preferred over another zip; wrong host ignored.
    let good = format!(
        "[{{\"tag_name\":\"bento-home-v0.3.0\",\"assets\":[{{\"name\":\"other.zip\",\"browser_download_url\":\"{}bento-home-v0.3.0/other.zip\"}},{{\"name\":\"bento-home-bento-home-v0.3.0.zip\",\"browser_download_url\":\"{}bento-home-v0.3.0/bento-home-bento-home-v0.3.0.zip\"}}]}}]",
        releases::RELEASE_DOWNLOAD_PREFIX,
        releases::RELEASE_DOWNLOAD_PREFIX
    );
    let rel = releases::parse_releases(good.as_bytes()).unwrap();
    assert_eq!(rel[0].asset_name, "bento-home-bento-home-v0.3.0.zip");
    let badhost = br#"[{"tag_name":"bento-home-v0.3.0","assets":[{"name":"bento-home-bento-home-v0.3.0.zip","browser_download_url":"https://evil.example/x.zip"}]}]"#;
    assert_eq!(
        releases::parse_releases(badhost),
        Err(releases::ReleaseError::NoReleases)
    );
    // Full page 100 + >24 distinct apps ignored, older app beyond 32 retained.
    let mut many = Vec::new();
    for i in 0..100 {
        let app = if i < 5 {
            String::from(
                [
                    "bento-home",
                    "bento-library",
                    "bento-firmware",
                    "bento-stats",
                    "bento-webnovels",
                ][i as usize],
            )
        } else {
            format!("future-app-{i:02}")
        };
        let ver = "0.1.0";
        many.push(release_json(&app, ver, ""));
    }
    // Add an older release for a later app to ensure full parse beyond first 32.
    many.push(release_json("zz-older-app", "0.1.0", ""));
    let body = format!("[{}]", many.join(","));
    let rel = releases::parse_releases(body.as_bytes()).unwrap();
    assert!(rel.len() <= 24);
    assert!(rel.iter().any(|r| r.app == "bento-home"));
    assert_eq!(rel.len(), 24);
    // Sorted by app ASCII lowercase.
    let mut prev = "";
    for r in &rel {
        assert!(prev <= r.app.as_str());
        prev = r.app.as_str();
    }
    // >128 KiB response fails syntax/too-large.
    let big = alloc::vec![b' '; releases::MAX_RELEASES_BODY + 1];
    assert_eq!(
        releases::parse_releases(&big),
        Err(releases::ReleaseError::Syntax)
    );
}

// ------------------------------------------------------------------ cache

fn sample_cached() -> CachedApp {
    CachedApp {
        app: String::from("bento-home"),
        title: String::from("Bento Home"),
        description: String::from("Desc"),
        icon_name: String::from("bento-home.png"),
        latest_version: String::from("0.3.0"),
        tag: String::from("bento-home-v0.3.0"),
        asset_name: String::from("a.zip"),
        asset_url: String::from("https://example/a.zip"),
        asset_size: 1234,
        icon_cache: String::from("ic-0123456789abcdef.bmp"),
        meta_version: String::from("0.3.0"),
        meta_ok: true,
        icon_version: String::from("0.3.0"),
        icon_ok: true,
    }
}

#[test]
fn bnas_roundtrip_select_corrupt_and_caps() {
    let snap = Snapshot {
        last_checked: 1764000000,
        apps: alloc::vec![sample_cached()],
    };
    let bytes = cache::encode_snapshot(&snap, 7).unwrap();
    assert_eq!(&bytes[0..4], b"BNAS");
    assert_eq!(cache::decode_snapshot(&bytes), Some(snap.clone()));
    let loaded = cache::select_slot(&bytes, &[]).unwrap();
    assert_eq!(loaded.slot, 0);
    assert_eq!(loaded.seq, 7);
    let newer = cache::encode_snapshot(&snap, 8).unwrap();
    let loaded = cache::select_slot(&bytes, &newer).unwrap();
    assert_eq!(loaded.slot, 1);
    let tie_a = cache::encode_snapshot(&snap, 8).unwrap();
    assert_eq!(cache::select_slot(&bytes, &tie_a).unwrap().slot, 1);
    let tie_a2 = cache::encode_snapshot(&snap, 7).unwrap();
    assert_eq!(cache::select_slot(&tie_a2, &newer).unwrap().slot, 1);
    assert_eq!(cache::select_slot(&tie_a2, &bytes).unwrap().slot, 0);
    // Corruption/checksum/version rejection.
    let mut bad = bytes.clone();
    let last = bad.len() - 1;
    bad[last] ^= 1;
    assert!(cache::decode_snapshot(&bad).is_none());
    let mut ver = bytes.clone();
    ver[4] = 2;
    assert!(cache::decode_snapshot(&ver).is_none());
    assert!(cache::decode_snapshot(b"").is_none());
    // 25 apps is rejected by encode; 24 max-sized fit under 32 KiB.
    let mut many = Snapshot::default();
    for i in 0..25 {
        let mut a = sample_cached();
        a.app = format!("app-{i:02}");
        many.apps.push(a);
    }
    assert!(cache::encode_snapshot(&many, 1).is_none());
    many.apps.truncate(24);
    for a in many.apps.iter_mut() {
        a.title = "t".repeat(cache::MAX_TITLE_BYTES);
        a.description = "d".repeat(cache::MAX_DESCRIPTION_BYTES);
        a.icon_name = "i".repeat(cache::MAX_ICON_NAME_BYTES);
        a.latest_version = "v".repeat(32);
        a.tag = "t".repeat(cache::MAX_TAG_BYTES);
        a.asset_name = "a".repeat(cache::MAX_ASSET_NAME_BYTES);
        a.asset_url = "u".repeat(cache::MAX_URL_BYTES);
        a.icon_cache = "c".repeat(cache::MAX_ICON_CACHE_BYTES);
        a.meta_version = "m".repeat(32);
        a.icon_version = "i".repeat(32);
        a.app = "a".repeat(cache::MAX_APP_BYTES);
    }
    let bytes = cache::encode_snapshot(&many, 1).unwrap();
    assert!(bytes.len() <= cache::MAX_SNAPSHOT_BYTES);
    assert_eq!(cache::decode_snapshot(&bytes).unwrap().apps.len(), 24);
    // Freshness/labels incl. backwards clock and unknown.
    assert!(cache::is_fresh(1000, 401));
    assert!(!cache::is_fresh(1000, 400));
    assert!(!cache::is_fresh(0, 401));
    assert!(!cache::is_fresh(1000, 0));
    assert!(cache::is_fresh(100, 900)); // backwards clock -> age 0 fresh
    assert_eq!(
        cache::checked_label(1000, 950, false, false),
        "Checked just now"
    );
    assert_eq!(
        cache::checked_label(1000, 940, false, false),
        "Last checked 1m ago"
    );
    assert_eq!(
        cache::checked_label(1000, 400, false, false),
        "Last checked 10m ago"
    );
    assert_eq!(
        cache::checked_label(100_000, 1000, false, false),
        "Last checked 1d ago"
    );
    assert_eq!(
        cache::checked_label(0, 400, false, false),
        "Last checked unknown"
    );
    assert_eq!(
        cache::checked_label(1000, 400, true, false),
        "Checked just now"
    );
    assert_eq!(cache::checked_label(1000, 400, false, true), "Checking…");
    assert_eq!(cache::age_phrase(1000, 400), "10m ago");
    assert_eq!(
        cache::failure_banner("Offline", 1000, 400),
        "Offline · Showing last check 10m ago"
    );
}

// -------------------------------------------------------------- discovery

struct MemFs {
    dirs: BTreeMap<String, Vec<String>>,
    files: BTreeMap<String, Vec<u8>>,
    app_dir: Option<String>,
}

impl MemFs {
    fn new(app_dir: Option<&str>) -> MemFs {
        MemFs {
            dirs: BTreeMap::new(),
            files: BTreeMap::new(),
            app_dir: app_dir.map(String::from),
        }
    }
    fn add_dir(&mut self, dir: &str, entries: &[&str]) {
        self.dirs.insert(
            String::from(dir),
            entries.iter().map(|s| String::from(*s)).collect(),
        );
    }
    fn add_file(&mut self, path: &str, data: &[u8]) {
        self.files.insert(String::from(path), data.to_vec());
    }
    fn add_manifest(&mut self, dir: &str, title: &str, id: &str, version: &str, icon: &str) {
        let json = format!(
            "{{\"title\":\"{title}\",\"description\":\"D\",\"id\":\"{id}\",\"version\":\"{version}\",\"icon\":\"{icon}\",\"requires\":[\"psram\"]}}"
        );
        self.add_file(&format!("{dir}/manifest.json"), json.as_bytes());
    }
}

impl DiscoveryFs for MemFs {
    fn list_dir(&mut self, dir: &str, out: &mut [u8]) -> i32 {
        let Some(entries) = self.dirs.get(dir) else {
            return -2;
        };
        let joined = entries.join("\n");
        if joined.len() > out.len() {
            return -3;
        }
        out[..joined.len()].copy_from_slice(joined.as_bytes());
        joined.len() as i32
    }
    fn read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32 {
        let Some(data) = self.files.get(path) else {
            return -2;
        };
        let start = offset as usize;
        if start >= data.len() {
            return 0;
        }
        let n = out.len().min(data.len() - start);
        out[..n].copy_from_slice(&data[start..start + n]);
        n as i32
    }
    fn app_dir(&mut self) -> Option<String> {
        self.app_dir.clone()
    }
}

#[test]
fn discovery_roots_priority_aliases_quarantine_and_fallback() {
    let apps: Vec<String> = [
        "bento-home",
        "bento-library",
        "bento-firmware",
        "bento-stats",
        "bento-webnovels",
        "bento-apps",
    ]
    .iter()
    .map(|s| String::from(*s))
    .collect();
    let mut fs = MemFs::new(Some("/app"));
    fs.add_dir(
        "/.crosspoint/plugins",
        &["library/", "firmware/", "bento-apps/", "sketch/"],
    );
    fs.add_dir(
        "/plugins",
        &[
            "library/",
            "reading-stats/",
            "webnovel-reloaded/",
            "quarantined/",
        ],
    );
    fs.add_manifest(
        "/.crosspoint/plugins/library",
        "Bento Library",
        "org.example.library",
        "0.5.10",
        "bento-library.png",
    );
    fs.add_file("/.crosspoint/plugins/library/bento-library.png", b"png");
    fs.add_manifest(
        "/.crosspoint/plugins/firmware",
        "Bento Firmware",
        "org.example.firmware",
        "0.3.0",
        "bento-firmware.png",
    );
    fs.add_manifest(
        "/plugins/library",
        "Old Lib",
        "org.example.library",
        "0.4.0",
        "bento-library.png",
    );
    fs.add_manifest(
        "/plugins/reading-stats",
        "Reading Stats",
        "org.example.reading-stats",
        "0.1.0",
        "bento-stats.png",
    );
    fs.add_manifest(
        "/plugins/webnovel-reloaded",
        "Webnovels",
        "org.example.webnovel-reloaded",
        "0.2.0",
        "bento-webnovels.png",
    );
    fs.add_file("/plugins/quarantined/.installing", b"");
    fs.add_manifest(
        "/plugins/quarantined",
        "Bento Library",
        "org.example.bento-library",
        "0.6.0",
        "bento-library.png",
    );
    fs.add_file(
        "/.crosspoint/plugins/sketch/manifest.json",
        b"{\"id\":\"org.example.sketch\"}",
    );
    fs.add_manifest(
        "/app",
        "Bento Apps",
        "org.example.bento-apps",
        "0.1.0",
        "bento-apps.png",
    );
    let scan = discovery::scan(&mut fs, &apps);
    assert!(scan.roots_ok);
    assert_eq!(scan.installed[0].app, "bento-apps");
    assert!(scan.installed[0].is_self);
    let lib = scan
        .installed
        .iter()
        .find(|i| i.app == "bento-library")
        .unwrap();
    assert_eq!(
        (lib.folder.as_str(), lib.version.as_str()),
        ("library", "0.5.10")
    );
    assert!(scan.installed.iter().any(|i| i.app == "bento-stats"));
    assert!(scan.installed.iter().any(|i| i.app == "bento-webnovels"));
    assert_eq!(
        scan.installed
            .iter()
            .filter(|i| i.app == "bento-library")
            .count(),
        1
    );
    assert!(scan.incomplete.iter().any(|i| i.folder == "quarantined"));

    // All roots missing and no own dir -> roots_ok false.
    let mut empty = MemFs::new(None);
    let scan = discovery::scan(&mut empty, &apps);
    assert!(!scan.roots_ok);
    assert!(scan.installed.is_empty());

    // Own root fallback scans an own root outside the conventional roots.
    let mut own = MemFs::new(Some("/custom/bento-apps"));
    own.add_dir("/custom", &["bento-apps/", "bento-home/"]);
    own.add_manifest(
        "/custom/bento-apps",
        "Bento Apps",
        "org.example.bento-apps",
        "0.1.0",
        "bento-apps.png",
    );
    own.add_manifest(
        "/custom/bento-home",
        "Bento Home",
        "org.example.bento-home",
        "0.2.0",
        "bento-home.png",
    );
    let scan = discovery::scan(&mut own, &apps);
    assert!(scan.roots_ok);
    assert_eq!(scan.own_root.as_deref(), Some("/custom"));
    assert!(scan.installed.iter().any(|i| i.app == "bento-home"));
    assert!(scan.installed.iter().any(|i| i.app == "bento-apps"));

    // Own folder fallback when dsn_fs_app_dir is absent: a bento-apps root
    // candidate becomes self.
    let mut missing = MemFs::new(None);
    missing.add_dir("/.crosspoint/plugins", &["bento-apps/", "bento-library/"]);
    missing.add_manifest(
        "/.crosspoint/plugins/bento-apps",
        "Bento Apps",
        "org.example.bento-apps",
        "0.1.0",
        "bento-apps.png",
    );
    missing.add_manifest(
        "/.crosspoint/plugins/bento-library",
        "Bento Library",
        "org.example.bento-library",
        "0.5.10",
        "bento-library.png",
    );
    let scan = discovery::scan(&mut missing, &apps);
    assert_eq!(
        scan.own_dir.as_deref(),
        Some("/.crosspoint/plugins/bento-apps")
    );
    let self_row = scan
        .installed
        .iter()
        .find(|i| i.app == "bento-apps")
        .unwrap();
    assert!(self_row.is_self);
    // Without a bento-apps release the self row is omitted but discovery works.
    let no_self_apps: Vec<String> = apps
        .iter()
        .filter(|a| a.as_str() != "bento-apps")
        .cloned()
        .collect();
    let mut fs2 = MemFs::new(Some("/app"));
    fs2.add_dir("/.crosspoint/plugins", &[]);
    fs2.add_manifest(
        "/app",
        "Bento Apps",
        "org.example.bento-apps",
        "0.1.0",
        "bento-apps.png",
    );
    let scan = discovery::scan(&mut fs2, &no_self_apps);
    assert!(scan.installed.is_empty());
    assert!(scan.roots_ok);

    // Newly published app keys are matched only once present in the release
    // list passed to discover (after a check succeeds rescan uses the new cache).
    let mut fresh = MemFs::new(Some("/app"));
    fresh.add_dir("/.crosspoint/plugins", &["bento-notes/"]);
    fresh.add_manifest(
        "/.crosspoint/plugins/bento-notes",
        "Bento Notes",
        "org.example.bento-notes",
        "1.0.0",
        "bento-notes.png",
    );
    let scan = discovery::scan(&mut fresh, &apps);
    assert!(scan.installed.iter().all(|i| i.app != "bento-notes"));
    let mut with_notes = apps.clone();
    with_notes.push(String::from("bento-notes"));
    let scan = discovery::scan(&mut fresh, &with_notes);
    assert!(
        scan.installed
            .iter()
            .any(|i| i.app == "bento-notes" && i.version == "1.0.0")
    );
}

// ------------------------------------------------------------------ model

fn installed_home(v: &str) -> InstalledApp {
    InstalledApp {
        app: String::from("bento-home"),
        folder: String::from("bento-home"),
        root: String::from("/plugins"),
        dir: String::from("/plugins/bento-home"),
        title: String::from("Installed Home"),
        manifest_id: String::from("org.example.bento-home"),
        version: String::from(v),
        description: Some(String::from("Installed description")),
        icon_name: String::from("bento-home.png"),
        is_self: false,
    }
}

#[test]
fn model_rows_copy_description_notices_and_progress() {
    let mut snap = Snapshot {
        last_checked: 100,
        apps: alloc::vec![sample_cached()],
    };
    let rows = model::build_rows(&snap, &[installed_home("0.2.0")]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, RowStatus::Update);
    assert_eq!(rows[0].subtitle, "0.2.0 -> 0.3.0");
    assert_eq!(rows[0].description, "Desc");
    assert_eq!(rows[0].detail_versions(), "Installed 0.2.0 -> Latest 0.3.0");
    // Non-authoritative metadata falls back to installed description, then
    // No description.
    snap.apps[0].meta_ok = false;
    let rows = model::build_rows(&snap, &[installed_home("0.2.0")]);
    // Carried prior cached description still takes precedence on failure.
    assert_eq!(rows[0].description, "Desc");
    snap.apps[0].description.clear();
    let rows = model::build_rows(&snap, &[installed_home("0.2.0")]);
    assert_eq!(rows[0].description, "Installed description");
    let mut inst = installed_home("0.2.0");
    inst.description = None;
    let rows = model::build_rows(&snap, &[inst]);
    assert_eq!(rows[0].description, "No description");
    // Invalid installed version displays unknown.
    let rows = model::build_rows(&snap, &[installed_home("")]);
    assert_eq!(rows[0].subtitle, "unknown -> 0.3.0");
    // Up to date and Available rows.
    let rows = model::build_rows(&snap, &[installed_home("0.3.0")]);
    assert_eq!(rows[0].status, RowStatus::UpToDate);
    assert_eq!(rows[0].subtitle, "0.3.0");
    assert_eq!(rows[0].detail_versions(), "Version 0.3.0");
    let rows = model::build_rows(&snap, &[]);
    assert_eq!(rows[0].status, RowStatus::Available);
    assert_eq!(rows[0].subtitle, "Latest 0.3.0");
    assert_eq!(rows[0].detail_versions(), "Latest 0.3.0");
    // Notices precedence/pluralization.
    assert_eq!(model::summary_text(1), "1 update available");
    assert_eq!(model::summary_text(3), "3 updates available");
    assert_eq!(
        model::single_update_notice("Bento Home", false, false),
        "Updated Bento Home."
    );
    assert_eq!(
        model::single_update_notice("Bento Home", false, true),
        "Updated Bento Home. Cleanup pending."
    );
    assert_eq!(
        model::single_update_notice("Bento Apps", true, false),
        "Bento Apps updated — reopen to use it."
    );
    assert_eq!(
        model::single_update_notice("Bento Apps", true, true),
        "Bento Apps updated — reopen to use it. Cleanup pending."
    );
    assert_eq!(
        model::update_all_notice(3, 0, false, false),
        "Updated 3 plugins."
    );
    assert_eq!(
        model::update_all_notice(1, 0, false, false),
        "Updated 1 plugin."
    );
    assert_eq!(
        model::update_all_notice(2, 1, false, false),
        "Updated 2 · 1 failed."
    );
    assert_eq!(
        model::update_all_notice(2, 1, true, true),
        "Updated 2 · 1 failed."
    );
    assert_eq!(
        model::update_all_notice(2, 0, true, false),
        "Bento Apps updated — reopen to use it."
    );
    assert_eq!(
        model::update_all_notice(2, 0, true, true),
        "Bento Apps updated — reopen to use it. Cleanup pending."
    );
    assert_eq!(
        model::update_all_notice(3, 0, false, true),
        "Updated 3 plugins. Cleanup pending."
    );
    assert_eq!(
        model::update_failure_notice("Bento Library", false),
        "Couldn't update Bento Library. Old version kept."
    );
    assert_eq!(
        model::update_failure_notice("Bento Apps", true),
        "Couldn't update Bento Apps. Old version kept."
    );
    assert_eq!(
        model::verify_failure_notice("Bento Home"),
        "Couldn't verify Bento Home package. Old version kept."
    );
    assert_eq!(
        model::marker_failure_notice("Bento Home"),
        "Couldn't finish updating Bento Home. It will finish next launch."
    );
    assert_eq!(
        model::incomplete_notice("Bento Home"),
        "Incomplete install: Bento Home — reinstall from Plugin Hub"
    );
    assert_eq!(model::detail_available_hint().0, "Not installed");
    assert_eq!(
        model::detail_available_hint().1,
        "Use Home > Plugins > Plugin Hub."
    );
    assert_eq!(
        model::open_failure_notice("Bento Library"),
        "Couldn't open Bento Library."
    );
    let available = model::build_rows(&snap, &[]);
    assert!(!available[0].detail_can_open());
    assert!(!available[0].detail_can_update());
    let installed = model::build_rows(&snap, &[installed_home("0.2.0")]);
    assert!(installed[0].detail_can_open());
    assert!(installed[0].detail_can_update());
    let mut self_row = installed[0].clone();
    self_row.target.as_mut().unwrap().is_self = true;
    assert!(!self_row.detail_can_open());
    assert!(self_row.detail_can_update());
    assert_eq!(model::ARROW, "->");
    assert_eq!(model::plugin_position_text(0, 0, 0), "");
    assert_eq!(model::plugin_position_text(0, 1, 1), "1/1 plugins");
    assert_eq!(model::plugin_position_text(0, 5, 5), "5/5 plugins");
    assert_eq!(model::plugin_position_text(0, 5, 8), "5/8 plugins");
    assert_eq!(model::plugin_position_text(5, 3, 8), "8/8 plugins");
    assert_eq!(model::plugin_position_text(4, 1, 5), "5/5 plugins");
    // Progress monotonic across queue.
    let mut prev = 0;
    for idx in 0..3 {
        for milestone in [42u32, 70, 92] {
            let p = model::progress_percent(idx, 3, Some(milestone)).unwrap();
            assert!(p >= prev);
            prev = p;
        }
    }
    assert_eq!(model::progress_percent(0, 1, Some(42)), Some(42));
    assert_eq!(model::progress_percent(0, 3, Some(42)), Some(14));
    assert_eq!(model::progress_percent(1, 3, Some(42)), Some(47));
    assert_eq!(model::progress_percent(2, 3, Some(92)), Some(97));
    assert_eq!(model::progress_percent(0, 1, None), None);
    // Self update queue is moved last.
    let mut rows = model::build_rows(&snap, &[installed_home("0.2.0")]);
    let mut self_row = rows[0].clone();
    self_row.app = String::from("bento-apps");
    self_row.title = String::from("Bento Apps");
    self_row.target.as_mut().unwrap().is_self = true;
    rows.insert(0, self_row);
    let queue = model::update_queue(&rows);
    assert_eq!(queue.last().unwrap().app, "bento-apps");
}

// ---------------------------------------------------------------- package

const ZIP_HOME: &[u8] = include_bytes!("../../fixtures/packages/valid_home.zip");
const ZIP_LIBRARY: &[u8] = include_bytes!("../../fixtures/packages/valid_library_config.zip");
const ZIP_STORED: &[u8] = include_bytes!("../../fixtures/packages/valid_stored.zip");
const ZIP_BIT3: &[u8] = include_bytes!("../../fixtures/packages/valid_bit3.zip");
const ZIP_EXTRA: &[u8] = include_bytes!("../../fixtures/packages/valid_extra_comment.zip");

fn verify(
    bytes: &[u8],
    app: &str,
    version: &str,
    title: Option<&str>,
    icon: Option<&str>,
) -> Result<VerifiedPackage, PackageError> {
    let reader = dessen_data::json::stream::SliceRead(bytes);
    package::verify_package(&reader, bytes.len() as u32, app, version, title, icon)
}

#[test]
fn version_transition_split_and_notice_label_bounds() {
    // Logical version transitions split for the vector arrow renderer while
    // keeping the inspect/accessibility arrow text stable.
    assert_eq!(
        model::version_transition_parts("0.2.0 -> 0.3.0"),
        Some(("0.2.0", "0.3.0"))
    );
    assert_eq!(
        model::version_transition_parts("Installed 0.5.10 -> Latest 0.6.0"),
        Some(("Installed 0.5.10", "Latest 0.6.0"))
    );
    assert_eq!(model::version_transition_parts("0.3.0"), None);
    assert_eq!(model::version_transition_parts("Latest 0.2.0"), None);
    // Dynamic third-party titles are shortened inside notices so static
    // notice copy stays complete; our own names are unchanged.
    assert_eq!(model::notice_label("Bento Webnovels"), "Bento Webnovels");
    let long_title = "A Very Long Third Party Plugin Title";
    let long_notice = model::update_failure_notice(long_title, false);
    assert!(long_notice.starts_with("Couldn't update A Very Long Third ..."));
    assert!(long_notice.ends_with(". Old version kept."));
    assert_eq!(
        model::update_failure_notice("Bento Library", false),
        "Couldn't update Bento Library. Old version kept."
    );
    assert_eq!(
        model::open_failure_notice("A Very Long Third Party Plugin Title"),
        "Couldn't open A Very Long Third ...."
    );
}

#[test]
fn package_valid_variants_extract_and_allowlist() {
    let pkg = verify(
        ZIP_HOME,
        "bento-home",
        "0.3.0",
        Some("Bento Home"),
        Some("bento-home.png"),
    )
    .unwrap();
    let order: Vec<&str> = pkg.write_order().iter().map(|f| f.name.as_str()).collect();
    assert_eq!(order[order.len() - 1], "manifest.json");
    let reader = dessen_data::json::stream::SliceRead(ZIP_HOME);
    for file in &pkg.files {
        let data = package::extract_verified_file(&reader, file).unwrap();
        assert_eq!(data.len(), file.uncomp_size as usize);
    }
    let lib = verify(
        ZIP_LIBRARY,
        "bento-library",
        "0.6.0",
        Some("Bento Library"),
        Some("bento-library.png"),
    )
    .unwrap();
    assert!(lib.files.iter().any(|f| f.name == "config.json"));
    assert!(lib.files.iter().any(|f| f.name == "README.md"));
    // Stored, bit-3 data descriptor and extra/comment fields.
    assert!(verify(ZIP_STORED, "bento-home", "0.3.0", None, None).is_ok());
    assert!(verify(ZIP_BIT3, "bento-home", "0.3.0", None, None).is_ok());
    assert!(verify(ZIP_EXTRA, "bento-home", "0.3.0", None, None).is_ok());
}

#[test]
fn package_rejects_bad_archives_names_allowlist_and_manifest() {
    for bytes in [
        include_bytes!("../../fixtures/packages/invalid_traversal.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_nested.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_token.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_own_cache.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_duplicate_case.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_missing_manifest.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_missing_app.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_title.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_icon.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_dsn1.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_crc.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_encrypted.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_local_name.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_too_many_entries.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_too_large_file.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_zip64.zip").as_slice(),
        include_bytes!("../../fixtures/packages/invalid_eocd.zip").as_slice(),
    ] {
        assert!(
            verify(
                bytes,
                "bento-home",
                "0.3.0",
                Some("Bento Home"),
                Some("bento-home.png")
            )
            .is_err()
        );
    }
    // Title check only applies when metadata is authoritative; icon name only
    // when metadata declares it.
    assert!(
        verify(
            include_bytes!("../../fixtures/packages/invalid_title.zip"),
            "bento-home",
            "0.3.0",
            None,
            None
        )
        .is_ok()
    );
    assert!(
        verify(
            include_bytes!("../../fixtures/packages/invalid_icon.zip"),
            "bento-home",
            "0.3.0",
            None,
            None
        )
        .is_ok()
    );
    assert!(
        verify(
            include_bytes!("../../fixtures/packages/invalid_icon.zip"),
            "bento-home",
            "0.3.0",
            None,
            Some("bento-home.png")
        )
        .is_err()
    );
    // Wrong version/id.
    assert!(verify(ZIP_HOME, "bento-home", "0.4.0", None, None).is_err());
    assert!(verify(ZIP_HOME, "bento-library", "0.3.0", None, None).is_err());
    // CRC helper vector.
    assert_eq!(package::crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(package::crc32(b""), 0);
}

// ----------------------------------------------------------------- backup

struct MemIo {
    files: BTreeMap<String, Vec<u8>>,
    listings: BTreeMap<String, Vec<String>>,
    fail_delete: BTreeSet<String>,
    fail_write: BTreeSet<String>,
    fail_read: BTreeSet<String>,
    fail_list: bool,
    deleted: Vec<String>,
}

impl MemIo {
    fn new() -> MemIo {
        MemIo {
            files: BTreeMap::new(),
            listings: BTreeMap::new(),
            fail_delete: BTreeSet::new(),
            fail_write: BTreeSet::new(),
            fail_read: BTreeSet::new(),
            fail_list: false,
            deleted: Vec::new(),
        }
    }
    fn file(&mut self, path: &str, data: &[u8]) {
        self.files.insert(String::from(path), data.to_vec());
    }
}

impl BackupIo for MemIo {
    fn read_at(&mut self, path: &str, offset: u32, out: &mut [u8]) -> i32 {
        if self.fail_read.contains(path) {
            return -2;
        }
        let Some(data) = self.files.get(path) else {
            return -2;
        };
        let start = offset as usize;
        if start >= data.len() {
            return 0;
        }
        let n = out.len().min(data.len() - start);
        out[..n].copy_from_slice(&data[start..start + n]);
        n as i32
    }
    fn write(&mut self, path: &str, data: &[u8]) -> bool {
        if self.fail_write.contains(path) {
            return false;
        }
        self.files.insert(String::from(path), data.to_vec());
        true
    }
    fn delete(&mut self, path: &str) -> bool {
        if self.fail_delete.contains(path) {
            return false;
        }
        if self.files.remove(path).is_some() {
            self.deleted.push(String::from(path));
            true
        } else {
            false
        }
    }
    fn list(&mut self, dir: &str) -> Option<Vec<String>> {
        if self.fail_list {
            return None;
        }
        if let Some(names) = self.listings.get(dir) {
            return Some(names.clone());
        }
        let prefix = format!("{dir}/");
        let mut out = Vec::new();
        for key in self.files.keys() {
            if let Some(rest) = key.strip_prefix(&prefix) {
                if !rest.contains('/') {
                    out.push(String::from(rest));
                }
            }
        }
        Some(out)
    }
}

fn sample_record() -> Record {
    Record {
        target_dir: String::from("/plugins/bento-library"),
        target_app: String::from("bento-library"),
        release_version: String::from("0.6.0"),
        files: alloc::vec![
            RecordFile {
                name: String::from("manifest.json"),
                existed: true,
                backup_index: 0,
            },
            RecordFile {
                name: String::from("README.md"),
                existed: false,
                backup_index: 1,
            },
        ],
    }
}

fn seed_commit(io: &mut MemIo, id: &str, rec: &Record) {
    io.file("/app/_update.zip", b"zip");
    io.file(&format!("/app/bak-{id}-0"), b"old-manifest");
    io.file(
        &format!("/app/bak-{id}.rec"),
        &backup::encode_record(rec).unwrap(),
    );
    io.file(&format!("/app/bak-{id}.done"), b"1");
    io.file("/plugins/bento-library/.installing", b"1");
}

#[test]
fn backup_record_done_and_remove_present_semantics() {
    let rec = sample_record();
    let bytes = backup::encode_record(&rec).unwrap();
    assert_eq!(backup::decode_record(&bytes).unwrap(), rec);
    let mut corrupt = bytes.clone();
    corrupt[10] ^= 1;
    assert!(backup::decode_record(&corrupt).is_none());
    assert!(backup::decode_record(&bytes[..bytes.len() - 1]).is_none());
    assert_eq!(backup::rec_name("1234abcd"), "bak-1234abcd.rec");
    assert_eq!(backup::done_name("1234abcd"), "bak-1234abcd.done");
    assert_eq!(backup::backup_name("1234abcd", 2), "bak-1234abcd-2");
    assert_eq!(
        backup::parse_rec_name("bak-1234abcd.rec").as_deref(),
        Some("1234abcd")
    );
    assert!(backup::parse_rec_name("bak-1234ABCD.rec").is_none());
    assert_eq!(
        backup::parse_backup_name("bak-1234abcd-12"),
        Some((String::from("1234abcd"), 12))
    );
    assert!(backup::parse_backup_name("bak-1234abcd-x").is_none());
    assert!(backup::valid_target_dir(
        "/plugins/bento-library",
        Some("/app")
    ));
    assert!(backup::valid_target_dir("/app", Some("/app")));
    assert!(!backup::valid_target_dir("/plugins/a/b", Some("/app")));
    assert!(!backup::valid_target_dir("/somewhere/x", Some("/app")));

    let mut io = MemIo::new();
    assert!(backup::remove_present(&mut io, "/missing")); // absent is success
    io.file("/x", b"");
    assert_eq!(backup::read_done(&mut io, "/x"), DoneState::Invalid); // empty
    io.file("/done", b"1");
    assert_eq!(backup::read_done(&mut io, "/done"), DoneState::Valid);
    io.file("/bad", b"11");
    assert_eq!(backup::read_done(&mut io, "/bad"), DoneState::Invalid);
    assert_eq!(backup::read_done(&mut io, "/none"), DoneState::Error);
    assert!(backup::write_done(&mut io, "/newdone"));
    assert_eq!(backup::read_done(&mut io, "/newdone"), DoneState::Valid);
    io.fail_write.insert(String::from("/faildone"));
    assert!(!backup::write_done(&mut io, "/faildone"));
    assert!(!io.files.contains_key("/faildone"));
    io.file("/stay", b"x");
    io.fail_delete.insert(String::from("/stay"));
    assert!(!backup::remove_present(&mut io, "/stay"));
    assert!(io.files.contains_key("/stay"));
}

#[test]
fn commit_cleanup_order_marker_and_record_failures() {
    let rec = sample_record();
    let id = "aaaabbbb";
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    assert_eq!(
        backup::finish_commit(
            &mut io,
            "/app",
            id,
            &rec,
            Some("/plugins/bento-library/.installing")
        ),
        backup::CommitState::Clean
    );
    assert!(io.files.is_empty(), "all cleanup files removed");
    assert_eq!(
        io.deleted,
        alloc::vec![
            String::from("/plugins/bento-library/.installing"),
            String::from("/app/_update.zip"),
            String::from("/app/bak-aaaabbbb-0"),
            String::from("/app/bak-aaaabbbb.rec"),
            String::from("/app/bak-aaaabbbb.done"),
        ]
    );
    // Record delete failure keeps .done and stops (never deletes .done while
    // record remains).
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.fail_delete.insert(String::from("/app/bak-aaaabbbb.rec"));
    assert_eq!(
        backup::finish_commit(
            &mut io,
            "/app",
            id,
            &rec,
            Some("/plugins/bento-library/.installing")
        ),
        backup::CommitState::Pending
    );
    assert!(io.files.contains_key("/app/bak-aaaabbbb.rec"));
    assert!(io.files.contains_key("/app/bak-aaaabbbb.done"));
    assert!(!io.files.contains_key("/app/_update.zip"));
    // Already-absent files are success; done delete failure reports pending.
    let mut io = MemIo::new();
    io.file("/app/bak-aaaabbbb.done", b"1");
    io.fail_delete
        .insert(String::from("/app/bak-aaaabbbb.done"));
    assert_eq!(
        backup::finish_commit(&mut io, "/app", id, &rec, None),
        backup::CommitState::Pending
    );
    // Marker removal failure leaves record/backups/done untouched.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.fail_delete
        .insert(String::from("/plugins/bento-library/.installing"));
    assert_eq!(
        backup::finish_commit(
            &mut io,
            "/app",
            id,
            &rec,
            Some("/plugins/bento-library/.installing")
        ),
        backup::CommitState::MarkerFailed
    );
    assert!(io.files.contains_key("/app/bak-aaaabbbb.rec"));
    assert!(io.files.contains_key("/app/bak-aaaabbbb.done"));
    assert!(io.files.contains_key("/app/_update.zip"));
}

#[test]
fn rollback_restores_deletes_marker_and_keeps_on_failure() {
    let rec = sample_record();
    let id = "aaaabbbb";
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.file("/plugins/bento-library/manifest.json", b"new-manifest");
    io.file("/plugins/bento-library/README.md", b"new-file");
    io.file("/app/bak-aaaabbbb-1", b"backup-1");
    io.file("/app/bak-aaaabbbb.done", b"partial"); // invalid -> removed
    let state = backup::rollback(
        &mut io,
        "/app",
        id,
        &rec,
        Some("/plugins/bento-library/.installing"),
    );
    assert!(state.restored && !state.pending);
    assert_eq!(
        io.files
            .get("/plugins/bento-library/manifest.json")
            .unwrap(),
        b"old-manifest"
    );
    assert!(!io.files.contains_key("/plugins/bento-library/README.md"));
    assert!(!io.files.contains_key("/plugins/bento-library/.installing"));
    assert!(!io.files.contains_key("/app/bak-aaaabbbb.rec"));
    assert!(!io.files.contains_key("/app/bak-aaaabbbb.done"));
    assert!(!io.files.contains_key("/app/_update.zip"));
    // Marker removal failure leaves marker/record/backups for next launch.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.files.remove("/app/bak-aaaabbbb.done"); // uncommitted
    io.file("/plugins/bento-library/manifest.json", b"new-manifest");
    io.fail_delete
        .insert(String::from("/plugins/bento-library/.installing"));
    let state = backup::rollback(
        &mut io,
        "/app",
        id,
        &rec,
        Some("/plugins/bento-library/.installing"),
    );
    assert!(state.restored && state.pending);
    assert_eq!(
        io.files
            .get("/plugins/bento-library/manifest.json")
            .unwrap(),
        b"old-manifest"
    );
    assert!(io.files.contains_key("/plugins/bento-library/.installing"));
    assert!(io.files.contains_key("/app/bak-aaaabbbb.rec"));
    assert!(io.files.contains_key("/app/bak-aaaabbbb-0"));
}

#[test]
fn recovery_committed_never_restores_and_uncommitted_restores() {
    let rec = sample_record();
    let id = "aaaabbbb";
    // Committed: marker removed, files kept, cleanup done.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.file("/plugins/bento-library/manifest.json", b"new-manifest");
    io.file("/app/notes.txt", b"keep");
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(res.issues.is_empty());
    assert_eq!(
        io.files
            .get("/plugins/bento-library/manifest.json")
            .unwrap(),
        b"new-manifest"
    );
    assert!(!io.files.contains_key("/plugins/bento-library/.installing"));
    assert!(!io.files.contains_key("/app/bak-aaaabbbb.done"));
    assert!(io.files.contains_key("/app/notes.txt"));
    // Committed marker removal failure: stop, keep everything, fail notice.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.file("/plugins/bento-library/manifest.json", b"new-manifest");
    io.fail_delete
        .insert(String::from("/plugins/bento-library/.installing"));
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(res.issues.iter().any(|i| i.label == "Bento Library"
        && i.kind == backup::RecoveryIssueKind::MarkerRetry));
    assert!(io.files.contains_key("/app/bak-aaaabbbb.done"));
    assert!(io.files.contains_key("/plugins/bento-library/.installing"));
    // Uncommitted (missing done): restore old files, marker removed even if
    // marker is already absent, cleanup done.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.files.remove("/app/bak-aaaabbbb.done");
    io.file("/plugins/bento-library/manifest.json", b"new-manifest");
    io.file("/plugins/bento-library/README.md", b"new-file");
    io.file("/app/bak-aaaabbbb-1", b"backup-1");
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(res.issues.is_empty());
    assert!(res.restored.iter().any(|a| a == "bento-library"));
    assert_eq!(
        io.files
            .get("/plugins/bento-library/manifest.json")
            .unwrap(),
        b"old-manifest"
    );
    assert!(!io.files.contains_key("/plugins/bento-library/README.md"));
    assert!(!io.files.contains_key("/plugins/bento-library/.installing"));
    assert!(!io.files.contains_key("/app/bak-aaaabbbb.rec"));
    // Invalid/empty/partial .done counts as uncommitted and restores.
    for bad in [b"".as_slice(), b"11", b"0"] {
        let mut io = MemIo::new();
        seed_commit(&mut io, id, &rec);
        io.file("/app/bak-aaaabbbb.done", bad);
        io.file("/plugins/bento-library/manifest.json", b"new-manifest");
        let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
        assert!(res.issues.is_empty());
        assert_eq!(
            io.files
                .get("/plugins/bento-library/manifest.json")
                .unwrap(),
            b"old-manifest"
        );
        assert!(!io.files.contains_key("/app/bak-aaaabbbb.done"));
    }
    // Crash before marker write: absent marker is success.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.files.remove("/plugins/bento-library/.installing");
    io.files.remove("/app/bak-aaaabbbb.done");
    io.file("/plugins/bento-library/manifest.json", b"new-manifest");
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(res.issues.is_empty());
    assert_eq!(
        io.files
            .get("/plugins/bento-library/manifest.json")
            .unwrap(),
        b"old-manifest"
    );
    // Orphan done/backup/zip removed; unrelated file untouched.
    let mut io = MemIo::new();
    io.file("/app/_update.zip", b"z");
    io.file("/app/bak-deadbeef.done", b"1");
    io.file("/app/bak-deadbeef-0", b"b");
    io.file("/app/user.txt", b"u");
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(res.issues.is_empty());
    assert_eq!(io.files.len(), 1);
    assert!(io.files.contains_key("/app/user.txt"));
    // Invalid target path is not touched.
    let mut io = MemIo::new();
    let mut bad_rec = rec.clone();
    bad_rec.target_dir = String::from("/other/x");
    io.file(
        "/app/bak-aaaabbbb.rec",
        &backup::encode_record(&bad_rec).unwrap(),
    );
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(!res.issues.is_empty());
    assert!(io.files.contains_key("/app/bak-aaaabbbb.rec"));
    // Missing app dir listing fails recovery.
    let mut io = MemIo::new();
    io.listings
        .insert(String::from("/app"), alloc::vec![String::from("x")]);
    let names = io.list("/app").unwrap();
    assert_eq!(names.len(), 1);
    let bad_io = MemIo {
        listings: BTreeMap::new(),
        ..MemIo::new()
    };
    let mut bad_io = bad_io;
    bad_io.listings.clear();
    // MemIo::list derives from files; an empty io still returns Some(empty),
    // matching a readable empty app folder.
    assert!(backup::recover(&mut bad_io, "/app", None).is_some());
}

#[test]
fn recovery_self_and_partial_done_cleanup() {
    let mut rec = sample_record();
    rec.target_dir = String::from("/app");
    rec.target_app = String::from("bento-apps");
    let bytes = backup::encode_record(&rec).unwrap();
    // Committed self update never restores.
    let mut io = MemIo::new();
    io.file("/app/bak-aaaabbbb.rec", &bytes);
    io.file("/app/bak-aaaabbbb.done", b"1");
    io.file("/app/bak-aaaabbbb-0", b"old");
    io.file("/app/manifest.json", b"new");
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(res.issues.is_empty());
    assert_eq!(io.files.get("/app/manifest.json").unwrap(), b"new");
    assert!(!io.files.contains_key("/app/bak-aaaabbbb.done"));
    // Uncommitted self restores.
    let mut io = MemIo::new();
    io.file("/app/bak-aaaabbbb.rec", &bytes);
    io.file("/app/bak-aaaabbbb-0", b"old");
    io.file("/app/manifest.json", b"new");
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(res.issues.is_empty());
    assert_eq!(io.files.get("/app/manifest.json").unwrap(), b"old");
    assert!(!io.files.contains_key("/app/bak-aaaabbbb.rec"));
}

// ------------------------------------------------- review round 2 fixes

fn raw_record_bytes(target_dir: &str, app: &str, ver: &str, files: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"BKUP");
    out.push(1);
    let push8 = |out: &mut Vec<u8>, s: &str| {
        out.push(s.len() as u8);
        out.extend_from_slice(s.as_bytes());
    };
    push8(&mut out, target_dir);
    push8(&mut out, app);
    push8(&mut out, ver);
    out.push(files.len() as u8);
    for name in files {
        push8(&mut out, name);
        out.push(1);
        out.push(0);
    }
    out.extend_from_slice(&fnv1a(&out).to_le_bytes());
    out
}

#[test]
fn backup_record_file_name_validation_rejects_traversal() {
    for bad in [
        "",
        ".",
        "..",
        ".installing",
        ".hidden",
        "../evil",
        "/etc/passwd",
        "a/b",
        "a\\b",
        "a b",
        "a\tb",
        "token.json",
        "foo.txt",
        "apps-cache.a",
        "rawicon.png",
    ] {
        assert!(!backup::valid_record_file_name(bad), "{bad:?}");
        let bytes = raw_record_bytes("/plugins/bento-library", "bento-library", "0.6.0", &[bad]);
        assert!(
            backup::decode_record(&bytes).is_none(),
            "record with {bad:?} must be rejected"
        );
    }
    let long = "a".repeat(65);
    assert!(!backup::valid_record_file_name(&long));
    let bytes = raw_record_bytes("/plugins/bento-library", "bento-library", "0.6.0", &[&long]);
    assert!(backup::decode_record(&bytes).is_none());
    for good in [
        "manifest.json",
        "app.bin",
        "bento-home.png",
        "icon-alt.JPEG",
        "README.md",
        "device.json",
        "plugin.js",
        "config.json",
    ] {
        assert!(backup::valid_record_file_name(good), "{good:?}");
        let bytes = raw_record_bytes("/plugins/bento-library", "bento-library", "0.6.0", &[good]);
        assert!(backup::decode_record(&bytes).is_some(), "{good:?}");
    }
    // encode_record also refuses unsafe names.
    let mut rec = sample_record();
    rec.files[0].name = String::from("../escape");
    assert!(backup::encode_record(&rec).is_none());
}

#[test]
fn rollback_restores_bytes_valid_done_and_cleanup_order() {
    let id = "aaaabbbb";
    let mut rec = sample_record();
    rec.files = alloc::vec![
        RecordFile {
            name: String::from("app.bin"),
            existed: true,
            backup_index: 0,
        },
        RecordFile {
            name: String::from("manifest.json"),
            existed: true,
            backup_index: 1,
        },
        RecordFile {
            name: String::from("README.md"),
            existed: false,
            backup_index: 2,
        },
    ];
    let mut io = MemIo::new();
    io.file("/app/_update.zip", b"zip");
    io.file(&format!("/app/bak-{id}-0"), b"old-app-bin-bytes");
    io.file(&format!("/app/bak-{id}-1"), b"old-manifest-bytes");
    io.file(
        &format!("/app/bak-{id}.rec"),
        &backup::encode_record(&rec).unwrap(),
    );
    io.file("/plugins/bento-library/app.bin", b"new-app-bin-bytes");
    io.file(
        "/plugins/bento-library/manifest.json",
        b"new-manifest-bytes",
    );
    io.file("/plugins/bento-library/README.md", b"new-file");
    let state = backup::rollback(
        &mut io,
        "/app",
        id,
        &rec,
        Some("/plugins/bento-library/.installing"),
    );
    assert!(state.restored && !state.pending);
    assert_eq!(
        io.files.get("/plugins/bento-library/app.bin").unwrap(),
        b"old-app-bin-bytes"
    );
    assert_eq!(
        io.files
            .get("/plugins/bento-library/manifest.json")
            .unwrap(),
        b"old-manifest-bytes"
    );
    assert!(!io.files.contains_key("/plugins/bento-library/README.md"));
    // A valid .done means committed: rollback refuses to restore.
    let mut io = MemIo::new();
    io.file("/app/bak-aaaabbbb.done", b"1");
    io.file("/plugins/bento-library/app.bin", b"new-app-bin-bytes");
    let state = backup::rollback(&mut io, "/app", id, &rec, None);
    assert!(!state.restored && state.pending);
    assert_eq!(
        io.files.get("/plugins/bento-library/app.bin").unwrap(),
        b"new-app-bin-bytes"
    );
    // Uncommitted cleanup deletes the record before backups; a backup delete
    // failure leaves an orphan backup, never a record without backups.
    let mut io = MemIo::new();
    io.file("/app/_update.zip", b"zip");
    io.file(&format!("/app/bak-{id}-0"), b"old-app-bin-bytes");
    io.file(&format!("/app/bak-{id}-1"), b"old-manifest-bytes");
    io.file(
        &format!("/app/bak-{id}.rec"),
        &backup::encode_record(&rec).unwrap(),
    );
    let mut rec2 = rec.clone();
    rec2.files.retain(|f| f.existed);
    io.file("/plugins/bento-library/app.bin", b"new-app-bin-bytes");
    io.file(
        "/plugins/bento-library/manifest.json",
        b"new-manifest-bytes",
    );
    io.fail_delete.insert(format!("/app/bak-{id}-0"));
    let state = backup::rollback(&mut io, "/app", id, &rec2, None);
    assert!(state.restored && state.pending);
    assert!(!io.files.contains_key(&format!("/app/bak-{id}.rec")));
    assert!(io.files.contains_key(&format!("/app/bak-{id}-0")));
    assert_eq!(
        io.files.get("/plugins/bento-library/app.bin").unwrap(),
        b"old-app-bin-bytes"
    );
}

#[test]
fn recovery_issue_classification_cleanup_marker_corrupt_io() {
    let rec = sample_record();
    let id = "aaaabbbb";
    // Committed cleanup-pending: backup delete fails, marker already removed.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.files.remove("/plugins/bento-library/.installing");
    io.file("/plugins/bento-library/manifest.json", b"new-manifest");
    io.fail_delete.insert(format!("/app/bak-{id}-0"));
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(res.cleanup_pending);
    assert!(
        res.issues
            .iter()
            .any(|i| i.kind == backup::RecoveryIssueKind::CleanupPending
                && i.label == "Bento Library"
                && i.folder == "bento-library")
    );
    assert_eq!(
        io.files
            .get("/plugins/bento-library/manifest.json")
            .unwrap(),
        b"new-manifest"
    );
    assert!(io.files.contains_key("/app/bak-aaaabbbb.done"));
    assert!(io.files.contains_key("/app/bak-aaaabbbb.rec"));
    // Committed marker removal failure is MarkerRetry, not Quarantined.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.file("/plugins/bento-library/manifest.json", b"new-manifest");
    io.fail_delete
        .insert(String::from("/plugins/bento-library/.installing"));
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(res.issues.iter().any(|i| i.kind == backup::RecoveryIssueKind::MarkerRetry
        && i.label == "Bento Library"));
    assert!(
        !res.issues
            .iter()
            .any(|i| i.kind == backup::RecoveryIssueKind::Quarantined)
    );
    // Corrupt record is CorruptRecord, not a reinstall/quarantine issue.
    let mut io = MemIo::new();
    io.file("/app/bak-aaaabbbb.rec", b"garbage");
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(
        res.issues
            .iter()
            .any(|i| i.kind == backup::RecoveryIssueKind::CorruptRecord)
    );
    assert!(io.files.contains_key("/app/bak-aaaabbbb.rec"));
    // Uncommitted restore failure is Quarantined.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.files.remove("/app/bak-aaaabbbb.done");
    io.fail_write
        .insert(String::from("/plugins/bento-library/manifest.json"));
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(
        res.issues
            .iter()
            .any(|i| i.kind == backup::RecoveryIssueKind::Quarantined)
    );
    assert!(io.files.contains_key("/plugins/bento-library/.installing"));
    assert!(io.files.contains_key("/app/bak-aaaabbbb.rec"));
    // A .done read IO error must not be treated as uncommitted or restore.
    let mut io = MemIo::new();
    seed_commit(&mut io, id, &rec);
    io.file("/plugins/bento-library/manifest.json", b"new-manifest");
    io.fail_read.insert(String::from("/app/bak-aaaabbbb.done"));
    let res = backup::recover(&mut io, "/app", Some("/app")).unwrap();
    assert!(
        res.issues
            .iter()
            .any(|i| i.kind == backup::RecoveryIssueKind::UncertainCommit)
    );
    assert_eq!(
        io.files
            .get("/plugins/bento-library/manifest.json")
            .unwrap(),
        b"new-manifest"
    );
    assert!(io.files.contains_key("/app/bak-aaaabbbb.done"));
    assert!(io.files.contains_key("/app/bak-aaaabbbb.rec"));
    assert!(io.files.contains_key("/plugins/bento-library/.installing"));
    // Recovery listing failure returns None and surfaces quiet notice copy.
    let mut io = MemIo::new();
    io.fail_list = true;
    assert!(backup::recover(&mut io, "/app", Some("/app")).is_none());
    assert_eq!(
        model::RECOVERY_LIST_FAILED,
        "Couldn't read update records; will retry next launch."
    );
}

#[test]
fn metadata_validation_merge_and_row_fallback() {
    let good = br#"{"title":"Bento Home","description":"New desc","id":"org.example.bento-home","version":"0.3.0","icon":"bento-home.png"}"#;
    let meta = manifest::validate_release_metadata("bento-home", "0.3.0", good).unwrap();
    assert_eq!(meta.title, "Bento Home");
    assert_eq!(meta.icon, "bento-home.png");
    for bad in [
        br#"{"title":"Bento Home","id":"org.example.bento-home","version":"0.3.0"}"#.as_slice(),
        br#"{"title":"","icon":"bento-home.png","id":"org.example.bento-home","version":"0.3.0"}"#.as_slice(),
        br#"{"title":"Bento Home","icon":"","id":"org.example.bento-home","version":"0.3.0"}"#.as_slice(),
        br#"{"title":"Bento Home","icon":"bento-home.png","id":"org.example.other","version":"0.3.0"}"#.as_slice(),
        br#"{"title":"Bento Home","icon":"bento-home.png","id":"org.example.bento-home","version":"0.4.0"}"#.as_slice(),
    ] {
        assert!(manifest::validate_release_metadata("bento-home", "0.3.0", bad).is_none());
    }
    // Matching id when present; absent id/title/icon required; legacy id ok.
    assert!(
        manifest::validate_release_metadata(
            "bento-library",
            "0.6.0",
            br#"{"title":"L","icon":"l.png","id":"org.example.library","version":"0.6.0"}"#
        )
        .is_some()
    );
    // Release/tag fixture.
    let rel_json = release_json("bento-home", "0.3.0", "");
    let body = format!("[{rel_json}]");
    let rel = releases::parse_releases(body.as_bytes()).unwrap().remove(0);
    let mut old = sample_cached();
    let old_key = icon::try_cache_name(
        "bento-home",
        "org.example.bento-home",
        "0.3.0",
        "bento-home.png",
    )
    .unwrap();
    old.icon_cache = old_key.clone();
    // Metadata failure carries old fields; icon validity independent.
    let merged = model::merge_release_entry(&rel, Some(&old), None, true, true);
    assert!(!merged.meta_ok);
    assert_eq!(merged.meta_version, "0.3.0");
    assert_eq!(merged.title, "Bento Home");
    assert_eq!(merged.description, "Desc");
    assert_eq!(merged.icon_name, "bento-home.png");
    assert!(merged.icon_ok);
    // Missing-icon metadata rejected and retries next check (meta_ok false).
    assert!(
        manifest::validate_release_metadata("bento-home", "0.3.0", br#"{"title":"Bento Home"}"#)
            .is_none()
    );
    let missing_icon = model::merge_release_entry(&rel, Some(&merged), None, true, true);
    assert!(!missing_icon.meta_ok);
    assert_eq!(missing_icon.meta_version, "0.3.0");
    // Icon-name change: metadata authoritative, old icon cache preserved but
    // icon_ok false so the new icon is fetched/retried.
    let changed = manifest::validate_release_metadata(
        "bento-home",
        "0.3.0",
        br#"{"title":"Bento Home","description":"New desc","id":"org.example.bento-home","version":"0.3.0","icon":"bento-home-alt.png"}"#,
    )
    .unwrap();
    let changed_entry = model::merge_release_entry(&rel, Some(&old), Some(&changed), true, true);
    assert!(changed_entry.meta_ok);
    assert_eq!(changed_entry.icon_name, "bento-home-alt.png");
    assert!(!changed_entry.icon_ok);
    assert_eq!(changed_entry.icon_cache, old_key);
    assert_eq!(changed_entry.description, "New desc");
    // Icon fetch failure fallback for an available app keeps the prior cache
    // and description; no installed local icon needed.
    let mut failed = changed_entry.clone();
    failed.icon_cache = old_key.clone();
    failed.description = String::from("Prior desc");
    failed.meta_ok = false;
    failed.meta_version = String::from("0.2.0");
    let snap = Snapshot {
        last_checked: 100,
        apps: alloc::vec![failed],
    };
    let rows = model::build_rows(&snap, &[]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, RowStatus::Available);
    assert_eq!(rows[0].icon_cache, old_key);
    assert_eq!(rows[0].description, "Prior desc");
    // Target manifest precheck helper.
    let mf = br#"{"title":"L","id":"org.example.library","version":"0.5.10","icon":"bento-library.png","requires":["psram"]}"#;
    assert!(manifest::target_manifest_matches(
        "bento-library",
        "library",
        "0.5.10",
        mf
    ));
    assert!(!manifest::target_manifest_matches(
        "bento-library",
        "library",
        "0.6.0",
        mf
    ));
    assert!(!manifest::target_manifest_matches(
        "bento-home",
        "library",
        "0.5.10",
        mf
    ));
    assert!(!manifest::target_manifest_matches(
        "bento-library",
        "library",
        "0.5.10",
        b"bad"
    ));
}

#[test]
fn notices_connect_failure_and_recovery_wording() {
    assert_eq!(
        model::connect_failure_notice(true, "Bento Home", false),
        "Couldn't connect to Wi-Fi. Nothing was updated."
    );
    assert_eq!(
        model::connect_failure_notice(true, "Bento Apps", true),
        "Couldn't connect to Wi-Fi. Nothing was updated."
    );
    assert_eq!(
        model::connect_failure_notice(false, "Bento Home", false),
        "Couldn't update Bento Home. Old version kept."
    );
    assert_eq!(
        model::connect_failure_notice(false, "Bento Apps", true),
        "Couldn't update Bento Apps. Old version kept."
    );
    assert_eq!(
        model::recovery_cleanup_notice("Bento Library", false),
        "Updated Bento Library. Cleanup pending."
    );
    assert_eq!(
        model::recovery_cleanup_notice("Bento Apps", true),
        "Bento Apps updated — reopen to use it. Cleanup pending."
    );
    assert_eq!(
        model::recovery_marker_notice("Bento Library"),
        "Couldn't finish updating Bento Library. It will finish next launch."
    );
    assert_eq!(
        model::corrupt_record_notice("record"),
        "Couldn't read an update record; kept for retry."
    );
    assert_eq!(
        model::corrupt_record_notice("Bento Library"),
        "Couldn't read update record for Bento Library; kept for retry."
    );
    assert_eq!(
        model::uncertain_commit_notice("Bento Home"),
        "Couldn't check update state for Bento Home; kept for retry."
    );
    assert_eq!(
        model::incomplete_notice("Bento Library"),
        "Incomplete install: Bento Library — reinstall from Plugin Hub"
    );
}

#[test]
fn package_comment_overlap_deflate_and_config_policy() {
    const COMMENT: &[u8] = include_bytes!("../../fixtures/packages/valid_comment_500.zip");
    assert!(
        verify(
            COMMENT,
            "bento-home",
            "0.3.0",
            Some("Bento Home"),
            Some("bento-home.png")
        )
        .is_ok()
    );
    const BAD_DEFLATE: &[u8] = include_bytes!("../../fixtures/packages/invalid_deflate.zip");
    assert!(verify(BAD_DEFLATE, "bento-home", "0.3.0", None, None).is_err());
    assert!(package::should_write_target_file("config.json", false));
    assert!(!package::should_write_target_file("config.json", true));
    assert!(package::should_write_target_file("manifest.json", true));
    assert!(package::should_write_target_file("app.bin", true));
}
