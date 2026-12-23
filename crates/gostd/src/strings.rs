//! Port of the parts of Go's `strings` the program uses; `bytes` holds
//! the same for byte slices. Positions are byte offsets, and "not found"
//! (Go's -1) is `None`.
use crate::unicode;
use std::borrow::Cow;
use std::cmp::Ordering;

/// Byte slice variants: Go's `bytes` package.
pub mod bytes;

/// Reports `a == b` for the short strings the program compares by the
/// million: element names, prefixes and namespaces. `==` calls the C
/// library's memcmp, and musl's, in the Linux program we ship, compares
/// byte by byte; here it is sixteen bytes at a time, without a call.
#[inline(always)]
pub fn same(a: &str, b: &str) -> bool {
    bytes::same(a.as_bytes(), b.as_bytes())
}

/// `out.push_str(s)` for the short pieces markup and JSON are made of, in
/// moves of a fixed size. push_str calls the C library's memcpy, and musl's
/// takes as long over a few bytes as over a hundred.
#[inline]
pub fn push(out: &mut String, s: &str) {
    let mut rest = s;
    if s.len() <= 32 {
        out.reserve(s.len());
        push_sized::<16>(out, &mut rest);
        push_sized::<16>(out, &mut rest);
        push_sized::<8>(out, &mut rest);
        push_sized::<4>(out, &mut rest);
        push_sized::<2>(out, &mut rest);
        push_sized::<1>(out, &mut rest);
        if rest.is_empty() {
            return;
        }
    }
    out.push_str(rest);
}

/// Moves the first N bytes of rest to out, if they are there and end at a
/// character boundary.
#[inline(always)]
fn push_sized<const N: usize>(out: &mut String, rest: &mut &str) {
    if let Some((a, b)) = rest.split_at_checked(N) {
        out.push_str(a);
        *rest = b;
    }
}

/// `strings.TrimSpace`.
pub fn trim_space(s: &str) -> &str {
    s.trim_matches(unicode::is_space)
}
/// `strings.TrimFunc`.
pub fn trim_func(s: &str, f: impl Fn(char) -> bool) -> &str {
    trim_right_func(trim_left_func(s, &f), &f)
}
/// `strings.TrimLeftFunc`.
pub fn trim_left_func(s: &str, f: impl Fn(char) -> bool) -> &str {
    s.trim_start_matches(f)
}
/// `strings.TrimRightFunc`.
pub fn trim_right_func(s: &str, f: impl Fn(char) -> bool) -> &str {
    s.trim_end_matches(f)
}
/// `strings.Trim`: without the characters of `cutset` at both ends.
pub fn trim<'a>(s: &'a str, cutset: &str) -> &'a str {
    trim_func(s, |c| cutset.contains(c))
}
/// `strings.TrimLeft`.
pub fn trim_left<'a>(s: &'a str, cutset: &str) -> &'a str {
    trim_left_func(s, |c| cutset.contains(c))
}
/// `strings.TrimRight`.
pub fn trim_right<'a>(s: &'a str, cutset: &str) -> &'a str {
    trim_right_func(s, |c| cutset.contains(c))
}
/// `strings.TrimPrefix`.
pub fn trim_prefix<'a>(s: &'a str, prefix: &str) -> &'a str {
    s.strip_prefix(prefix).unwrap_or(s)
}
/// `strings.TrimSuffix`.
pub fn trim_suffix<'a>(s: &'a str, suffix: &str) -> &'a str {
    s.strip_suffix(suffix).unwrap_or(s)
}
/// `strings.CutPrefix`: what follows the prefix (or `s`), and whether it was there.
pub fn cut_prefix<'a>(s: &'a str, prefix: &str) -> (&'a str, bool) {
    s.strip_prefix(prefix).map_or((s, false), |t| (t, true))
}
/// `strings.CutSuffix`: what precedes the suffix (or `s`), and whether it was there.
pub fn cut_suffix<'a>(s: &'a str, suffix: &str) -> (&'a str, bool) {
    s.strip_suffix(suffix).map_or((s, false), |t| (t, true))
}
/// `strings.Cut`: the text before and after the first `sep`; without one, `(s, "", false)`.
pub fn cut<'a>(s: &'a str, sep: &str) -> (&'a str, &'a str, bool) {
    s.split_once(sep)
        .map_or((s, "", false), |(a, b)| (a, b, true))
}

