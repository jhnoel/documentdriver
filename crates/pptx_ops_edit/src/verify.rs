use crate::*;
use ooxml_tree::{Document, Kind, Node};
use std::rc::Rc;

/// ErrUndeclared is returned by Verify when the working copy changed
/// something no operation declared (plan.ErrUndeclared).
pub fn err_undeclared() -> gostd::Error {
    plan::err_undeclared()
}

impl Workspace {
    /// Verify checks the working copy against the write set before commit,
    /// with plan.Verify over the slide's units (see units):
    ///
    ///   - every changed part was declared;
    ///   - in every changed part with a shape tree, every object that existed
    ///     when the plan started and is not a declared target is byte for byte
    ///     unchanged (its own content: nested objects are compared on their
    ///     own), and still in the same container, in the same order;
    ///   - every container (the slide root, the shape tree, groups,
    ///     mc:AlternateContent and its branches) that is not declared keeps its
    ///     start tag, its own content and its list of child objects; a declared
    ///     container may change only its list of child objects.
    ///
    /// It compares bytes against the part as stored in the file, so it needs
    /// no snapshot and sees changes made by any means, not only through
    /// Handles.
    pub fn verify(&self) -> std::result::Result<(), gostd::Error> {
        self.core.verify()
    }
}

/// units divides PresentationML parts for the verifier: a part with a
/// shape tree has units (isUnit); objects are named by their id.
pub(crate) struct Units;

impl plan::Units for Units {
    /// HasUnits implements plan.Units: parts with a p:cSld/p:spTree.
    fn has_units(&self, doc: Document) -> bool {
        pptx_derive::path(doc.root(), pptx_derive::PML, &["cSld", "spTree"]).is_some()
    }

    /// IsUnit implements plan.Units.
    fn is_unit(&self, e: Option<Node>) -> bool {
        is_unit(e)
    }

    /// Describe implements plan.Units.
    fn describe(&self, n: Option<Node>) -> String {
        match n {
            Some(n) if is_object(n) => format!("object s{}", object_id(n)),
            Some(n) => n.name().to_string(),
            None => String::new(),
        }
    }
}

/// isContainer reports whether e holds objects: a shape tree, a group, or
/// a branch of an object-level mc:AlternateContent.
pub(crate) fn is_container(e: impl Into<Option<Node>>) -> bool {
    let e = e.into();
    pptx_derive::is(e, pptx_derive::PML, "spTree") || is_group(e) || (is_branch(e) && is_unit(e))
}

/// isUnit reports whether e is compared on its own by the verifier: a
/// shape tree, an object or mc:AlternateContent in a container, or a
/// branch of such an mc:AlternateContent.
pub(crate) fn is_unit(e: impl Into<Option<Node>>) -> bool {
    let Some(e) = e.into().filter(|e| e.kind() == Kind::ElementNode) else {
        return false;
    };
    if pptx_derive::is(e, pptx_derive::PML, "spTree") {
        return true;
    }
    let Some(p) = e.parent() else {
        return false;
    };
    if is_object(e) || is_ac(e) {
        return is_container(p);
    }
    if is_branch(e) {
        return is_ac(p) && is_unit(p);
    }
    false
}

/// Units returns the slide units the verifier compares (plan.Units), for
/// law harnesses that hold plans to the same division (internal/laws).
pub fn units() -> Rc<dyn plan::Units> {
    Rc::new(Units)
}
