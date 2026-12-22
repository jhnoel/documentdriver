use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// paragraphEntries returns the read/find entry of every body paragraph:
/// its index, id (the canonical w14:paraId address), text in view,
/// selectable (current-view) text, equations (as LaTeX, with the content
/// the LaTeX leaves out), style, list label (number)
/// and list membership. Labels and lists are counted as the markup view
/// shows them, whatever view the text is in. match gives each
/// paragraph's text, as read shows it under the paragraph's address, and
/// whether to list it, so equations are converted only for the entries
/// returned.
pub(crate) fn paragraph_entries(st: &docx_model::Document, opt: &Options, match_: &mut dyn FnMut(Node) -> Option<String>) -> std::result::Result<Vec<std::collections::BTreeMap<String, Rc<dyn std::any::Any>>>, gostd::Error> {
    todo!()
}

/// paragraphEntry is the find entry of paragraph p whose text read shows
/// is text: the text, the selectable text (p's own current text, what
/// select matches) when it differs (in the final view only when the view
/// joins another paragraph's text into p's),
/// the address id when hasID, the paragraph's current equations (as LaTeX,
/// with the content the LaTeX leaves out) and its style. The caller adds
/// what depends on the paragraph's story (a body paragraph's index and
/// list facts, another story's name).
pub(crate) fn paragraph_entry(p: Node, text: &str, id: &str, has_id: bool, opt: &Options) -> std::result::Result<std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, gostd::Error> {
    todo!()
}
