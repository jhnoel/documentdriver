//! Port of the parts of Go's `unicode`, `unicode/utf8` and
//! `unicode/utf16` the program uses, over tables generated from Go's.
#[rustfmt::skip]
mod tables;
pub use tables::{
    CC, L, LL, LT, LU, M, ME, MN, N, ND, NL, OTHER_ALPHABETIC, P, PRINT, S, VERSION, WHITE_SPACE,
};
use tables::{SIMPLE_FOLD, TO_LOWER, TO_TITLE, TO_UPPER};

/// A set of code points as sorted inclusive ranges.
pub type RangeTable = &'static [(u32, u32)];

/// Code points `.0..=.1` in steps of `.2` that map to themselves plus `.3`.
type CaseRun = (u32, u32, u32, i32);

/// `unicode.ReplacementChar`, also `utf8.RuneError`.
pub const REPLACEMENT_CHAR: char = '\u{FFFD}';
/// `unicode.MaxRune`.
pub const MAX_RUNE: char = '\u{10FFFF}';

/// Reports whether `r` is in `table` (`unicode.Is`).
pub fn is(table: RangeTable, r: char) -> bool {
    let r = r as u32;
    let i = table.partition_point(|&(_, hi)| hi < r);
    i < table.len() && table[i].0 <= r
}

/// Reports whether `r` is in one of `tables` (`unicode.In`).
pub fn in_(r: char, tables: &[RangeTable]) -> bool {
    tables.iter().any(|t| is(t, r))
}

/// `unicode.IsLetter`.
pub fn is_letter(r: char) -> bool {
    if r.is_ascii() {
        r.is_ascii_alphabetic()
    } else {
        is(L, r)
    }
}
/// `unicode.IsDigit`.
pub fn is_digit(r: char) -> bool {
    if r.is_ascii() {
        r.is_ascii_digit()
    } else {
        is(ND, r)
    }
}
/// `unicode.IsNumber`.
pub fn is_number(r: char) -> bool {
    if r.is_ascii() {
        r.is_ascii_digit()
    } else {
        is(N, r)
    }
}
/// `unicode.IsSpace`.
pub fn is_space(r: char) -> bool {
    if r.is_ascii() {
        matches!(r, '\t'..='\r' | ' ')
    } else {
        is(WHITE_SPACE, r)
    }
}
/// `unicode.IsPunct`.
pub fn is_punct(r: char) -> bool {
    is(P, r)
}
/// `unicode.IsSymbol`.
pub fn is_symbol(r: char) -> bool {
    is(S, r)
}
/// `unicode.IsMark`.
pub fn is_mark(r: char) -> bool {
    is(M, r)
}
/// `unicode.IsControl`.
pub fn is_control(r: char) -> bool {
    is(CC, r)
}
/// `unicode.IsPrint`, the same set as `strconv.IsPrint`.
pub fn is_print(r: char) -> bool {
    if r.is_ascii() {
        matches!(r, ' '..='~')
    } else {
        is(PRINT, r)
    }
}
/// `unicode.IsUpper`.
pub fn is_upper(r: char) -> bool {
    if r.is_ascii() {
        r.is_ascii_uppercase()
    } else {
        is(LU, r)
    }
}
/// `unicode.IsLower`.
pub fn is_lower(r: char) -> bool {
    if r.is_ascii() {
        r.is_ascii_lowercase()
    } else {
        is(LL, r)
    }
}
/// `unicode.IsTitle`.
pub fn is_title(r: char) -> bool {
    is(LT, r)
}

fn mapped(runs: &[CaseRun], r: char) -> char {
    let c = r as u32;
    let i = runs.partition_point(|run| run.1 < c);
    match runs.get(i) {
        Some(&(lo, _, stride, delta)) if lo <= c && (c - lo).is_multiple_of(stride) => c
            .checked_add_signed(delta)
            .and_then(char::from_u32)
            .unwrap_or(r),
        _ => r,
    }
}

/// `unicode.ToLower`: the simple, one to one mapping.
pub fn to_lower(r: char) -> char {
    if r.is_ascii() {
        r.to_ascii_lowercase()
    } else {
        mapped(TO_LOWER, r)
    }
}
/// `unicode.ToUpper`: the simple, one to one mapping.
pub fn to_upper(r: char) -> char {
    if r.is_ascii() {
        r.to_ascii_uppercase()
    } else {
        mapped(TO_UPPER, r)
    }
}
/// `unicode.ToTitle`: the simple, one to one mapping.
pub fn to_title(r: char) -> char {
    if r.is_ascii() {
        r.to_ascii_uppercase()
    } else {
        mapped(TO_TITLE, r)
    }
}
/// `unicode.SimpleFold`: the next larger equivalent under simple case
/// folding, or the smallest one.
pub fn simple_fold(r: char) -> char {
    mapped(SIMPLE_FOLD, r)
}

/// Go's `unicode/utf8`, for bytes that may not be UTF-8.
pub mod utf8 {
    /// `utf8.RuneError`.
    pub const RUNE_ERROR: char = '\u{FFFD}';
    /// `utf8.RuneSelf`.
    pub const RUNE_SELF: u8 = 0x80;

