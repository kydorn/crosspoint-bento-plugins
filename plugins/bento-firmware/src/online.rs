//! CrossPoint firmware release metadata: the three channels, their URLs, and
//! the streaming parser for the site's JSON answers.
//!
//! Pure logic over [`ReadAt`]: the screen fetches each response into the app
//! cache file with `dsn_fetch_to_sd` and then lets this parser read it in
//! 256-byte chunks, so neither the stable response's ~32 KB body nor the
//! nightly changelog is ever held as one big response buffer.

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::json::stream::{JsonError, Parser, ReadAt};

use crate::config::{self, push_u32};

pub const STABLE_META: &str = "https://crosspointreader.com/api/release/latest";
pub const RC_META: &str = "https://crosspointreader.com/api/rc/info";
pub const NIGHTLY_META: &str = "https://crosspointreader.com/api/build/latest";
pub const STABLE_FIRMWARE: &str = "https://crosspointreader.com/api/release/firmware?device=";
pub const RC_FIRMWARE: &str = "https://crosspointreader.com/api/rc/firmware?device=";
pub const NIGHTLY_FIRMWARE: &str = "https://crosspointreader.com/api/build/firmware?device=";

pub const CHANNEL_STABLE: usize = 0;
pub const CHANNEL_RC: usize = 1;
pub const CHANNEL_NIGHTLY: usize = 2;
pub const CHANNEL_COUNT: usize = 3;
/// The nightly response currently carries 40 changelog entries; cap the list
/// so a hostile or broken response cannot grow the heap without bound.
pub const MAX_CHANGELOG: usize = 120;
const CHANGELOG_RESERVE: usize = 4608;
const MAX_SUMMARY: usize = 4096;
const SUMMARY_RESERVE: usize = 1024;

pub fn channel_title(index: usize) -> &'static str {
    match index {
        CHANNEL_RC => "Release candidate",
        CHANNEL_NIGHTLY => "Nightly",
        _ => "Stable",
    }
}

