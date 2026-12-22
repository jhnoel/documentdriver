use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// WML is the WordprocessingML main namespace (transitional, then
/// strict), tabulated as "w": the read model's family, so read and
/// edit agree on what is WordprocessingML.
// PORT: the Go variable WML (names.go:14); use a LazyLock or thread_local if building it per call costs.
pub fn wml() -> ooxml_edit::NS {
    todo!()
}

/// W14 is the Office 2010 wordprocessing extension namespace of
/// w14:paraId and w14:textId.
// PORT: the Go variable W14 (names.go:17); use a LazyLock or thread_local if building it per call costs.
pub fn w14() -> ooxml_edit::NS {
    todo!()
}

/// M is Office Math (transitional, then strict), tabulated as "m": the
/// WordprocessingML tables list m:oMath and m:oMathPara among a
/// paragraph's content, so an equation is placed like a run.
// PORT: the Go variable M (names.go:21); use a LazyLock or thread_local if building it per call costs.
pub fn m() -> ooxml_edit::NS {
    todo!()
}

/// MC is the markup-compatibility namespace of mc:Ignorable.
// PORT: the Go variable MC (names.go:23); use a LazyLock or thread_local if building it per call costs.
pub fn mc() -> ooxml_edit::NS {
    todo!()
}

/// W returns the WordprocessingML element name local.
pub fn w(local: impl Into<std::borrow::Cow<'static, str>>) -> ooxml_edit::Name {
    todo!()
}

/// is reports whether e is the WordprocessingML element local.
pub(crate) fn is(e: impl Into<Option<Node>>, local: &str) -> bool {
    todo!()
}

/// isRoot reports whether e is a part's root element.
pub(crate) fn is_root(e: impl Into<Option<Node>>) -> bool {
    todo!()
}
