use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MainKind names the workbook part in opc's open failure wording.
pub const MAIN_KIND: &str = "workbook";

/// WorkbookPart returns the workbook part's name: the target of the
/// package's one internal officeDocument relationship (Transitional or
/// Strict type), as opc's MainPart, the resolver all four tools share,
/// finds it (ruling R7). It is the one way read, find, apply, recalc and
/// the integrity check find the main part. Every failure is opc's: an
/// *opc.MainPartError when there is no such relationship or several, or
/// when its target is not in the package, and an *opc.PartError when the
/// package relationships cannot be read.
pub fn workbook_part(pkg: &Rc<opc::Package>) -> std::result::Result<String, gostd::Error> {
    todo!()
}
