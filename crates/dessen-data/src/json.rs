//! A small, bounded JSON scanner for one-object-per-line reading sessions and
//! compact plugin manifests. It validates the whole value (strings, escapes,
//! numbers, arrays, objects, literals) with a nesting cap and hands top-level
//! fields to a visitor as borrowed slices; no `serde`, no recursion beyond a
//! fixed depth.

use alloc::string::String;

pub mod stream;

const MAX_DEPTH: u8 = 12;

/// One top-level field of a JSON object.
pub enum Field<'a> {
    /// A string value: the raw bytes between its quotes (escapes intact).
    Str(&'a [u8]),
    /// An integer value that fit in an `i64`.
    Int(i64),
    /// An array value: the raw bytes between `[` and `]`.
    Array(&'a [u8]),
    /// An object value: the raw bytes including `{` and `}`.
    Object(&'a [u8]),
    /// Any other value (bool, null, fraction, out-of-range number).
    Other,
}

/// Parses one JSON object from `bytes` (surrounding whitespace allowed),
/// validating the whole document. Calls `visit` for each top-level field;
/// returns false when the input is not a single valid JSON object.
pub fn parse_object<'a>(bytes: &'a [u8], visit: &mut impl FnMut(&str, Field<'a>)) -> bool {
    let mut pos = 0usize;
    let ok = parse_object_at(bytes, &mut pos, 0, visit);
    if !ok {
        return false;
    }
    skip_ws(bytes, &mut pos);
    pos == bytes.len()
}

fn parse_object_at<'a>(
    bytes: &'a [u8],
    pos: &mut usize,
    depth: u8,
    visit: &mut dyn FnMut(&str, Field<'a>),
) -> bool {
    if depth >= MAX_DEPTH {
        return false;
    }
    skip_ws(bytes, pos);
    if bytes.get(*pos) != Some(&b'{') {
        return false;
    }
    *pos += 1;
    skip_ws(bytes, pos);
    if bytes.get(*pos) == Some(&b'}') {
        *pos += 1;
        return true;
    }
    loop {
        skip_ws(bytes, pos);
        if bytes.get(*pos) != Some(&b'"') {
            return false;
        }
        let key_at = *pos + 1;
        if !scan_string(bytes, pos) {
            return false;
        }
        let key_raw = &bytes[key_at..*pos - 1];
        let fast_key = if key_raw.len() <= 64 && !key_raw.contains(&b'\\') {
            core::str::from_utf8(key_raw).ok()
        } else {
            None
        };
        let mut key_buf = String::new();
        let key_ok;
        let key: &str = match fast_key {
            Some(key) => {
                key_ok = true;
                key
            }
            None => {
                key_ok = decode_string(key_raw, &mut key_buf, 64);
                key_buf.as_str()
            }
        };
        skip_ws(bytes, pos);
        if bytes.get(*pos) != Some(&b':') {
            return false;
        }
        *pos += 1;
        skip_ws(bytes, pos);
        let value = match bytes.get(*pos) {
            Some(&b'"') => {
                let at = *pos + 1;
                if !scan_string(bytes, pos) {
                    return false;
                }
                Field::Str(&bytes[at..*pos - 1])
            }
            Some(&b'[') => {
                let open = *pos;
                if !scan_array(bytes, pos, depth + 1) {
                    return false;
                }
                Field::Array(&bytes[open + 1..*pos - 1])
            }
            Some(&b'{') => {
                let open = *pos;
                if !parse_object_at(bytes, pos, depth + 1, &mut |_, _| {}) {
                    return false;
                }
                Field::Object(&bytes[open..*pos])
            }
            _ => {
                if let Some(value) = parse_number(bytes, pos) {
                    value
                } else if !scan_literal(bytes, pos) {
                    return false;
                } else {
                    Field::Other
                }
            }
        };
        if key_ok {
            visit(key, value);
        }
        skip_ws(bytes, pos);
        match bytes.get(*pos) {
            Some(&b',') => {
                *pos += 1;
            }
            Some(&b'}') => {
                *pos += 1;
                return true;
            }
            _ => return false,
        }
    }
}

fn scan_array(bytes: &[u8], pos: &mut usize, depth: u8) -> bool {
    if depth >= MAX_DEPTH {
        return false;
    }
    if bytes.get(*pos) != Some(&b'[') {
        return false;
    }
    *pos += 1;
    skip_ws(bytes, pos);
    if bytes.get(*pos) == Some(&b']') {
        *pos += 1;
        return true;
    }
    loop {
        skip_ws(bytes, pos);
        match bytes.get(*pos) {
            Some(&b'"') => {
                if !scan_string(bytes, pos) {
                    return false;
                }
            }
            Some(&b'[') => {
                if !scan_array(bytes, pos, depth + 1) {
                    return false;
                }
            }
            Some(&b'{') => {
                if !parse_object_at(bytes, pos, depth + 1, &mut |_, _| {}) {
                    return false;
                }
            }
            Some(_) => {
                if parse_number(bytes, pos).is_none() && !scan_literal(bytes, pos) {
                    return false;
                }
            }
            None => return false,
        }
        skip_ws(bytes, pos);
        match bytes.get(*pos) {
            Some(&b',') => *pos += 1,
            Some(&b']') => {
                *pos += 1;
                return true;
            }
            _ => return false,
        }
    }
}

fn scan_literal(bytes: &[u8], pos: &mut usize) -> bool {
    for lit in [&b"true"[..], &b"false"[..], &b"null"[..]] {
        if bytes.get(*pos..*pos + lit.len()) == Some(lit) {
            *pos += lit.len();
            return true;
        }
    }
    false
}

/// Scans a JSON string starting at its opening quote, validating escapes and
/// control bytes, and leaves `pos` just past the closing quote.
fn scan_string(bytes: &[u8], pos: &mut usize) -> bool {
    if bytes.get(*pos) != Some(&b'"') {
        return false;
    }
    *pos += 1;
    loop {
        let Some(&byte) = bytes.get(*pos) else {
            return false;
        };
        *pos += 1;
        match byte {
            b'"' => return true,
            b'\\' => {
                let Some(&esc) = bytes.get(*pos) else {
                    return false;
                };
                *pos += 1;
                match esc {
                    b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                    b'u' => {
                        for _ in 0..4 {
                            let Some(&hex) = bytes.get(*pos) else {
                                return false;
                            };
                            if !hex.is_ascii_hexdigit() {
                                return false;
                            }
                            *pos += 1;
                        }
                    }
                    _ => return false,
                }
            }
            0x00..=0x1f => return false,
            _ => {}
        }
    }
}

fn parse_number(bytes: &[u8], pos: &mut usize) -> Option<Field<'static>> {
    let start = *pos;
    if bytes.get(*pos) == Some(&b'-') {
        *pos += 1;
    }
    match bytes.get(*pos) {
        Some(b'0') => *pos += 1,
        Some(b'1'..=b'9') => {
            while matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
                *pos += 1;
            }
        }
        _ => {
            *pos = start;
            return None;
        }
    }
    let mut integer = true;
    if bytes.get(*pos) == Some(&b'.') {
        integer = false;
        *pos += 1;
        if !matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
            *pos = start;
            return None;
        }
        while matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
            *pos += 1;
        }
    }
    if matches!(bytes.get(*pos), Some(b'e' | b'E')) {
        integer = false;
        *pos += 1;
        if matches!(bytes.get(*pos), Some(b'+' | b'-')) {
            *pos += 1;
        }
        if !matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
            *pos = start;
            return None;
        }
        while matches!(bytes.get(*pos), Some(b'0'..=b'9')) {
            *pos += 1;
        }
    }
    if !integer {
        return Some(Field::Other);
    }
    let mut value: i64 = 0;
    let negative = bytes[start] == b'-';
    let digits = if negative {
        &bytes[start + 1..*pos]
    } else {
        &bytes[start..*pos]
    };
    for &digit in digits {
        let digit = i64::from(digit - b'0');
        let Some(next) = value.checked_mul(10).and_then(|v| {
            if negative {
                v.checked_sub(digit)
            } else {
                v.checked_add(digit)
            }
        }) else {
            return Some(Field::Other);
        };
        value = next;
    }
    Some(Field::Int(value))
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while matches!(bytes.get(*pos), Some(b' ' | b'\t' | b'\r' | b'\n')) {
        *pos += 1;
    }
}

