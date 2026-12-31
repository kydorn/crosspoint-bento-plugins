//! Webnovels Reloaded EPUB metadata (`META-INF/royalroad.json`) and page templates.
//! The layout mirrors the CrossPoint browser plugin's `buildEpub` so updates
//! stay readable by the plugin and the reader.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::error::Error;
use crate::html::xml_escape;
use crate::json::{Key, Kind, Reader, Source};
use crate::library::{Range, json_quote};
use crate::pw::{Num, html_to_text};
use crate::zip::{ReadAt, ZipArchive};

pub const CSS_TEXT: &str = "body{margin:0 4%;line-height:1.45}h1,h2{text-align:center;margin:1em 0 .8em}p{margin:0 0 .7em}\
.center{text-align:center}table{border-collapse:collapse}td,th{border:1px solid #888;padding:.2em .4em}\
.meta{text-align:center;font-size:.9em}img{max-width:100%;height:auto}img.cover{max-height:100%}";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChapterRef {
    pub id: String,
    pub title: String,
    pub file: String,
}

#[derive(Clone, Debug, Default)]
pub struct EpubInfo {
    pub fiction_id: String,
    pub url: String,
    pub title: String,
    pub author: String,
    pub series: String,
    pub series_number: String,
    pub status: String,
    pub updated: String,
    pub genres: Vec<String>,
    pub range: Option<Range>,
    pub custom_cover: bool,
    pub chapters: Vec<ChapterRef>,
}

