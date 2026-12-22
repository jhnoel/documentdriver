use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// tableInfo is a table part as the checks need it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TableInfo {
    pub(crate) part: String,
    pub(crate) ref_: Rect,
    /// headerRowCount
    pub(crate) headers: i64,
    pub(crate) names: Vec<String>,
}

impl Checker {
    /// readTable parses a table part (a small part, as a tree) and checks what
    /// needs no sheet: its ref, header row count, column list and names.
    pub(crate) fn read_table(&self, part: &str, ids: &mut std::collections::BTreeMap<String, bool>, names: &mut std::collections::BTreeMap<String, bool>) -> Option<TableInfo> {
        todo!()
    }

    /// checkHeaders compares each table's header cells with its column names:
    /// Excel repairs a workbook whose header text differs from the name. text
    /// resolves shared string indexes.
    pub(crate) fn check_headers(&self, sheet: &str, ts: &[TableInfo], hdr: &std::collections::BTreeMap<[i64; 2], HeaderCell>, text: &std::collections::BTreeMap<i64, String>) {
        todo!()
    }
}
