//! Web Novel Reloaded's library (`/.webnovels/library.json`): a top-level
//! object keyed by book id. We keep every field the plugin writes so saving
//! after a check/update does not lose custom titles, covers or ranges.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::error::Error;
use crate::json::{Key, Kind, Reader, Source};
use crate::pw::Num;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub from: u32,
    pub to: Option<u32>,
}

impl Range {
    pub fn from_num(from: Num, to: Option<Num>) -> Option<Range> {
        if from.is_zero() && to.is_none() {
            return None;
        }
        Some(Range {
            from: from.floor().max(1),
            to: to.map(Num::floor),
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub site_title: String,
    pub author: String,
    pub url: String,
    pub file: String,
    pub dir: String,
    pub source: String,
    pub status: String,
    pub chapters: u32,
    pub online: u32,
    pub genres: Vec<String>,
    pub cover_url: String,
    pub range: Option<Range>,
    pub custom_title: Option<String>,
    pub custom_cover: bool,
    pub custom_series: Option<String>,
    pub custom_series_number: Option<String>,
    pub thumb: u8,
    pub checked: String,
    pub ids: Vec<String>,
    pub ch_nums: Vec<Option<Num>>,
    pub has_cover: bool,
    pub size: u32,
    pub new_count: u32,
    /// ids/chNums/hasCover/size were present and consistent (the fast path).
    pub has_meta: bool,
}

impl Book {
    pub fn folder(&self) -> &str {
        if self.dir.is_empty() { "/" } else { &self.dir }
    }

    pub fn display_title(&self) -> &str {
        if self.title.is_empty() {
            &self.site_title
        } else {
            &self.title
        }
    }

    pub fn source_label(&self) -> &'static str {
        match self.source.as_str() {
            "sh" => "Scribble Hub",
            "ao" => "AO3",
            "pw" => "Pawchive",
            _ => "Royal Road",
        }
    }

    /// Online chapter count after a partial feed result (the site total is
    /// unknown): keep the known higher total and add only missing chapters
    /// not already counted by the last check (`new_count`).
    pub fn partial_online(&self, missing: u32) -> u32 {
        let fresh = missing.saturating_sub(self.new_count);
        self.online.max(self.chapters).saturating_add(fresh)
    }

    pub fn range_from(&self) -> Option<u32> {
        self.range.map(|r| r.from.max(1))
    }

    pub fn range_to(&self) -> Option<u32> {
        self.range.and_then(|r| r.to)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Library {
    pub books: Vec<Book>,
    pub skipped: u32,
}

pub fn json_quote(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn read_string<S: Source>(reader: &mut Reader<'_, S>, out: &mut String, max: usize) {
    out.clear();
    if reader.kind() == Kind::String || reader.kind() == Kind::Number {
        reader.text(out, max);
    } else {
        reader.skip();
    }
}

fn parse_string_list<S: Source>(reader: &mut Reader<'_, S>, out: &mut Vec<String>, max: usize) {
    out.clear();
    if !reader.array() {
        return;
    }
    let mut text = String::new();
    while reader.next_item() {
        text.clear();
        if reader.kind() == Kind::String {
            if reader.text(&mut text, max) {
                out.push(text.clone());
            }
        } else {
            reader.skip();
        }
    }
}

fn parse_range<S: Source>(reader: &mut Reader<'_, S>) -> Option<Range> {
    if reader.kind() != Kind::Object {
        reader.skip();
        return None;
    }
    if !reader.object() {
        return None;
    }
    let mut from = None;
    let mut to = None;
    let mut key = Key::new();
    while reader.next_key(&mut key) {
        match key.bytes() {
            b"from" => {
                if reader.kind() == Kind::Number {
                    from = reader.integer();
                } else {
                    reader.skip();
                }
            }
            b"to" => {
                if reader.kind() == Kind::Number {
                    to = reader.integer();
                } else {
                    reader.skip();
                }
            }
            _ => reader.skip(),
        }
    }
    Some(Range {
        from: from.unwrap_or(1).max(1),
        to,
    })
}

fn parse_book<S: Source>(reader: &mut Reader<'_, S>, id: String) -> Result<Option<Book>, Error> {
    if !reader.object() {
        return Ok(None);
    }
    let mut book = Book {
        id,
        ..Book::default()
    };
    let mut key = Key::new();
    let mut text = String::new();
    let mut has_ids = false;
    let mut has_nums = false;
    let mut has_cover_field = false;
    let mut has_size = false;
    while reader.next_key(&mut key) {
        match key.bytes() {
            b"title" => read_string(reader, &mut book.title, 1024),
            b"siteTitle" => read_string(reader, &mut book.site_title, 1024),
            b"author" => read_string(reader, &mut book.author, 1024),
            b"url" => read_string(reader, &mut book.url, 1024),
            b"file" => read_string(reader, &mut book.file, 256),
            b"dir" => read_string(reader, &mut book.dir, 256),
            b"source" => read_string(reader, &mut book.source, 16),
            b"status" => read_string(reader, &mut book.status, 32),
            b"coverUrl" => read_string(reader, &mut book.cover_url, 1024),
            b"checked" => read_string(reader, &mut book.checked, 64),
            b"chapters" => book.chapters = reader.integer().unwrap_or(0),
            b"online" => book.online = reader.integer().unwrap_or(0),
            b"newCount" => book.new_count = reader.integer().unwrap_or(0),
            b"size" => {
                has_size = true;
                book.size = reader.integer().unwrap_or(0);
            }
            b"hasCover" => {
                has_cover_field = true;
                book.has_cover = reader.boolean().unwrap_or(false);
            }
            b"customCover" => book.custom_cover = reader.boolean().unwrap_or(false),
            b"thumb" => match reader.kind() {
                Kind::Number => book.thumb = reader.integer().unwrap_or(0) as u8,
                Kind::Literal => book.thumb = u8::from(reader.boolean().unwrap_or(false)),
                _ => reader.skip(),
            },
            b"customTitle" => {
                if reader.kind() == Kind::String {
                    text.clear();
                    reader.text(&mut text, 1024);
                    if !text.is_empty() {
                        book.custom_title = Some(text.clone());
                    }
                } else {
                    reader.skip();
                }
            }
            b"customSeries" => {
                if reader.kind() == Kind::String {
                    text.clear();
                    reader.text(&mut text, 1024);
                    if !text.is_empty() {
                        book.custom_series = Some(text.clone());
                    }
                } else {
                    reader.skip();
                }
            }
            b"customSeriesNumber" => {
                if matches!(reader.kind(), Kind::String | Kind::Number) {
                    text.clear();
                    if reader.text(&mut text, 32) && !text.is_empty() {
                        book.custom_series_number = Some(text.clone());
                    }
                } else {
                    reader.skip();
                }
            }
            b"genres" => parse_string_list(reader, &mut book.genres, 128),
            b"ids" => {
                has_ids = true;
                parse_string_list(reader, &mut book.ids, 256);
            }
            b"chNums" => {
                has_nums = true;
                book.ch_nums.clear();
                if reader.array() {
                    let mut token = String::new();
                    while reader.next_item() {
                        token.clear();
                        if reader.kind() == Kind::Number {
                            reader.text(&mut token, 32);
                            book.ch_nums.push(Num::parse(&token));
                        } else {
                            reader.skip();
                            book.ch_nums.push(None);
                        }
                    }
                }
            }
            b"range" => book.range = parse_range(reader),
            _ => reader.skip(),
        }
    }
    if reader.failed() {
        return Err(reader.error().unwrap_or(Error::Malformed));
    }
    if book.source.is_empty() {
        book.source = source_of(&book.url).to_string();
    }
    book.has_meta =
        has_ids && has_nums && has_cover_field && has_size && book.ch_nums.len() == book.ids.len();
    if book.ids.is_empty() && !book.has_meta {
        // legacy record: the EPUB carries the chapter list
    }
    Ok(Some(book))
}

pub fn source_of(url: &str) -> &'static str {
    let lower = url.to_ascii_lowercase();
    if lower.contains("scribblehub.com") {
        "sh"
    } else if lower.contains("archiveofourown.org") || lower.contains("ao3.org") {
        "ao"
    } else if lower.contains("pawchive.pw") {
        "pw"
    } else {
        "rr"
    }
}

impl Library {
    pub fn from_json(bytes: &[u8]) -> Result<Library, Error> {
        let mut window = [0u8; 64];
        let mut reader = Reader::new(bytes, &mut window);
        if !reader.object() {
            return Err(Error::Malformed);
        }
        let mut library = Library::default();
        let mut key = Key::new();
        while reader.next_key(&mut key) {
            let id = String::from_utf8_lossy(key.bytes()).into_owned();
            match parse_book(&mut reader, id) {
                Ok(Some(book)) => library.books.push(book),
                Ok(None) => library.skipped += 1,
                Err(_) => {
                    if reader.failed() {
                        return Err(Error::Malformed);
                    }
                    library.skipped += 1;
                }
            }
        }
        if reader.failed() {
            return Err(reader.error().unwrap_or(Error::Malformed));
        }
        Ok(library)
    }

    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        for (index, book) in self.books.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push('\n');
            json_quote(&mut out, &book.id);
            out.push_str(":{");
            let mut first = true;
            let mut field = |out: &mut String, name: &str, value: &str| {
                if !first {
                    out.push(',');
                }
                first = false;
                json_quote(out, name);
                out.push(':');
                json_quote(out, value);
            };
            field(&mut out, "title", &book.title);
            field(&mut out, "siteTitle", &book.site_title);
            field(&mut out, "author", &book.author);
            field(&mut out, "url", &book.url);
            field(&mut out, "file", &book.file);
            field(&mut out, "dir", &book.dir);
            field(&mut out, "source", &book.source);
            field(&mut out, "status", &book.status);
            out.push_str(&format!(",\"chapters\":{}", book.chapters));
            out.push_str(&format!(",\"online\":{}", book.online));
            out.push_str(",\"genres\":[");
            for (i, genre) in book.genres.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_quote(&mut out, genre);
            }
            out.push(']');
            field(&mut out, "coverUrl", &book.cover_url);
            out.push_str(",\"range\":");
            match book.range {
                Some(range) => {
                    out.push_str(&format!("{{\"from\":{},\"to\":", range.from));
                    match range.to {
                        Some(to) => out.push_str(&to.to_string()),
                        None => out.push_str("null"),
                    }
                    out.push('}');
                }
                None => out.push_str("null"),
            }
            out.push_str(",\"customTitle\":");
            match &book.custom_title {
                Some(title) => json_quote(&mut out, title),
                None => out.push_str("null"),
            }
            out.push_str(",\"customCover\":");
            out.push_str(if book.custom_cover { "true" } else { "false" });
            out.push_str(",\"customSeries\":");
            match &book.custom_series {
                Some(series) => json_quote(&mut out, series),
                None => out.push_str("null"),
            }
            out.push_str(",\"customSeriesNumber\":");
            match &book.custom_series_number {
                Some(number) => json_quote(&mut out, number),
                None => out.push_str("null"),
            }
            out.push_str(",\"thumb\":");
            match book.thumb {
                0 => out.push_str("false"),
                1 => out.push_str("true"),
                other => out.push_str(&other.to_string()),
            }
            field(&mut out, "checked", &book.checked);
            out.push_str(",\"ids\":[");
            for (i, id) in book.ids.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_quote(&mut out, id);
            }
            out.push_str("],\"chNums\":[");
            for (i, num) in book.ch_nums.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                match num {
                    Some(num) => out.push_str(&num.decimal_string()),
                    None => out.push_str("null"),
                }
            }
            out.push_str("],\"hasCover\":");
            out.push_str(if book.has_cover { "true" } else { "false" });
            out.push_str(&format!(
                ",\"size\":{},\"newCount\":{}}}",
                book.size, book.new_count
            ));
        }
        if !self.books.is_empty() {
            out.push('\n');
        }
        out.push('}');
        out
    }

    pub fn find(&self, id: &str) -> Option<&Book> {
        self.books.iter().find(|book| book.id == id)
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut Book> {
        self.books.iter_mut().find(|book| book.id == id)
    }
}

/// Parse the plugin's config.json for the download folder (read-only here).
pub fn config_download_dir(bytes: &[u8]) -> Option<String> {
    let mut window = [0u8; 32];
    let mut reader = Reader::new(bytes, &mut window);
    if !reader.object() {
        return None;
    }
    let mut key = Key::new();
    let mut text = String::new();
    let mut dir = None;
    while reader.next_key(&mut key) {
        if key.bytes() == b"downloadDir" && reader.kind() == Kind::String {
            text.clear();
            reader.text(&mut text, 256);
            dir = Some(text.clone());
        } else {
            reader.skip();
        }
    }
    if reader.failed() {
        return None;
    }
    dir
}
