use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// emptyNumbering is a numbering part without definitions.
pub(crate) const EMPTY_NUMBERING: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>";

/// Numbering returns the main document's numbering part, adding an empty
/// one (word/numbering.xml beside the main part) when it has none, a
/// region over its root, and its root.
pub fn numbering(ws: &docx_edit::Workspace) -> std::result::Result<(String, Rc<ooxml_edit::Handle>, Option<Node>), gostd::Error> {
    todo!()
}

/// NewListIn is Lists.New over the workspace's numbering part: a fresh
/// definition of the levels given, the part created on first use. Its
/// w:numId is numID when that is given and free (no lower than the
/// part's next id, and not given before), and otherwise the next free id.
/// The part's ids and slots are read once, on the first list, and kept:
/// the lists of one lowering cost the same however many came before.
pub fn new_list_in(ws: &docx_edit::Workspace) -> Rc<dyn Fn(&str, &[ListLevel]) -> std::result::Result<String, gostd::Error>> {
    todo!()
}

/// numIDValue is s as a w:numId a definition can take: a decimal from 1
/// to 2147483647 written as Word writes one (no sign, no leading zero).
pub(crate) fn num_id_value(s: &str) -> Option<u64> {
    todo!()
}
