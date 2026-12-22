use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Sheet {
    /// Rel returns relationship rid of the sheet's relationships, and
    /// whether there is one. The error is the relationships part failing to
    /// parse.
    pub fn rel(&self, rid: &str) -> std::result::Result<Option<opc::Relationship>, gostd::Error> {
        todo!()
    }

    /// AddHyperlinkRel adds an external hyperlink relationship (TargetMode
    /// External, ctypes.RelHyperlink) to url to the sheet's relationships,
    /// creating the part when the sheet has none (with a content type
    /// override when the package has no default for .rels; Finish drops it
    /// again when no relationship is left in it), and returns its id.
    pub fn add_hyperlink_rel(&self, url: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// RemoveRel removes relationship rid from the sheet's relationships, if
    /// it is there.
    pub fn remove_rel(&self, rid: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// AttrValuesOutside returns every attribute value (decoded) of the
    /// top-level elements of the sheet other than sheetData and except, as
    /// the overlay leaves them: a superset of the relationship ids they name
    /// (drawing, legacyDrawing, tableParts and the rest), so that a
    /// relationship whose id is not in it is named by none of them.
    /// sheetData holds no relationship ids. An element xmlscan cannot lex is
    /// an error.
    pub fn attr_values_outside(&self, except: &str) -> std::result::Result<std::collections::BTreeMap<String, bool>, gostd::Error> {
        todo!()
    }

    /// Strict reports whether the sheet is in the Strict main namespace.
    pub fn strict(&self) -> bool {
        todo!()
    }
}