/// `strings.Fields`.
pub fn fields(s: &str) -> Vec<&str> {
    fields_seq(s).collect()
}
/// `strings.FieldsSeq`.
pub fn fields_seq(s: &str) -> impl Iterator<Item = &str> {
    s.split(unicode::is_space).filter(|f| !f.is_empty())
}
/// `strings.FieldsFunc`.
pub fn fields_func(s: &str, f: impl Fn(char) -> bool) -> Vec<&str> {
    s.split(f).filter(|f| !f.is_empty()).collect()
}
/// `strings.Split`; an empty `sep` splits into characters.
pub fn split<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    split_n(s, sep, -1)
}
/// `strings.SplitN`: at most `n` parts, all when `n` is negative.
pub fn split_n<'a>(s: &'a str, sep: &str, n: i64) -> Vec<&'a str> {
    if n == 0 {
        return Vec::new();
    }
    let max = if n < 0 { usize::MAX } else { n as usize };
    if !sep.is_empty() {
        return s.splitn(max, sep).collect();
    }
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let w = if out.len() + 1 == max {
            rest.len()
        } else {
            c.len_utf8()
        };
        out.push(&rest[..w]);
        rest = &rest[w..];
    }
    out
}
/// `strings.SplitAfter`: parts that keep their `sep`.
pub fn split_after<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    if sep.is_empty() {
        return split(s, sep);
    }
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find(sep) {
        out.push(&rest[..i + sep.len()]);
        rest = &rest[i + sep.len()..];
    }
    out.push(rest);
    out
}

/// `strings.Index`.
pub fn index(s: &str, sub: &str) -> Option<usize> {
    s.find(sub)
}
/// `strings.LastIndex`.
pub fn last_index(s: &str, sub: &str) -> Option<usize> {
    s.rfind(sub)
}
/// `strings.IndexByte`.
pub fn index_byte(s: &str, c: u8) -> Option<usize> {
    s.bytes().position(|b| b == c)
}
/// `strings.LastIndexByte`.
pub fn last_index_byte(s: &str, c: u8) -> Option<usize> {
    s.bytes().rposition(|b| b == c)
}
/// `strings.IndexAny`: the first of the characters `chars`.
pub fn index_any(s: &str, chars: &str) -> Option<usize> {
    s.find(|c| chars.contains(c))
}
/// `strings.LastIndexAny`.
pub fn last_index_any(s: &str, chars: &str) -> Option<usize> {
    s.rfind(|c| chars.contains(c))
}
/// `strings.IndexFunc`.
pub fn index_func(s: &str, f: impl Fn(char) -> bool) -> Option<usize> {
    s.find(f)
}
/// `strings.ContainsAny`.
pub fn contains_any(s: &str, chars: &str) -> bool {
    index_any(s, chars).is_some()
}
/// `strings.ContainsFunc`.
pub fn contains_func(s: &str, f: impl Fn(char) -> bool) -> bool {
    index_func(s, f).is_some()
}
/// `strings.ContainsRune`.
pub fn contains_rune(s: &str, r: char) -> bool {
    s.contains(r)
}
/// `strings.Count`: matches that do not overlap; an empty `sub` counts
/// one more than the characters.
pub fn count(s: &str, sub: &str) -> i64 {
    s.matches(sub).count() as i64
}
/// `strings.Compare`.
pub fn compare(a: &str, b: &str) -> Ordering {
    a.cmp(b)
}
/// `strings.Repeat`; a count below 0 (a panic in Go) gives "".
pub fn repeat(s: &str, n: i64) -> String {
    s.repeat(n.max(0) as usize)
}
/// `strings.Replace`: the first `n` matches, all when `n` is negative.
pub fn replace(s: &str, old: &str, new: &str, n: i64) -> String {
    if n < 0 {
        s.replace(old, new)
    } else {
        s.replacen(old, new, n as usize)
    }
}
/// `strings.ReplaceAll`.
pub fn replace_all(s: &str, old: &str, new: &str) -> String {
    s.replace(old, new)
}

