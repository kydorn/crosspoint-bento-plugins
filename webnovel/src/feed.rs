//! Parsing Pawchive's JSON API answers (`/posts?q=`, creator pages, and
//! `/profile`) from a streaming `Source` (a file read a window at a time).

use alloc::string::String;

use crate::error::Error;
use crate::json::{Key, Kind, Reader, Source};
use crate::pw::{Post, PostFile, html_to_text};

/// Largest chapter HTML accepted for one post (bytes). A chapter larger than
/// this is refused clearly rather than exhausting the app's memory budget.
pub const MAX_CONTENT: usize = 1_500_000;

#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub id: Option<String>,
    pub name: Option<String>,
}

fn read_string<S: Source>(
    reader: &mut Reader<'_, S>,
    out: &mut String,
    max: usize,
) -> Result<(), Error> {
    out.clear();
    match reader.kind() {
        Kind::String => {
            if !reader.text(out, max) {
                return Err(Error::TooLarge);
            }
            Ok(())
        }
        Kind::Number => {
            if !reader.text(out, max) {
                return Err(Error::TooLarge);
            }
            Ok(())
        }
        _ => {
            reader.skip();
            Ok(())
        }
    }
}

fn parse_file<S: Source>(reader: &mut Reader<'_, S>) -> Result<Option<PostFile>, Error> {
    if !reader.object() {
        return Ok(None);
    }
    let mut file = PostFile::default();
    let mut any = false;
    let mut key = Key::new();
    while reader.next_key(&mut key) {
        let mut value = String::new();
        match key.bytes() {
            b"path" | b"temp_url" | b"server" | b"name" => {
                if reader.kind() == Kind::String || reader.kind() == Kind::Number {
                    read_string(reader, &mut value, 1024)?;
                    any = true;
                    match key.bytes() {
                        b"path" => file.path = value,
                        b"temp_url" => file.temp_url = value,
                        b"server" => file.server = value,
                        _ => file.name = value,
                    }
                } else {
                    reader.skip();
                }
            }
            _ => reader.skip(),
        }
    }
    if reader.failed() {
        return Err(reader.error().unwrap_or(Error::Malformed));
    }
    Ok(any.then_some(file))
}

fn parse_post<S: Source>(
    reader: &mut Reader<'_, S>,
    keep_substring: bool,
    want_content: &mut dyn FnMut(&str, &str) -> bool,
) -> Result<Option<Post>, Error> {
    if !reader.object() {
        return Ok(None);
    }
    let mut post = Post::default();
    let mut key = Key::new();
    while reader.next_key(&mut key) {
        match key.bytes() {
            b"id" => read_string(reader, &mut post.id, 64)?,
            b"user" => read_string(reader, &mut post.user, 128)?,
            b"service" => read_string(reader, &mut post.service, 32)?,
            b"title" => read_string(reader, &mut post.title, 1024)?,
            b"published" => read_string(reader, &mut post.published, 64)?,
            b"content" => {
                if want_content(&post.id, &post.title) {
                    read_string(reader, &mut post.content, MAX_CONTENT)?;
                } else {
                    reader.skip();
                }
            }
            b"substring" => {
                if keep_substring {
                    read_string(reader, &mut post.substring, 4096)?;
                } else {
                    reader.skip();
                }
            }
            b"file" => post.file = parse_file(reader)?,
            _ => reader.skip(),
        }
    }
    if reader.failed() {
        return Err(reader.error().unwrap_or(Error::Malformed));
    }
    if post.id.is_empty() {
        return Ok(None);
    }
    if keep_substring && post.substring.is_empty() && !post.content.is_empty() {
        post.substring = html_to_text(&post.content);
    }
    Ok(Some(post))
}

fn parse_posts_impl<S: Source>(
    source: S,
    window: &mut [u8],
    keep_substring: bool,
    want_content: &mut dyn FnMut(&str, &str) -> bool,
    on_post: &mut dyn FnMut(Post),
) -> Result<usize, Error> {
    let mut reader = Reader::new(source, window);
    if !reader.array() {
        return Err(reader.error().unwrap_or(Error::Malformed));
    }
    let mut raw_count = 0usize;
    while reader.next_item() {
        raw_count += 1;
        let post = parse_post(&mut reader, keep_substring, want_content)?;
        if let Some(post) = post {
            on_post(post);
        }
    }
    if reader.failed() {
        return Err(reader.error().unwrap_or(Error::Malformed));
    }
    Ok(raw_count)
}

/// Parse a Pawchive posts array: `[ {id, user, service, title, content,
/// published, file, substring}, ... ]`. Calls `on_post` for each post with a
/// non-empty id. Returns the raw item count (including skipped items), as the
/// Lua InkApp's `raw_count` does for its page-size stop rule.
pub fn parse_posts<S: Source>(
    source: S,
    window: &mut [u8],
    on_post: &mut dyn FnMut(Post),
) -> Result<usize, Error> {
    parse_posts_impl(source, window, true, &mut |_, _| true, on_post)
}