    /// `utf8.DecodeRune`: the first character and its width; an invalid
    /// byte is `(RUNE_ERROR, 1)`, no bytes are `(RUNE_ERROR, 0)`.
    pub fn decode_rune(p: &[u8]) -> (char, usize) {
        const BAD: (char, usize) = (RUNE_ERROR, 1);
        let Some(&b0) = p.first() else {
            return (RUNE_ERROR, 0);
        };
        let (n, first) = match b0 {
            0..=0x7F => return (b0 as char, 1),
            0xC2..=0xDF => (2, b0 & 0x1F),
            0xE0..=0xEF => (3, b0 & 0x0F),
            0xF0..=0xF4 => (4, b0 & 0x07),
            _ => return BAD,
        };
        if p.len() < n {
            return BAD;
        }
        let mut c = first as u32;
        for &b in &p[1..n] {
            if b & 0xC0 != 0x80 {
                return BAD;
            }
            c = c << 6 | (b & 0x3F) as u32;
        }
        let min = [0, 0, 0x80, 0x800, 0x10000][n];
        match char::from_u32(c) {
            Some(r) if c >= min => (r, n),
            _ => BAD,
        }
    }

    /// `utf8.DecodeLastRune`.
    pub fn decode_last_rune(p: &[u8]) -> (char, usize) {
        if p.is_empty() {
            return (RUNE_ERROR, 0);
        }
        let end = p.len();
        for n in 1..=end.min(4) {
            if rune_start(p[end - n]) {
                let (r, w) = decode_rune(&p[end - n..]);
                return if w == n { (r, n) } else { (RUNE_ERROR, 1) };
            }
        }
        (RUNE_ERROR, 1)
    }

    /// The runes of `p` with their offsets and widths, as Go's `range`
    /// over a string gives them.
    pub fn runes(p: &[u8]) -> impl Iterator<Item = (usize, char, usize)> + '_ {
        let mut i = 0;
        std::iter::from_fn(move || {
            let (r, w) = decode_rune(&p[i..]);
            i += w;
            (w > 0).then_some((i - w, r, w))
        })
    }

    /// `utf8.RuneCount`; for a `&str`, `s.chars().count()`.
    pub fn rune_count(p: &[u8]) -> usize {
        runes(p).count()
    }

    /// `utf8.RuneCountInString`.
    pub fn rune_count_in_string(s: &str) -> i64 {
        s.chars().count() as i64
    }

    /// `utf8.Valid`.
    pub fn valid(p: &[u8]) -> bool {
        std::str::from_utf8(p).is_ok()
    }

    /// `utf8.RuneStart`: whether `b` can be the first byte of a character.
    pub fn rune_start(b: u8) -> bool {
        b & 0xC0 != 0x80
    }

    /// `utf8.RuneLen`.
    pub fn rune_len(r: char) -> usize {
        r.len_utf8()
    }

    /// `utf8.AppendRune`.
    pub fn append_rune(p: &mut Vec<u8>, r: char) {
        p.extend_from_slice(r.encode_utf8(&mut [0; 4]).as_bytes());
    }

    /// The text of `p` with U+FFFD for every invalid byte, as a Go loop
    /// over the string's runes sees it (`from_utf8_lossy` writes fewer).
    pub fn lossy(p: &[u8]) -> String {
        match std::str::from_utf8(p) {
            Ok(s) => s.to_string(),
            Err(_) => runes(p).map(|(_, r, _)| r).collect(),
        }
    }
}

/// Go's `unicode/utf16`.
pub mod utf16 {
    use super::REPLACEMENT_CHAR;

    /// `utf16.Encode` of a text.
    pub fn encode(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// `utf16.Decode`: an unpaired surrogate gives U+FFFD.
    pub fn decode(units: &[u16]) -> String {
        char::decode_utf16(units.iter().copied())
            .map(|r| r.unwrap_or(REPLACEMENT_CHAR))
            .collect()
    }

    /// `utf16.IsSurrogate`.
    pub fn is_surrogate(r: u32) -> bool {
        (0xD800..0xE000).contains(&r)
    }

    /// `utf16.DecodeRune`: U+FFFD when the two are not a surrogate pair.
    pub fn decode_rune(r1: u32, r2: u32) -> char {
        if (0xD800..0xDC00).contains(&r1) && (0xDC00..0xE000).contains(&r2) {
            return char::from_u32(((r1 - 0xD800) << 10 | (r2 - 0xDC00)) + 0x10000)
                .unwrap_or(REPLACEMENT_CHAR);
        }
        REPLACEMENT_CHAR
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_and_mappings() {
        assert!(
            is_letter('é')
                && !is_letter('1')
                && is(MN, '\u{301}')
                && in_('Ⅷ', &[NL, OTHER_ALPHABETIC])
        );
        assert!(
            is_space('\u{85}')
                && is_space('\u{a0}')
                && !is_space('\u{200b}')
                && !is_space('\u{1c}')
        );
        assert!(
            is_print(' ') && !is_print('\u{a0}') && !is_print('\u{ad}') && is_print('\u{fffd}')
        );
        assert_eq!(
            (to_upper('ß'), to_lower('İ'), to_title('ǆ'), to_upper('ǆ')),
            ('ß', 'i', 'ǅ', 'Ǆ')
        );
        assert_eq!(
            (simple_fold('k'), simple_fold('\u{212a}'), simple_fold('1')),
            ('\u{212a}', 'K', '1')
        );
    }

    #[test]
    fn utf8_invalid_bytes() {
        assert_eq!(utf8::decode_rune(b"\xe2\x82"), ('\u{fffd}', 1));
        assert_eq!(utf8::decode_rune(b"\xed\xa0\x80"), ('\u{fffd}', 1));
        assert_eq!(utf8::decode_rune(b"\xc0\x80"), ('\u{fffd}', 1));
        assert_eq!(utf8::decode_last_rune("a€".as_bytes()), ('€', 3));
        assert_eq!(utf8::decode_last_rune(b"a\x82"), ('\u{fffd}', 1));
        assert_eq!(utf8::lossy(b"a\xe2\x82b"), "a\u{fffd}\u{fffd}b");
    }
}
