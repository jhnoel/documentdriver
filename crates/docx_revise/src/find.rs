use crate::*;
use ooxml_tree::Node;

/// isPropertyRecord reports whether n is a property-change record.
pub(crate) fn is_property_record(n: Node) -> bool {
    is_record(n)
}

/// Revisions lists the revisions under scope in the order docxdriver's
/// listing gives them (revisions.rs collect_revisions_in): per story
/// paragraph its content wrappers, its paragraph-mark insertion and
/// deletion, and the property records inside it; then the table rows'
/// insertions and deletions. Records outside paragraphs (table, row, cell
/// and section properties) and cell insertions and deletions are not
/// listed: the listing does not show them and revision_settle cannot
/// address them by id.
pub fn revisions(scope: impl Into<Option<Node>>) -> Vec<Node> {
    let mut out = Vec::new();
    let Some(scope) = scope.into() else {
        return out;
    };
    for p in docx_model::paragraphs_in(scope) {
        out.extend(content_wrappers(p.node));
        out.extend(docx_model::paragraph_mark_ins(p.node));
        out.extend(docx_model::paragraph_mark_del(p.node));
        out.extend(docx_model::descendants(p.node, &mut is_property_record));
    }
    for row in docx_model::descendants(scope, &mut |n| docx_model::is_w(n, "tr")) {
        out.extend(docx_model::row_revision(row));
    }
    out
}

/// content_wrappers returns the content wrappers (w:ins, w:del, w:moveTo,
/// w:moveFrom) of paragraph p, its mark's revisions left out, in document
/// order.
pub(crate) fn content_wrappers(p: Node) -> Vec<Node> {
    docx_model::descendants(p, &mut |n| {
        (docx_model::is_rev_ins(n) || docx_model::is_rev_del(n)) && !docx_model::inside_p_pr(n, p)
    })
}
