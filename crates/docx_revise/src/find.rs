use crate::*;
use docx_model::{Paragraph, TextBoxes};
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};

/// isPropertyRecord reports whether n is a property-change record.
pub(crate) fn is_property_record(n: Node) -> bool {
    is_record(n)
}

/// Revisions lists the revisions under scope in the order docxdriver's
/// listing gives them (revisions.rs collect_revisions_in): per paragraph
/// (Paragraphs) its content wrappers, its paragraph-mark insertion and
/// deletion, the property records inside it, and the mark of its inserted
/// numbering; then the table rows'
/// insertions and deletions; then the changes docxdriver leaves out
/// (StructureRevisions). The branches read does not show
/// (TextBoxes.is_copy) are left out.
pub fn revisions(scope: impl Into<Option<Node>>) -> Vec<Node> {
    let mut out = Vec::new();
    let Some(scope) = scope.into() else {
        return out;
    };
    let boxes = docx_model::find_text_boxes(scope);
    for p in paragraphs(scope, &boxes) {
        out.extend(content_wrappers(p.node, &boxes));
        out.extend(docx_model::paragraph_mark_ins(p.node));
        out.extend(docx_model::paragraph_mark_del(p.node));
        out.extend(own(p.node, &boxes, &mut is_property_record));
        out.extend(numbering_mark(p.node));
    }
    for row in shown(scope, &boxes, &mut |n| docx_model::is_w(n, "tr")) {
        out.extend(docx_model::row_revisions(row));
    }
    out.extend(structure_revisions(scope, &boxes));
    out
}

/// Paragraphs returns the story paragraphs under scope, each followed by
/// those of the text boxes it holds (boxes, find_text_boxes of scope). A
/// text box's paragraph has the index of the story paragraph holding it.
pub fn paragraphs(scope: Node, boxes: &TextBoxes) -> Vec<Paragraph> {
    /// add appends p and, as deep as the boxes nest, those of its boxes.
    fn add(p: Paragraph, held: &HashMap<Node, Vec<Node>>, out: &mut Vec<Paragraph>) {
        out.push(p);
        for &b in held.get(&p.node).into_iter().flatten() {
            for q in docx_model::paragraphs_in(b) {
                add(
                    Paragraph {
                        index: p.index,
                        ..q
                    },
                    held,
                    out,
                );
            }
        }
    }
    let story = docx_model::paragraphs_in(scope);
    if boxes.list.is_empty() {
        return story;
    }
    let held = boxes.by_host();
    let mut out = Vec::new();
    for p in story {
        add(p, &held, &mut out);
    }
    out
}

/// NumberingMark returns the w:ins of paragraph p's w:numPr, which records
/// that its numbering was inserted, or None.
pub fn numbering_mark(p: Node) -> Option<Node> {
    ["pPr", "numPr", "ins"]
        .into_iter()
        .try_fold(p, docx_model::child_w)
}

/// Own returns the descendants of paragraph p that keep picks, those
/// inside a text box left out: they belong to its paragraphs and tables.
/// So are those of the branches read does not show (boxes).
pub fn own(p: Node, boxes: &TextBoxes, keep: &mut dyn FnMut(Node) -> bool) -> Vec<Node> {
    let mut out = Vec::new();
    p.walk(&mut |n| {
        if docx_model::is_w(n, "txbxContent") || boxes.is_copy(n) {
            return false;
        }
        if n != p && keep(n) {
            out.push(n);
        }
        true
    });
    out
}

/// Shown returns the descendants of scope that keep picks, but for those
/// in the branches read does not show.
pub fn shown(scope: Node, boxes: &TextBoxes, keep: &mut dyn FnMut(Node) -> bool) -> Vec<Node> {
    let mut out = Vec::new();
    scope.walk(&mut |n| {
        if boxes.is_copy(n) {
            return false;
        }
        if n != scope && keep(n) {
            out.push(n);
        }
        true
    });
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
/// outside paragraphs (one inside is listed with its paragraph), and
/// every cell mark and w:tblPrExChange. boxes are scope's text boxes,
/// whose tables count and whose stored copies do not.
pub fn structure_revisions(scope: Node, boxes: &TextBoxes) -> Vec<Node> {
    let mut found = shown(scope, boxes, &mut |n| {
        is_cell_mark(n) || is_any_w(n, STRUCTURE_RECORDS)
    });
    if found.is_empty() {
        return found;
    }
    let story: HashSet<Node> = paragraphs(scope, boxes).iter().map(|p| p.node).collect();
    found.retain(|&n| {
        !is_property_record(n)
            || !std::iter::successors(n.parent(), |a| a.parent())
                .take_while(|&a| a != scope && !docx_model::is_w(a, "txbxContent"))
                .any(|a| story.contains(&a))
    });
    found
}

/// content_wrappers returns the content wrappers (w:ins, w:del, w:moveTo,
/// w:moveFrom) of paragraph p, its mark's revisions and its text boxes left
/// out, in document order.
pub(crate) fn content_wrappers(p: Node, boxes: &TextBoxes) -> Vec<Node> {
    own(p, boxes, &mut |n| {
        (docx_model::is_rev_ins(n) || docx_model::is_rev_del(n)) && !docx_model::inside_p_pr(n, p)
    })
}
