use crate::*;
use ooxml_tree::Node;

/// runHoldsContent reports whether run holds content: something read's
/// markup shows for it (rulings B17, B24). That is text that is not
/// empty, a break, a tab or an inline element: any child but properties,
/// markers (the rendered page break cache, proofing marks, a comment
/// reference, range markers, and a field's characters and code, whose
/// field read shows by its result runs or its placeholder) and a text
/// element with no text (w:t or w:delText, which shows nothing). A run
/// without content formats nothing, so its formatting is not lifted onto
/// the paragraph, as the paragraph mark's is not; a paragraph none of
/// whose runs holds content shows no run CSS.
pub(crate) fn run_holds_content(run: Node) -> bool {
    run.children_seq().any(|ch| {
        docx_model::is_element(ch)
            && match docx_model::classify(ch) {
                docx_model::LeafKind::KindMarker | docx_model::LeafKind::KindProps => false,
                docx_model::LeafKind::KindText => !docx_model::text_content(ch).is_empty(),
                _ => true,
            }
    })
}

/// hiddenIn reports whether view v hides the content of n, a revision
/// wrapper: a deletion in the final view, an insertion in the original
/// (as the emitter hides them). The body, headers and footers of those
/// views are rendered settled, with no such wrapper left; notes, and a
/// document whose copy cannot be settled, are rendered as stored.
pub(crate) fn hidden_in(n: impl Into<Option<Node>>, v: View) -> bool {
    match v {
        View::Final => docx_model::is_rev_del(n),
        View::Original => docx_model::is_rev_ins(n),
        View::Markup => false,
    }
}