/// Parse a posts array for the updater: content strings are decoded only for
/// posts the predicate accepts (the rest are skipped in place, which is much
/// faster on the device VM for the large feed pages), and excerpts are not
/// decoded at all.
pub fn parse_posts_filtered<S: Source>(
    source: S,
    window: &mut [u8],
    want_content: &mut dyn FnMut(&str, &str) -> bool,
    on_post: &mut dyn FnMut(Post),
) -> Result<usize, Error> {
    parse_posts_impl(source, window, false, want_content, on_post)
}

/// Parse one post object (`/api/v1/<service>/user/<id>/post/<post id>`),
/// including its full content and file metadata.
pub fn parse_post_document<S: Source>(source: S, window: &mut [u8]) -> Result<Option<Post>, Error> {
    let mut reader = Reader::new(source, window);
    let post = parse_post(&mut reader, false, &mut |_, _| true)?;
    if reader.failed() {
        return Err(reader.error().unwrap_or(Error::Malformed));
    }
    Ok(post)
}

/// Parse `/api/v1/<service>/user/<id>/profile` for an id and a name.
pub fn parse_profile<S: Source>(source: S, window: &mut [u8]) -> Result<Profile, Error> {
    let mut reader = Reader::new(source, window);
    if !reader.object() {
        return Err(reader.error().unwrap_or(Error::Malformed));
    }
    let mut profile = Profile::default();
    let mut key = Key::new();
    while reader.next_key(&mut key) {
        match key.bytes() {
            b"id" => {
                let mut value = String::new();
                read_string(&mut reader, &mut value, 64)?;
                if !value.is_empty() {
                    profile.id = Some(value);
                }
            }
            b"name" => {
                let mut value = String::new();
                read_string(&mut reader, &mut value, 256)?;
                if !value.is_empty() {
                    profile.name = Some(value);
                }
            }
            _ => reader.skip(),
        }
    }
    if reader.failed() {
        return Err(reader.error().unwrap_or(Error::Malformed));
    }
    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    #[test]
    fn posts_with_escapes_and_file() {
        let json = br#"[
          {"id": 201, "user": "48257698", "service": "patreon",
           "title": "Return of the Runebound Professor - Chapter 1050",
           "content": "<p>Chapter &amp; body.</p>", "published": "2026-12-17T14:38:25",
           "file": {"path": "/a.png", "temp_url": "https://tmp/x", "server": "https://n1", "name": "a"},
           "ignored": [1,2,{"deep":true}]},
          {"id": "202", "title": "T \u00e9 \ud83d\ude00", "content": "", "published": "2026-12-16"},
          {"title": "no id"}
        ]"#;
        let mut window = [0u8; 7];
        let mut posts: Vec<Post> = Vec::new();
        let raw = parse_posts(&json[..], &mut window, &mut |post| posts.push(post)).unwrap();
        assert_eq!(raw, 3);
        assert_eq!(posts.len(), 2);
        assert_eq!(posts[0].id, "201");
        assert_eq!(posts[0].service, "patreon");
        assert_eq!(posts[0].content, "<p>Chapter &amp; body.</p>");
        assert_eq!(posts[0].substring, "Chapter & body.");
        let file = posts[0].file.as_ref().unwrap();
        assert_eq!(file.path, "/a.png");
        assert_eq!(file.temp_url, "https://tmp/x");
        assert_eq!(posts[1].title, "T é 😀");
        assert!(posts[1].file.is_none());
    }

    #[test]
    fn profile_fields() {
        let json = br#"{"id": 48257698, "name": "TheFirstDefier", "service": "patreon"}"#;
        let mut window = [0u8; 3];
        let p = parse_profile(&json[..], &mut window).unwrap();
        assert_eq!(p.id.as_deref(), Some("48257698"));
        assert_eq!(p.name.as_deref(), Some("TheFirstDefier"));
    }

    #[test]
    fn single_post_document_with_content_and_file() {
        let json = br#"{"id": 201, "user": "48257698", "service": "patreon",
            "title": "Return of the Runebound Professor - Chapter 1050",
            "content": "<p>Chapter body.</p>", "published": "2026-12-17T14:38:25",
            "file": {"path": "/a.png", "server": "https://n1", "name": "a"}}"#;
        let mut window = [0u8; 5];
        let post = parse_post_document(&json[..], &mut window)
            .unwrap()
            .unwrap();
        assert_eq!(post.id, "201");
        assert_eq!(
            post.title,
            "Return of the Runebound Professor - Chapter 1050"
        );
        assert_eq!(post.content, "<p>Chapter body.</p>");
        assert_eq!(post.file.unwrap().path, "/a.png");
    }

    #[test]
    fn broken_json_is_malformed() {
        let json = br#"[{"id": "1", "title": "x""#;
        let mut window = [0u8; 4];
        let mut count = 0;
        assert_eq!(
            parse_posts(&json[..], &mut window, &mut |_| count += 1).unwrap_err(),
            Error::Malformed
        );
        let mut window = [0u8; 4];
        assert_eq!(
            parse_profile(&b"not json"[..], &mut window).unwrap_err(),
            Error::Malformed
        );
    }
}
