use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Vocab is the namespace families the docx side writes: WordprocessingML
/// (tabulated), relationships, the w14 extension, and Office Math (whose
/// equations the WordprocessingML tables place).
// PORT: the Go variable Vocab (format.go:11); use a LazyLock or thread_local if building it per call costs.
pub fn vocab() -> ooxml_edit::Vocab {
    todo!()
}

/// Format is what the edit core needs from WordprocessingML: its
/// namespaces, the units the verifier compares, the complex type of an
/// element (where Ensure and the placed inserts start their walk) and the
/// units a path must not step into (another unit: a handle on a paragraph
/// cannot reach into a table nested in a text box, or a section).
// PORT: the Go variable Format (format.go:18); use a LazyLock or thread_local if building it per call costs.
pub fn format() -> ooxml_edit::Format {
    todo!()
}
