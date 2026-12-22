use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Open opens the deck file at path: its package and its presentation
/// (OpenDeck). A failure is opc's: an *opc.OpenError, an
/// *opc.LimitError, an *opc.PartError or an *opc.MainPartError, each an
/// Explainer worded once for the four tools (rule R7); the caller
/// closes the package.
pub fn open(path: &str) -> std::result::Result<(Rc<opc::Package>, Rc<Deck>), gostd::Error> {
    todo!()
}

/// presentation locates the package's presentation part (the target of
/// its one internal officeDocument relationship) and parses it. A
/// package without one or with several (ruling C-batch3-8), whose
/// relationship names no part, or whose part
/// cannot be read or has another root than p:presentation is an
/// *opc.MainPartError; package relationships that cannot be read are
/// opc's *opc.PartError.
pub(crate) fn presentation(p: &Rc<opc::Package>) -> std::result::Result<(String, Option<Document>), gostd::Error> {
    todo!()
}
