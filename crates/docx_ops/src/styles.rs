use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// StyleDefinition names a new document style by its Word style id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct StyleDefinition {
    #[tag(json = "id", doc = "A new style id, also used as its name.")]
    pub id: String,
    #[tag(json = "type", doc = "Style type, paragraph by default.", default_ = "null", enum_ = "paragraph,character", schema = "w:ST_StyleType")]
    pub type_: Option<String>,
    #[tag(json = "based_on", doc = "Existing or earlier style id of the same type.", default_ = "null")]
    pub based_on: Option<String>,
    #[tag(json = "css", doc = "Paragraph and run CSS declarations.")]
    pub css: String,
}

impl StyleDefinition {
    /// kind resolves the optional type of a new style.
    pub(crate) fn kind(&self) -> String {
        todo!()
    }
}

impl Plan {
    /// styleErrors checks definitions independently of the document.
    pub(crate) fn style_errors(&self) -> Vec<Diagnostic> {
        todo!()
    }

    /// DefineStyles installs all definitions in the same transaction as their uses.
    /// Refuse ambiguous or misplaced parts rather than adding a second styles part.
    pub fn define_styles(&self, ws: &Rc<docx_edit::Workspace>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Env {
    /// characterStyle looks up declared character styles once per operation.
    pub(crate) fn character_style(&self, id: &str) -> bool {
        todo!()
    }
}
