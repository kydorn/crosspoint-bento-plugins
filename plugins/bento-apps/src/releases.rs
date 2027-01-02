//! GitHub releases parser, tag/asset rules and raw URL builders.

use alloc::string::String;
use alloc::vec::Vec;

use dessen_data::json::stream::{JsonError, Parser, SliceRead};

use crate::semver::Version;

pub const REPO_RAW_BASE: &str = "https://raw.githubusercontent.com/kydorn/crosspoint-bento-plugins";
pub const RELEASE_DOWNLOAD_PREFIX: &str =
    "https://github.com/kydorn/crosspoint-bento-plugins/releases/download/";
pub const MAX_RELEASES_BODY: usize = 128 * 1024;
pub const RELEASES_BUF_CAP: usize = 4 + MAX_RELEASES_BODY; // 131076
pub const MAX_RELEASES: usize = 100;
pub const MAX_APPS: usize = 24;
pub const MAX_TAG_BYTES: usize = 64;
pub const MAX_ASSET_NAME_BYTES: usize = 128;
pub const MAX_URL_BYTES: usize = 320;
pub const MAX_ASSETS_PER_RELEASE: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub app: String,
    pub version: Version,
    pub version_text: String,
    pub tag: String,
    pub asset_name: String,
    pub asset_url: String,
    /// 0 means unknown.
    pub asset_size: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseError {
    Syntax,
    NoReleases,
}

impl From<JsonError> for ReleaseError {
    fn from(_: JsonError) -> ReleaseError {
        ReleaseError::Syntax
    }
}

pub fn metadata_url(release: &Release) -> String {
    let mut out =
        String::with_capacity(REPO_RAW_BASE.len() + release.tag.len() + release.app.len() + 24);
    out.push_str(REPO_RAW_BASE);
    out.push('/');
    out.push_str(&release.tag);
    out.push_str("/plugins/");
    out.push_str(&release.app);
    out.push_str("/app.json");
    out
}

struct Asset {
    name: String,
    size: Option<u32>,
    url: String,
}

struct RawRelease {
    tag: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
    bad: bool,
}

fn peek_is_string(parser: &mut Parser<'_>) -> Result<bool, JsonError> {
    parser.skip_ws()?;
    Ok(parser.peek()? == Some(b'"'))
}

fn parse_assets(parser: &mut Parser<'_>, bad: &mut bool) -> Result<Vec<Asset>, JsonError> {
    let mut assets = Vec::new();
    if parser.skip_ws_ok()? != Some(b'[') {
        parser.skip_value()?;
        *bad = true;
        return Ok(assets);
    }
    parser.expect(b'[')?;
    while parser.next_item()? {
        if assets.len() >= MAX_ASSETS_PER_RELEASE {
            parser.skip_value()?;
            if parser.close_or_comma()? {
                break;
            }
            continue;
        }
        let mut asset = Asset {
            name: String::new(),
            size: None,
            url: String::new(),
        };
        let mut asset_bad = false;
        if parser.skip_ws_ok()? != Some(b'{') {
            parser.skip_value()?;
            asset_bad = true;
        } else {
            parser.expect(b'{')?;
            let mut key = [0u8; 32];
            while let Some(len) = parser.next_key(&mut key)? {
                match &key[..len] {
                    b"name" => {
                        if peek_is_string(parser)? {
                            parser.string_capped(&mut asset.name, MAX_ASSET_NAME_BYTES)?;
                        } else {
                            parser.skip_value()?;
                            asset_bad = true;
                        }
                    }
                    b"size" => {
                        parser.skip_ws()?;
                        if let Some(byte) = parser.peek()? {
                            if byte.is_ascii_digit() {
                                asset.size = Some(parser.u32()?);
                            } else {
                                parser.skip_value()?;
                            }
                        } else {
                            return Err(JsonError::Syntax);
                        }
                    }
                    b"browser_download_url" => {
                        if peek_is_string(parser)? {
                            parser.string_capped(&mut asset.url, MAX_URL_BYTES)?;
                        } else {
                            parser.skip_value()?;
                            asset_bad = true;
                        }
                    }
                    _ => parser.skip_value()?,
                }
                if parser.end_or_comma()? {
                    break;
                }
            }
        }
        if !asset_bad && !asset.url.is_empty() {
            assets.push(asset);
        }
        if parser.close_or_comma()? {
            break;
        }
    }
    Ok(assets)
}

trait ParserExt {
    fn skip_ws_ok(&mut self) -> Result<Option<u8>, JsonError>;
}

impl ParserExt for Parser<'_> {
    fn skip_ws_ok(&mut self) -> Result<Option<u8>, JsonError> {
        self.skip_ws()?;
        self.peek()
    }
}