impl EpubInfo {
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"fictionId\":");
        json_quote(&mut out, &self.fiction_id);
        out.push_str(",\"url\":");
        json_quote(&mut out, &self.url);
        out.push_str(",\"title\":");
        json_quote(&mut out, &self.title);
        out.push_str(",\"author\":");
        json_quote(&mut out, &self.author);
        out.push_str(",\"series\":");
        json_quote(&mut out, &self.series);
        out.push_str(",\"seriesNumber\":");
        json_quote(&mut out, &self.series_number);
        out.push_str(",\"status\":");
        json_quote(&mut out, &self.status);
        out.push_str(",\"updated\":");
        json_quote(&mut out, &self.updated);
        out.push_str(",\"genres\":[");
        for (i, genre) in self.genres.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            json_quote(&mut out, genre);
        }
        out.push_str("],\"range\":");
        match self.range {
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
        out.push_str(",\"customCover\":");
        out.push_str(if self.custom_cover { "true" } else { "false" });
        out.push_str(",\"chapters\":[");
        for (i, chapter) in self.chapters.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"id\":");
            json_quote(&mut out, &chapter.id);
            out.push_str(",\"title\":");
            json_quote(&mut out, &chapter.title);
            out.push_str(",\"file\":");
            json_quote(&mut out, &chapter.file);
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    pub fn from_json(bytes: &[u8]) -> Result<EpubInfo, Error> {
        let mut window = [0u8; 64];
        let mut reader = Reader::new(bytes, &mut window);
        if !reader.object() {
            return Err(Error::Malformed);
        }
        let mut info = EpubInfo::default();
        let mut key = Key::new();
        let mut text = String::new();
        while reader.next_key(&mut key) {
            match key.bytes() {
                b"fictionId" => read_text(&mut reader, &mut info.fiction_id, 256),
                b"url" => read_text(&mut reader, &mut info.url, 1024),
                b"title" => read_text(&mut reader, &mut info.title, 1024),
                b"author" => read_text(&mut reader, &mut info.author, 1024),
                b"series" => read_text(&mut reader, &mut info.series, 1024),
                b"seriesNumber" => read_text(&mut reader, &mut info.series_number, 32),
                b"status" => read_text(&mut reader, &mut info.status, 32),
                b"updated" => read_text(&mut reader, &mut info.updated, 64),
                b"customCover" => info.custom_cover = reader.boolean().unwrap_or(false),
                b"genres" => {
                    if reader.array() {
                        while reader.next_item() {
                            text.clear();
                            if reader.kind() == Kind::String && reader.text(&mut text, 128) {
                                info.genres.push(text.clone());
                            } else {
                                reader.skip();
                            }
                        }
                    }
                }
                b"range" => {
                    if reader.kind() == Kind::Object && reader.object() {
                        let mut from = 1u32;
                        let mut to = None;
                        let mut rkey = Key::new();
                        while reader.next_key(&mut rkey) {
                            match rkey.bytes() {
                                b"from" => from = reader.integer().unwrap_or(1).max(1),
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
                        info.range = Some(Range { from, to });
                    } else {
                        reader.skip();
                    }
                }
                b"chapters" => {
                    if reader.array() {
                        while reader.next_item() {
                            if let Some(chapter) = parse_chapter(&mut reader) {
                                info.chapters.push(chapter);
                            }
                        }
                    }
                }
                _ => reader.skip(),
            }
        }
        if reader.failed() {
            return Err(reader.error().unwrap_or(Error::Malformed));
        }
        Ok(info)
    }
}

fn read_text<S: Source>(reader: &mut Reader<'_, S>, out: &mut String, max: usize) {
    out.clear();
    if reader.kind() == Kind::String || reader.kind() == Kind::Number {
        reader.text(out, max);
    } else {
        reader.skip();
    }
}

fn parse_chapter<S: Source>(reader: &mut Reader<'_, S>) -> Option<ChapterRef> {
    if !reader.object() {
        return None;
    }
    let mut chapter = ChapterRef::default();
    let mut key = Key::new();
    while reader.next_key(&mut key) {
        match key.bytes() {
            b"id" => read_text(reader, &mut chapter.id, 256),
            b"title" => read_text(reader, &mut chapter.title, 1024),
            b"file" => read_text(reader, &mut chapter.file, 256),
            _ => reader.skip(),
        }
    }
    if chapter.file.is_empty() {
        None
    } else {
        Some(chapter)
    }
}

pub fn read_info<R: ReadAt>(archive: &ZipArchive<R>) -> Result<EpubInfo, Error> {
    let entry = archive
        .entry("META-INF/royalroad.json")
        .ok_or(Error::NotFound)?;
    let bytes = archive.read_entry(entry)?;
    EpubInfo::from_json(&bytes)
}

pub fn find_cover_name<R: ReadAt>(archive: &ZipArchive<R>) -> Option<String> {
    for name in ["OEBPS/cover.jpg", "OEBPS/cover.jpeg", "OEBPS/cover.png"] {
        if archive.entry(name).is_some() {
            return Some(name.to_string());
        }
    }
    None
}

/// Description XHTML carried in the old title page (after `<hr/>`).
pub fn read_description<R: ReadAt>(archive: &ZipArchive<R>) -> String {
    let Some(entry) = archive.entry("OEBPS/title.xhtml") else {
        return String::new();
    };
    let Ok(bytes) = archive.read_entry(entry) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let Some(hr) = text.find("<hr/>").or_else(|| text.find("<hr />")) else {
        return String::new();
    };
    let after = &text[hr..];
    let start = after.find('>').map_or(0, |at| at + 1);
    let body = &after[start..];
    let end = body.find("</body>").unwrap_or(body.len());
    body[..end].trim().to_string()
}

pub fn page(title: &str, body: &str, extra_head: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n\
<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"en\" xml:lang=\"en\">\n\
<head><meta charset=\"utf-8\"/><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/>{}</head>\n\
<body>\n{}\n</body>\n</html>\n",
        xml_escape(title),
        extra_head,
        body
    )
}

pub fn chapter_page(title: &str, body_html: &str) -> String {
    page(
        title,
        &format!(
            "<section epub:type=\"chapter\"><h2>{}</h2>\n{}\n</section>",
            xml_escape(title),
            body_html
        ),
        "",
    )
}

pub fn mime_of_name(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        _ => "application/octet-stream",
    }
}

pub struct BuildInfo<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub author: &'a str,
    pub series: &'a str,
    pub series_number: &'a str,
    pub status: &'a str,
    pub url: &'a str,
    pub source_name: &'a str,
    pub updated: &'a str,
    pub genres: &'a [String],
    pub description_html: &'a str,
    pub range: Option<Range>,
    pub custom_cover: bool,
    /// Cover file name in OEBPS/ (e.g. "cover.jpg") and its mime type.
    pub cover: Option<(&'a str, &'a str)>,
}

