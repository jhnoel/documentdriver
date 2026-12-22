use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ReplaceText is text.replace (docxdriver's replace_text).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ReplaceText {
    #[tag(json = "at")]
    pub at: ParagraphAddress,
    #[tag(json = "select")]
    pub select: String,
    #[tag(json = "with", doc = "Plain text: a tab is \\t, a line break \\n. An equation or other object in the selection (U+FFFC in select) must stay U+FFFC in `with`; one cannot be made or removed here.")]
    pub with: String,
    #[tag(json = "occurrence", default_ = "null")]
    pub occurrence: Option<Whole>,
    #[tag(json = "all,omitzero", doc = "Replace every match of `select` in the paragraph. Not with `occurrence`.", default_ = "false")]
    pub all: bool,
}

impl Spec for ReplaceText {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTextReplace is text.replace's entry in the operation table.
// PORT: the Go variable opTextReplace (run_text_replace.go:13); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_text_replace() -> OpDef {
    todo!()
}

impl ReplaceText {
    /// Run replaces the selected text of a paragraph's final view (typed.rs
    /// replace_text_typed; with all, every non-overlapping match, as
    /// revise_text's all does) through the text engine (span_text.go): word by
    /// word, a tracked deletion and insertion per changed word, the new text
    /// wearing the run properties of what it replaces: the new text takes the
    /// place of the first selected character, its formatting and, when that
    /// character is in a link, the link (rulings B8; a link the replacement
    /// leaves without content is removed, Reviser.Finish). A selection crossing a
    /// comment, field, drawing, note or content control is refused; in direct
    /// mode so is one overlapping a tracked change or a comment range.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
