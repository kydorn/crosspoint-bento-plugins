//! Firmware Downloader: fetches CrossPoint firmware metadata from
//! crosspointreader.com over Wi-Fi, downloads the chosen channel's `.bin`
//! straight to the SD card, and shows the Nightly changelog on-device.
//!
//! Modules, from the pure rules to the screen:
//! - `json`: the 256-byte-chunk streaming JSON parser over ranged reads;
//! - `config`: devices, `config.json`, folder validation and path joining;
//! - `online`: channel URLs and the stable/rc/nightly metadata parsers;
//! - `device`: the host edge (`dsn_fetch_to_sd`, files, Wi-Fi, keyboard);
//! - `views`: RoundedRaff-style row cards and outlined heading chip;
//! - `screen`: the root list, picker, folder prompt and pushed channel screen.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

extern crate alloc;

mod config;
mod device;
mod json;
mod online;
mod screen;
mod views;

use xpui::App;

// Measured on the VM (`dsn test --peaks`: every walk, key and tap): heap
// 9,472 B and stack 2,344 B at most. The heap also has room for a full live
// Nightly summary (~600 B) beyond the short test fixture; each keeps 10-50 %
// headroom over the measured peak, rounded up to a multiple of 256 bytes.
xpui_dessen::heap!(12288);
xpui_dessen::stack!(2816);

fn app() -> App {
    App::new(screen::Firmware::new())
}

xpui_dessen::main!(app);
