use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// partReads are the reads an operation that replaces paragraphs of one
/// part makes for every paragraph, each made once, when first asked for:
/// the styles (view.LoadStyles of the read model) and the part's
/// relationship targets by id (linkHrefs). An operation that replaces
/// many paragraphs (header.set paired with its story, keepStory) shares
/// one, so it reads the styles part and the part's relationships once,
/// not once per paragraph. Neither changes while the operation compares
/// and replaces paragraphs: the relationships it adds are for new links,
/// which no old paragraph names.
#[derive(Clone)]
pub(crate) struct PartReads {
    pub(crate) env: Rc<Env>,
    pub(crate) part: String,
    pub(crate) loaded: RefCell<Option<Rc<docx_view::Styles>>>,
    pub(crate) targets: RefCell<std::collections::BTreeMap<String, String>>,
    pub(crate) hrefs_err: RefCell<Option<gostd::Error>>,
    pub(crate) hrefs_ok: Cell<bool>,
}

impl Env {
    /// partReads returns the reads of part, none made yet.
    pub(crate) fn part_reads(self: &Rc<Self>, part: &str) -> Rc<PartReads> {
        todo!()
    }
}

impl PartReads {
    /// styles returns the document's styles, loaded on the first call.
    pub(crate) fn styles(&self) -> Option<Rc<docx_view::Styles>> {
        todo!()
    }

    /// hrefs returns the part's relationship targets by id (linkHrefs), read
    /// on the first call.
    pub(crate) fn hrefs(&self) -> std::result::Result<std::collections::BTreeMap<String, String>, gostd::Error> {
        todo!()
    }
}
