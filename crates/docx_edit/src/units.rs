use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// storyRoots are the part roots whose parts are divided into units.
pub(crate) static STORY_ROOTS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([("document", true), ("ftr", true), ("hdr", true)]));

/// units divides WordprocessingML parts for the verifier (plan.Units).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Units {
}

impl plan::Units for Units {
    fn describe(&self, e: Option<Node>) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn has_units(&self, doc: Document) -> bool {
        todo!() // PORT: call the method of the same name
    }
    fn is_unit(&self, e: Option<Node>) -> bool {
        todo!() // PORT: call the method of the same name
    }
}

/// Units returns the docx units the verifier compares, for law harnesses
/// that hold plans to the same division (internal/laws).
pub fn units() -> Rc<dyn plan::Units> {
    todo!()
}

impl Units {
    /// HasUnits implements plan.Units: the main document, header and footer
    /// parts. Other parts (styles, numbering, comments, settings) are declared
    /// as a whole.
    pub fn has_units(self, doc: Document) -> bool {
        todo!()
    }

    /// IsUnit implements plan.Units.
    pub fn is_unit(self, e: impl Into<Option<Node>>) -> bool {
        todo!()
    }

    /// Describe implements plan.Units.
    pub fn describe(self, e: impl Into<Option<Node>>) -> String {
        todo!()
    }
}

/// IsUnit reports whether element e is a unit the verifier compares on its
/// own: w:body; every w:p, w:tbl, w:tr and w:tc; a w:sectPr outside
/// w:sectPrChange; and a w:sdt that is not inside a paragraph (block, row
/// or cell level), with its w:sdtContent. Part roots are units by
/// plan.Verify itself.
pub fn is_unit(e: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// Type returns the schema complex type of WordprocessingML element e
/// (w:p is w:CT_P), and false when the schema does not tabulate it (w:tbl,
/// whose content model the slot tables cannot express) or e is not
/// WordprocessingML.
pub fn type_(e: impl Into<Option<Node>>) -> Option<String> {
    todo!()
}

/// typeOf returns e's complex type, tabulated or not, or "". It walks up
/// to the nearest element whose type is fixed by its name (a paragraph,
/// run, row, cell, body or part root), at most the tree's depth.
pub(crate) fn type_of(e: impl Into<Option<Node>>) -> String {
    todo!()
}
