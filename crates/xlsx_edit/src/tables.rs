use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Sheet {
    /// AddTablePart adds a table part holding text in the tables directory
    /// beside the sheet's (tables/tableN.xml, the first free N, as Excel
    /// names them), with its content type override and the sheet's table
    /// relationship, and returns the part and the relationship id.
    pub fn add_table_part(&self, text: &str) -> std::result::Result<(String, String), gostd::Error> {
        todo!()
    }
}

impl Workspace {
    /// PartRels reports whether part has relationships of its own (a table
    /// linked to a query table has one): an error when its relationships
    /// part cannot be read.
    pub fn part_rels(&self, part: &str) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// dropEmptyNewRels deletes each relationships part this plan created
    /// that no relationship is left in (a table or comments part added and
    /// deleted again), so that such a plan writes nothing. It runs in
    /// Finish, after the last op: opc keeps a source's relationships as one
    /// object for the whole plan, so an op could not delete the part and
    /// let a later op add to it.
    pub(crate) fn drop_empty_new_rels(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Sheet {
    /// BaseElement returns the top-level element local as the sheet's text
    /// held it before this plan's element edits (Element shows them), and
    /// whether it was there.
    pub fn base_element(&self, local: &str) -> Option<String> {
        todo!()
    }
}