/// Decodes a raw JSON string body (between quotes) into `out`, stopping once
/// `max_bytes` UTF-8 bytes are stored. Returns false when an escape or UTF-8
/// sequence is invalid.
pub fn decode_string(raw: &[u8], out: &mut String, max_bytes: usize) -> bool {
    let budget = max_bytes.saturating_sub(out.len());
    if budget > 0 {
        let reserve = raw.len().min(budget);
        if out.capacity() < out.len() + reserve && out.try_reserve(reserve).is_err() {
            return false;
        }
    }
    let mut at = 0usize;
    while at < raw.len() {
        if raw[at] != b'\\' {
            let start = at;
            while at < raw.len() && raw[at] != b'\\' {
                at += 1;
            }
            let Ok(text) = core::str::from_utf8(&raw[start..at]) else {
                return false;
            };
            if out.len() < max_bytes && !text.is_empty() {
                let room = max_bytes - out.len();
                if text.len() <= room {
                    out.push_str(text);
                } else {
                    let mut end = room;
                    while end > 0 && !text.is_char_boundary(end) {
                        end -= 1;
                    }
                    out.push_str(&text[..end]);
                }
            }
            continue;
        }
        at += 1;
        let Some(&esc) = raw.get(at) else {
            return false;
        };
        at += 1;
        let piece: &str = match esc {
            b'"' => "\"",
            b'\\' => "\\",
            b'/' => "/",
            b'b' => "\u{0008}",
            b'f' => "\u{000c}",
            b'n' => "\n",
            b'r' => "\r",
            b't' => "\t",
            b'u' => {
                let Some(code) = hex4(raw, &mut at) else {
                    return false;
                };
                let mut scalar = u32::from(code);
                if (0xd800..=0xdbff).contains(&code) {
                    if raw.get(at) == Some(&b'\\') && raw.get(at + 1) == Some(&b'u') {
                        at += 2;
                        let Some(low) = hex4(raw, &mut at) else {
                            return false;
                        };
                        if (0xdc00..=0xdfff).contains(&low) {
                            scalar = 0x10000
                                + (u32::from(code - 0xd800) << 10)
                                + u32::from(low - 0xdc00);
                        } else {
                            scalar = 0xfffd;
                        }
                    } else {
                        scalar = 0xfffd;
                    }
                } else if (0xdc00..=0xdfff).contains(&code) {
                    scalar = 0xfffd;
                }
                let ch = char::from_u32(scalar).unwrap_or('\u{fffd}');
                let mut buf = [0u8; 4];
                let piece = ch.encode_utf8(&mut buf);
                if out.len() < max_bytes && out.len() + piece.len() <= max_bytes {
                    out.push_str(piece);
                }
                continue;
            }
            _ => return false,
        };
        if out.len() < max_bytes && out.len() + piece.len() <= max_bytes {
            out.push_str(piece);
        }
    }
    true
}

