use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrContent is wrapped by every refusal of the content itself (what the
    /// HTML asks for cannot be built here): the operation reports it as
    /// invalid_operation on its html field. Other errors are failures of the
    /// engine.
    pub fn err_content = "html"
}

/// contentErr returns a refusal of the content with a formatted message.
/// The message is the reader's alone: the field the refusal names is the
/// path's, so no "html:" prefix (contract §2).
pub(crate) fn content_err(msg: impl Into<String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// contentError is a refusal of the content: its message, errors.Is
/// ErrContent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ContentError(pub String);

impl gostd::ErrorValue for ContentError {
    fn message(&self) -> String {
        todo!()
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        todo!()
    }
}

/// ElementError is content the lowering does not build yet, named by its
/// HTML element ("table", "ol", "img", "footnote"). It is a refusal of the
/// content (errors.Is ErrContent).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementError {
    pub element: String,
    pub msg: String,
}

impl gostd::ErrorValue for ElementError {
    fn message(&self) -> String {
        todo!()
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        todo!()
    }
}

/// unsupported returns an ElementError saying the element is not supported here yet.
pub(crate) fn unsupported(element: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// RefError is an item whose data-ref names nothing in the content being
/// replaced (contract.md section 7: not_found).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RefError {
    /// Ref is the address the item carried.
    pub ref_: String,
}

impl gostd::ErrorValue for RefError {
    fn message(&self) -> String {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrStrict is returned for an equation in a Strict document: the
    /// converter writes transitional Office Math only.
    pub fn err_strict = "new equations cannot be written into a Strict document"
}

/// AttributeError is a refusal of an attribute's value, named by the
/// attribute ("style"). It is a refusal of the content (errors.Is
/// ErrContent). Source, when set, is the input attribute that holds the
/// value when it is not Attr (a character style: Attr "style", Source
/// "data-style").
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttributeError {
    pub attr: String,
    pub msg: String,
    pub source: String,
}

impl gostd::ErrorValue for AttributeError {
    fn message(&self) -> String {
        todo!()
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        todo!()
    }
}

impl AttributeError {
    /// Path is the attribute a refusal's path names: Source when set, else
    /// Attr.
    pub fn path(&self) -> String {
        todo!()
    }
}

/// styleErr refuses a table, row or cell style.
pub(crate) fn style_err(msg: impl Into<String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// characterStyleErr refuses a character style (a span's data-style)
/// that names no style of the document.
pub(crate) fn character_style_err(id: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
