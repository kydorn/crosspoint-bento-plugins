//! Integration-level checks across the pure modules.

use crate::adapter::{CacheIo, load_home_data};
use crate::entries::*;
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
        modules: 5,
        shelf_tab: 0,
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
    assert_eq!(decoded.modules, 5);
    assert!(decoded.modules & 0x08 == 0);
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
        entries: alloc::vec![EntryFlag {
            id_hash: 0xabcd,
            visible: true
        }],
    };
    let bytes = encode(&record);
    assert_eq!(bytes[4], VERSION);
    assert_eq!(bytes[9], 0x0f);
    let decoded = decode(&bytes).unwrap();
    assert_eq!(decoded.modules, 7);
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
