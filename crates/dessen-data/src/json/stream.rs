//! A small streaming JSON parser over ranged reads.
//!
//! Originally the Firmware Downloader's parser over its ranged response file.
//! The app never holds a whole metadata response in memory: the release
//! response is ~32 KB (most of it the release body), and a non-PSRAM board
//! gives the whole app 64 KB. The parser reads 256-byte chunks through
//! [`ReadAt`] (on the device `dsn_fs_read_at` over the cached response file)
//! and only builds the strings and lists its caller asks for. Large fields
//! such as the release body are skipped in place and object keys go into a
//! fixed stack buffer, so they allocate nothing.

use alloc::string::String;

/// A ranged read over one file: up to `out.len()` bytes from `offset`, the
/// number of bytes read (0 at end of file), or a negative error.
pub trait ReadAt {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32;
}

impl<T: ReadAt + ?Sized> ReadAt for &T {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        (**self).read_at(offset, out)
    }
}

/// A byte slice as a [`ReadAt`], for unit tests and small in-memory inputs.
pub struct SliceRead<'a>(pub &'a [u8]);

impl ReadAt for SliceRead<'_> {
    fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
        let start = offset as usize;
        if start >= self.0.len() {
            return 0;
        }
        let n = out.len().min(self.0.len() - start);
        out[..n].copy_from_slice(&self.0[start..start + n]);
        n as i32
    }
}

pub const CHUNK: usize = 256;
/// The largest metadata response the parser accepts. Real responses are
/// 1-32 KB; anything past this is refused instead of streamed forever.
pub const MAX_BYTES: u32 = 128 * 1024;
const MAX_DEPTH: u8 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonError {
    Io,
    TooLarge,
    Syntax,
    Depth,
}

pub struct Parser<'a> {
    src: &'a dyn ReadAt,
    buf: [u8; CHUNK],
    pos: usize,
    len: usize,
    offset: u32,
    total: u32,
}

impl<'a> Parser<'a> {
    pub fn new(src: &'a dyn ReadAt) -> Self {
        Parser {
            src,
            buf: [0; CHUNK],
            pos: 0,
            len: 0,
            offset: 0,
            total: 0,
        }
    }

    #[inline(never)]
    fn fill(&mut self) -> Result<bool, JsonError> {
        if self.pos < self.len {
            return Ok(true);
        }
        let remaining = MAX_BYTES.saturating_sub(self.total);
        if remaining == 0 {
            let mut probe = [0u8; 1];
            let n = self.src.read_at(self.offset, &mut probe);
            if n < 0 {
                return Err(JsonError::Io);
            }
            return if n == 0 {
                Ok(false)
            } else {
                Err(JsonError::TooLarge)
            };
        }
        let cap = (CHUNK as u32).min(remaining) as usize;
        let n = self.src.read_at(self.offset, &mut self.buf[..cap]);
        if n < 0 {
            return Err(JsonError::Io);
        }
        if n == 0 {
            return Ok(false);
        }
        let n = (n as usize).min(cap);
        self.pos = 0;
        self.len = n;
        self.offset = self
            .offset
            .checked_add(n as u32)
            .ok_or(JsonError::TooLarge)?;
        self.total += n as u32;
        Ok(true)
    }

    pub fn peek(&mut self) -> Result<Option<u8>, JsonError> {
        if self.fill()? {
            Ok(Some(self.buf[self.pos]))
        } else {
            Ok(None)
        }
    }

    fn bump(&mut self) -> Result<Option<u8>, JsonError> {
        if self.fill()? {
            let byte = self.buf[self.pos];
            self.pos += 1;
            Ok(Some(byte))
        } else {
            Ok(None)
        }
    }

