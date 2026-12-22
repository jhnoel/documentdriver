use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// invalidDocument is the error for a file that cannot be opened as a
/// workbook at all (doc.go lists the cases).
pub(crate) fn invalid_document(msg: &str, cause: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// cannotOpen is the error for a package that cannot be opened, or whose
/// workbook part cannot be found or read: invalid_document whose
/// message is opc's wording (cli.Explain), the same in the four tools
/// (rule R7).
pub(crate) fn cannot_open(err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// unreadable is the error for a targeted sheet whose part cannot be read.
pub(crate) fn unreadable(path: &str, sheet: &str, cause: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// notFound is the error for a sheet, name, table or column the workbook
/// does not have; what is the address as the agent typed it.
pub(crate) fn not_found(path: &str, what: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// badAddress maps a model.AddressError (or any address problem) to
/// invalid_operation at path.
pub(crate) fn bad_address(path: &str, err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
