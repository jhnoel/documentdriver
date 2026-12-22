use crate::*;
use std::borrow::Cow;

/// Attr is one attribute of a tag as written, as offsets into the source.
/// src[Start:NameStart] is the whitespace before it (so src[Start:End()]
/// is the whole attribute, to drop it), src[NameStart:NameEnd] its
/// qualified name, src[ValueStart:ValueEnd] its raw value between the
/// quotes, and src[ValueStart-1] the quote.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Attr {
    pub start: i64,
    pub name_start: i64,
    pub name_end: i64,
    pub value_start: i64,
    pub value_end: i64,
}

impl Attr {
    /// Name returns the attribute's qualified name as written. It does not
    /// allocate.
    pub fn name(self, src: &str) -> &str {
        &src[self.name_start as usize..self.name_end as usize]
    }

    /// Raw returns the attribute's value as written between its quotes,
    /// references undecoded. It does not allocate.
    pub fn raw(self, src: &str) -> &str {
        &src[self.value_start as usize..self.value_end as usize]
    }

    /// Value returns the attribute's decoded value (DecodeAttr of Raw). It
    /// returns Raw itself when there is nothing to decode.
    pub fn value(self, src: &str) -> Cow<'_, str> {
        decode_attr(self.raw(src))
    }

    /// Quote returns the attribute's quote character: a double or a single quote.
    pub fn quote(self, src: &str) -> u8 {
        src.as_bytes()[self.value_start as usize - 1]
    }

    /// End returns the offset just past the attribute's closing quote.
    pub fn end(self) -> i64 {
        self.value_end + 1
    }
}

/// attrAt reads the attribute whose name starts at k, with its leading
/// whitespace starting at start: name, S? '=' S?, a quoted value holding
/// no '<'.
pub(crate) fn attr_at(src: &str, start: usize, k: usize) -> Option<Attr> {
    let b = src.as_bytes();
    let name_start = k;
    let n = b
        .get(k..)?
        .iter()
        .position(|&c| matches!(c, b'=' | b'<' | b'>' | b'/' | b'"' | b'\'') || is_space(c))?;
    let name_end = k + n;
    if n == 0 || !(b[name_end] == b'=' || is_space(b[name_end])) {
        return None;
    }
    let mut k = skip_space(b, name_end);
    if b.get(k) != Some(&b'=') {
        return None;
    }
    k = skip_space(b, k + 1);
    let q = *b.get(k)?;
    if q != b'"' && q != b'\'' {
        return None;
    }
    let value_start = k + 1;
    let value = &b[value_start..];
    // One pass: '<' before the closing quote refuses the tag.
    let n = value.iter().position(|&c| c == q || c == b'<')?;
    if value[n] != q {
        return None;
    }
    Some(Attr {
        start: start as i64,
        name_start: name_start as i64,
        name_end: name_end as i64,
        value_start: value_start as i64,
        value_end: (value_start + n) as i64,
    })
}

/// nextAttr returns the attribute after offset k of tag t (k is NameEnd
/// or an attribute's End), or false at the tag's close.
pub(crate) fn next_attr(src: &str, t: Token, k: i64) -> Option<Attr> {
    let end = usize::try_from(t.end).ok()?.min(src.len());
    let ws = usize::try_from(k).ok()?;
    let b = src.as_bytes().get(..end)?;
    let k = skip_space(b, ws);
    if k >= end || k == ws || b[k] == b'>' || b[k] == b'/' {
        return None;
    }
    attr_at(src, ws, k).filter(|a| a.end() <= end as i64)
}

/// Attrs yields the attributes of tag t of src in document order,
/// namespace declarations included. t must come from Next (a start or
/// empty tag; any other token yields nothing). It does not allocate.
pub fn attrs(src: &str, t: Token) -> impl Iterator<Item = Attr> + '_ {
    let mut k = if t.is_element() { t.name_end } else { i64::MAX };
    std::iter::from_fn(move || {
        let a = next_attr(src, t, k);
        k = a.map_or(i64::MAX, Attr::end);
        a
    })
}

/// FindAttr returns the attribute of tag t of src whose qualified name as
/// written is qname (the first, if a malformed tag repeats it). It does
/// not allocate.
pub fn find_attr(src: &str, t: Token, qname: &str) -> Option<Attr> {
    let q = qname.as_bytes();
    attrs(src, t).find(|a| &src.as_bytes()[a.name_start as usize..a.name_end as usize] == q)
}

/// Returns the offset of the first byte of b at or after k that is not
/// XML whitespace, or b's length.
pub(crate) fn skip_space(b: &[u8], mut k: usize) -> usize {
    while k < b.len() && is_space(b[k]) {
        k += 1;
    }
    k
}