pub fn generated_info(book: &BuildInfo<'_>, chapters: &[ChapterRef]) -> EpubInfo {
    EpubInfo {
        fiction_id: book.id.to_string(),
        url: book.url.to_string(),
        title: book.title.to_string(),
        author: book.author.to_string(),
        series: book.series.to_string(),
        series_number: book.series_number.to_string(),
        status: book.status.to_string(),
        updated: book.updated.to_string(),
        genres: book.genres.to_vec(),
        range: book.range,
        custom_cover: book.custom_cover,
        chapters: chapters.to_vec(),
    }
}

/// Write the generated metadata/chapter-list entries (mimetype first). Old
/// chapter entries and image/cover entries are copied/added afterwards by the
/// job, before `zip.finish()`.
#[allow(clippy::too_many_arguments)]
pub fn write_generated_entries(
    zip: &mut crate::zip::StoredZip<'_>,
    book: &BuildInfo<'_>,
    chapters: &[ChapterRef],
    image_names: &[String],
) -> Result<(), Error> {
    let info = generated_info(book, chapters);
    zip.add_bytes("mimetype", b"application/epub+zip")?;
    zip.add_bytes(
        "META-INF/container.xml",
        concat!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
            "<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">",
            "<rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/>",
            "</rootfiles></container>\n"
        )
        .as_bytes(),
    )?;
    zip.add_bytes("META-INF/royalroad.json", info.to_json().as_bytes())?;
    zip.add_bytes("OEBPS/style.css", CSS_TEXT.as_bytes())?;

    let mut items = Vec::new();
    items.push("<item id=\"css\" href=\"style.css\" media-type=\"text/css\"/>".to_string());
    items.push("<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>".to_string());
    items.push(
        "<item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>".to_string(),
    );
    let mut spine: Vec<String> = Vec::new();
    if let Some((cover, mime)) = book.cover {
        let cover_xhtml = page(
            "Cover",
            &format!(
                "<div class=\"center\"><img class=\"cover\" src=\"{}\" alt=\"Cover\"/></div>",
                xml_escape(cover)
            ),
            "",
        );
        zip.add_bytes("OEBPS/cover.xhtml", cover_xhtml.as_bytes())?;
        items.push(format!(
            "<item id=\"cover-img\" href=\"{}\" media-type=\"{}\" properties=\"cover-image\"/>",
            xml_escape(cover),
            xml_escape(mime)
        ));
        items.push(
            "<item id=\"cover\" href=\"cover.xhtml\" media-type=\"application/xhtml+xml\"/>"
                .to_string(),
        );
        spine.push("<itemref idref=\"cover\"/>".to_string());
    }

    let title_html = title_page(book, chapters);
    zip.add_bytes("OEBPS/title.xhtml", title_html.as_bytes())?;
    items.push(
        "<item id=\"title\" href=\"title.xhtml\" media-type=\"application/xhtml+xml\"/>"
            .to_string(),
    );
    spine.push("<itemref idref=\"title\"/>".to_string());

    for (i, chapter) in chapters.iter().enumerate() {
        items.push(format!(
            "<item id=\"c{}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>",
            i,
            xml_escape(&chapter.file)
        ));
        spine.push(format!("<itemref idref=\"c{}\"/>", i));
    }
    for (i, name) in image_names.iter().enumerate() {
        let href = name.strip_prefix("images/").unwrap_or(name);
        items.push(format!(
            "<item id=\"i{}\" href=\"images/{}\" media-type=\"{}\"/>",
            i,
            xml_escape(href),
            mime_of_name(href)
        ));
    }

    let modified = if book.updated.is_empty() {
        "2026-01-01T00:00:00Z"
    } else {
        book.updated
    };
    let description_text = html_to_text(book.description_html);
    let mut opf = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\">\n",
    );
    opf.push_str("<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">");
    opf.push_str(&format!(
        "<dc:identifier id=\"uid\">royalroad-{}</dc:identifier>",
        xml_escape(book.id)
    ));
    opf.push_str(&format!(
        "<dc:title>{}</dc:title><dc:creator>{}</dc:creator>",
        xml_escape(book.title),
        xml_escape(book.author)
    ));
    for genre in book.genres {
        opf.push_str(&format!("<dc:subject>{}</dc:subject>", xml_escape(genre)));
    }
    opf.push_str("<dc:language>en</dc:language>");
    opf.push_str(&format!(
        "<dc:publisher>{}</dc:publisher><dc:source>{}</dc:source>",
        xml_escape(if book.source_name.is_empty() {
            "Royal Road"
        } else {
            book.source_name
        }),
        xml_escape(book.url)
    ));
    if !description_text.is_empty() {
        opf.push_str(&format!(
            "<dc:description>{}</dc:description>",
            xml_escape(&description_text)
        ));
    }
    opf.push_str(&format!(
        "<meta property=\"dcterms:modified\">{}</meta>",
        xml_escape(modified)
    ));
    if book.cover.is_some() {
        opf.push_str("<meta name=\"cover\" content=\"cover-img\"/>");
    }
    if !book.series.is_empty() {
        opf.push_str(&format!(
            "<meta name=\"calibre:series\" content=\"{}\"/>",
            xml_escape(book.series)
        ));
        if !book.series_number.is_empty() {
            opf.push_str(&format!(
                "<meta name=\"calibre:series_index\" content=\"{}\"/>",
                xml_escape(book.series_number)
            ));
        }
    }
    opf.push_str("</metadata>\n<manifest>");
    for item in &items {
        opf.push_str(item);
    }
    opf.push_str("</manifest>\n<spine toc=\"ncx\">");
    for ref_ in &spine {
        opf.push_str(ref_);
    }
    opf.push_str("</spine>\n</package>\n");
    zip.add_bytes("OEBPS/content.opf", opf.as_bytes())?;

    let nav = page(
        "Contents",
        &format!(
            "<nav epub:type=\"toc\" id=\"toc\"><h2>Contents</h2><ol>{}</ol></nav>",
            chapters
                .iter()
                .map(|c| format!(
                    "<li><a href=\"{}\">{}</a></li>",
                    xml_escape(&c.file),
                    xml_escape(&c.title)
                ))
                .collect::<String>()
        ),
        "",
    );
    zip.add_bytes("OEBPS/nav.xhtml", nav.as_bytes())?;
    let ncx = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\">\
<head><meta name=\"dtb:uid\" content=\"{}\"/></head><docTitle><text>{}</text></docTitle><navMap>{}</navMap></ncx>\n",
        xml_escape(&format!("royalroad-{}", book.id)),
        xml_escape(book.title),
        chapters
            .iter()
            .enumerate()
            .map(|(i, c)| format!(
                "<navPoint id=\"n{}\" playOrder=\"{}\"><navLabel><text>{}</text></navLabel><content src=\"{}\"/></navPoint>",
                i,
                i + 1,
                xml_escape(&c.title),
                xml_escape(&c.file)
            ))
            .collect::<String>()
    );
    zip.add_bytes("OEBPS/toc.ncx", ncx.as_bytes())?;
    Ok(())
}

