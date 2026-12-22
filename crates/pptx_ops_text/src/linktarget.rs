use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Builder {
    /// checkNewLink returns nil when href may be the target of a run's click
    /// hyperlink: a target linkurl.Allowed takes (http, https, mailto or
    /// tel), or one an external hyperlink of the text body being replaced
    /// already targets, which is kept whatever it is (rulings R4). Any other
    /// target is new and refused (rulings F3; a target with no scheme, such
    /// as a relative or drive path, included): invalid_operation at html,
    /// which the operation's path completes.
    pub(crate) fn check_new_link(&self, href: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// storedLink reports whether an a:hlinkClick of the body being replaced
    /// names an external hyperlink relationship whose target is href.
    pub(crate) fn stored_link(&self, href: &str) -> bool {
        todo!()
    }
}
