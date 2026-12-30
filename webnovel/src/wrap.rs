//! Greedy word wrapping into at most two measured lines (ported from the
//! Library app's text helpers). Pure and host-tested.

pub const ELLIPSIS: &str = "\u{2026}";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TwoLines {
    pub first: (usize, usize),
    pub second: (usize, usize),
    pub lines: u8,
    pub truncated: bool,
}

impl TwoLines {
    pub fn first<'a>(&self, text: &'a str) -> &'a str {
        &text[self.first.0..self.first.1]
    }

    pub fn second<'a>(&self, text: &'a str) -> &'a str {
        if self.lines < 2 {
            return "";
        }
        &text[self.second.0..self.second.1]
    }
}

fn is_line_break(byte: u8) -> bool {
    byte == b' ' || byte == b'\n' || byte == b'\t'
}

fn next_char_len(text: &str, at: usize) -> usize {
    text.as_bytes()
        .get(at)
        .map(|byte| {
            if *byte < 0x80 {
                1
            } else {
                text[at..].chars().next().map(char::len_utf8).unwrap_or(1)
            }
        })
        .unwrap_or(0)
}

fn fit_prefix<M: Fn(&str) -> i32>(text: &str, width: i32, measure: &M) -> usize {
    if width <= 0 || text.is_empty() {
        return 0;
    }
    let whole = measure(text);
    if whole <= width {
        return text.len();
    }
    let (mut low, mut fitted, mut high) = (0usize, 0usize, text.len());
    while low < high {
        let mut mid = low + (high - low).div_ceil(2);
        while mid < text.len() && !text.is_char_boundary(mid) {
            mid += 1;
        }
        let measured = if mid == text.len() {
            whole
        } else {
            measure(&text[..mid])
        };
        if measured <= width {
            low = mid;
            fitted = mid;
        } else {
            if mid == 0 {
                break;
            }
            high = mid - 1;
            while high > 0 && !text.is_char_boundary(high) {
                high -= 1;
            }
        }
    }
    fitted
}

fn trim_end_breaks(text: &str, start: usize, end: usize) -> usize {
    let bytes = text.as_bytes();
    let mut end = end;
    while end > start && is_line_break(bytes[end - 1]) {
        end -= 1;
    }
    end
}

fn skip_breaks(text: &str, mut at: usize) -> usize {
    let bytes = text.as_bytes();
    while at < bytes.len() && is_line_break(bytes[at]) {
        at += 1;
    }
    at
}

pub fn wrap_two_lines<M: Fn(&str) -> i32>(text: &str, max_w: i32, measure: M) -> TwoLines {
    let len = text.len();
    if len == 0 || max_w <= 0 {
        return TwoLines {
            first: (0, 0),
            second: (0, 0),
            lines: 1,
            truncated: false,
        };
    }
    if measure(text) <= max_w {
        return TwoLines {
            first: (0, len),
            second: (len, len),
            lines: 1,
            truncated: false,
        };
    }
    let bytes = text.as_bytes();
    let fit = fit_prefix(text, max_w, &measure);
    let (first_end, next_start) = if fit == 0 {
        let end = next_char_len(text, 0).max(1).min(len);
        (end, end)
    } else if fit < len && is_line_break(bytes[fit]) {
        (trim_end_breaks(text, 0, fit), skip_breaks(text, fit))
    } else if let Some(space) = bytes[..fit].iter().rposition(|&byte| is_line_break(byte)) {
        let trimmed = trim_end_breaks(text, 0, space);
        if trimmed > 0 {
            (trimmed, skip_breaks(text, space))
        } else {
            (fit, fit)
        }
    } else {
        (fit, fit)
    };
    if next_start >= len {
        return TwoLines {
            first: (0, first_end),
            second: (len, len),
            lines: 1,
            truncated: false,
        };
    }
    let rest = &text[next_start..];
    if measure(rest) <= max_w {
        return TwoLines {
            first: (0, first_end),
            second: (next_start, len),
            lines: 2,
            truncated: false,
        };
    }
    let ell_w = measure(ELLIPSIS).max(1);
    let budget = max_w - ell_w - 1;
    if budget <= 0 {
        return TwoLines {
            first: (0, first_end),
            second: (next_start, next_start),
            lines: 2,
            truncated: true,
        };
    }
    let fit2 = fit_prefix(rest, budget, &measure);
    let rest_bytes = rest.as_bytes();
    let second_len = if fit2 == 0 {
        0
    } else if fit2 < rest.len() && is_line_break(rest_bytes[fit2]) {
        trim_end_breaks(rest, 0, fit2)
    } else if let Some(space) = rest_bytes[..fit2]
        .iter()
        .rposition(|&byte| is_line_break(byte))
    {
        let trimmed = trim_end_breaks(rest, 0, space);
        if trimmed > 0 { trimmed } else { fit2 }
    } else {
        fit2
    };
    TwoLines {
        first: (0, first_end),
        second: (next_start, next_start + second_len),
        lines: 2,
        truncated: true,
    }
}
