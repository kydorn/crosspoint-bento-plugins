//! Integration-level checks across the pure modules.

use crate::adapter::{CacheIo, load_home_data};
use crate::entries::*;
use crate::layout::{MODULE_LIBRARY, MODULE_STATS};
use crate::settings::*;

#[test]
fn settings_merge_roundtrip_preserves_hidden_order() {
    let mut discovery = crate::discovery::Discovery::default();
    let plugin = crate::discovery::PluginCandidate {
        folder: alloc::string::String::from("sketchpad"),
        dir: alloc::string::String::from("/plugins/sketchpad"),
        label: alloc::string::String::from("Sketchpad"),
        id_string: alloc::string::String::from("sketchpad"),
        id_hash: crate::discovery::id_hash("sketchpad"),
        manifest_id: alloc::string::String::new(),
        version: alloc::string::String::new(),
        icon_name: alloc::string::String::new(),
        icon_src: None,
        icon_cache: None,
        kind: crate::discovery::PluginKind::App,
    };
    discovery.plugins.push(plugin);
    let merged = merge_entries(&discovery, None);
    let record = Record {
        seq: 1,
        modules: MODULE_STATS | MODULE_LIBRARY,
        shelf_tab: 0,
        module_order: MODULE_ORDER_DEFAULT_BYTE,
        hero: HeroSettings::default(),
        shortcuts_boxed: false,
        entries: flags_from_entries(&merged.entries),
    };
    let bytes = encode(&record);
    let decoded = decode(&bytes).unwrap();
    let again = merge_entries(&discovery, Some(&decoded.entries));
    assert_eq!(
        again
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<alloc::vec::Vec<_>>(),
        merged
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<alloc::vec::Vec<_>>()
    );
    assert_eq!(decoded.modules, MODULE_STATS | MODULE_LIBRARY);
    assert!(decoded.modules & 0x08 == 0);
    assert_eq!(decoded.hero, HeroSettings::default());
    assert_eq!(decoded.module_order, MODULE_ORDER_DEFAULT_BYTE);
    assert!(!decoded.shortcuts_boxed);
}

#[test]
fn adapter_defaults_are_honest_without_storage() {
    struct Empty;
    impl CacheIo for Empty {
        fn read_at(&mut self, _: &str, _: u32, _: &mut [u8]) -> i32 {
            -2
        }
        fn probe_file(&mut self, _: &str) -> bool {
            false
        }
        fn book_progress(&mut self, _: &str) -> i32 {
            -1
        }
        fn load_recents(&mut self, _: &mut [u8]) -> i32 {
            -2
        }
    }
    let data = load_home_data(&mut Empty, false);
    assert!(data.current.is_none());
    assert!(data.degraded);
    assert!(data.shelves.recent.is_empty());
    assert!(data.shelves.pinned.is_empty());
    assert!(data.shelves.added.is_empty());
}

#[test]
fn settings_corrupt_and_flags_sanitize() {
    let record = Record {
        seq: 9,
        modules: 0xff,
        shelf_tab: 0,
        module_order: 0xff,
        hero: HeroSettings::default(),
        shortcuts_boxed: false,
        entries: alloc::vec![EntryFlag {
            id_hash: 0xabcd,
            visible: true
        }],
    };
    let bytes = encode(&record);
    assert_eq!(bytes[4], VERSION);
    assert_eq!(bytes[9], 0x0e);
    let decoded = decode(&bytes).unwrap();
    assert_eq!(decoded.modules, MODULE_STATS | MODULE_LIBRARY);
    assert_eq!(decoded.module_order, MODULE_ORDER_DEFAULT_BYTE);
    for bad in [
        {
            let mut b = bytes.clone();
            b[0] = b'X';
            b
        },
        {
            let mut b = bytes.clone();
            b[4] = 4;
            b
        },
        {
            let mut b = bytes.clone();
            b[10] = 49;
            b
        },
        {
            let mut b = bytes.clone();
            b.pop();
            b
        },
        {
            let mut b = bytes.clone();
            let last = b.len() - 1;
            b[last] ^= 0x80;
            b
        },
    ] {
        assert!(decode(&bad).is_none());
    }
    assert_eq!(select(None, None), None);
    assert_eq!(decode(&bytes[..15]), None);
}

