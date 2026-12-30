//! App-wide state: the Web Novels plugin's library (read from
//! `/.webnovels/library.json`) and a transient notice line.

use alloc::string::{String, ToString};
use core::cell::RefCell;

use crate::error::Error;
use crate::library::Library;
use crate::sys;

pub const LIBRARY_PATH: &str = "/.webnovels/library.json";

pub struct Session {
    pub library: RefCell<Library>,
    pub notice: RefCell<String>,
}

impl Session {
    pub fn empty() -> Session {
        Session {
            library: RefCell::new(Library::default()),
            notice: RefCell::new(String::new()),
        }
    }

    pub fn load_library(&self) {
        let mut notice = String::new();
        let library = match sys::read_file_capped(LIBRARY_PATH, 1024 * 1024) {
            Ok(bytes) => match Library::from_json(&bytes) {
                Ok(library) => library,
                Err(_) => {
                    notice.push_str("library.json is invalid; no books loaded.");
                    Library::default()
                }
            },
            Err(_) => Library::default(),
        };
        *self.library.borrow_mut() = library;
        if !notice.is_empty() {
            *self.notice.borrow_mut() = notice;
        }
    }

    pub fn reload_library(&self) -> Result<(), String> {
        let bytes = sys::read_file_capped(LIBRARY_PATH, 1024 * 1024)
            .map_err(|_| "Could not read /.webnovels/library.json".to_string())?;
        let library =
            Library::from_json(&bytes).map_err(|_| "library.json is invalid".to_string())?;
        *self.library.borrow_mut() = library;
        Ok(())
    }

    pub fn save_library(&self) -> Result<(), String> {
        let json = self.library.borrow().to_json();
        if sys::write_file(LIBRARY_PATH, json.as_bytes()) == 0 {
            Ok(())
        } else {
            Err("Could not save /.webnovels/library.json".into())
        }
    }

    pub fn set_notice(&self, text: impl Into<String>) {
        *self.notice.borrow_mut() = text.into();
    }
}

pub fn error_text(err: Error) -> &'static str {
    match err {
        Error::Malformed => "the data is malformed",
        Error::Storage => "the SD card could not be read or written",
        Error::TooLarge => "the output was too large",
        Error::Memory => "the app is out of memory",
        Error::Unsupported => "unsupported EPUB compression",
        Error::NotFound => "a required entry is missing",
    }
}
