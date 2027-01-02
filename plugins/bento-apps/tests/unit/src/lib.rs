#![forbid(unsafe_code)]
#![allow(
    dead_code,
    clippy::collapsible_if,
    clippy::needless_lifetimes,
    clippy::too_many_arguments,
    clippy::unnecessary_map_or
)]

extern crate alloc;

#[path = "../../../src/backup.rs"]
pub mod backup;
#[path = "../../../src/cache.rs"]
pub mod cache;
#[path = "../../../src/discovery.rs"]
pub mod discovery;
#[path = "../../../src/icon.rs"]
pub mod icon;
#[path = "../../../src/manifest.rs"]
pub mod manifest;
#[path = "../../../src/model.rs"]
pub mod model;
#[path = "../../../src/package.rs"]
pub mod package;
#[path = "../../../src/releases.rs"]
pub mod releases;
#[path = "../../../src/semver.rs"]
pub mod semver;

#[cfg(test)]
mod tests;
