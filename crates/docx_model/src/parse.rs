// The integer parsers read attribute values the way docxdriver's Rust
// str::parse does: an optional sign ("+" for unsigned types, "+" or "-"
// for signed ones), then one or more ASCII digits and nothing else, and no
// overflow.

/// ParseU32 parses a u32.
pub fn parse_u32(s: &str) -> Option<u32> {
    unsigned_digits(s)?.parse().ok()
}

/// ParseU64 parses a u64.
pub fn parse_u64(s: &str) -> Option<u64> {
    unsigned_digits(s)?.parse().ok()
}

/// MaxRevisionID is the highest revision id a new revision gets: Word reads
/// w:id as a signed 32-bit number.
pub const MAX_REVISION_ID: u64 = (1 << 31) - 1;

/// ParseRevisionID parses a revision id a new one is numbered above: a
/// decimal number up to MaxRevisionID.
pub fn parse_revision_id(s: &str) -> Option<u64> {
    parse_u64(s).filter(|&v| v <= MAX_REVISION_ID)
}

/// ParseI64 parses an i64.
pub fn parse_i64(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if !ascii::digits(digits) {
        return None;
    }
    s.parse().ok()
}

/// unsignedDigits strips an optional '+' from s and returns the rest when it is all digits.
pub(crate) fn unsigned_digits(s: &str) -> Option<&str> {
    let s = s.strip_prefix('+').unwrap_or(s);
    ascii::digits(s).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_integers() {
        assert_eq!(parse_u32("+7"), Some(7));
        for s in ["", "-1", " 1", "1 ", "4294967296", "0x1", "+", "++1"] {
            assert_eq!(parse_u32(s), None, "{s:?}");
        }
        assert_eq!(parse_u64("18446744073709551615"), Some(u64::MAX));
        assert_eq!(parse_i64("-12"), Some(-12));
        assert_eq!(parse_i64("+12"), Some(12));
        assert_eq!(parse_i64("-9223372036854775808"), Some(i64::MIN));
        for s in ["--1", "", "-", "9223372036854775808"] {
            assert_eq!(parse_i64(s), None, "{s:?}");
        }
    }
}
