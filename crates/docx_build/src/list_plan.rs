use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ownKey is the definition key of a list without a data-list: its list
/// element.
pub(crate) fn own_key(a: &docx_html::ListAttrs) -> String {
    todo!()
}

/// planKey is the definition key of a list in a plan: its data-list, or
/// its own.
pub(crate) fn plan_key(a: &docx_html::ListAttrs) -> String {
    todo!()
}

/// planLevel is one level of a planned definition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PlanLevel {
    pub(crate) set: bool,
    pub(crate) format: String,
    pub(crate) start: u32,
    /// text is the level text a list at this level gave, when one did.
    pub(crate) text: docx_html::Opt<String>,
}

/// planDef is a planned numbering definition.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PlanDef {
    pub(crate) levels: RefCell<[PlanLevel; 9]>,
    /// kind is the format of the definition's first list, the format of
    /// every level no list is at.
    pub(crate) kind: String,
}

/// maxLevels is the number of levels of a numbering definition.
pub(crate) const MAX_LEVELS: i64 = 9;

/// unusedStart is the start of a level no list is at (ruling B20); its
/// format is the definition's kind and its text templateLabel's for it.
pub(crate) const UNUSED_START: i64 = 1;

impl Lists {
    /// Plan derives the numbering definitions of stories, the list
    /// paragraphs of each story (the body, then each header and footer) in
    /// document order, for Apply. A list attribute it cannot build is an
    /// AttributeError naming it.
    pub fn plan(&mut self, stories: &[Vec<docx_html::ListAttrs>]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// count counts the items of one story as read will, checking each list's
/// start against the number its definition continues with.
pub(crate) fn count(story: &[docx_html::ListAttrs], defs: &std::collections::BTreeMap<String, Rc<PlanDef>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// definitionLevels are the nine levels of planned definition d: the
/// template's indents, each level's format and start, and its level text
/// (the one a list gave, else the template's).
pub(crate) fn definition_levels(d: &PlanDef) -> Vec<ListLevel> {
    todo!()
}

/// ListParagraphs appends the list membership of every list paragraph of
/// blocks, table cells included, to out in document order: one story's
/// input to Plan.
pub fn list_paragraphs(out: &[docx_html::ListAttrs], blocks: &[Block]) -> Vec<docx_html::ListAttrs> {
    todo!()
}