/// `strings.Map`: `None` (Go's negative rune) drops the character.
pub fn map(s: &str, f: impl FnMut(char) -> Option<char>) -> String {
    s.chars().filter_map(f).collect()
}
/// `strings.ToLower`: character by character, unlike `str::to_lowercase`.
pub fn to_lower(s: &str) -> String {
    if s.is_ascii() {
        s.to_ascii_lowercase()
    } else {
        s.chars().map(unicode::to_lower).collect()
    }
}
/// `strings.ToUpper`: character by character, unlike `str::to_uppercase`.
pub fn to_upper(s: &str) -> String {
    if s.is_ascii() {
        s.to_ascii_uppercase()
    } else {
        s.chars().map(unicode::to_upper).collect()
    }
}
/// `strings.Title`: the first letter of each word in title case.
pub fn title(s: &str) -> String {
    let separator = |r: char| {
        if r.is_ascii() {
            !(r.is_ascii_alphanumeric() || r == '_')
        } else {
            !unicode::is_letter(r) && !unicode::is_digit(r) && unicode::is_space(r)
        }
    };
    let mut prev = ' ';
    let word_start = |r: char| {
        let start = separator(prev);
        prev = r;
        if start { unicode::to_title(r) } else { r }
    };
    s.chars().map(word_start).collect()
}

/// Reports whether two characters are equal under simple case folding.
pub(crate) fn fold_eq(a: char, b: char) -> bool {
    if a == b || a.eq_ignore_ascii_case(&b) {
        return true;
    }
    if a.is_ascii() && b.is_ascii() {
        return false;
    }
    let mut r = unicode::simple_fold(a);
    while r != a {
        if r == b {
            return true;
        }
        r = unicode::simple_fold(r);
    }
    false
}
/// `strings.EqualFold`: equal under simple Unicode case folding.
pub fn equal_fold(s: &str, t: &str) -> bool {
    let (mut a, mut b) = (s.chars(), t.chars());
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) if fold_eq(x, y) => {}
            _ => return false,
        }
    }
}

/// `strings.ToValidUTF8`: each run of invalid bytes becomes `replacement`.
pub fn to_valid_utf8(s: &[u8], replacement: &str) -> String {
    if let Ok(s) = std::str::from_utf8(s) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + replacement.len());
    let mut invalid = false;
    for (_, r, w) in unicode::utf8::runes(s) {
        let bad = w == 1 && r == unicode::REPLACEMENT_CHAR;
        if !bad {
            out.push(r);
        } else if !invalid {
            out.push_str(replacement);
        }
        invalid = bad;
    }
    out
}

/// `strings.Replacer`: replaces several texts in one pass. At each
/// position the first pair (in argument order) that matches wins. An
/// empty old text, which no caller uses, never matches.
#[derive(Clone)]
pub struct Replacer {
    pairs: Vec<(Cow<'static, str>, Cow<'static, str>)>,
    first: [bool; 256],
}

