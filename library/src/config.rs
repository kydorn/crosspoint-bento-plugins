//! The app's own settings: which tabs are visible, the active tab, each tab's
//! sort direction and whether the groups are collapsed. Stored as one short
//! line in the app's folder (`dsn_fs_app_dir()/settings`).
//!
//! Pure byte parsing and mask rules: the unit tests run them on the computer.

use alloc::string::String;

/// The declared app heap (`xpui_dessen::heap!`). The SD scan keeps a
/// 48 KiB directory-listing buffer, a 12.8 KiB catalogue shard buffer and the
/// bounded EPUB OPF buffers live at once; sorted orders are built one at a
/// time from compact 8-byte prefixes and a 64-bit full-key hash.
pub const APP_HEAP_BYTES: usize = 163_840;

pub const TAB_RECENT: u8 = 0;
pub const TAB_TITLE: u8 = 1;
pub const TAB_AUTHOR: u8 = 2;
pub const TAB_SERIES: u8 = 3;
pub const TAB_COUNT: usize = 4;

pub const ALL_TABS: u8 = 0x0F;
/// Recent, Title and Author visible; Series hidden, as in the firmware.
pub const DEFAULT_VISIBLE: u8 = 0x07;
/// One bit per tab, set = descending. Recent starts newest first.
pub const DEFAULT_DESCENDING: u8 = 0x01;

const CONFIG_MAGIC: &str = "v1";

pub fn tab_label(tab: u8) -> &'static str {
    match tab {
        TAB_TITLE => "Title",
        TAB_AUTHOR => "Author",
        TAB_SERIES => "Series",
        _ => "Recent",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// One bit per tab in the fixed Recent/Title/Author/Series order.
    pub visible: u8,
    /// Stable tab id (0..4), not a slot among the visible tabs.
    pub active: u8,
    /// One bit per tab: set = descending.
    pub descending: u8,
    /// Whether the grouped tabs are collapsed to their headings.
    pub collapsed: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            visible: DEFAULT_VISIBLE,
            active: TAB_RECENT,
            descending: DEFAULT_DESCENDING,
            collapsed: false,
        }
    }
}

impl Config {
    /// A non-empty mask, at most four bits.
    pub fn sanitize_mask(mask: u8) -> u8 {
        let visible = mask & ALL_TABS;
        if visible == 0 {
            DEFAULT_VISIBLE
        } else {
            visible
        }
    }

    /// The visible tab ids in fixed order, and how many there are. `mask`
    /// must already be sanitized.
    pub fn visible_ids(mask: u8) -> ([u8; TAB_COUNT], usize) {
        let mut ids = [0u8; TAB_COUNT];
        let mut count = 0;
        for id in 0..TAB_COUNT as u8 {
            if (mask & (1 << id)) != 0 {
                ids[count] = id;
                count += 1;
            }
        }
        (ids, count)
    }

    /// Normalises the loaded values in place.
    pub fn sanitize(&mut self) {
        self.visible = Self::sanitize_mask(self.visible);
        self.descending &= ALL_TABS;
        if self.active >= TAB_COUNT as u8 || (self.visible & (1 << self.active)) == 0 {
            self.active = Self::visible_ids(self.visible).0[0];
        }
        if self.active == TAB_RECENT {
            self.collapsed = false;
        }
    }

    /// Parses the stored line, e.g. `v1 7 0 1 0`; `None` for anything else.
    pub fn parse(bytes: &[u8]) -> Option<Config> {
        let text = core::str::from_utf8(bytes).ok()?;
        let mut words = text.split_whitespace();
        if words.next()? != CONFIG_MAGIC {
            return None;
        }
        let visible = parse_u8(words.next()?)?;
        let active = parse_u8(words.next()?)?;
        let descending = parse_u8(words.next()?)?;
        let collapsed = match words.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        if words.next().is_some() {
            return None;
        }
        let mut config = Config {
            visible,
            active,
            descending,
            collapsed,
        };
        config.sanitize();
        Some(config)
    }

    pub fn encode(&self) -> String {
        let mut out = String::with_capacity(16);
        out.push_str(CONFIG_MAGIC);
        out.push(' ');
        push_u8(&mut out, self.visible);
        out.push(' ');
        push_u8(&mut out, self.active);
        out.push(' ');
        push_u8(&mut out, self.descending);
        out.push(' ');
        out.push(if self.collapsed { '1' } else { '0' });
        out.push('\n');
        out
    }

    /// The picker's rule for toggling visible tab `index`: a disabled row
    /// cannot change, and the last checked enabled tab cannot be unchecked.
    /// The Series row's disabled state comes from `disabled` (bit 3).
    pub fn toggle_visible(mask: u8, index: usize, disabled: u8) -> u8 {
        if index >= TAB_COUNT {
            return mask;
        }
        let bit = 1u8 << index;
        if (disabled & bit) != 0 {
            return mask;
        }
        let checked = (mask & bit) != 0;
        if checked {
            let others = mask & !disabled & !bit & ALL_TABS;
            if others == 0 {
                return mask;
            }
            mask & !bit
        } else {
            (mask | bit) & ALL_TABS
        }
    }
}

fn parse_u8(word: &str) -> Option<u8> {
    let mut value: u16 = 0;
    if word.is_empty() || word.len() > 4 {
        return None;
    }
    for byte in word.bytes() {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value * 10 + (byte - b'0') as u16;
        if value > 255 {
            return None;
        }
    }
    Some(value as u8)
}

pub fn push_u8(out: &mut String, value: u8) {
    push_u32(out, u32::from(value));
}

pub fn push_u32(out: &mut String, value: u32) {
    let divisors: [u32; 9] = [
        100_000_000,
        10_000_000,
        1_000_000,
        100_000,
        10_000,
        1_000,
        100,
        10,
        1,
    ];
    for divisor in divisors {
        if divisor == 1 || value >= divisor {
            out.push((b'0' + ((value / divisor) % 10) as u8) as char);
        }
    }
}
