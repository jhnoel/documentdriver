use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// Strict reports whether the main document part is in the Strict
    /// WordprocessingML namespace. A main part that cannot be parsed is not.
    pub fn strict(&self) -> bool {
        todo!()
    }

    /// RelType returns relationship type rel (a ctypes Rel constant) as the
    /// main document's conformance class names it: in a Strict document a
    /// type of the Transitional officeDocument vocabulary takes the prefix
    /// of the package's own officeDocument relationship (ctypes.Rebase), so
    /// a new header is related by the Strict header type; any other type
    /// (the package's core properties, Microsoft's extension parts) and
    /// every type of a Transitional document is rel itself.
    pub fn rel_type(&self, rel: &str) -> String {
        todo!()
    }

    /// PartXML returns empty, a new part's XML whose WordprocessingML and
    /// relationships namespaces are declared in their Transitional URIs, as
    /// the main document's conformance class writes it: in a Strict document
    /// those declarations name the Strict URIs (model.WordML, core.REL).
    pub fn part_xml(&self, empty: &str) -> String {
        todo!()
    }
}
