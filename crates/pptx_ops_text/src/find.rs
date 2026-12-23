use crate::*;
use ooxml_tree::Node;
use pptx_derive::{DML, is};

// Why text.replace refuses a match that Find reports (contract section 8,
// pptx find's not_replaceable).
pub const REFUSED_FIELD: &str = "field";
pub const REFUSED_EQUATION: &str = "equation";
pub const REFUSED_LINE_BREAK: &str = "line_break";
pub const REFUSED_PARAGRAPH_BREAK: &str = "paragraph_break";
pub const REFUSED_ALTERNATE_CONTENT: &str = "alternate_content";

/// plain is a text body's plain text, as find gives it: a paragraph or line
/// break a line feed, an equation U+FFFC, a field the text it shows.
pub fn plain(body: Node) -> String {
    find(body, "", None).map_or(String::new(), |(text, _)| text)
}

/// Find searches the text body for query, which the caller has passed
/// through fold, as text.replace searches it. None when the body's text does
/// not contain it; else the body's plain text (a paragraph or line break a
/// line feed, an equation U+FFFC, a field the text it shows) and why
/// text.replace refuses the query there: what the first match a
/// replacement cannot keep touches, "" when none does. The empty query is
/// found in every text that is not empty.
pub fn find(
    body: Node,
    query: &str,
    fold: Option<fn(&str) -> String>,
) -> Option<(String, &'static str)> {
    let eqs = placeholders(body);
    let its: Vec<Vec<Item>> = body
        .elements_seq()
        .filter(|&c| is(c, DML, "p"))
        .map(|p| items(p, None, &eqs))
        .collect();
    let lines = |s: &str| s.replace('\x0b', "\n");
    let shown = || shown_text(&lines(&searched(&its, None).0));
    if query.is_empty() {
        let shown = shown();
        return (!shown.is_empty()).then_some((shown, ""));
    }
    let (mut s, segs) = searched(&its, fold);
    if !s.contains(query) {
        // A line feed in the query is a line break too, which text.replace
        // does not find.
        s = lines(&s);
        if !s.contains(query) {
            return None;
        }
    }
    let refused = s
        .match_indices(query)
        .map(|(a, _)| refused_in(&segs, &its, a as i64, (a + query.len()) as i64))
        .find(|why| !why.is_empty())
        .unwrap_or_default();
    Some((shown(), refused))
}

/// refusedIn names what locate refuses in the byte range [a, z) of the
/// searched text, "" for nothing.
fn refused_in(segs: &[Seg], its: &[Vec<Item>], a: i64, z: i64) -> &'static str {
    let k = segs.partition_point(|sg| sg.start + sg.n <= a);
    segs[k..]
        .iter()
        .take_while(|sg| sg.start < z)
        .map(|sg| sg.refused(its))
        .find(|why| !why.is_empty())
        .unwrap_or_default()
}

impl Seg {
    /// refused says why a match touching the segment cannot be replaced in
    /// place, "" when it can. An empty run refuses nothing: it is merged
    /// away.
    pub(crate) fn refused(&self, its: &[Vec<Item>]) -> &'static str {
        if self.n == 0 {
            return "";
        }
        match self.kind {
            SEG_PARA => return REFUSED_PARAGRAPH_BREAK,
            SEG_BREAK => return REFUSED_LINE_BREAK,
            SEG_EQ => return REFUSED_EQUATION,
            _ => {}
        }
        let it = &its[self.para as usize][self.item as usize];
        if it.mc.is_some() {
            REFUSED_ALTERNATE_CONTENT
        } else if is_field(it.el) {
            REFUSED_FIELD
        } else {
            ""
        }
    }
}
