//! Decimal formatting helpers shared by dessen apps without `format!`.

use alloc::string::String;

/// Appends `value` in decimal (`0`..=`4294967295`) to `out`.
#[inline]
pub fn push_u32(out: &mut String, mut value: u32) {
    let mut digits = [0u8; 10];
    let mut len = 0usize;
    if value == 0 {
        out.push('0');
        return;
    }
    while value > 0 {
        digits[len] = b'0' + (value % 10) as u8;
        value /= 10;
        len += 1;
    }
    for i in (0..len).rev() {
        out.push(char::from(digits[i]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_u32_boundaries() {
        let cases = [
            (0, "0"),
            (7, "7"),
            (10, "10"),
            (99, "99"),
            (100, "100"),
            (1_000_000_000, "1000000000"),
            (u32::MAX, "4294967295"),
        ];
        for (value, expected) in cases {
            let mut out = String::from("x");
            push_u32(&mut out, value);
            assert_eq!(out, alloc::format!("x{expected}"), "{value}");
        }
        let mut zero = String::new();
        push_u32(&mut zero, 0);
        assert_eq!(zero, "0");
    }
}
