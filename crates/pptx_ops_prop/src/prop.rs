use gostd::Result;
use pptx_derive::Val;
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;

use crate::*;

/// ErrInexpressible is returned when a value cannot be stored so that it
/// reads back as requested: DrawingML cannot express it under the object's
/// groups, or rounding to stored units changes what is shown.
pub fn err_inexpressible() -> gostd::Error {
    pptx_derive::err_inexpressible()
}

gostd::sentinel! {
    /// ErrNotDerived is returned when a property's current value cannot be
    /// read, so a write relative to it cannot be made.
    pub fn err_not_derived = "current value not derived"
}

/// Codec reads, writes and shows one property of type T of a slide
/// object: the edit core's codec (core.Codec, with Name, Read, Write and
/// Show) over pptx handles, read as derive values with their origin.
pub type Codec<T> = ooxml_edit::Codec<Handle, T, Val<T>>;

/// Set writes want unless the object already shows it (core.Set). When the
/// current value shows as want, it returns without touching any XML.
/// Otherwise it writes, re-reads every branch and fails with
/// ErrInexpressible unless each shows want. Then, where the input held
/// want, the parts of the object the codec alone writes get the input's
/// own bytes back (restore), so a property set to a new value and back
/// within one plan writes nothing.
pub fn set<T: Clone + 'static>(h: &Handle, c: &Codec<T>, want: &T) -> Result<()> {
    ooxml_edit::set(h, c, want, &err_inexpressible())?;
    restore(h, &c.name, &mut || check(h, c, want).is_ok())
}

/// check fails with ErrInexpressible unless every branch shows want
/// (core.Check).
pub(crate) fn check<T: Clone + 'static>(h: &Handle, c: &Codec<T>, want: &T) -> Result<()> {
    ooxml_edit::check(h, c, want, &err_inexpressible())
}

/// sub returns the path to the child named c of the element at p.
pub(crate) fn sub(p: &edit::Path, c: edit::Name) -> edit::Path {
    let mut out = p.clone();
    out.0.push(c);
    out
}

/// attr_edit sets attribute name to value on the element at path.
pub(crate) fn attr_edit(path: &edit::Path, name: &str, value: String) -> edit::AttrEdit {
    edit::AttrEdit {
        path: path.clone(),
        name: name.into(),
        value,
        ..Default::default()
    }
}

/// prefixed returns the element name local with the prefix pfx, if any.
pub(crate) fn prefixed(pfx: &str, local: &str) -> String {
    if pfx.is_empty() {
        local.to_string()
    } else {
        format!("{pfx}:{local}")
    }
}
