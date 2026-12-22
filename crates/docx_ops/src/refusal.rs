use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Explained returns the Explain text of the first cli.Explainer in
/// err's chain, and whether there is one.
pub fn explained(err: &gostd::Error) -> Option<String> {
    todo!()
}

/// FaultText returns what err says is wrong with a part, for a refusal's
/// detail (cli.Explain).
pub fn fault_text(err: &gostd::Error) -> String {
    todo!()
}

/// Unreadable returns an unreadable_target refusal (docs/contract.md
/// section 10) at field, the field whose value names the unreadable
/// thing, or "" when the operation needs a part none of its fields names
/// (path ops[n]). msg says in plan terms what the operation cannot do;
/// detail says what is wrong with the part, in the document's names.
pub fn unreadable(field: &str, msg: &str, detail: &str) -> Rejection {
    todo!()
}

/// rootFault is the detail for part when reading it failed with err, or
/// parsed (err nil) without the root element root (a qualified name).
pub(crate) fn root_fault(part: &str, err: Option<&gostd::Error>, root: &str) -> String {
    todo!()
}

/// anchorField is the field a refusal about where a selection or
/// insertion point falls is at: select when the operation has one (it
/// places the point), else at (the whole paragraph, or its start or end).
pub(crate) fn anchor_field(sel: Option<&String>) -> String {
    todo!()
}

/// refuseAt returns a refusal of code at field whose detail is detail.
pub(crate) fn refuse_at(code: &str, field: &str, msg: &str, detail: &str) -> Rejection {
    todo!()
}

/// deletionFault says in document terms why a paragraph's content
/// cannot be deleted as a tracked change (revise.ContentBlocker and
/// Reviser.DeleteContent), for a refusal's detail.
pub(crate) fn deletion_fault(err: &gostd::Error) -> String {
    todo!()
}

/// isolationFault says in document terms why a span end cannot become an
/// element boundary (span's isolation errors), for a refusal's detail.
pub(crate) fn isolation_fault(err: &gostd::Error) -> String {
    todo!()
}
