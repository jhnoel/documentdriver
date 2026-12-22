use gostd::unicode;

/// Object is the character an object (an equation, a symbol, a drawing, a
/// note reference) counts as in a paragraph's text.
pub const OBJECT: char = '\u{fffc}';

gostd::sentinel! {
    /// ErrDiffTooLarge is a word diff whose table would pass the bound
    /// docxdriver sets (4,000,000 cells).
    pub fn err_diff_too_large = "span: word-level diff selection is too large"
}

/// Change is one difference a word diff found: old characters [A, B)
/// become new characters [C, D). A == B is an insertion, C == D a
/// deletion.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Change {
    pub a: i64,
    pub b: i64,
    pub c: i64,
    pub d: i64,
}

/// tokenKind is a character's class for the diff: word characters, white
/// space and everything else (each its own token).
pub(crate) fn token_kind(r: char) -> i64 {
    if unicode::is_letter(r) || unicode::is_number(r) || r == '_' {
        0
    } else if unicode::is_space(r) {
        1
    } else {
        2
    }
}

/// tokens splits text into diff tokens (typed.rs diff_tokens): runs of word
/// characters, runs of white space, and every other character alone. ends
/// holds each token's end offset, after a leading 0. Each token is sliced
/// from text once, when the next token starts: appending a rune at a time
/// costs quadratic bytes on a long word.
pub(crate) fn tokens(text: &[char]) -> (Vec<&[char]>, Vec<i64>) {
    let mut toks = Vec::new();
    let mut ends = vec![0];
    let mut prev = None;
    let mut start = 0;
    for (i, &r) in text.iter().enumerate() {
        let k = token_kind(r);
        if prev.is_some_and(|prev| k != prev || k == 2) {
            toks.push(&text[start..i]);
            ends.push(i as i64);
            start = i;
        }
        prev = Some(k);
    }
    if !text.is_empty() {
        toks.push(&text[start..]);
        ends.push(text.len() as i64);
    }
    (toks, ends)
}

/// WordDiff returns the changes that turn old into repl, word by word
/// (typed.rs word_diff): the unmatched spans around a deterministic token
/// longest common subsequence, with changes separated only by separators
/// joined into one, so a rewritten phrase is one deletion and one
/// insertion rather than one per word. A change is never joined across an
/// object (U+FFFC), which is content the diff keeps, not a separator.
/// It returns ErrDiffTooLarge past docxdriver's bound.
pub fn word_diff(old: &[char], repl: &[char]) -> std::result::Result<Vec<Change>, gostd::Error> {
    if old == repl {
        return Ok(Vec::new());
    }
    let (a, ao) = tokens(old);
    let (b, bo) = tokens(repl);
    let width = b.len() + 1;
    let cells = (a.len() + 1).saturating_mul(width);
    if cells > 4_000_000 {
        return Err(err_diff_too_large());
    }
    let mut lcs = vec![0u32; cells];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i * width + j] = if a[i] == b[j] {
                1 + lcs[(i + 1) * width + j + 1]
            } else {
                lcs[(i + 1) * width + j].max(lcs[i * width + j + 1])
            };
        }
    }
    let mut spans = Vec::new();
    let (mut i, mut j, mut ai, mut bj) = (0, 0, 0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            if ai != i || bj != j {
                spans.push(Change {
                    a: ao[ai],
                    b: ao[i],
                    c: bo[bj],
                    d: bo[j],
                });
            }
            i += 1;
            j += 1;
            (ai, bj) = (i, j);
        } else if lcs[(i + 1) * width + j] >= lcs[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    if ai != a.len() || bj != b.len() {
        spans.push(Change {
            a: ao[ai],
            b: ao[a.len()],
            c: bo[bj],
            d: bo[b.len()],
        });
    }
    let mut grouped: Vec<Change> = Vec::new();
    for s in spans {
        if let Some(last) = grouped.last_mut()
            && separators(&old[last.b as usize..s.a as usize])
        {
            (last.b, last.d) = (s.b, s.d);
            continue;
        }
        grouped.push(s);
    }
    Ok(grouped)
}

