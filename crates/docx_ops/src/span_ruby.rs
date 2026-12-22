use crate::*;
use ooxml_tree::Node;

/// rubyGuard refuses a selection of paragraph p (id its address) that
/// overlaps a ruby's text, its annotation or its base, in part or whole,
/// and an insertion point (an empty s) strictly inside one: read shows a
/// ruby as one placeholder whose text cannot be edited, and an edit there
/// would split, drop or misplace it. A point at the ruby's start or end
/// is outside it. The refusal is operation_failed at field, naming the
/// ruby by its placeholder address.
pub(crate) fn ruby_guard(
    p: Node,
    id: &str,
    s: docx_span::Span,
    field: &str,
) -> std::result::Result<(), gostd::Error> {
    ruby_guard_in(&docx_span::read(p), id, s, field)
}

/// ruby_guard_in is ruby_guard given para, the reading of the paragraph.
pub(crate) fn ruby_guard_in(
    para: &docx_span::Para,
    id: &str,
    s: docx_span::Span,
    field: &str,
) -> std::result::Result<(), gostd::Error> {
    let p = para.node;
    let mut segs = para.segs.iter().peekable();
    while let Some(seg) = segs.next() {
        let Some(ruby) = enclosing_ruby(seg.leaf, p) else {
            continue;
        };
        let (start, mut end) = (seg.start, seg.end);
        while let Some(next) = segs.next_if(|next| enclosing_ruby(next.leaf, p) == Some(ruby)) {
            end = next.end;
        }
        let overlaps = if s.empty() {
            start < s.start && s.start < end
        } else {
            s.start < end && s.end > start
        };
        if overlaps {
            return Err(reject(
                "operation_failed",
                field,
                format!(
                    "blocked in paragraph {id}: the selection overlaps the ruby {}, whose annotation and base text cannot be edited by a text operation — select text outside it",
                    ruby_name(p, id, ruby)
                ),
            ));
        }
    }
    Ok(())
}

/// enclosingRuby is the w:ruby that holds leaf inside paragraph p, or nil.
pub(crate) fn enclosing_ruby(leaf: Node, p: Node) -> Option<Node> {
    enclosing_w(leaf, p, "ruby")
}

/// rubyName is how a refusal names ruby of paragraph p: its placeholder
/// address, <id>/opaque:N, or "in paragraph <id>" when it is not one of
/// the paragraph's current placeholders (inside a deletion).
pub(crate) fn ruby_name(p: Node, id: &str, ruby: Node) -> String {
    let (list, _) = docx_model::placeholders(p);
    match list.iter().position(|ph| ph.key == Some(ruby)) {
        Some(i) => format!("{id}/opaque:{}", i + 1),
        None => format!("in paragraph {id}"),
    }
}
