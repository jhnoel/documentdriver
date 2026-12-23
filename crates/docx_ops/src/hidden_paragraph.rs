use crate::*;
use ooxml_tree::Node;

/// hiddenParagraph refuses paragraph p, addressed as id, when read's
/// markup does not show it: it lies in a vertically merged continuation
/// cell that read folds into the rowspan of the cell above
/// (view.Visibility, the rule read and find use). An address read does
/// not show is not_found, as one no paragraph holds is (R3).
pub(crate) fn hidden_paragraph(p: Node, id: &str) -> std::result::Result<(), gostd::Error> {
    if docx_view::new_visibility(docx_view::View::Markup).shown(p) {
        return Ok(());
    }
    Err(reject(
        "not_found",
        "at",
        format!(
            "paragraph not found: {id} is in a vertically merged cell that read shows as part of the cell above it; address the paragraphs of that cell"
        ),
    ))
}
