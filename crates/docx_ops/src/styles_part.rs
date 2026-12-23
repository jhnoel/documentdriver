use crate::*;
use docx_model as model;
use gostd::fmt::q;
use std::rc::Rc;

impl Env {
    /// readStyles returns the working tree of the styles part beside the main
    /// document part (stylesPart), nil when the document has none; fault is
    /// "" unless the document has one that cannot be read, when it says why
    /// (not well formed, as the parser reports it, or without a w:styles
    /// root). Only an operation that must look a style up refuses on the
    /// fault (styleUnreadable); the others go on without the styles.
    pub(crate) fn read_styles(&self) -> (Option<Rc<docx_model::XML>>, String) {
        let name = self.styles_part();
        if !self.work().package().has(&name) {
            return (None, String::new());
        }
        match self.work().tree(&name) {
            Err(err) => (None, root_fault(&name, Some(&err), "w:styles")),
            Ok(doc) if doc.root().is_some_and(|root| model::is_w(root, "styles")) => {
                (Some(Rc::new(model::XML { doc })), String::new())
            }
            Ok(_) => (None, root_fault(&name, None, "w:styles")),
        }
    }
}

/// styleUnreadable is the refusal of an operation that names style id at
/// field when the document's styles cannot be read (fault, readStyles):
/// the style cannot be looked up, so the operation's target is
/// unreadable (rulings R6).
pub(crate) fn style_unreadable(field: &str, id: &str, fault: &str) -> gostd::Error {
    unreadable(
        field,
        format!(
            "style {} cannot be looked up: the document's styles cannot be read",
            q(id)
        ),
        fault,
    )
}
