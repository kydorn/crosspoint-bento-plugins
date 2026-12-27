//! The app's settings and the device/path rules: the ten devices the site
//! serves, `config.json` parsing and saving in the old web plugin's shape,
//! download folder validation, and safe file names and destination paths.
//!
//! Pure logic: the unit tests build this file on the computer.

use alloc::string::String;

use crate::json::{JsonError, Parser, SliceRead};

pub struct Device {
    pub id: &'static str,
    pub label: &'static str,
    pub short: &'static str,
}

/// The device ids accepted by crosspointreader.com's `?device=` endpoints,
/// with the labels shown in the picker and the root bar.
pub const DEVICES: [Device; 10] = [
    Device {
        id: "x4",
        label: "Xteink X4 / X3 (combined)",
        short: "X4 / X3",
    },
    Device {
        id: "x4pro",
        label: "Xteink X4 Pro",
        short: "X4 Pro",
    },
    Device {
        id: "x4c",
        label: "Xteink X4 Classic",
        short: "X4 Classic",
    },
    Device {
        id: "sticky",
        label: "Sticky (reTerminal)",
        short: "Sticky",
    },
    Device {
        id: "papermono",
        label: "M5Paper Mono",
        short: "M5Paper",
    },
    Device {
        id: "metalio",
        label: "Metalio E-Ink 4",
        short: "Metalio",
    },
    Device {
        id: "eego_a4",
        label: "EEGO A4",
        short: "EEGO A4",
    },
    Device {
        id: "picco",
        label: "BOOX Picco",
        short: "Picco",
    },
    Device {
        id: "ws397",
        label: "Waveshare 3.97 E-Paper",
        short: "WS397",
    },
    Device {
        id: "onepage",
        label: "OnePage",
        short: "OnePage",
    },
];

pub const DEFAULT_DEVICE: &str = "x4";
pub const DEFAULT_DEST_DIR: &str = "/";
pub const MAX_DEST_DIR: usize = 128;
pub const MAX_FILENAME: usize = 96;

/// The device facts dessen exposes that distinguish the site's board ids:
/// panel size, safe-area insets and input. `frontlight` is `None` when the
/// board has no frontlight, `Some(false)` for a single-channel light and
/// `Some(true)` when it has both warm and cool channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hardware {
    pub panel_width: u16,
    pub panel_height: u16,
    pub inset_top: u16,
    pub inset_right: u16,
    pub inset_bottom: u16,
    pub inset_left: u16,
    pub orientation: u8,
    pub has_touch: bool,
    pub has_psram: bool,
    pub frontlight: Option<bool>,
}

/// Maps the hardware facts to the site's device id. Returns `None` when the
/// board cannot be identified uniquely (not a site device, or Sticky vs
/// Metalio E-Ink 4, which report the same facts to a dessen app).
pub fn detect_device(hw: &Hardware) -> Option<&'static str> {
    // Undo the render rotation so the panel size and insets are compared in
    // their native portrait frame.
    let (panel, insets) = match hw.orientation {
        1 => (
            (hw.panel_height, hw.panel_width),
            (hw.inset_right, hw.inset_bottom, hw.inset_left, hw.inset_top),
        ),
        2 => (
            (hw.panel_width, hw.panel_height),
            (hw.inset_bottom, hw.inset_left, hw.inset_top, hw.inset_right),
        ),
        3 => (
            (hw.panel_height, hw.panel_width),
            (hw.inset_left, hw.inset_top, hw.inset_right, hw.inset_bottom),
        ),
        _ => (
            (hw.panel_width, hw.panel_height),
            (hw.inset_top, hw.inset_right, hw.inset_bottom, hw.inset_left),
        ),
    };
    if panel == (552, 768) {
        return Some("eego_a4");
    }
    if panel == (528, 792) {
        return Some("x4");
    }
    if panel != (480, 800) {
        return None;
    }
    let no_light = hw.frontlight.is_none();
    if hw.has_touch {
        match insets {
            (9, 7, 3, 7) => match hw.frontlight {
                Some(true) => Some("x4pro"),
                Some(false) => Some("papermono"),
                None => None,
            },
            // Default insets: Sticky and Metalio both reach here with no
            // frontlight; Picco has the I2C warm/cool frontlight.
            (9, 3, 3, 3) if hw.frontlight.is_some() => Some("picco"),
            _ => None,
        }
    } else {
        match insets {
            (9, 7, 3, 7) if hw.has_psram && no_light => Some("x4c"),
            (9, 3, 3, 3) if hw.has_psram && no_light => Some("ws397"),
            (0, 0, 0, 0) if hw.has_psram && no_light => Some("onepage"),
            (9, 3, 3, 3) if !hw.has_psram && no_light => Some("x4"),
            _ => None,
        }
    }
}

pub fn device_index(id: &str) -> Option<usize> {
    DEVICES.iter().position(|device| device.id == id)
}

pub fn device_short(id: &str) -> &'static str {
    DEVICES
        .iter()
        .find(|device| device.id == id)
        .map_or(DEVICES[0].short, |device| device.short)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub device: String,
    pub dest_dir: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            device: String::from(DEFAULT_DEVICE),
            dest_dir: String::from(DEFAULT_DEST_DIR),
        }
    }
}

