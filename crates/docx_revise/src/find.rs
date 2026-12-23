use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;

/// isPropertyRecord reports whether n is a property-change record.
pub(crate) fn is_property_record(n: Node) -> bool {
    is_record(n)
}

/// Revisions lists the revisions under scope in the order docxdriver's
/// listing gives them (revisions.rs collect_revisions_in): per story
/// paragraph its content wrappers, its paragraph-mark insertion and
/// deletion, and the property records inside it; then the table rows'
/// insertions and deletions; then the changes docxdriver leaves out
/// (StructureRevisions).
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
        out.extend(docx_model::row_revisions(row));
    }
    out.extend(structure_revisions(scope));
    out
}

/// structureRecords are the property-change records of tables, rows,
/// cells and sections.
static STRUCTURE_RECORDS: &[&str] = &[
    "tblPrChange",
    "tblGridChange",
    "tblPrExChange",
    "trPrChange",
    "tcPrChange",
    "sectPrChange",
];

/// isCellMark reports whether n marks a cell as inserted, deleted or
/// merged: a w:cellIns, w:cellDel or w:cellMerge of the cell's own w:tcPr,
/// not of a snapshot's.
pub(crate) fn is_cell_mark(n: Node) -> bool {
    is_any_w(n, &["cellIns", "cellDel", "cellMerge"])
        && n.parent().is_some_and(|tcpr| {
            docx_model::is_w(tcpr, "tcPr") && docx_model::is_w(tcpr.parent(), "tc")
        })
}

/// StructureRevisions lists, in document order, the changes of tables,
/// rows, cells and sections under scope that belong to no story
/// paragraph and are no row insertion or deletion: the property records
/// outside story paragraphs (one inside is listed with its paragraph), and
/// every cell mark and w:tblPrExChange, also in a text box's table.
pub fn structure_revisions(scope: Node) -> Vec<Node> {
    let mut found = docx_model::descendants(scope, &mut |n| {
        is_cell_mark(n) || is_any_w(n, STRUCTURE_RECORDS)
    });
    if found.is_empty() {
        return found;
    }
    let story: HashSet<Node> = docx_model::paragraphs_in(scope)
        .iter()
        .map(|p| p.node)
        .collect();
    found.retain(|&n| {
        !is_property_record(n)
            || !std::iter::successors(n.parent(), |a| a.parent())
                .take_while(|&a| a != scope)
                .any(|a| story.contains(&a))
    });
    found
}

/// content_wrappers returns the content wrappers (w:ins, w:del, w:moveTo,
/// w:moveFrom) of paragraph p, its mark's revisions left out, in document
/// order.
pub(crate) fn content_wrappers(p: Node) -> Vec<Node> {
    docx_model::descendants(p, &mut |n| {
        (docx_model::is_rev_ins(n) || docx_model::is_rev_del(n)) && !docx_model::inside_p_pr(n, p)
    })
}
