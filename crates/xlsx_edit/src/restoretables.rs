use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// tableKey is what read and table.add say about a table: read's name,
/// range, header and totals rows and column names, and the style
/// table.add sets (tableStyleInfo@name), plus table@id, which must stay
/// unique.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TableKey {
    pub(crate) t: xlsx_sml::Table,
    pub(crate) style: String,
    pub(crate) id: String,
}

impl TableKey {
    /// same reports whether a and b read the same and have the same style.
    pub(crate) fn same(&self, b: &TableKey) -> bool {
        todo!()
    }
}

/// tableDrop is a table part a plan removed (Sheet.DropRelPart): the
/// sheet's part, the relationship id and table part, the part's input
/// bytes and key, and the detached Relationship and Override elements
/// with the element neighbours each had when it went.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TableDrop {
    pub(crate) sheet: String,
    pub(crate) rid: String,
    pub(crate) part: String,
    pub(crate) text: Vec<u8>,
    pub(crate) key: TableKey,
    pub(crate) rel: Option<Node>,
    pub(crate) rel_prev: Option<Node>,
    pub(crate) rel_next: Option<Node>,
    pub(crate) ct: Option<Node>,
    pub(crate) ct_prev: Option<Node>,
    pub(crate) ct_next: Option<Node>,
    pub(crate) revived: bool,
}

/// tableMade is a table part a plan added (Sheet.AddTablePart).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TableMade {
    pub(crate) sheet: String,
    pub(crate) rid: String,
    pub(crate) part: String,
}

impl Workspace {
    /// tableKeyOf reads part's key from its tree. ok is false when the part
    /// does not parse or is not a table.
    pub(crate) fn table_key_of(&self, part: &str) -> Option<TableKey> {
        todo!()
    }
}

impl Sheet {
    /// noteTableDrop records relationship rid of the sheet and its part, when
    /// it is a table part the plan has not changed, before DropRelPart
    /// removes them. Anything it cannot read is not recorded: such a table
    /// is never put back.
    pub(crate) fn note_table_drop(&self, rid: &str, part: &str) {
        todo!()
    }
}

impl Workspace {
    /// findChild returns the first child element of part's root named local
    /// whose attribute attr matches, with its previous and next element
    /// siblings; nil when there is none.
    pub(crate) fn find_child(&self, part: &str, local: &str, attr: &str, match_: &mut dyn FnMut(&str) -> bool) -> (Option<Node>, Option<Node>, Option<Node>) {
        todo!()
    }
}

/// elemNext returns the element after e among its parent's children.
pub(crate) fn elem_next(e: Node) -> Node {
    todo!()
}

/// elemPrev returns the element before e among its parent's children.
pub(crate) fn elem_prev(e: Node) -> Node {
    todo!()
}

/// elemSibling returns the first element step reaches from e, or nil.
pub(crate) fn elem_sibling(e: Node, step: &mut dyn FnMut(Node) -> Node) -> Node {
    todo!()
}

/// tablePair is a made table and the dropped one it reads as.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TablePair {
    pub(crate) made: TableMade,
    /// index into Workspace.dropped
    pub(crate) drop: i64,
}

impl Workspace {
    /// reviveTables puts back each table the plan deleted and made again as
    /// read shows it, on the same sheet with the same style (Finish, before
    /// the sheets are flushed). A sheet whose tableParts would not then be
    /// the input's (another table added or deleted there) keeps the made
    /// tables, as does a table whose input id another table of the output
    /// now has.
    pub(crate) fn revive_tables(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// reviveOn puts back the dropped tables of pairs, all on the sheet whose
    /// part is sheetPart, when the sheet's tableParts then lists what the
    /// input's did and no other table of the output has a revived table's
    /// id.
    pub(crate) fn revive_on(&self, sheet_part: &str, pairs: &[TablePair]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// putBack inserts the detached input element e into the root of part
    /// between the neighbours it had (prev, next), when they are still
    /// neighbours; otherwise after the root's last element. e's bytes are
    /// the input's, so a part whose other children are as they were is
    /// written as it was.
    pub(crate) fn put_back(&self, part: &str, e: Node, prev: impl Into<Option<Node>>, next: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// tableIDClash reports whether a table part of the output other than the
    /// made tables of pairs has the id of one of the dropped tables.
    pub(crate) fn table_id_clash(&self, pairs: &[TablePair]) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}

/// tablePartIDs returns the relationship ids of the tablePart elements of
/// a tableParts element's text, in order; ok is false when the text does
/// not lex or a tablePart has no prefixed id.
pub(crate) fn table_part_ids(text: &str) -> Option<Vec<String>> {
    todo!()
}

impl Workspace {
    /// settleSpace gives part its input bytes back when what the plan left
    /// differs from them only in the whitespace between elements: a revived
    /// element is placed beside an element neighbour, and the whitespace an
    /// indented part keeps around it cannot follow. A part the plan did not
    /// change, or changed otherwise, is left as it is.
    pub(crate) fn settle_space(&self, part: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// sameButSpace reports whether a and b are the same tokens once the
/// text tokens that are only whitespace are left out.
pub(crate) fn same_but_space(a: &str, b: &str) -> bool {
    todo!()
}

/// nextSolid returns the next token of src from *at that is not
/// whitespace-only text, and advances *at past it; false at the end or
/// when src does not lex.
pub(crate) fn next_solid(src: &str, at: &mut i64) -> Option<String> {
    todo!()
}