    #[inline(never)]
    pub fn skip_ws(&mut self) -> Result<(), JsonError> {
        while let Some(byte) = self.peek()? {
            if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                self.pos += 1;
            } else {
                break;
            }
        }
        Ok(())
    }

    #[inline(never)]
    pub fn expect(&mut self, want: u8) -> Result<(), JsonError> {
        self.skip_ws()?;
        match self.bump()? {
            Some(byte) if byte == want => Ok(()),
            _ => Err(JsonError::Syntax),
        }
    }

    #[inline(never)]
    pub fn eat(&mut self, want: u8) -> Result<bool, JsonError> {
        self.skip_ws()?;
        if self.peek()? == Some(want) {
            self.pos += 1;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Checks that only whitespace remains.
    pub fn finish(&mut self) -> Result<(), JsonError> {
        self.skip_ws()?;
        if self.peek()?.is_none() {
            Ok(())
        } else {
            Err(JsonError::Syntax)
        }
    }

    #[inline(never)]
    fn hex4(&mut self) -> Result<u16, JsonError> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let byte = self.bump()?.ok_or(JsonError::Syntax)?;
            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => return Err(JsonError::Syntax),
            };
            value = value * 16 + u16::from(digit);
        }
        Ok(value)
    }

    /// Reads a JSON string into `out` (appending), decoding escapes and
    /// UTF-8.
    #[inline(never)]
    pub fn string(&mut self, out: &mut String) -> Result<(), JsonError> {
        self.string_capped(out, usize::MAX)
    }

    /// Reads a JSON string into `out` (appending), keeping at most `max`
    /// bytes of it and skipping the rest of the string.
    #[inline(never)]
    pub fn string_capped(&mut self, out: &mut String, max: usize) -> Result<(), JsonError> {
        self.skip_ws()?;
        if self.bump()? != Some(b'"') {
            return Err(JsonError::Syntax);
        }
        let push = |out: &mut String, ch: char| {
            if ch.len_utf8() <= max.saturating_sub(out.len()) {
                out.push(ch);
            }
        };
        loop {
            let byte = self.bump()?.ok_or(JsonError::Syntax)?;
            match byte {
                b'"' => return Ok(()),
                b'\\' => {
                    let escape = self.bump()?.ok_or(JsonError::Syntax)?;
                    let ch = match escape {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{0008}',
                        b'f' => '\u{000C}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let code = self.hex4()?;
                            char::from_u32(u32::from(code)).ok_or(JsonError::Syntax)?
                        }
                        _ => return Err(JsonError::Syntax),
                    };
                    push(out, ch);
                }
                byte if byte < 0x20 => return Err(JsonError::Syntax),
                byte if byte < 0x80 => push(out, byte as char),
                byte => {
                    let need = if byte & 0xE0 == 0xC0 {
                        1
                    } else if byte & 0xF0 == 0xE0 {
                        2
                    } else if byte & 0xF8 == 0xF0 {
                        3
                    } else {
                        return Err(JsonError::Syntax);
                    };
                    let mut code = u32::from(byte & (0xFF >> (need + 2)));
                    for _ in 0..need {
                        let cont = self.bump()?.ok_or(JsonError::Syntax)?;
                        if cont & 0xC0 != 0x80 {
                            return Err(JsonError::Syntax);
                        }
                        code = (code << 6) | u32::from(cont & 0x3F);
                    }
                    let ch = char::from_u32(code).ok_or(JsonError::Syntax)?;
                    push(out, ch);
                }
            }
        }
    }

    #[inline(never)]
    fn skip_string(&mut self) -> Result<(), JsonError> {
        self.skip_ws()?;
        if self.bump()? != Some(b'"') {
            return Err(JsonError::Syntax);
        }
        loop {
            let byte = self.bump()?.ok_or(JsonError::Syntax)?;
            match byte {
                b'"' => return Ok(()),
                b'\\' => match self.bump()?.ok_or(JsonError::Syntax)? {
                    b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                    b'u' => {
                        self.hex4()?;
                    }
                    _ => return Err(JsonError::Syntax),
                },
                byte if byte < 0x20 => return Err(JsonError::Syntax),
                _ => {}
            }
        }
    }

    fn literal(&mut self, word: &[u8]) -> Result<(), JsonError> {
        for &want in word {
            match self.bump()? {
                Some(byte) if byte == want => {}
                _ => return Err(JsonError::Syntax),
            }
        }
        Ok(())
    }

    fn skip_number(&mut self) -> Result<(), JsonError> {
        let mut any = false;
        while let Some(byte) = self.peek()? {
            if byte.is_ascii_digit() || matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E') {
                self.pos += 1;
                any = true;
            } else {
                break;
            }
        }
        if any { Ok(()) } else { Err(JsonError::Syntax) }
    }

    /// Skips one JSON value of any shape.
    #[inline(never)]
    pub fn skip_value(&mut self) -> Result<(), JsonError> {
        self.skip_value_depth(0)
    }

    fn skip_value_depth(&mut self, depth: u8) -> Result<(), JsonError> {
        if depth > MAX_DEPTH {
            return Err(JsonError::Depth);
        }
        self.skip_ws()?;
        match self.peek()?.ok_or(JsonError::Syntax)? {
            b'"' => self.skip_string(),
            b'{' => {
                self.pos += 1;
                loop {
                    let mut key = [0u8; 32];
                    match self.next_key(&mut key)? {
                        Some(_) => self.skip_value_depth(depth + 1)?,
                        None => return Ok(()),
                    }
                    if self.end_or_comma()? {
                        return Ok(());
                    }
                }
            }
            b'[' => {
                self.pos += 1;
                while self.next_item()? {
                    self.skip_value_depth(depth + 1)?;
                    if self.close_or_comma()? {
                        return Ok(());
                    }
                }
                Ok(())
            }
            b't' => self.literal(b"true"),
            b'f' => self.literal(b"false"),
            b'n' => self.literal(b"null"),
            b'-' | b'0'..=b'9' => self.skip_number(),
            _ => Err(JsonError::Syntax),
        }
    }

    /// Reads an unsigned integer.
    #[inline(never)]
    pub fn u32(&mut self) -> Result<u32, JsonError> {
        self.skip_ws()?;
        let mut any = false;
        let mut value: u32 = 0;
        while let Some(byte) = self.peek()? {
            if byte.is_ascii_digit() {
                self.pos += 1;
                any = true;
                value = value
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(u32::from(byte - b'0')))
                    .ok_or(JsonError::TooLarge)?;
            } else {
                break;
            }
        }
        if any {
            Ok(value)
        } else {
            Err(JsonError::Syntax)
        }
    }

    /// Reads `true` or `false`.
    #[inline(never)]
    pub fn bool(&mut self) -> Result<bool, JsonError> {
        self.skip_ws()?;
        if self.peek()? == Some(b't') {
            self.literal(b"true")?;
            Ok(true)
        } else {
            self.literal(b"false")?;
            Ok(false)
        }
    }

    /// After `{` or a value and comma: reads the next key, decoded into
    /// `out`, and its colon; returns its length, or `None` after consuming
    /// `}`.
    #[inline(never)]
    pub fn next_key(&mut self, out: &mut [u8]) -> Result<Option<usize>, JsonError> {
        self.skip_ws()?;
        if self.peek()? == Some(b'}') {
            self.pos += 1;
            return Ok(None);
        }
        if self.bump()? != Some(b'"') {
            return Err(JsonError::Syntax);
        }
        let mut len = 0usize;
        loop {
            let byte = self.bump()?.ok_or(JsonError::Syntax)?;
            let decoded = match byte {
                b'"' => {
                    self.expect(b':')?;
                    return Ok(Some(len));
                }
                b'\\' => match self.bump()?.ok_or(JsonError::Syntax)? {
                    b'"' => b'"',
                    b'\\' => b'\\',
                    b'/' => b'/',
                    b'b' => 8,
                    b'f' => 12,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'u' => {
                        let code = self.hex4()?;
                        if code < 128 { code as u8 } else { b'?' }
                    }
                    _ => return Err(JsonError::Syntax),
                },
                byte if byte < 0x20 => return Err(JsonError::Syntax),
                byte if byte < 0x80 => byte,
                _ => b'?',
            };
            let Some(slot) = out.get_mut(len) else {
                return Err(JsonError::Syntax);
            };
            *slot = decoded;
            len += 1;
        }
    }

    /// After `[` or an item and comma: returns `true` if an item follows, or
    /// consumes `]` and returns `false`.
    #[inline(never)]
    pub fn next_item(&mut self) -> Result<bool, JsonError> {
        self.skip_ws()?;
        match self.peek()? {
            Some(b']') => {
                self.pos += 1;
                Ok(false)
            }
            Some(_) => Ok(true),
            None => Err(JsonError::Syntax),
        }
    }

    /// Consumes `}` after an object's value, or a comma before its next key.
    /// Returns `true` when the object ended.
    #[inline(never)]
    pub fn end_or_comma(&mut self) -> Result<bool, JsonError> {
        if self.eat(b'}')? {
            return Ok(true);
        }
        self.expect(b',')?;
        Ok(false)
    }

    /// Consumes `]` after an array's item, or a comma before its next item.
    /// Returns `true` when the array ended.
    #[inline(never)]
    pub fn close_or_comma(&mut self) -> Result<bool, JsonError> {
        if self.eat(b']')? {
            return Ok(true);
        }
        self.expect(b',')?;
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicU32, Ordering};

    struct TrackingRead<'a> {
        bytes: &'a [u8],
        max_request: AtomicU32,
        calls: AtomicU32,
    }

    impl ReadAt for TrackingRead<'_> {
        fn read_at(&self, offset: u32, out: &mut [u8]) -> i32 {
            self.max_request
                .fetch_max(out.len() as u32, Ordering::Relaxed);
            self.calls.fetch_add(1, Ordering::Relaxed);
            let start = offset as usize;
            if start >= self.bytes.len() {
                return 0;
            }
            let n = out.len().min(self.bytes.len() - start);
            out[..n].copy_from_slice(&self.bytes[start..start + n]);
            n as i32
        }
    }

    struct EndlessSpaces;

    impl ReadAt for EndlessSpaces {
        fn read_at(&self, _offset: u32, out: &mut [u8]) -> i32 {
            out.fill(b' ');
            out.len() as i32
        }
    }

    #[test]
    fn decodes_escapes_unicode_and_nested_fields() {
        let text = br#"{
            "title": "line\nquote\"slash\\solidus\/tab\t",
            "unicode": "\u00e9 caf\u00e9",
            "nested": {"a": [1, 2, {"b": false}], "nil": null},
            "count": 5350400,
            "enabled": true
        }"#;
        let reader = SliceRead(text);
        let mut parser = Parser::new(&reader);
        let mut title = String::new();
        let mut unicode = String::new();
        let mut count = 0u32;
        let mut enabled = false;
        parser.expect(b'{').unwrap();
        let mut key = [0u8; 32];
        while let Some(len) = parser.next_key(&mut key).unwrap() {
            match &key[..len] {
                b"title" => parser.string(&mut title).unwrap(),
                b"unicode" => parser.string(&mut unicode).unwrap(),
                b"nested" => parser.skip_value().unwrap(),
                b"count" => count = parser.u32().unwrap(),
                b"enabled" => enabled = parser.bool().unwrap(),
                _ => parser.skip_value().unwrap(),
            }
            if parser.end_or_comma().unwrap() {
                break;
            }
        }
        parser.finish().unwrap();
        assert_eq!(title, "line\nquote\"slash\\solidus/tab\t");
        assert_eq!(unicode, "\u{00e9} caf\u{00e9}");
        assert_eq!(count, 5_350_400);
        assert!(enabled);

        let mut capped = String::new();
        Parser::new(&SliceRead(b"\"abcdef\\n\""))
            .string_capped(&mut capped, 4)
            .unwrap();
        assert_eq!(capped, "abcd");
        let mut multi = String::new();
        Parser::new(&SliceRead("\"\u{00e9}\u{00e9}\u{00e9}\"".as_bytes()))
            .string_capped(&mut multi, 4)
            .unwrap();
        assert_eq!(multi, "\u{00e9}\u{00e9}");

        // Truncated and malformed inputs are errors, not panics.
        assert_eq!(
            Parser::new(&SliceRead(b"{\"x\":")).string(&mut String::new()),
            Err(JsonError::Syntax)
        );
        assert_eq!(
            Parser::new(&SliceRead(b"not json")).skip_value(),
            Err(JsonError::Syntax)
        );
        assert_eq!(
            Parser::new(&SliceRead(b"\"\\q\"")).skip_value(),
            Err(JsonError::Syntax)
        );
        // A response past the size cap fails with TooLarge.
        let mut parser = Parser::new(&EndlessSpaces);
        assert_eq!(parser.skip_value(), Err(JsonError::TooLarge));
    }

    #[test]
    fn streams_strings_and_arrays_across_chunks() {
        let mut text = String::from("{\"body\":\"");
        let body = "x".repeat(CHUNK * 3);
        text.push_str(&body);
        text.push_str("\",\"items\":[");
        for i in 0..90 {
            if i > 0 {
                text.push(',');
            }
            text.push_str("\"item\"");
        }
        text.push_str("]}");
        let reader = TrackingRead {
            bytes: text.as_bytes(),
            max_request: AtomicU32::new(0),
            calls: AtomicU32::new(0),
        };
        let mut parser = Parser::new(&reader);
        parser.expect(b'{').unwrap();
        let mut key = [0u8; 32];
        let mut got_body = String::new();
        let mut items = 0usize;
        while let Some(len) = parser.next_key(&mut key).unwrap() {
            match &key[..len] {
                b"body" => parser.string(&mut got_body).unwrap(),
                b"items" => {
                    parser.expect(b'[').unwrap();
                    while parser.next_item().unwrap() {
                        parser.skip_value().unwrap();
                        items += 1;
                        if parser.close_or_comma().unwrap() {
                            break;
                        }
                    }
                }
                _ => parser.skip_value().unwrap(),
            }
            if parser.end_or_comma().unwrap() {
                break;
            }
        }
        parser.finish().unwrap();
        assert_eq!(got_body, body);
        assert_eq!(items, 90);
        assert!(reader.max_request.load(Ordering::Relaxed) as usize <= CHUNK);
        assert!(reader.calls.load(Ordering::Relaxed) > 4);
    }
}
