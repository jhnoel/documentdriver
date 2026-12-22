use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ChangedUnits builds the edit result's changed and deleted lists
/// (docs/contract.md, section 4) by reading the document before and after
/// the plan through the read side, as pptx does: nothing comes from what
/// the operations reported. One entry per unit, in read's shape and under
/// read's key for a unit's own address, id:
///
///   - a new paragraph, or one whose read differs (its element in the
///     markup, with its list label; for one read does not show, in a
///     text box, its bytes: rulings R1, R3), as {id, html}, html its
///     markup in the document read, or as {id} alone when read does not
///     show it;
///   - a table whose structure or format changed, as read's tables entry;
///   - a section whose properties changed, or whose headers' or
///     footers' content outside their addressed paragraphs reads
///     differently (a paragraph with no stored id: ruling B38), as
///     read's sections entry;
///   - a new or changed comment thread, as read's comments entry.
///
/// Deleted are the paragraphs and comments that are gone. Tables and
/// sections are addressed by position, so one that was removed shows as a
/// change of those after it.
///
/// With idsOnly each entry is the unit's address alone. A plan that
/// changed nothing has no output model and no units. before are the
/// input's units, read from apply's model of it (Options.Input); the
/// output's model and the paragraphs' markup are apply's too.
pub fn changed_units(before: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, res: &ApplyResult, ids_only: bool) -> (Vec<Rc<dyn std::any::Any>>, Vec<String>) {
    todo!()
}

/// Kept counts the tables, sections and comment threads read shows the
/// same before and after a plan (the result's unchanged counts).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Kept {
    pub tables: i64,
    pub sections: i64,
    pub comments: i64,
}

/// UnitChanges is ChangedUnits over two documents' units (read.Units):
/// now is nil when a plan changed nothing, and then every unit of before
/// is unchanged. paras, gone and markup are the changed and deleted
/// paragraphs and the changed ones' markup (Compare,
/// view.AffectedMarkup). The counts of units left as they were go into
/// kept. sameSection, when not nil, also judges a section entry read shows
/// the same (its headers and footers outside their addressed paragraphs,
/// ruling B38). docx diff calls it for two documents.
pub fn unit_changes(before: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, now: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, paras: &[String], gone: &[String], markup: &std::collections::BTreeMap<String, String>, ids_only: bool, same_section: Option<&mut dyn FnMut(&std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>) -> bool>, kept: &mut Kept) -> (Vec<Rc<dyn std::any::Any>>, Vec<String>) {
    todo!()
}

/// byID indexes a read list's entries by their address.
pub(crate) fn by_id(list: &dyn std::any::Any) -> std::collections::BTreeMap<String, std::collections::BTreeMap<String, Rc<dyn std::any::Any>>> {
    todo!()
}

/// same reports whether two read entries are equal as read prints them.
pub(crate) fn same(a: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, b: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>) -> bool {
    todo!()
}

/// sameStories reports whether what read shows of the headers and
/// footers of section entry old before the plan, outside their addressed
/// paragraphs, is what it shows of those of entry now after it
/// (Result's stories, by each entry's index).
pub(crate) fn same_stories(res: &ApplyResult, old: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, now: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>) -> bool {
    todo!()
}

impl ApplyResult {
    /// SameSection reports whether section entry old of the input and now of
    /// the output show their headers and footers alike outside their
    /// addressed paragraphs (sameStories; ruling B38), for UnitChanges.
    pub fn same_section(&self, old: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, now: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>) -> bool {
        todo!()
    }
}
