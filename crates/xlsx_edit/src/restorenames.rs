use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// nameKey is what read shows of a definedName: its name, its scope as
/// stored (localSheetId), whether it is hidden, and its formula as read
/// shows it (formula.Display of the stored text).
pub(crate) fn name_key(e: Node) -> String {
    todo!()
}

/// definedNameEls returns the definedName children of c (none for nil).
pub(crate) fn defined_name_els(c: impl Into<Option<Node>>) -> Vec<Node> {
    todo!()
}

impl Workspace {
    /// restoreNames puts the input's bytes back for the defined names the
    /// plan leaves as the input had them (Finish, before the flush). Nothing
    /// is read when the plan did not change the workbook.
    pub(crate) fn restore_names(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// sameNames reports whether a and b hold the same keys, in any order.
pub(crate) fn same_names(a: &mut [String], b: &mut [String]) -> bool {
    todo!()
}

impl Workspace {
    /// restoreEachName gives each name of now (the children of cur) that
    /// reads as an input name the input's bytes: a name of the input the
    /// plan changed and changed back (Restore), and a name the plan made
    /// that reads as an input name it deleted (replaced by a copy of the
    /// input's). The names that stand for input names then follow the
    /// input's order, and the plan's new names follow them in the order the
    /// plan left them. was are the input's names as parsed, with their
    /// keys.
    pub(crate) fn restore_each_name(&self, h: &ooxml_edit::Handle, cur: impl Into<Option<Node>>, was: &[Node], was_keys: &[String], now: &[Node]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

gostd::sentinel! {
    /// errNotOneName is a name's input bytes that do not parse as one
    /// element.
    pub(crate) fn err_not_one_name = "edit: a defined name's input bytes are not one element"
}

impl Workspace {
    /// bookValuesChanged reports whether the workbook's defined names or its
    /// sheet entries differ from the input's bytes.
    pub(crate) fn book_values_changed(&self) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// restoreKeptNames is restoreNames when no input name left cur, the
    /// input's own definedNames: no name the plan made can be one it
    /// deleted, and the input's names keep their order, so each name the
    /// plan changed that holds its input attributes and text again gets its
    /// input bytes (Restore), and nothing else is compared or parsed. It
    /// reports false, having changed nothing, when an input name left cur
    /// or one of cur's elements took an input element's place.
    pub(crate) fn restore_kept_names(&self, h: &ooxml_edit::Handle, doc: Document, cur: Node) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}

/// sameAsInput reports whether input element e, a definedName the plan
/// changed, holds again what the input held: the same attributes (by
/// decoded value) and the same decoded text, its only content. The text
/// is compared as stored, so &apos; and ' are the same and a formula
/// written differently is not.
pub(crate) fn same_as_input(h: &ooxml_edit::Handle, e: Node) -> bool {
    todo!()
}

/// onlyText returns the decoded text of element src, whose start tag is
/// start, and false when it holds anything but text.
pub(crate) fn only_text(src: &str, start: ooxml_xmlscan::Token) -> Option<String> {
    todo!()
}
