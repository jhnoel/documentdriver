use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// unitNode is the node that holds existing unit u: its text leaf, its
/// run, or a placeholder's or equation's own element (nil for new
/// content).
pub(crate) fn unit_node(u: &Unit) -> Option<Node> {
    todo!()
}

/// keepsIdentity reports whether n is an inline wrapper that a change
/// inside it keeps, writing the change inside it: a hyperlink, a smart
/// tag or custom XML around runs. A simple field is not one: a change
/// inside its result is a change of the field.
pub(crate) fn keeps_identity(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// within reports whether n lies inside c (or is c).
pub(crate) fn within(n: impl Into<Option<Node>>, c: Node) -> bool {
    todo!()
}

/// inner is where paragraph.replace (either mode) writes a change that lies
/// wholly inside an inline wrapper of the paragraph (innerContainer).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Inner {
    /// c is the innermost wrapper that holds the change.
    pub(crate) c: Option<Node>,
    /// link is the href of the hyperlink c is or lies in (unset for
    /// none): the new content goes in without it.
    pub(crate) link: docx_html::Opt<String>,
}

/// innerContainer finds the innermost inline wrapper of paragraph p that
/// keeps its identity (keepsIdentity, every wrapper between it and p
/// too) and holds the whole change: the existing units between the kept
/// start kpre and end ksuf of old, or the two units around the place of
/// a pure insertion. The new units of the change must be text, tabs and
/// breaks outside any field, linked where the wrapper is (inside a
/// hyperlink) so they can go into it as they are; the old ones of the
/// change outside a field. False when there is no such wrapper: the
/// change is written beside the paragraph's children.
pub(crate) fn inner_container(p: Node, old: &[Unit], news: &[Unit], kpre: i64, ksuf: i64) -> Option<Inner> {
    todo!()
}

/// keptEndsDeep is keptEnds over the children of c (the paragraph, or a
/// wrapper in it) that hold the existing units old[s0:s1], given the
/// paragraph's common start pre and end suf: it keeps the children
/// wholly in either, and where the change begins (or ends) inside a
/// wrapper that keeps its identity (keepsIdentity) and holds none of the
/// common end (start), it keeps that wrapper's unchanged children the
/// same way, so a change across a link's end keeps the link and its
/// unchanged runs. It returns how many units of old[s0:s1] each kept end
/// covers.
pub(crate) fn kept_ends_deep(c: Node, old: &[Unit], s0: i64, s1: i64, pre: i64, suf: i64, keep: &mut std::collections::HashMap<Node, bool>) -> (i64, i64) {
    todo!()
}

/// keptEndsInner keeps, for a change that lies inside wrapper c of
/// paragraph p (innerContainer), every child of p and of each wrapper on
/// the way down to c but the one leading to c, and of c the children
/// wholly in the common start (the first pre units of old) or end (the
/// last suf); it returns how many units each kept end covers and the
/// first kept child of c after the change (nil for c's end).
pub(crate) fn kept_ends_inner(p: Node, c: Node, old: &[Unit], pre: i64, suf: i64, keep: &mut std::collections::HashMap<Node, bool>) -> (i64, i64, Node) {
    todo!()
}
