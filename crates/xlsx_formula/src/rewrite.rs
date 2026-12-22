use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// rewrite returns the text of toks with each token replaced by what f
/// returns for it (f gets the token's index and the token). changed is
/// false, and text "", when f changed no token; same is false when the
/// new text does not lex back into exactly the pieces written, so that
/// it would read as another formula (a rewritten prefix that joins the
/// token before it, as "Gone:" and "Mar!A" join into the span
/// Gone:Mar!A).
pub(crate) fn rewrite(toks: &[Token], f: &mut dyn FnMut(i64, &Token) -> String) -> (String, bool, bool) {
    todo!()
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
    todo!()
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
    todo!()
}