impl Config {
    /// Parses `{"device":"...","dest_dir":"..."}`; other keys are ignored so
    /// an old web-plugin config is read as it is. Unknown devices and invalid
    /// folders fall back to the defaults.
    pub fn parse(bytes: &[u8]) -> Option<Config> {
        let reader = SliceRead(bytes);
        let mut parser = Parser::new(&reader);
        let mut device: Option<String> = None;
        let mut dest_dir: Option<String> = None;
        let parsed = (|| -> Result<(), JsonError> {
            parser.expect(b'{')?;
            let mut key = [0u8; 32];
            while let Some(len) = parser.next_key(&mut key)? {
                match &key[..len] {
                    b"device" => {
                        let mut value = String::new();
                        parser.string(&mut value)?;
                        device = Some(value);
                    }
                    b"dest_dir" => {
                        let mut value = String::new();
                        parser.string(&mut value)?;
                        dest_dir = Some(value);
                    }
                    _ => parser.skip_value()?,
                }
                if parser.end_or_comma()? {
                    break;
                }
            }
            parser.finish()
        })();
        parsed.ok()?;
        let device = device
            .filter(|id| device_index(id).is_some())
            .unwrap_or_else(|| String::from(DEFAULT_DEVICE));
        let dest_dir = dest_dir
            .and_then(|raw| validate_dest_dir(&raw).ok())
            .unwrap_or_else(|| String::from(DEFAULT_DEST_DIR));
        Some(Config { device, dest_dir })
    }

    /// The same pretty-printed JSON shape the old plugin wrote. Both values
    /// are validated (device id from the list, folder without quotes,
    /// backslashes or control characters), so no escaping is needed.
    pub fn encode(&self) -> String {
        let mut out = String::with_capacity(64 + self.device.len() + self.dest_dir.len());
        out.push_str("{\n  \"device\": \"");
        out.push_str(&self.device);
        out.push_str("\",\n  \"dest_dir\": \"");
        out.push_str(&self.dest_dir);
        out.push_str("\"\n}");
        out
    }
}

/// Cleans and validates a download folder: trims, adds a leading slash,
/// strips trailing slashes (except root), rejects `.`/`..` segments, empty
/// segments, FAT-invalid or control characters and overly long paths. Keeps
/// the old value on an error.
pub fn validate_dest_dir(raw: &str) -> Result<String, &'static str> {
    let bytes = raw.as_bytes();
    let mut start = 0usize;
    let mut end = bytes.len();
    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    if start == end {
        return Ok(String::from(DEFAULT_DEST_DIR));
    }
    let trimmed = &raw[start..end];
    let mut dir = String::with_capacity(trimmed.len() + 1);
    if trimmed.as_bytes()[0] != b'/' {
        dir.push('/');
    }
    dir.push_str(trimmed);
    let mut keep = dir.len();
    while keep > 1 && dir.as_bytes()[keep - 1] == b'/' {
        keep -= 1;
    }
    dir.truncate(keep);
    if dir.len() > MAX_DEST_DIR {
        return Err("Folder path is too long.");
    }
    if dir == DEFAULT_DEST_DIR {
        return Ok(dir);
    }
    let bytes = dir.as_bytes();
    let mut segment_start = 1usize;
    let mut index = 1usize;
    loop {
        if index == bytes.len() || bytes[index] == b'/' {
            let segment = &bytes[segment_start..index];
            if segment.is_empty() {
                return Err("Folder path has an empty name.");
            }
            if segment == b".." {
                return Err("Folder must not contain \"..\".");
            }
            if segment == b"." {
                return Err("Folder must not contain \".\".");
            }
            if index == bytes.len() {
                break;
            }
            segment_start = index + 1;
        } else {
            let byte = bytes[index];
            if byte < 0x20
                || byte == 0x7F
                || matches!(byte, b'\\' | b':' | b'*' | b'?' | b'"' | b'<' | b'>' | b'|')
            {
                return Err("Folder has characters FAT does not allow.");
            }
        }
        index += 1;
    }
    Ok(dir)
}

/// Whether a server-supplied file name is a plain FAT file name with no path
/// separators, control characters or path tricks.
pub fn safe_filename(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_FILENAME {
        return false;
    }
    if bytes[0] == b'.'
        || bytes[0] == b' '
        || bytes[bytes.len() - 1] == b' '
        || bytes[bytes.len() - 1] == b'.'
    {
        return false;
    }
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte < 0x20
            || byte == 0x7F
            || matches!(
                byte,
                b'/' | b'\\' | b':' | b'*' | b'?' | b'"' | b'<' | b'>' | b'|'
            )
        {
            return false;
        }
        if byte == b'.' && index + 1 < bytes.len() && bytes[index + 1] == b'.' {
            return false;
        }
        index += 1;
    }
    true
}

/// Uses `raw` when it is a safe file name, else `fallback` (or a last-resort
/// plain name if even that is unsafe).
pub fn sanitize_filename(raw: &str, fallback: &str) -> String {
    if safe_filename(raw) {
        String::from(raw)
    } else if safe_filename(fallback) {
        String::from(fallback)
    } else {
        String::from("firmware.bin")
    }
}

/// Joins a validated folder and a safe file name without a double slash at
/// the root.
pub fn dest_path(dir: &str, filename: &str) -> String {
    let mut path = String::with_capacity(dir.len() + filename.len() + 1);
    path.push_str(dir);
    if dir != "/" {
        path.push('/');
    }
    path.push_str(filename);
    path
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