fn parse_release(parser: &mut Parser<'_>) -> Result<RawRelease, JsonError> {
    let mut raw = RawRelease {
        tag: String::new(),
        draft: false,
        prerelease: false,
        assets: Vec::new(),
        bad: false,
    };
    parser.expect(b'{')?;
    let mut key = [0u8; 32];
    while let Some(len) = parser.next_key(&mut key)? {
        match &key[..len] {
            b"tag_name" => {
                if peek_is_string(parser)? {
                    parser.string_capped(&mut raw.tag, MAX_TAG_BYTES)?;
                } else {
                    parser.skip_value()?;
                    raw.bad = true;
                }
            }
            b"draft" => {
                parser.skip_ws()?;
                if matches!(parser.peek()?, Some(b't' | b'f')) {
                    raw.draft = parser.bool()?;
                } else {
                    parser.skip_value()?;
                    raw.bad = true;
                }
            }
            b"prerelease" => {
                parser.skip_ws()?;
                if matches!(parser.peek()?, Some(b't' | b'f')) {
                    raw.prerelease = parser.bool()?;
                } else {
                    parser.skip_value()?;
                    raw.bad = true;
                }
            }
            b"assets" => {
                raw.assets = parse_assets(parser, &mut raw.bad)?;
            }
            _ => parser.skip_value()?,
        }
        if parser.end_or_comma()? {
            break;
        }
    }
    Ok(raw)
}

pub fn parse_releases(body: &[u8]) -> Result<Vec<Release>, ReleaseError> {
    let reader = SliceRead(body);
    let mut parser = Parser::new(&reader);
    parser.expect(b'[')?;
    let mut releases: Vec<Release> = Vec::new();
    let mut objects = 0usize;
    while parser.next_item()? {
        if objects >= MAX_RELEASES {
            parser.skip_value()?;
            if parser.close_or_comma()? {
                break;
            }
            continue;
        }
        objects += 1;
        if parser.skip_ws_ok()? != Some(b'{') {
            parser.skip_value()?;
        } else {
            let raw = parse_release(&mut parser)?;
            if let Some(release) = validate_release(raw) {
                if let Some(existing) = releases.iter_mut().find(|r| r.app == release.app) {
                    if release.version > existing.version {
                        *existing = release;
                    }
                } else if releases.len() < MAX_APPS {
                    releases.push(release);
                }
            }
        }
        if parser.close_or_comma()? {
            break;
        }
    }
    parser.finish()?;
    if releases.is_empty() {
        return Err(ReleaseError::NoReleases);
    }
    sort_by_app(&mut releases);
    Ok(releases)
}

fn sort_by_app(releases: &mut [Release]) {
    releases.sort_by(|a, b| {
        ascii_ci_cmp(&a.app, &b.app).then_with(|| a.app.as_bytes().cmp(b.app.as_bytes()))
    });
}

pub fn ascii_ci_cmp(a: &str, b: &str) -> core::cmp::Ordering {
    let mut ai = a.bytes();
    let mut bi = b.bytes();
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return core::cmp::Ordering::Equal,
            (None, Some(_)) => return core::cmp::Ordering::Less,
            (Some(_), None) => return core::cmp::Ordering::Greater,
            (Some(ac), Some(bc)) => {
                let al = ac.to_ascii_lowercase();
                let bl = bc.to_ascii_lowercase();
                if al != bl {
                    return al.cmp(&bl);
                }
            }
        }
    }
}

fn valid_app(app: &str) -> bool {
    let bytes = app.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

fn validate_release(raw: RawRelease) -> Option<Release> {
    if raw.bad || raw.tag.is_empty() {
        return None;
    }
    if raw.draft {
        return None;
    }
    if raw.prerelease {
        return None;
    }
    let (app, version_text) = raw.tag.rsplit_once("-v")?;
    if !valid_app(app) {
        return None;
    }
    if version_text.is_empty() || version_text.len() > 32 {
        return None;
    }
    let version = Version::parse(version_text)?;
    let exact_name = {
        let mut name = String::with_capacity(app.len() * 2 + version_text.len() + 8);
        name.push_str(app);
        name.push('-');
        name.push_str(app);
        name.push_str("-v");
        name.push_str(version_text);
        name.push_str(".zip");
        name
    };
    let chosen = raw
        .assets
        .iter()
        .find(|a| a.name == exact_name)
        .or_else(|| raw.assets.iter().find(|a| a.name.ends_with(".zip")))?;
    if chosen.name.len() > MAX_ASSET_NAME_BYTES || chosen.name.is_empty() {
        return None;
    }
    if chosen.url.len() > MAX_URL_BYTES
        || !chosen.url.starts_with(RELEASE_DOWNLOAD_PREFIX)
        || !chosen.url.ends_with(".zip")
    {
        return None;
    }
    let asset_size = chosen.size.unwrap_or(0);
    Some(Release {
        app: String::from(app),
        version,
        version_text: String::from(version_text),
        tag: raw.tag,
        asset_name: chosen.name.clone(),
        asset_url: chosen.url.clone(),
        asset_size,
    })
}
