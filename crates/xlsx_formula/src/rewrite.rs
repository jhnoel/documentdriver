use crate::*;
use std::borrow::Cow;

/// rewrite returns the text of toks with each token replaced by what f
/// returns for it (f gets the token's index and the token). changed is
/// false, and text "", when f changed no token; same is false when the
/// new text does not lex back into exactly the pieces written, so that
/// it would read as another formula (a rewritten prefix that joins the
/// token before it, as "Gone:" and "Mar!A" join into the span
/// Gone:Mar!A).
pub(crate) fn rewrite<'a>(
    toks: &[Token<'a>],
    f: &mut dyn FnMut(i64, &Token<'a>) -> Cow<'a, str>,
) -> (String, bool, bool) {
    let mut text = String::new();
    let mut changed = false;
    // The tokens whose text f changed, with their new length.
    let mut outs = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        let out = f(i as i64, t);
        if out != t.text {
            if !changed {
                changed = true;
                let src_len = toks
                    .last()
                    .map_or(0, |last| last.pos as usize + last.text.len());
                text.reserve(src_len + 8);
                text.extend(toks[..i].iter().map(|p| p.text));
            }
            outs.push(OutLen {
                i: i as i64,
                n: out.len() as i64,
            });
        }
        if changed {
            text.push_str(&out);
        }
    }
    if !changed {
        return (String::new(), false, true);
    }
    let same = lexes_as(&text, toks, &outs);
    (text, true, same)
}

/// outLen is the index of a token rewrite changed and its new length.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct OutLen {
    pub(crate) i: i64,
    pub(crate) n: i64,
}

/// lexesAs reports whether Lex splits text into exactly the pieces
/// written for toks: each token's own text, or for the tokens in outs
/// (in index order) text of the length given. It steps the lexer itself
/// rather than calling Lex, so it allocates nothing. The pieces'
/// lengths add up to len(text), as rewrite wrote them.
pub(crate) fn lexes_as(text: &str, toks: &[Token], outs: &[OutLen]) -> bool {
    let mut i = 0;
    let mut outs = outs.iter().peekable();
    let mut seen = Seen::default();
    for (k, t) in toks.iter().enumerate() {
        let n = outs
            .next_if(|o| o.i == k as i64)
            .map_or(t.text.len() as i64, |o| o.n);
        // A token written as "": Lex makes no empty token.
        if n == 0 || next(text, i, &mut seen).1 != i + n {
            return false;
        }
        i += n;
    }
    true
}

/// spanPrefix writes the prefix for sheet first or the 3-D span
/// first:last of a token that follows a ":" token (afterColon) or not.
/// After ":" a span quoted as a whole ("x:'Jan:My Sheet'!A1") would read
/// back as the span x:'Jan:My Sheet' and swallow the "x:" before it, so
/// it is written with each end quoted apart ("x:'Jan':'My Sheet'!A1"),
/// which a prefix of at most two names cannot extend; apart asks for that
/// form after ":" for a bare span too, for when its first end would join
/// the token before it ("A:Jan:Mar!A1" reads as the columns A:JAN, the
/// range operator and Mar!A1).
pub(crate) fn span_prefix(first: &str, last: &str, after_colon: bool, apart: bool) -> String {
    let p = sheet_prefix(first, last);
    if after_colon && !last.is_empty() && (apart || p.starts_with('\'')) {
        return quoted_apart(first, last);
    }
    p
}
