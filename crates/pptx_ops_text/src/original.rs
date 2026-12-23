use crate::*;
use ooxml_tree::Node;
use pptx_derive::DML;
use std::collections::BTreeMap;
use std::rc::Rc;

/// originalParas returns the input's own bytes of branch i's paragraphs,
/// from its first a:p to its last with whatever lies between, when the
/// text body as the input held it (Object.OriginalTextBody) shows want:
/// a text sent back, within one plan, to what read showed before is
/// written as the input stored it, so the pair writes nothing (R2(b) for
/// a text body), not as a rewrite that merges runs and drops proofing
/// state and a:endParaRPr. body is the branch's text body now; its
/// equations and fields must be the input's, since want numbers them. It
/// returns nil when the input had no such text body or it shows something else.
pub(crate) fn original_paras(
    o: &dyn Object,
    i: i64,
    body: impl Into<Option<Node>>,
    want: &Body,
    rels: Option<Rc<dyn Rels>>,
    gone: &BTreeMap<Mark, bool>,
) -> std::result::Result<Option<Vec<u8>>, gostd::Error> {
    let Some(ob) = o.original_text_body(i)? else {
        return Ok(None);
    };
    let (is, was) = (held_in(body), held_in(ob));
    if !same_equations(&is.eqs, &was.eqs) || !same_equations(&is.flds, &was.flds) {
        return Ok(None);
    }
    // A body the input held that build refuses does not show want: the
    // plan's text is written as any other.
    if !matches!(build_(ob, want, rels, gone), Ok((_, false))) {
        return Ok(None);
    }
    let mut ends: Option<(Node, Node)> = None;
    for c in ob.elements_seq() {
        if pptx_derive::is(c, DML, "p") {
            ends = Some((ends.map_or(c, |e| e.0), c));
        }
    }
    let Some((first, last)) = ends else {
        return Ok(None);
    };
    let mut out = Vec::new();
    let end = last.next_sibling();
    let mut next = Some(first);
    while let Some(c) = next.filter(|_| next != end) {
        out.extend(c.raw());
        next = c.next_sibling();
    }
    Ok(Some(out))
}