pub fn download_url(channel: usize, device: &str) -> String {
    let prefix = match channel {
        CHANNEL_RC => RC_FIRMWARE,
        CHANNEL_NIGHTLY => NIGHTLY_FIRMWARE,
        _ => STABLE_FIRMWARE,
    };
    let mut url = String::with_capacity(prefix.len() + device.len());
    url.push_str(prefix);
    url.push_str(device);
    url
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Channel {
    /// Safe destination file name; empty when unavailable.
    pub filename: String,
    pub version: String,
    pub size: Option<u32>,
    /// Why the channel is unavailable (or "Checking..." while loading).
    pub note: String,
}

impl Channel {
    pub fn pending() -> Channel {
        Channel {
            note: String::from("Checking..."),
            ..Channel::default()
        }
    }

    pub fn unavailable(note: &str) -> Channel {
        Channel {
            note: String::from(note),
            ..Channel::default()
        }
    }

    pub fn available(&self) -> bool {
        !self.filename.is_empty()
    }

    pub fn subtitle(&self) -> &str {
        if self.available() {
            &self.filename
        } else {
            &self.note
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub channel: Channel,
    pub changelog: String,
    pub summary: String,
}

struct Asset {
    name: String,
    size: Option<u32>,
}

fn fallback_name(device: &str) -> String {
    let mut name = String::from("crosspoint-");
    name.push_str(device);
    name.push_str(".bin");
    name
}

fn size_value(parser: &mut Parser<'_>) -> Result<Option<u32>, JsonError> {
    parser.skip_ws()?;
    if parser.peek()? == Some(b'n') {
        parser.skip_value()?;
        return Ok(None);
    }
    Ok(Some(parser.u32()?))
}

fn parse_asset(parser: &mut Parser<'_>, device: &str) -> Result<Option<Asset>, JsonError> {
    let mut name = String::new();
    let mut size: Option<u32> = None;
    let mut matched = false;
    parser.expect(b'{')?;
    let mut key = [0u8; 32];
    while let Some(len) = parser.next_key(&mut key)? {
        match &key[..len] {
            b"name" => parser.string(&mut name)?,
            b"size" => size = size_value(parser)?,
            b"devices" => {
                parser.expect(b'[')?;
                while parser.next_item()? {
                    let mut id = String::new();
                    parser.string(&mut id)?;
                    if id == device {
                        matched = true;
                    }
                    if parser.close_or_comma()? {
                        break;
                    }
                }
            }
            _ => parser.skip_value()?,
        }
        if parser.end_or_comma()? {
            break;
        }
    }
    if matched && !name.is_empty() {
        Ok(Some(Asset { name, size }))
    } else {
        Ok(None)
    }
}

fn parse_assets(parser: &mut Parser<'_>, device: &str) -> Result<Option<Asset>, JsonError> {
    let mut found: Option<Asset> = None;
    parser.expect(b'[')?;
    while parser.next_item()? {
        if let Some(asset) = parse_asset(parser, device)?
            && found.is_none()
        {
            found = Some(asset);
        }
        if parser.close_or_comma()? {
            break;
        }
    }
    Ok(found)
}

fn asset_channel(asset: Asset, device: &str, version: String) -> Channel {
    let fallback = fallback_name(device);
    Channel {
        filename: config::sanitize_filename(&asset.name, &fallback),
        version,
        size: asset.size,
        note: String::new(),
    }
}

fn prefix_chars(text: &str, count: usize) -> &str {
    text.get(..count).unwrap_or(text)
}

fn yyyymmdd(build_date: &str) -> String {
    let mut digits = String::new();
    for &byte in build_date.as_bytes().iter().take(10) {
        if byte.is_ascii_digit() {
            digits.push(byte as char);
        }
    }
    digits
}

fn parse_changelog_entry(parser: &mut Parser<'_>) -> Result<String, JsonError> {
    let mut message = String::new();
    let mut hash_short = String::new();
    let mut hash = String::new();
    let mut author = String::new();
    let mut date = String::new();
    parser.expect(b'{')?;
    let mut key = [0u8; 32];
    while let Some(len) = parser.next_key(&mut key)? {
        match &key[..len] {
            b"message" => parser.string(&mut message)?,
            b"hashShort" => parser.string(&mut hash_short)?,
            b"hash" => parser.string(&mut hash)?,
            b"author" => parser.string(&mut author)?,
            b"date" => parser.string(&mut date)?,
            _ => parser.skip_value()?,
        }
        if parser.end_or_comma()? {
            break;
        }
    }
    let mut meta = String::new();
    let short = if hash_short.is_empty() {
        prefix_chars(&hash, 7)
    } else {
        hash_short.as_str()
    };
    if !short.is_empty() {
        meta.push_str(short);
    }
    let day = prefix_chars(&date, 10);
    if !day.is_empty() {
        if !meta.is_empty() {
            meta.push_str(" \u{00B7} ");
        }
        meta.push_str(day);
    }
    if !author.is_empty() {
        if !meta.is_empty() {
            meta.push_str(" \u{00B7} ");
        }
        meta.push_str(&author);
    }
    if !meta.is_empty() {
        if !message.is_empty() {
            message.push('\n');
        }
        message.push_str(&meta);
    }
    Ok(message)
}

/// Parses one channel's metadata response (`which` is one of the
/// `CHANNEL_*` constants).
pub fn parse_meta(src: &dyn ReadAt, device: &str, which: usize) -> Result<Meta, JsonError> {
    let mut parser = Parser::new(src);
    let mut tag = String::new();
    let mut enabled = false;
    let mut has_release = false;
    let mut version = String::new();
    let mut name = String::new();
    let mut rtag = String::new();
    let mut asset: Option<Asset> = None;
    let mut status = String::new();
    let mut build_date = String::new();
    let mut commit_short = String::new();
    let mut devices_seen = false;
    let mut device_ok = false;
    let mut changelog = String::new();
    let _ = changelog.try_reserve(CHANGELOG_RESERVE);
    let mut summary = String::new();
    let _ = summary.try_reserve(SUMMARY_RESERVE);
    let mut entries = 0usize;
    parser.expect(b'{')?;
    let mut key = [0u8; 32];
    while let Some(len) = parser.next_key(&mut key)? {
        match &key[..len] {
            b"tag" if which == CHANNEL_STABLE => parser.string(&mut tag)?,
            b"assets" if which != CHANNEL_NIGHTLY => asset = parse_assets(&mut parser, device)?,
            b"enabled" if which == CHANNEL_RC => enabled = parser.bool()?,
            b"release" if which == CHANNEL_RC => {
                parser.skip_ws()?;
                if parser.peek()? == Some(b'n') {
                    parser.skip_value()?;
                } else {
                    has_release = true;
                    parser.expect(b'{')?;
                    let mut nested = [0u8; 32];
                    while let Some(nlen) = parser.next_key(&mut nested)? {
                        match &nested[..nlen] {
                            b"version" => parser.string(&mut version)?,
                            b"name" => parser.string(&mut name)?,
                            b"tag" => parser.string(&mut rtag)?,
                            b"assets" => asset = parse_assets(&mut parser, device)?,
                            _ => parser.skip_value()?,
                        }
                        if parser.end_or_comma()? {
                            break;
                        }
                    }
                }
            }
            b"status" if which == CHANNEL_NIGHTLY => parser.string(&mut status)?,
            b"buildDate" if which == CHANNEL_NIGHTLY => parser.string(&mut build_date)?,
            b"commitShort" if which == CHANNEL_NIGHTLY => parser.string(&mut commit_short)?,
            b"version" if which == CHANNEL_NIGHTLY => parser.string(&mut version)?,
            b"summary" if which == CHANNEL_NIGHTLY => {
                parser.string_capped(&mut summary, MAX_SUMMARY)?
            }
            b"devices" if which == CHANNEL_NIGHTLY => {
                parser.expect(b'[')?;
                while parser.next_item()? {
                    let mut id = String::new();
                    parser.string(&mut id)?;
                    devices_seen = true;
                    if id == device {
                        device_ok = true;
                    }
                    if parser.close_or_comma()? {
                        break;
                    }
                }
            }
            b"changelog" if which == CHANNEL_NIGHTLY => {
                parser.expect(b'[')?;
                while parser.next_item()? {
                    if entries >= MAX_CHANGELOG {
                        parser.skip_value()?;
                    } else {
                        let entry = parse_changelog_entry(&mut parser)?;
                        if !entry.is_empty() && changelog.try_reserve(entry.len() + 2).is_ok() {
                            if !changelog.is_empty() {
                                changelog.push_str("\n\n");
                            }
                            changelog.push_str(&entry);
                            entries += 1;
                        }
                    }
                    if parser.close_or_comma()? {
                        break;
                    }
                }
            }
            _ => parser.skip_value()?,
        }
        if parser.end_or_comma()? {
            break;
        }
    }
    parser.finish()?;

    let channel = match which {
        CHANNEL_STABLE => match asset {
            Some(asset) => asset_channel(asset, device, tag),
            None => Channel::unavailable("No stable build for this device in the latest release."),
        },
        CHANNEL_RC => {
            if !enabled || !has_release {
                Channel::unavailable("No release candidate is available right now.")
            } else {
                match asset {
                    Some(asset) => {
                        let chosen = if !version.is_empty() {
                            version
                        } else if !name.is_empty() {
                            name
                        } else {
                            rtag
                        };
                        asset_channel(asset, device, chosen)
                    }
                    None => Channel::unavailable("No release candidate for this device."),
                }
            }
        }
        _ => {
            if status != "success" || build_date.is_empty() {
                Channel::unavailable("Nightly info unavailable right now.")
            } else if devices_seen && !device_ok {
                Channel::unavailable("Nightly builds are not offered for this device yet.")
            } else {
                let commit = if commit_short.is_empty() {
                    "dev"
                } else {
                    commit_short.as_str()
                };
                let mut raw = String::from("crosspoint-");
                raw.push_str(&yyyymmdd(&build_date));
                raw.push('-');
                raw.push_str(commit);
                raw.push('-');
                raw.push_str(device);
                raw.push_str(".bin");
                let fallback = fallback_name(device);
                let chosen = if version.is_empty() {
                    String::from(commit)
                } else {
                    version
                };
                Channel {
                    filename: config::sanitize_filename(&raw, &fallback),
                    version: chosen,
                    size: None,
                    note: String::new(),
                }
            }
        }
    };
    Ok(Meta {
        channel,
        changelog,
        summary,
    })
}

/// Byte spans of the non-empty `"\n\n"`-separated entries in a changelog.
pub fn changelog_spans(changelog: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = 0;
    for entry in changelog.split("\n\n") {
        let end = start + entry.len();
        if !entry.is_empty() {
            spans.push((start, end));
        }
        start = end + 2;
    }
    spans
}

/// One pre-wrapped line: byte span in the source string and its measured
/// pixel width in the font it was wrapped for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineSpan {
    pub start: u32,
    pub end: u32,
    pub width: i32,
}

/// Byte spans and widths of the lines of `text` wrapped on words to `width`,
/// matching XPUI's `Text::wrap` line breaks (hard newlines, last fitting
/// space, or a mid-word break for a word wider than the line).
///
/// Wrapping once in `update` lets scrolling draw lines with no per-frame
/// wrapping or font measurement.
pub fn wrapped_line_spans<F: Fn(&str) -> i32>(text: &str, width: i32, measure: F) -> Vec<LineSpan> {
    let mut spans = Vec::new();
    if width <= 0 || text.is_empty() {
        return spans;
    }
    let mut pos = 0usize;
    while pos < text.len() {
        let hard = text.as_bytes()[pos..]
            .iter()
            .position(|&byte| byte == b'\n')
            .unwrap_or(text.len() - pos);
        let hard_end = pos + hard;
        if hard > 0 {
            let line = &text[pos..hard_end];
            let mut at = 0usize;
            while at < line.len() {
                let (end, next, used_w) = next_wrapped_line(&line[at..], width, &measure);
                if end > 0 {
                    spans.push(LineSpan {
                        start: (pos + at) as u32,
                        end: (pos + at + end) as u32,
                        width: used_w,
                    });
                }
                if next == 0 || next > line.len() - at {
                    break;
                }
                at += next;
            }
        }
        pos = if hard_end < text.len() {
            hard_end + 1
        } else {
            text.len()
        };
    }
    spans
}

fn next_wrapped_line<F: Fn(&str) -> i32>(
    line: &str,
    width: i32,
    measure: &F,
) -> (usize, usize, i32) {
    let hard = line.len();
    let whole = measure(line);
    if whole <= width {
        return (hard, hard, whole);
    }
    let (end, _) = fit_prefix(line, width, measure);
    if end == hard {
        return (hard, hard, whole);
    }
    let window_end = (end + next_char(line, end)).min(hard);
    if let Some(space) = line.as_bytes()[..window_end]
        .iter()
        .rposition(|&byte| byte == b' ')
    {
        let mut used = space;
        while used > 0 && line.as_bytes()[used - 1] == b' ' {
            used -= 1;
        }
        if used > 0 {
            return (used, space + 1, measure(&line[..used]));
        }
    }
    let end = if end == 0 { next_char(line, 0) } else { end };
    (end, end, measure(&line[..end]))
}

fn fit_prefix<F: Fn(&str) -> i32>(text: &str, width: i32, measure: &F) -> (usize, i32) {
    let (mut low, mut high) = (0usize, text.len());
    let mut low_w = 0i32;
    while low < high {
        let mut mid = low + (high - low).div_ceil(2);
        while mid < text.len() && !text.is_char_boundary(mid) {
            mid += 1;
        }
        let measured = measure(&text[..mid]);
        if measured <= width {
            low = mid;
            low_w = measured;
        } else {
            high = mid.saturating_sub(1);
            while high > low && !text.is_char_boundary(high) {
                high -= 1;
            }
        }
    }
    (low, low_w)
}

fn next_char(text: &str, at: usize) -> usize {
    match text.as_bytes().get(at) {
        None => 0,
        Some(&lead) if lead < 0x80 => 1,
        Some(&lead) if lead < 0xE0 => 2,
        Some(&lead) if lead < 0xF0 => 3,
        Some(_) => 4,
    }
}

/// The note for a metadata fetch that returned a negative dessen code.
pub fn fetch_error_note(code: i32) -> String {
    let reason = match code {
        -6 => "cancelled.",
        -5 => "server refused the request.",
        -3 => "response is too large.",
        -2 => "network or HTTP error.",
        -4 => "network unavailable.",
        -1 => "invalid request.",
        _ => {
            let mut text = String::from("error ");
            push_i32(&mut text, code);
            text.push('.');
            return check_note(&text);
        }
    };
    check_note(reason)
}

pub fn json_error_note(error: JsonError) -> String {
    check_note(match error {
        JsonError::Io => "could not read the response.",
        JsonError::TooLarge => "response is too large.",
        JsonError::Syntax | JsonError::Depth => "invalid response.",
    })
}

pub fn wifi_error_note(code: i32) -> String {
    if code == -4 {
        check_note("no saved Wi-Fi network.")
    } else {
        check_note("could not connect to Wi-Fi.")
    }
}

fn check_note(reason: &str) -> String {
    let mut note = String::from("Could not check: ");
    note.push_str(reason);
    note
}

fn push_i32(out: &mut String, value: i32) {
    if value < 0 {
        out.push('-');
        push_u32(out, value.unsigned_abs());
    } else {
        push_u32(out, value as u32);
    }
}

/// Friendly byte count: `5.1 MB`, `64 KB`, `128 B`.
pub fn format_size(bytes: u32) -> String {
    let mut out = String::new();
    if bytes >= 1_048_576 {
        let whole = bytes / 1_048_576;
        let frac = (bytes % 1_048_576) * 10 / 1_048_576;
        push_u32(&mut out, whole);
        out.push('.');
        out.push((b'0' + frac as u8) as char);
        out.push_str(" MB");
    } else if bytes >= 1024 {
        push_u32(&mut out, (bytes + 512) / 1024);
        out.push_str(" KB");
    } else {
        push_u32(&mut out, bytes);
        out.push_str(" B");
    }
    out
}