fn hex4(raw: &[u8], at: &mut usize) -> Option<u16> {
    let mut value = 0u16;
    for _ in 0..4 {
        let digit = *raw.get(*at)?;
        *at += 1;
        let nibble = match digit {
            b'0'..=b'9' => u16::from(digit - b'0'),
            b'a'..=b'f' => u16::from(digit - b'a') + 10,
            b'A'..=b'F' => u16::from(digit - b'A') + 10,
            _ => return None,
        };
        value = (value << 4) | nibble;
    }
    Some(value)
}

/// Parses a raw JSON array body (`[...]` interior) of strings only, handing
/// each decoded string (clamped to 64 bytes) to `visit`. Rejects (false) once
/// more than `max_tokens` elements have been seen or when `visit` returns
/// false, without collecting the array; malformed bodies or non-string
/// elements also return false.
pub fn parse_string_array_bounded(
    raw: &[u8],
    max_tokens: usize,
    visit: &mut impl FnMut(&str) -> bool,
) -> bool {
    let mut pos = 0usize;
    let mut count = 0usize;
    skip_ws(raw, &mut pos);
    if pos == raw.len() {
        return true;
    }
    loop {
        skip_ws(raw, &mut pos);
        if raw.get(pos) != Some(&b'"') {
            return false;
        }
        if count >= max_tokens {
            return false;
        }
        count += 1;
        let at = pos + 1;
        if !scan_string(raw, &mut pos) {
            return false;
        }
        let mut text = String::new();
        if !decode_string(&raw[at..pos - 1], &mut text, 64) {
            return false;
        }
        if !visit(&text) {
            return false;
        }
        skip_ws(raw, &mut pos);
        match raw.get(pos) {
            Some(&b',') => pos += 1,
            Some(&b']') => return false, // unreachable: interior has no bracket
            None => return true,
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_object_and_escapes() {
        let text = br#"{"doc":"a\"b\\c","start":1763974800,"flag":true,"arr":["x","y"],"f":1.5}"#;
        let mut doc = String::new();
        let mut start = 0;
        let mut arr_count = 0;
        let ok = parse_object(text, &mut |key, field| match (key, field) {
            ("doc", Field::Str(raw)) => assert!(decode_string(raw, &mut doc, 64)),
            ("start", Field::Int(value)) => start = value,
            ("arr", Field::Array(raw)) => {
                assert!(parse_string_array_bounded(raw, 8, &mut |_| {
                    arr_count += 1;
                    true
                }));
            }
            _ => {}
        });
        assert!(ok);
        assert_eq!(doc, "a\"b\\c");
        assert_eq!(start, 1_763_974_800);
        assert_eq!(arr_count, 2);
    }

    #[test]
    fn nested_objects_keep_their_raw_bytes() {
        let text = br#"{"browse":{"format":"json","url":"https://example.test/c"},"n":1}"#;
        let mut nested = 0;
        let ok = parse_object(text, &mut |key, field| {
            if let ("browse", Field::Object(raw)) = (key, field) {
                nested += 1;
                let mut url = String::new();
                assert!(parse_object(raw, &mut |k, f| {
                    if k == "url"
                        && let Field::Str(v) = f
                    {
                        assert!(decode_string(v, &mut url, 64));
                    }
                }));
                assert_eq!(url, "https://example.test/c");
            }
        });
        assert!(ok);
        assert_eq!(nested, 1);
    }

    #[test]
    fn rejects_malformed_json() {
        for bad in [
            &b"[]"[..],
            br#"{"a":1,}"#,
            br#"{"a":"unterminated}"#,
            br#"{"a":01}"#,
            br#"{"a":1} junk"#,
            br#"{"a":"\q"}"#,
        ] {
            assert!(!parse_object(bad, &mut |_, _| {}), "{:?}", bad);
        }
    }

    #[test]
    fn decodes_unicode_and_clamps() {
        let raw = br#"caf\u00e9"#;
        let mut out = String::new();
        assert!(decode_string(raw, &mut out, 64));
        assert_eq!(out, "café");
        let mut clamped = String::new();
        assert!(decode_string(b"abcdef", &mut clamped, 3));
        assert_eq!(clamped, "abc");
    }

    #[test]
    fn integer_bounds_including_i64_min_and_overflow() {
        fn int_of(text: &[u8]) -> Option<Field<'_>> {
            let mut got = None;
            assert!(parse_object(text, &mut |key, field| {
                if key == "n" {
                    got = Some(field);
                }
            }));
            got
        }
        let Some(Field::Int(min)) = int_of(br#"{"n":-9223372036854775808}"#) else {
            panic!("i64::MIN should parse as Int");
        };
        assert_eq!(min, i64::MIN);
        let Some(Field::Int(max)) = int_of(br#"{"n":9223372036854775807}"#) else {
            panic!("i64::MAX should parse as Int");
        };
        assert_eq!(max, i64::MAX);
        assert!(matches!(
            int_of(br#"{"n":9223372036854775808}"#),
            Some(Field::Other)
        ));
        assert!(matches!(
            int_of(br#"{"n":-9223372036854775809}"#),
            Some(Field::Other)
        ));
        let Some(Field::Int(neg_zero)) = int_of(br#"{"n":-0}"#) else {
            panic!("-0 should parse as Int(0)");
        };
        assert_eq!(neg_zero, 0);
    }

    #[test]
    fn rejects_nesting_past_max_depth() {
        for depth in 1..=u8::MAX {
            let mut text = String::from(r#"{"a":"#);
            for _ in 0..depth {
                text.push_str(r#"{"b":"#);
            }
            text.push('1');
            for _ in 0..=depth {
                text.push('}');
            }
            let ok = parse_object(text.as_bytes(), &mut |_, _| {});
            assert_eq!(ok, depth < MAX_DEPTH, "depth {depth}");
            if depth >= MAX_DEPTH {
                break;
            }
        }
        // Array nesting uses the same depth cap.
        for depth in 1..=MAX_DEPTH {
            let mut text = String::from(r#"{"a":"#);
            for _ in 0..depth {
                text.push('[');
            }
            text.push('1');
            for _ in 0..depth {
                text.push(']');
            }
            text.push('}');
            let ok = parse_object(text.as_bytes(), &mut |_, _| {});
            assert_eq!(
                ok,
                usize::from(depth) < usize::from(MAX_DEPTH),
                "arrays {depth}"
            );
        }
    }

    #[test]
    fn bounded_string_array_rejects_over_cap_and_visitor_stop() {
        let raw = br#""a","b","c""#;
        let mut seen = 0usize;
        assert!(parse_string_array_bounded(raw, 3, &mut |_| {
            seen += 1;
            true
        }));
        assert_eq!(seen, 3);
        let mut capped = 0usize;
        assert!(!parse_string_array_bounded(raw, 2, &mut |_| {
            capped += 1;
            true
        }));
        assert_eq!(capped, 2);
        assert!(!parse_string_array_bounded(raw, 3, &mut |_| false));
        assert!(!parse_string_array_bounded(br#""a",1"#, 4, &mut |_| true));
        assert!(!parse_string_array_bounded(br#""a""#, 0, &mut |_| true));
        assert!(parse_string_array_bounded(b"  ", 0, &mut |_| true));
    }
}