impl Replacer {
    /// `strings.NewReplacer`, with the arguments as pairs of old and new.
    pub fn new(pairs: &[(&'static str, &'static str)]) -> Replacer {
        Replacer::build(
            pairs
                .iter()
                .map(|&(a, b)| (Cow::Borrowed(a), Cow::Borrowed(b)))
                .collect(),
        )
    }
    /// `strings.NewReplacer` with texts made at run time.
    pub fn from_strings(pairs: Vec<(String, String)>) -> Replacer {
        Replacer::build(
            pairs
                .into_iter()
                .map(|(a, b)| (Cow::Owned(a), Cow::Owned(b)))
                .collect(),
        )
    }
    fn build(pairs: Vec<(Cow<'static, str>, Cow<'static, str>)>) -> Replacer {
        let mut first = [false; 256];
        for b in pairs.iter().filter_map(|(old, _)| old.bytes().next()) {
            first[b as usize] = true;
        }
        Replacer { pairs, first }
    }
    /// `Replacer.Replace`.
    pub fn replace(&self, s: &str) -> String {
        let b = s.as_bytes();
        let mut out = String::with_capacity(s.len());
        let (mut i, mut done) = (0, 0);
        while i < b.len() {
            let hit = self.first[b[i] as usize]
                .then(|| {
                    self.pairs
                        .iter()
                        .find(|(old, _)| !old.is_empty() && b[i..].starts_with(old.as_bytes()))
                })
                .flatten();
            match hit {
                Some((old, new)) => {
                    out.push_str(&s[done..i]);
                    out.push_str(new);
                    i += old.len();
                    done = i;
                }
                None => i += 1,
            }
        }
        out.push_str(&s[done..]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// push is push_str at every length, whatever characters it cuts at.
    #[test]
    fn push_is_push_str() {
        let texts = [
            "abcdefghijklmnopqrstuvwxyz0123456789ABCDEF",
            "é😀aé€bcdé😀😀x€y€zabé",
            "€€€€€€€€€€€€€€€",
        ];
        for text in texts {
            for (from, _) in text.char_indices() {
                for (to, _) in text.char_indices().filter(|&(to, _)| to >= from) {
                    let mut got = String::from("<");
                    push(&mut got, &text[from..to]);
                    assert_eq!(got[1..], text[from..to]);
                }
            }
        }
    }

    /// same is ==, wherever two strings of any length differ.
    #[test]
    fn same_is_equality() {
        let text = "abcdefghijklmnopqrstuvwxyz".repeat(3);
        for n in 0..text.len() {
            let a = &text[..n];
            assert!(same(a, &String::from(a)));
            assert!(!same(a, &text[..n + 1]) && !same(&text[..n + 1], a));
            for i in 0..n {
                let mut b = a.to_string();
                b.replace_range(i..=i, "-");
                assert!(!same(a, &b), "{n} {i}");
            }
        }
    }

    #[test]
    fn case() {
        assert_eq!(
            (to_upper("straße ŉ"), to_lower("İΣ")),
            ("STRAßE ŉ".into(), "iσ".into())
        );
        assert_eq!(title("o'neil ǆx a_b"), "O'Neil ǅx A_b");
        assert!(
            equal_fold("Kelvin", "\u{212a}ELVIN") && equal_fold("ſ", "S") && !equal_fold("ß", "ss")
        );
        assert!(!equal_fold("a", "ab") && !equal_fold("[", "{") && equal_fold("ΣΑΣ", "ςας"));
    }

    #[test]
    fn splitting() {
        assert_eq!(fields(" a\u{85}b\u{a0} c\u{1c}d "), ["a", "b", "c\u{1c}d"]);
        assert_eq!(split("", ","), [""]);
        assert_eq!(split("aé", ""), ["a", "é"]);
        assert_eq!(split_n("aéb", "", 2), ["a", "éb"]);
        assert_eq!(split_n("a,b,c", ",", 2), ["a", "b,c"]);
        assert_eq!(split_after("a\nb\n", "\n"), ["a\n", "b\n", ""]);
        assert_eq!(cut("k=v=w", "="), ("k", "v=w", true));
        assert_eq!(cut("k", "="), ("k", "", false));
        assert_eq!((count("aaaa", "aa"), count("né", "")), (2, 3));
        assert_eq!(
            (
                index_any("abc", "xcb"),
                last_index_any("abc", "ab"),
                index_any("a", "")
            ),
            (Some(1), Some(1), None)
        );
        assert_eq!(
            (trim("  x ", " "), trim_space("\u{feff} x\u{2028}")),
            ("x", "\u{feff} x")
        );
    }

    #[test]
    fn rewriting() {
        let r = Replacer::new(&[("&", "&amp;"), ("<", "&lt;"), ("ab", "1"), ("a", "2")]);
        assert_eq!(r.replace("é<aab&"), "é&lt;21&amp;");
        assert_eq!(
            to_valid_utf8(b"a\xff\xfeb\xe2\x82", "\u{fffd}"),
            "a\u{fffd}b\u{fffd}"
        );
        assert_eq!(replace("aaa", "a", "b", 2), "bba");
        assert_eq!(map("abc", |c| if c == 'b' { None } else { Some(c) }), "ac");
    }
}
