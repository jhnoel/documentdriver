use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ErrInexpressible is returned when a value cannot be stored so that it
/// reads back as requested: DrawingML cannot express it under the object's
/// groups, or rounding to stored units changes what is shown.
// PORT: the Go variable ErrInexpressible (prop.go:25); use a LazyLock or thread_local if building it per call costs.
pub fn err_inexpressible() -> gostd::Error {
    todo!()
}

gostd::sentinel! {
    /// ErrNotDerived is returned when a property's current value cannot be
    /// read, so a write relative to it cannot be made.
    pub fn err_not_derived = "current value not derived"
}

/// Codec reads, writes and shows one property of type T of a slide
/// object: the edit core's codec (core.Codec, with Name, Read, Write and
/// Show) over pptx handles, read as derive values with their origin.
pub type Codec<T> = ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, T, pptx_derive::Val<T>>;

/// Set writes want unless the object already shows it (core.Set). When the
/// current value shows as want, it returns without touching any XML.
/// Otherwise it writes, re-reads every branch and fails with
/// ErrInexpressible unless each shows want. Then, where the input held
/// want, the parts of the object the codec alone writes get the input's
/// own bytes back (restore), so a property set to a new value and back
/// within one plan writes nothing.
pub fn set<T: Clone + 'static>(h: &pptx_ops_edit::Handle, c: &ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, T, pptx_derive::Val<T>>, want: &T) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// check fails with ErrInexpressible unless every branch shows want
/// (core.Check).
pub(crate) fn check<T: Clone + 'static>(h: &pptx_ops_edit::Handle, c: &ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, T, pptx_derive::Val<T>>, want: &T) -> std::result::Result<(), gostd::Error> {
    todo!()
}
