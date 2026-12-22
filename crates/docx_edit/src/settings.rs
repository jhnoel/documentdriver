use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// emptySettings is a new document settings part (headers.rs
/// EMPTY_SETTINGS).
pub(crate) const EMPTY_SETTINGS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"></w:settings>";

impl Workspace {
    /// SettingsPart returns the document settings part the main document's
    /// relationships name, or "" when it has none.
    pub fn settings_part(&self) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// EnsureSettingsPart returns the document settings part, adding an empty
    /// one beside the main document (settings.xml, related and registered)
    /// when the document has none. It refuses up front, adding nothing, when
    /// the content types stream cannot register the part (opc.ErrContentTypes)
    /// or the name is taken by a part the document does not relate to. It
    /// declares what it changes.
    pub fn ensure_settings_part(&self) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}
