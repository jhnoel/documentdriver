//! Port of the parts of Go's `bytes` the program uses.
use crate::unicode::{self, utf8};

/// `bytes.Index`, in time linear in `s`.
pub fn index(s: &[u8], sub: &[u8]) -> Option<usize> {
    let Some((&first, tail)) = sub.split_first() else {
        return Some(0);
    };
    if sub.len() > 32 {
        return index_kmp(s, sub);
    }
    let last = s.len().checked_sub(sub.len())?;
    let mut i = 0;
    while i <= last {
        i += s[i..=last].iter().position(|&b| b == first)?;
        if s[i + 1..].starts_with(tail) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// The Knuth-Morris-Pratt search, for long texts.
fn index_kmp(s: &[u8], sub: &[u8]) -> Option<usize> {
    let step = |fail: &[usize], mut k: usize, b: u8| {
        while k > 0 && sub[k] != b {
            k = fail[k - 1];
        }
        k + (sub[k] == b) as usize
    };
    let mut fail = vec![0; sub.len()];
    for i in 1..sub.len() {
        fail[i] = step(&fail, fail[i - 1], sub[i]);
    }
    let mut k = 0;
    for (i, &b) in s.iter().enumerate() {
        k = step(&fail, k, b);
        if k == sub.len() {
            return Some(i + 1 - k);
        }
    }
    None
}

/// `bytes.Contains`.
pub fn contains(s: &[u8], sub: &[u8]) -> bool {
    index(s, sub).is_some()
}
/// `bytes.LastIndex`.
pub fn last_index(s: &[u8], sub: &[u8]) -> Option<usize> {
    if sub.is_empty() {
        return Some(s.len());
    }
    s.windows(sub.len()).rposition(|w| w == sub)
}
/// `bytes.IndexByte`.
pub fn index_byte(s: &[u8], c: u8) -> Option<usize> {
    // Whole blocks first, without leaving one early, so that the compiler
    // can compare a block at once.
    let (blocks, _) = s.as_chunks::<16>();
    let i = 16
        * blocks
            .iter()
            .take_while(|k| !k.iter().fold(false, |a, &b| a | (b == c)))
            .count();
    s[i..].iter().position(|&b| b == c).map(|j| i + j)
}
/// `bytes.LastIndexByte`.
pub fn last_index_byte(s: &[u8], c: u8) -> Option<usize> {
    s.iter().rposition(|&b| b == c)
}
/// `bytes.IndexAny`: the first of the characters `chars`; an invalid
/// byte counts as U+FFFD.
pub fn index_any(s: &[u8], chars: &str) -> Option<usize> {
    if chars.is_ascii() {
        return s.iter().position(|b| chars.as_bytes().contains(b));
    }
    utf8::runes(s)
        .find(|&(_, r, _)| chars.contains(r))
        .map(|(i, ..)| i)
}
/// `bytes.LastIndexAny`.
pub fn last_index_any(s: &[u8], chars: &str) -> Option<usize> {
    if chars.is_ascii() {
        return s.iter().rposition(|b| chars.as_bytes().contains(b));
    }
    let mut end = s.len();
    while end > 0 {
        let (r, w) = utf8::decode_last_rune(&s[..end]);
        end -= w;
        if chars.contains(r) {
            return Some(end);
        }
    }
    None
}
/// `bytes.Count`: matches that do not overlap; an empty `sub` counts one
/// more than the characters.
pub fn count(s: &[u8], sub: &[u8]) -> i64 {
    match sub {
        [] => utf8::rune_count(s) as i64 + 1,
        [c] => s.iter().filter(|b| *b == c).count() as i64,
        _ => {
            let (mut n, mut rest) = (0, s);
            while let Some(i) = index(rest, sub) {
                n += 1;
                rest = &rest[i + sub.len()..];
            }
            n
        }
    }
}
/// `bytes.ReplaceAll`; an empty `old`, which no caller uses, changes nothing.
pub fn replace_all(s: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = index(rest, old).filter(|_| !old.is_empty()) {
        out.extend_from_slice(&rest[..i]);
        out.extend_from_slice(new);
        rest = &rest[i + old.len()..];
    }
    out.extend_from_slice(rest);
    out
}
/// `bytes.TrimLeft`: without the characters of `cutset` at the start.
pub fn trim_left<'a>(s: &'a [u8], cutset: &str) -> &'a [u8] {
    trim_left_func(s, |r| cutset.contains(r))
}
/// `bytes.TrimRight`.
pub fn trim_right<'a>(s: &'a [u8], cutset: &str) -> &'a [u8] {
    trim_right_func(s, |r| cutset.contains(r))
}
/// `bytes.Trim`.
pub fn trim<'a>(s: &'a [u8], cutset: &str) -> &'a [u8] {
    trim_right(trim_left(s, cutset), cutset)
}
/// `bytes.TrimSpace`.
pub fn trim_space(s: &[u8]) -> &[u8] {
    trim_right_func(trim_left_func(s, unicode::is_space), unicode::is_space)
}
/// `bytes.TrimPrefix`.
pub fn trim_prefix<'a>(s: &'a [u8], prefix: &[u8]) -> &'a [u8] {
    s.strip_prefix(prefix).unwrap_or(s)
}
/// `bytes.TrimSuffix`.
pub fn trim_suffix<'a>(s: &'a [u8], suffix: &[u8]) -> &'a [u8] {
    s.strip_suffix(suffix).unwrap_or(s)
}
/// `bytes.CutPrefix`.
pub fn cut_prefix<'a>(s: &'a [u8], prefix: &[u8]) -> (&'a [u8], bool) {
    s.strip_prefix(prefix).map_or((s, false), |t| (t, true))
}
/// `bytes.CutSuffix`.
pub fn cut_suffix<'a>(s: &'a [u8], suffix: &[u8]) -> (&'a [u8], bool) {
    s.strip_suffix(suffix).map_or((s, false), |t| (t, true))
}

