//! Strict `MAJOR.MINOR.PATCH` version parsing and comparison.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = text.split('.');
        let major = parse_u32(parts.next()?)?;
        let minor = parse_u32(parts.next()?)?;
        let patch = parse_u32(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Version {
            major,
            minor,
            patch,
        })
    }
}

fn parse_u32(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Missing/invalid installed version is offered the update; invalid latest is
/// never considered newer.
pub fn is_newer(latest: &str, installed: &str) -> bool {
    let Some(latest) = Version::parse(latest) else {
        return false;
    };
    let Some(installed) = Version::parse(installed) else {
        return true;
    };
    latest > installed
}
