use crate::*;
use ooxml_tree::Node;

/// hiddenParagraph refuses paragraph p, addressed as id, when read's
/// markup does not show it: it lies in a vertically merged continuation
/// cell that read folds into the rowspan of the cell above
/// (view.Visibility, the rule read and find use), or in the copy of a text
/// box stored for older programs or another form of content read leaves
/// out, or in a text box of a comment, whose text read gives without
/// addresses. An address read does
/// not show is not_found, as one no paragraph holds is (R3).
pub(crate) fn hidden_paragraph(p: Node, id: &str) -> std::result::Result<(), gostd::Error> {
    if in_comment_box(p) {
        return Err(reject(
            "not_found",
            "at",
            format!(
                "paragraph not found: {id} is in a text box of a comment, which read shows without addresses; no operation changes it"
            ),
        ));
    }
    let v = docx_view::new_visibility(docx_view::View::Markup);
    if v.shown(p) {
        return Ok(());
    }
    if v.copy(p) {
        return Err(reject(
            "not_found",
            "at",
            format!(
                "paragraph not found: {id} is in the copy of a text box stored for older programs; address the paragraph as read shows it in the text box, and the copy follows"
            ),
        ));
    }
    if v.left_out(p) {
        return Err(reject(
            "not_found",
            "at",
            format!(
                "paragraph not found: {id} is in a form of its content that read leaves out (mc:AlternateContent); address the paragraphs read shows"
            ),
        ));
    }
    Err(reject(
        "not_found",
        "at",
        format!(
            "paragraph not found: {id} is in a vertically merged cell that read shows as part of the cell above it; address the paragraphs of that cell"
        ),
    ))
}

/// in_comment_box reports whether p is in a text box of a comment.
fn in_comment_box(p: Node) -> bool {
    let mut boxed = false;
    for a in std::iter::successors(p.parent(), |a| a.parent()) {
        if docx_model::is_w(a, "comment") {
            return boxed;
        }
        boxed = boxed || docx_model::is_w(a, "txbxContent");
    }
    false
}
