use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ErrUndeclared is returned by Verify when the working copy changed
/// something no operation declared (plan.ErrUndeclared).
// PORT: the Go variable ErrUndeclared (verify.go:11); use a LazyLock or thread_local if building it per call costs.
pub fn err_undeclared() -> gostd::Error {
    todo!()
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
        todo!()
    }
}

/// units divides PresentationML parts for the verifier: a part with a
/// shape tree has units (isUnit); objects are named by their id.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Units {
}

impl plan::Units for Units {
    fn describe(&self, e: Option<Node>) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn has_units(&self, doc: Document) -> bool {
        todo!() // PORT: call the method of the same name
    }
    fn is_unit(&self, e: Option<Node>) -> bool {
        todo!() // PORT: call the method of the same name
    }
}

impl Units {
    /// HasUnits implements plan.Units: parts with a p:cSld/p:spTree.
    pub fn has_units(self, doc: Document) -> bool {
        todo!()
    }

    /// IsUnit implements plan.Units.
    pub fn is_unit(self, e: impl Into<Option<Node>>) -> bool {
        todo!()
    }

    /// Describe implements plan.Units.
    pub fn describe(self, n: impl Into<Option<Node>>) -> String {
        todo!()
    }
}

/// isContainer reports whether e holds objects: a shape tree, a group, or
/// a branch of an object-level mc:AlternateContent.
pub(crate) fn is_container(e: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// isUnit reports whether e is compared on its own by the verifier: a
/// shape tree, an object or mc:AlternateContent in a container, or a
/// branch of such an mc:AlternateContent.
pub(crate) fn is_unit(e: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// Units returns the slide units the verifier compares (plan.Units), for
/// law harnesses that hold plans to the same division (internal/laws).
pub fn units() -> Rc<dyn plan::Units> {
    todo!()
}
