use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// revisionStoryParts lists the parts other than the main document that a
    /// revision operation's all covers (docs/contract.md, section 3: the same
    /// stories for revision.accept, revision.reject and
    /// revision.convert_to_formatting): the header and footer parts the
    /// sections of x use (view.ChromePartNames), then the footnotes and
    /// endnotes parts, each once.
    pub(crate) fn revision_story_parts(&self, snap: &docx_model::Package, x: &docx_model::XML) -> std::result::Result<Vec<String>, gostd::Error> {
        todo!()
    }
}
