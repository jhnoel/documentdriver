use crate::*;
use std::rc::Rc;

/// SetEvenAndOddHeaders is document.set_even_odd_headers (docxdriver's set_even_and_odd_headers).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SetEvenAndOddHeaders {
    #[tag(
        json = "even_and_odd",
        doc = "Whether even and odd pages have their own headers and footers (w:evenAndOddHeaders in the document settings)."
    )]
    pub even_and_odd: bool,
}

impl Spec for SetEvenAndOddHeaders {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opDocumentSetEvenOddHeaders is document.set_even_odd_headers's entry in the operation table.
pub(crate) fn op_document_set_even_odd_headers() -> OpDef {
    OpDef {
        name: "document.set_even_odd_headers".into(),
        new: Some(Rc::new(|| Box::new(SetEvenAndOddHeaders::default()))),
        track: Track::DirectOnly,
        direct: Direct::OnlyDirect,
        track_guards: REFUSED_IN_TRACK.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl SetEvenAndOddHeaders {
    /// Run turns the document's distinct even-page headers on or off
    /// (headers.rs set_even_and_odd_headers_typed): a w:evenAndOddHeaders in
    /// the settings part where the schema puts it (and the settings part
    /// itself, related and registered, when the document has none), or none.
    /// Word records no revision for a document setting, so track mode refuses
    /// it. A document already so writes nothing; a settings part that cannot
    /// be read is its unreadable target.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        if env.mode.0 != MODE_DIRECT {
            return Err(reject(
                "refused_in_mode",
                "",
                "document.set_even_odd_headers cannot be tracked: it changes a document setting (w:evenAndOddHeaders in the settings part), which Word records no revision for; run it in a change_mode=direct plan",
            ));
        }
        let ws = env.work();
        let mut name = ws.settings_part()?;
        let mut current = false;
        if !name.is_empty() {
            let (root, err) = match ws.tree(&name) {
                Ok(doc) => (
                    doc.root().filter(|r| docx_model::is_w(*r, "settings")),
                    None,
                ),
                Err(e) => (None, Some(e)),
            };
            let Some(root) = root else {
                return Err(unreadable(
                    "",
                    "even and odd headers cannot be set: the document's settings cannot be read",
                    root_fault(&name, err.as_ref(), "w:settings"),
                ));
            };
            if let Some(n) = docx_model::child_w(root, "evenAndOddHeaders") {
                let v = docx_model::attr_or(n, "val");
                current = v != "0" && v != "false" && v != "off";
                // Asked for now: a header or footer delete leaves it.
                ws.clear_implied(n);
            }
        }
        if current == self.even_and_odd {
            return Ok(());
        }
        if name.is_empty() {
            name = match ws.ensure_settings_part() {
                Ok(name) => name,
                Err(err) if err.is(&opc::err_content_types()) => {
                    return Err(unreadable(
                        "",
                        "even and odd headers need a settings part, but the package's content types cannot register it",
                        fault_text(&err),
                    ));
                }
                Err(err) => return Err(err),
            };
        }
        let h = ws.core().part(&name)?;
        let root = h.elem(0);
        let existing = docx_model::child_w(root, "evenAndOddHeaders");
        if !self.even_and_odd {
            return h.remove_node(existing);
        }
        if existing.is_some() {
            return remove_w(&h, existing, "val");
        }
        h.ensure_in(root, &docx_edit::w("evenAndOddHeaders"))?;
        Ok(())
    }
}