#[test]
fn reading_log_error_paths_through_read_log() {
    use dessen_data::reading::{LogLoad, read_log};
    assert_eq!(
        read_log(&mut |offset, _| if offset == 0 { -2 } else { 0 }, None),
        LogLoad::Empty
    );
    assert_eq!(
        read_log(&mut |offset, _| if offset == 0 { -4 } else { 0 }, None),
        LogLoad::Unavailable
    );
    assert_eq!(read_log(&mut |_, _| -2, None), LogLoad::Empty);
    let line = b"{\"doc\":\"a\",\"start\":1763974800,\"secs\":60,\"tz\":0,\"from\":0,\"to\":10}\n";
    let mut sent = false;
    let load = read_log(
        &mut |offset, out| {
            if offset == 0 && !sent {
                sent = true;
                out[..line.len()].copy_from_slice(line);
                line.len() as i32
            } else {
                -2
            }
        },
        Some(20_416),
    );
    assert!(matches!(load, LogLoad::Unavailable));
}

#[test]
fn snapshot_roundtrip_canonical_hash_and_changes() {
    use crate::adapter::{CurrentBook, HomeData, ShelfRow, Shelves};
    use crate::discovery::{Discovery, PluginCandidate, PluginKind};
    use crate::snapshot::{self, CachedStats};
    use dessen_data::library::ProgressMark;

    let candidate = PluginCandidate {
        folder: alloc::string::String::from("library"),
        dir: alloc::string::String::from("/plugins/library"),
        label: alloc::string::String::from("Library"),
        id_string: alloc::string::String::from("library"),
        id_hash: crate::discovery::id_hash("library"),
        manifest_id: alloc::string::String::from("org.example.library"),
        version: alloc::string::String::from("0.4.0"),
        icon_name: alloc::string::String::from("library.png"),
        icon_src: Some(alloc::string::String::from("/plugins/library/library.png")),
        icon_cache: Some(alloc::string::String::from("ic-0123456789abcdef.bmp")),
        kind: PluginKind::App,
    };
    let discovery = Discovery {
        library: Some(candidate.clone()),
        reading_stats: Some(candidate.clone()),
        plugins: alloc::vec![candidate],
        truncated: true,
    };
    let row = ShelfRow {
        path: alloc::string::String::from("/books/the-glass-tide.epub"),
        title: alloc::string::String::from("The Glass Tide"),
        author: alloc::string::String::from("Rowan Hale"),
        series: alloc::string::String::from("#2 · Tidefall"),
        badge: alloc::string::String::from("37%"),
        mark: ProgressMark::Percent,
    };
    let data = HomeData {
        current: Some(CurrentBook {
            path: row.path.clone(),
            title: row.title.clone(),
            author: row.author.clone(),
            series: alloc::string::String::from("#2 · Tidefall"),
            percent: 37,
        }),
        shelves: Shelves {
            added: alloc::vec![row.clone()],
            recent: alloc::vec![row.clone()],
            pinned: alloc::vec![row],
            library_ready: true,
        },
        degraded: false,
    };
    let stats = CachedStats::Ready {
        streak: 4,
        minutes_today: 45,
        week_minutes: 45,
    };
    let bytes = snapshot::encode(&discovery, &data, stats, true).unwrap();
    let decoded = snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded.data, data);
    assert_eq!(decoded.stats, stats);
    assert!(decoded.stats_loaded);
    assert!(decoded.discovery.truncated);
    let lib = decoded.discovery.library.as_ref().unwrap();
    assert_eq!(lib.dir, "/plugins/library");
    assert_eq!(lib.label, "Library");
    assert_eq!(lib.id_hash, crate::discovery::id_hash("library"));
    assert_eq!(lib.icon_cache.as_deref(), Some("ic-0123456789abcdef.bmp"));
    // Unused manifest-only fields are not part of the cached projection;
    // re-encoding decoded state produces identical bytes (equal hash ->
    // no repaint for unchanged fresh sources).
    let again = snapshot::encode(
        &decoded.discovery,
        &decoded.data,
        decoded.stats,
        decoded.stats_loaded,
    )
    .unwrap();
    assert_eq!(again, bytes);
    assert_eq!(snapshot::fingerprint(&again), snapshot::fingerprint(&bytes));

    let mut changed = data;
    changed.current.as_mut().unwrap().percent = 38;
    let changed_bytes = snapshot::encode(&discovery, &changed, stats, true).unwrap();
    assert_ne!(
        snapshot::fingerprint(&changed_bytes),
        snapshot::fingerprint(&bytes)
    );
}

