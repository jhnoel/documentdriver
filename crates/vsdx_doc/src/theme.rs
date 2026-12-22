use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// themeState is the document's theme part, read on first use: the
/// parsed theme (nil when there is none) and why it could not be read.
#[derive(Clone, Default)]
pub(crate) struct ThemeState {
    pub(crate) read: bool,
    pub(crate) t: Option<Rc<vsdx_theme::Theme>>,
    pub(crate) err: Option<gostd::Error>,
}

impl Document {
    /// Theme returns the document's theme part (MS-VSDX 2.3.3.11: the
    /// target of the document part's theme relationship), parsed on first
    /// use and kept. It returns nil and no error when the document has no
    /// theme relationship, and an error naming the part when the part is
    /// missing, malformed or not a DrawingML theme; the error is the same
    /// on every call.
    pub fn theme(&self) -> std::result::Result<Option<Rc<vsdx_theme::Theme>>, gostd::Error> {
        todo!()
    }

    /// readTheme reads the theme part related from the document part.
    pub(crate) fn read_theme(&self) -> std::result::Result<Option<Rc<vsdx_theme::Theme>>, gostd::Error> {
        todo!()
    }
}
