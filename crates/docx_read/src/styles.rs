use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// listStyles lists the style definitions of the styles part beside the
/// main document part: styleId, type (paragraph when absent), default,
/// name, basedOn, next and resolved CSS for paragraph and character styles.
/// A package without the part lists none; one whose
/// part is not well formed is rejected.
pub(crate) fn list_styles(pkg: &Rc<docx_model::Package>) -> (std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, String) {
    todo!()
}