/// separators reports whether rs holds no word character and no object.
pub(crate) fn separators(rs: &[char]) -> bool {
    rs.iter().all(|&r| token_kind(r) != 0 && r != OBJECT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    /// base_tokens grows each token one character at a time, as a baseline.
    fn base_tokens(text: &[char]) -> (Vec<Vec<char>>, Vec<i64>) {
        let (mut toks, mut ends): (Vec<Vec<char>>, _) = (Vec::new(), vec![0]);
        let mut prev = None;
        for (i, &r) in text.iter().enumerate() {
            let k = token_kind(r);
            if prev == Some(k) && k != 2 {
                toks.last_mut().unwrap().push(r);
                *ends.last_mut().unwrap() = i as i64 + 1;
            } else {
                toks.push(vec![r]);
                ends.push(i as i64 + 1);
            }
            prev = Some(k);
        }
        (toks, ends)
    }

    #[test]
    fn tokens_match_the_baseline() {
        let texts = [
            "",
            "a",
            "hello world",
            "one  two",
            "a,b!!c",
            "  leading and trailing  ",
            "café naïve",
            "a \u{fffc} b",
            "one\nline\ttab",
            "!!!",
        ];
        for s in texts.map(String::from).into_iter().chain([
            "w".repeat(5000),
            "ab ".repeat(1000),
            "!".repeat(100),
        ]) {
            let text = chars(&s);
            let (toks, ends) = tokens(&text);
            let (want, want_ends) = base_tokens(&text);
            assert!(toks == want && ends == want_ends, "{s:?}");
        }
    }

    #[test]
    fn word_diff_groups_and_rebuilds() {
        for (old, new, changes) in [
            (
                "Payment is due within thirty days.",
                "Payment is due within sixty days.",
                Some(1),
            ),
            (
                "one two three four five",
                "one TWO three FOUR five",
                Some(2),
            ),
            ("hello world", "hello brave world", Some(1)),
            ("hello brave world", "hello world", Some(1)),
            ("hello", "hello!", Some(1)),
            ("hello!", "hello", Some(1)),
            ("café naïve résumé", "café wise résumé", Some(1)),
            ("a a b a", "a b a a", None),
            ("one  two", "one two", Some(1)),
            ("same words", "same words", Some(0)),
            ("delete everything", "", Some(1)),
            ("", "new text", Some(1)),
            ("old red car", "new blue truck", Some(1)),
            ("old, red car", "new, blue truck", Some(1)),
            (
                "old red car stays here",
                "new blue truck stays there",
                Some(2),
            ),
            ("a \u{fffc} b", "x \u{fffc} y", Some(2)),
            ("one\nline", "1\nLINE", Some(1)),
        ] {
            let (from, to) = (chars(old), chars(new));
            let found = word_diff(&from, &to).unwrap();
            let (mut rebuilt, mut at) = (Vec::new(), 0);
            for c in &found {
                rebuilt.extend_from_slice(&from[at..c.a as usize]);
                rebuilt.extend_from_slice(&to[c.c as usize..c.d as usize]);
                at = c.b as usize;
                assert!(
                    !from[c.a as usize..at].contains(&OBJECT),
                    "{old:?} -> {new:?} removes the object"
                );
            }
            rebuilt.extend_from_slice(&from[at..]);
            assert_eq!(rebuilt, to, "{old:?} -> {new:?}: {found:?}");
            assert!(
                changes.is_none_or(|n| n == found.len()),
                "{old:?} -> {new:?}: {found:?}"
            );
        }
        let err = word_diff(&chars(&"w ".repeat(1500)), &chars(&"v ".repeat(1500))).unwrap_err();
        assert!(err.is(&err_diff_too_large()));
    }
}