fn title_page(book: &BuildInfo<'_>, chapters: &[ChapterRef]) -> String {
    let updated = if book.updated.len() >= 10 {
        &book.updated[..10]
    } else {
        book.updated
    };
    let mut body = format!(
        "<h1>{}</h1><p class=\"meta\">by {}</p><p class=\"meta\">{} · {} chapters · updated {}</p>",
        xml_escape(book.title),
        xml_escape(book.author),
        xml_escape(book.status),
        chapters.len(),
        xml_escape(updated)
    );
    if !book.genres.is_empty() {
        let genres: Vec<String> = book.genres.iter().map(|g| xml_escape(g)).collect();
        body.push_str(&format!(
            "<p class=\"meta\">Genres: {}</p>",
            genres.join(", ")
        ));
    }
    body.push_str(&format!(
        "<p class=\"meta\">{}</p><hr/>{}",
        xml_escape(book.url),
        book.description_html
    ));
    page(book.title, &body, "")
}

pub fn verify_epub<R: ReadAt>(archive: &ZipArchive<R>) -> Result<(), Error> {
    for required in [
        "mimetype",
        "META-INF/container.xml",
        "META-INF/royalroad.json",
        "OEBPS/content.opf",
    ] {
        if archive.entry(required).is_none() {
            return Err(Error::Malformed);
        }
    }
    let mimetype = archive.read_entry(archive.entry("mimetype").ok_or(Error::NotFound)?)?;
    if mimetype != b"application/epub+zip" {
        return Err(Error::Malformed);
    }
    Ok(())
}

/// Number of a chapter title for `library.json`'s `chNums`.
pub fn title_chapter_num(title: &str) -> Option<Num> {
    crate::pw::chapter_num(title)
}
