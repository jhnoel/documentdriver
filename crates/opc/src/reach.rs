use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Package {
    /// Reach walks the package's internal relationships breadth first from
    /// source (a part name, or "/" for the package's own relationships) and
    /// returns every part it reaches, by PartKey: source itself when it is a
    /// part, and only parts the package has. A part for which skip returns
    /// true (skip may be nil) is neither returned nor walked from. visit, when
    /// not nil, sees every internal relationship to a part the package has,
    /// with the part whose relationships hold it, once per relationship,
    /// skipped targets included. complete is false when some relationships
    /// part on the way could not be read: what it names is unknown, so a
    /// caller proving that nothing else reaches a part must not rely on the
    /// walk.
    pub fn reach(self: &Rc<Self>, source: &str, skip: Option<&mut dyn FnMut(&str) -> bool>, visit: Option<&mut dyn FnMut(&str, &Relationship, &str)>) -> (std::collections::BTreeMap<String, String>, bool) {
        todo!()
    }
}
