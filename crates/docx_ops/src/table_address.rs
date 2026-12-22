use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// tablePart is one component of a table address.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TablePart {
    /// table, row, cell or column
    pub(crate) kind: String,
    /// 1-based
    pub(crate) n: i64,
}

/// parseTableAddress splits at into its components; the first may be an
/// alias, returned as alias with n 0. The rules have checked the form.
pub(crate) fn parse_table_address(at: &str) -> Option<(String, Vec<TablePart>)> {
    todo!()
}

/// nthTable returns the n-th (1-based) table of the body, walking no
/// further than it.
pub(crate) fn nth_table(body: Node, n: i64) -> Option<Node> {
    todo!()
}

/// tableRows returns a table's rows (its w:tr children).
pub(crate) fn table_rows(t: Node) -> Vec<Node> {
    todo!()
}

/// rowCells returns a row's cells (its w:tc children).
pub(crate) fn row_cells(r: Node) -> Vec<Node> {
    todo!()
}

/// childrenW returns n's WordprocessingML children named local.
pub(crate) fn children_w(n: Node, local: &str) -> Vec<Node> {
    todo!()
}

/// tableTarget is a resolved table address: the table, and the row and
/// cell when the address names them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TableTarget {
    pub(crate) table: Option<Node>,
    pub(crate) row: Option<Node>,
    pub(crate) cell: Option<Node>,
    /// column is the 1-based grid column of a column address.
    pub(crate) column: i64,
    /// at is the address as the plan gave it, for messages.
    pub(crate) at: String,
}

impl Env {
    /// resolveTable resolves a table, row, cell or column address against the
    /// main document as it stands. A component past the end, or an alias no
    /// earlier op bound, is not_found at at; a table, row or cell an earlier
    /// operation removed is not_found too.
    pub(crate) fn resolve_table(&self, at: &str) -> std::result::Result<TableTarget, gostd::Error> {
        todo!()
    }
}