fn trim_left_func(mut s: &[u8], f: impl Fn(char) -> bool) -> &[u8] {
    loop {
        let (r, w) = utf8::decode_rune(s);
        if w == 0 || !f(r) {
            return s;
        }
        s = &s[w..];
    }
}
fn trim_right_func(mut s: &[u8], f: impl Fn(char) -> bool) -> &[u8] {
    loop {
        let (r, w) = utf8::decode_last_rune(s);
        if w == 0 || !f(r) {
            return s;
        }
        s = &s[..s.len() - w];
    }
}

/// Calls f with the place and value of each byte of b that `special`
/// accepts. Blocks of sixteen bytes are checked at once, so a text with few
/// such bytes is passed over quickly.
#[inline]
pub fn each_special(b: &[u8], special: impl Fn(u8) -> bool, mut f: impl FnMut(usize, u8)) {
    let (blocks, rest) = b.as_chunks::<16>();
    let mut each = |at: usize, block: &[u8]| {
        for (i, &c) in block.iter().enumerate() {
            if special(c) {
                f(at + i, c);
            }
        }
    };
    for (n, block) in blocks.iter().enumerate() {
        if block.iter().fold(false, |any, &c| any | special(c)) {
            each(16 * n, block);
        }
    }
    each(16 * blocks.len(), rest);
}

/// [`super::same`] of byte slices.
#[inline(always)]
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && same_length(a, b)
}

/// same of two slices of one length.
#[inline]
fn same_length(a: &[u8], b: &[u8]) -> bool {
    // The last chunk overlaps the one before it, so every byte is compared.
    if let (Some(x), Some(y)) = (a.last_chunk::<16>(), b.last_chunk::<16>()) {
        let (chunks, _) = a.as_chunks::<16>();
        return x == y
            && chunks
                .iter()
                .zip(b.as_chunks::<16>().0)
                .all(|(x, y)| x == y);
    }
    if let (Some(x), Some(y)) = (a.first_chunk::<8>(), b.first_chunk::<8>()) {
        return x == y && a.last_chunk::<8>() == b.last_chunk::<8>();
    }
    if let (Some(x), Some(y)) = (a.first_chunk::<4>(), b.first_chunk::<4>()) {
        return x == y && a.last_chunk::<4>() == b.last_chunk::<4>();
    }
    a.iter().zip(b).all(|(x, y)| x == y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searching() {
        let long = [b"ab".repeat(40), b"aab".to_vec()].concat();
        assert_eq!(
            index(&long, &[b"ab".repeat(20), b"aa".to_vec()].concat()),
            Some(40)
        );
        assert_eq!(index(&long, &b"ba".repeat(41)), None);
        assert_eq!(
            (index(b"aab", b"ab"), index(b"ab", b"abc"), index(b"", b"")),
            (Some(1), None, Some(0))
        );
        assert_eq!(
            (last_index(b"abab", b"ab"), last_index_any(b"a,b;", ",;")),
            (Some(2), Some(3))
        );
        assert_eq!(replace_all(b"a\r\nb\r\n", b"\r\n", b"\n"), b"a\nb\n");
        assert_eq!(
            (trim_space(b"\xc2\x85a\xa0 "), trim_right(b"a\n\n", "\n")),
            (&b"a\xa0"[..], &b"a"[..])
        );
        assert_eq!((count(b"aaa", b"aa"), count(b"a\xff", b"")), (1, 3));
    }
}
