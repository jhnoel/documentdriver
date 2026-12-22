use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NSMC is the markup compatibility namespace (mc:AlternateContent,
/// ECMA-376 Part 3), the same in Transitional and Strict packages.
pub const NSMC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// Entries returns the entries of the list element c whose entries are
/// main-namespace elements named member (cellXfs and xf, fonts and
/// font), in index order: the index a cell's s or an xf's fontId names
/// is a position in this list. A member child is one entry. An
/// mc:AlternateContent child stands for the members of the branch a
/// consumer takes: this tool understands no Choice's Requires, so it
/// takes the Fallback (ECMA-376 Part 3 §10.2.1), as Excel does for a
/// vendor namespace (a Hancell writer wraps xfs, fonts and borders in
/// AlternateContent with an hs: Choice: apache-poi
/// style-alternate-content.xlsx). Its entries are the Fallback's
/// members. Other children (other namespaces) are not entries.
///
/// The positions after an AlternateContent are known only when every
/// branch holds the same number of members (a missing Fallback holds
/// none) and none nests another AlternateContent: then every consumer
/// counts the same entries, whichever branch it takes. When one does not,
/// ok is false and the entries after it are not derived; out holds the
/// entries before it.
pub fn entries(c: Node, member: &str) -> (Vec<Node>, bool) {
    todo!()
}

/// alternateEntries returns the members of an mc:AlternateContent's
/// Fallback, and whether every branch (each Choice and the Fallback, an
/// absent Fallback counting as empty) holds as many members and none
/// holds a nested AlternateContent.
pub(crate) fn alternate_entries(ac: Node, member: &str) -> Option<Vec<Node>> {
    todo!()
}
