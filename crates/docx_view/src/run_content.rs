use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
    todo!()
}

/// hiddenIn reports whether view v hides the content of n, a revision
/// wrapper: a deletion in the final view, an insertion in the original
/// (as the emitter hides them). The body, headers and footers of those
/// views are rendered settled, with no such wrapper left; notes, and a
/// document whose copy cannot be settled, are rendered as stored.
pub(crate) fn hidden_in(n: impl Into<Option<Node>>, v: View) -> bool {
    todo!()
}