#[test]
fn snapshot_rejects_corrupt_version_checksum_and_overlimit_bytes() {
    use crate::adapter::{CurrentBook, HomeData};
    use crate::discovery::{Discovery, PluginCandidate};
    use crate::snapshot::{self, CachedStats};

    let discovery = Discovery::default();
    let data = HomeData {
        current: Some(CurrentBook {
            path: alloc::string::String::from("/books/a.epub"),
            title: alloc::string::String::from("A"),
            author: alloc::string::String::from("B"),
            series: alloc::string::String::new(),
            percent: 12,
        }),
        ..HomeData::default()
    };
    let bytes = snapshot::encode(&discovery, &data, CachedStats::Empty, true).unwrap();
    assert!(snapshot::decode(&bytes).is_some());
    for bad in [
        {
            let mut b = bytes.clone();
            b[0] = b'X';
            b
        },
        {
            let mut b = bytes.clone();
            b[4] = 2;
            b
        },
        {
            let mut b = bytes.clone();
            let last = b.len() - 1;
            b[last] ^= 0x80;
            b
        },
        {
            let mut b = bytes.clone();
            b.pop();
            b
        },
        {
            let mut b = bytes.clone();
            b.push(0);
            b
        },
        alloc::vec![0u8; snapshot::MAX_SNAPSHOT_BYTES + 1],
    ] {
        assert!(snapshot::decode(&bad).is_none());
    }

    // A state whose encoded projection exceeds the bound is not cached.
    let mut many = Discovery::default();
    let mut big = alloc::string::String::new();
    for _ in 0..400 {
        big.push('x');
    }
    for i in 0..crate::discovery::MAX_PLUGIN_CANDIDATES {
        many.plugins.push(PluginCandidate {
            folder: alloc::string::String::new(),
            dir: big.clone(),
            label: big.clone(),
            id_string: big.clone(),
            id_hash: i as u64,
            manifest_id: alloc::string::String::new(),
            version: alloc::string::String::new(),
            icon_name: alloc::string::String::new(),
            icon_src: Some(big.clone()),
            icon_cache: Some(big.clone()),
            kind: crate::discovery::PluginKind::App,
        });
    }
    assert!(snapshot::encode(&many, &HomeData::default(), CachedStats::Loading, false).is_none());
    let mut too_long = alloc::string::String::new();
    for _ in 0..=snapshot::MAX_STRING_BYTES {
        too_long.push('y');
    }
    let long_data = HomeData {
        current: Some(CurrentBook {
            path: too_long,
            title: alloc::string::String::new(),
            author: alloc::string::String::new(),
            series: alloc::string::String::new(),
            percent: 0,
        }),
        ..HomeData::default()
    };
    assert!(snapshot::encode(&discovery, &long_data, CachedStats::Empty, true).is_none());
}
