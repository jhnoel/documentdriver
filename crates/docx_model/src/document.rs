use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrStrict is docxdriver's refusal of ISO Strict documents. The read
    /// model reads Strict (docxdriver refuses it at open, a limitation not
    /// copied); operations that cannot yet write Strict refuse with it
    /// (IsStrict).
    pub fn err_strict = "this document is saved as Strict Open XML, which docxdriver does not support; save it as a standard Word Document (.docx) and try again"
}

/// Document is the read model of one docx: the package, its parsed main
/// document, the input hash, and the derived facts every view (read, find,
/// the HTML projection) shares, each computed once on first use.
#[derive(Clone)]
pub struct Document {
    pub pkg: Rc<Package>,
    pub xml: Option<Rc<XML>>,
    /// SHA-256 of the input bytes
    pub source: [u8; 32],
    pub(crate) ids: RefCell<Option<Rc<ParaIDIndex>>>,
    pub(crate) numbering: RefCell<Option<Rc<Numbering>>>,
    pub(crate) markers: RefCell<std::collections::BTreeMap<View, std::collections::HashMap<Node, String>>>,
    pub(crate) lists: RefCell<std::collections::BTreeMap<View, std::collections::HashMap<Node, ListInfo>>>,
}

/// OpenDocument opens the package in b and parses its main document. Its
/// errors are opc's (Open, and an *opc.MainPartError for the main
/// document part), worded by cli.Explain as in the other tools (rule R7).
pub fn open_document(b: &[u8]) -> std::result::Result<Rc<Document>, gostd::Error> {
    todo!()
}

/// NewDocument returns the read model of an opened package whose input
/// bytes hash to source (an edit workspace's package, after edits: its
/// views read the working trees).
pub fn new_document(pkg: &Rc<Package>, source: [u8; 32]) -> std::result::Result<Rc<Document>, gostd::Error> {
    todo!()
}

impl Document {
    /// SourceString is "sha256:<hex>" of the input bytes.
    pub fn source_string(&self) -> String {
        todo!()
    }

    /// ParaIDs is the main document's paragraph identity resolution, seeded by
    /// the input hash: the stable address of every paragraph.
    pub fn para_ids(&self) -> Option<Rc<ParaIDIndex>> {
        todo!()
    }

    /// Scope is the body, or the document element when there is none.
    pub fn scope(&self) -> Option<Node> {
        todo!()
    }

    /// Numbering is the package's numbering and paragraph-style tables.
    pub fn numbering(&self) -> Option<Rc<Numbering>> {
        todo!()
    }

    /// ListMarkers is the rendered list label of every numbered body paragraph
    /// as view v counts them.
    pub fn list_markers(&self, v: View) -> std::collections::HashMap<Node, String> {
        todo!()
    }

    /// Lists is the list membership of every numbered body paragraph as view v
    /// counts them.
    pub fn lists(&self, v: View) -> std::collections::HashMap<Node, ListInfo> {
        todo!()
    }

    /// IsStrict reports whether the main document is ISO Strict
    /// WordprocessingML.
    pub fn is_strict(&self) -> bool {
        todo!()
    }
}
