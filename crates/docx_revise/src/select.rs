use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Selection is the Options.Select of a settle narrowed to some
/// paragraphs, to one author's revisions, or to both: paragraphs, when
/// not nil, keeps the revisions that belong to one of them (Owners);
/// author, when not nil, keeps those whose w:author is *author (and a
/// table's grid change with that author's table changes). With
/// neither it returns nil, which selects every revision.
pub fn selection(paragraphs: &std::collections::HashMap<Node, bool>, author: Option<&String>) -> Option<Rc<dyn Fn(Node) -> bool>> {
    todo!()
}

/// Owners are the paragraphs a revision element belongs to, nearest
/// first: every w:p it sits in, so that a revision in a text box belongs
/// to the text box's paragraph and to the story paragraph anchoring it
/// (where the revision listing and Settle place it). Row and cell markers
/// and table, row and cell property records belong to no paragraph (nil),
/// even in a table inside a text box: settling them changes a whole row
/// or cell. A paragraph's content wrappers, its mark's insertion or
/// deletion and the property records in its w:pPr (its section's
/// included) and runs belong to it.
pub fn owners(n: Node) -> Vec<Node> {
    todo!()
}

/// tableRecords are the table, row and cell revisions a table's
/// w:tblGridChange goes with.
pub(crate) static TABLE_RECORDS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("cellDel", true),
    ("cellIns", true),
    ("cellMerge", true),
    ("tblPrChange", true),
    ("tcPrChange", true),
    ("trPrChange", true),
]));

/// byAuthor reports whether revision n is author's. A w:tblGridChange
/// has no author (CT_Markup): it is the author's when its table has a
/// table, row or cell revision of theirs, so that settling those (cell
/// spans, inserted cells) settles the grid they were made against too.
pub(crate) fn by_author(n: impl Into<Option<Node>>, author: &str) -> bool {
    todo!()
}
