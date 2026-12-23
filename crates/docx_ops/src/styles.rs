use crate::*;
use docx_model as model;
use gostd::fmt::q;
use ooxml_ctypes as ctypes;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// StyleDefinition names a new document style by its Word style id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct StyleDefinition {
    #[tag(
        json = "id",
        doc = "A new style id, also its name: letters, digits and _, not first a digit, at most 253 characters, and no id or name the document has in any case."
    )]
    pub id: String,
    #[tag(
        json = "type",
        doc = "A paragraph style, for paragraph.format style and <p data-style>, or a character style, for text.format style and <span data-style>.",
        default_ = "paragraph",
        enum_ = "paragraph,character",
        schema = "w:ST_StyleType"
    )]
    pub type_: Option<String>,
    #[tag(
        json = "based_on",
        doc = "The style of the same type it inherits from: one of the document, or one before it in styles.",
        default_ = "null"
    )]
    pub based_on: Option<String>,
    #[tag(
        json = "css",
        doc = "CSS declarations: a paragraph style takes those of a paragraph and of text, but not white-space; a character style those of text alone."
    )]
    pub css: String,
}

impl StyleDefinition {
    /// kind resolves the optional type of a new style.
    pub(crate) fn kind(&self) -> &str {
        self.type_.as_deref().unwrap_or("paragraph")
    }
}

impl Plan {
    /// styleErrors checks definitions independently of the document.
    pub(crate) fn style_errors(&self) -> Vec<Diagnostic> {
        let diag = |code: &str, path: String, message: &str| Diagnostic {
            code: code.into(),
            message: message.into(),
            path,
        };
        let mut errs = Vec::new();
        if !self.styles.is_empty() && self.change_mode.0 == MODE_TRACK {
            errs.push(diag(
                "refused_in_mode",
                "styles".into(),
                "Word cannot track style creation. Define styles in a direct plan.",
            ));
        }
        let mut seen = HashSet::new();
        for (i, s) in self.styles.iter().enumerate() {
            let path = cli::index("styles", i as i64);
            let fresh = seen.insert(casefold::simple(&s.id));
            if !cli::valid_identifier(&s.id) || s.id.len() > 253 || !fresh {
                errs.push(diag(
                    "invalid_plan",
                    format!("{path}.id"),
                    "use a unique style id matching [A-Za-z_][A-Za-z_0-9]* up to 253 characters",
                ));
            }
            if s.kind() != "paragraph" && s.kind() != "character" {
                errs.push(diag(
                    "invalid_plan",
                    format!("{path}.type"),
                    "expected paragraph or character",
                ));
            }
            if s.based_on
                .as_ref()
                .is_some_and(|b| b.is_empty() || !ooxml_xmlscan::valid_chars(b))
            {
                errs.push(diag(
                    "invalid_plan",
                    format!("{path}.based_on"),
                    "expected a style id",
                ));
            }
            match docx_html::style_format(&s.css, s.kind() == "character") {
                Err(err) => errs.push(diag(
                    "invalid_plan",
                    format!("{path}.css"),
                    &err.to_string(),
                )),
                Ok(_) if !ooxml_xmlscan::valid_chars(&s.css) => errs.push(diag(
                    "invalid_plan",
                    format!("{path}.css"),
                    "invalid XML characters in style CSS",
                )),
                Ok(_) => {}
            }
        }
        errs
    }

    /// DefineStyles installs all definitions in the same transaction as their uses.
    /// Refuse ambiguous or misplaced parts rather than adding a second styles part.
    pub fn define_styles(&self, ws: &Rc<docx_edit::Workspace>) -> gostd::Result<()> {
        let cannot = |what: &str, detail: &str| {
            unreadable(
                "styles",
                format!("the plan's styles cannot be defined: {what}"),
                detail,
            )
        };
        let (h, name) = open_styles_part(ws, &cannot)?;
        let root = h.elem(0);
        // A new definition must not silently activate an unresolved reference in
        // an unrelated paragraph, numbering level, or another style.
        let mut taken = referenced_styles(ws, &name, &cannot)?;
        let mut kinds: BTreeMap<String, String> = BTreeMap::new();
        for n in root.children_seq() {
            if !model::is_w(n, "style") {
                continue;
            }
            let id = model::attr_or(n, "styleId");
            taken.insert(casefold::simple(&id));
            // An id defined twice has no kind to base a style on.
            let kind = if kinds.contains_key(&*id) {
                String::new()
            } else {
                model::attr(n, "type")
                    .unwrap_or_else(|| "paragraph".into())
                    .into_owned()
            };
            kinds.insert(id.into_owned(), kind);
            if let Some(label) = model::child_w(n, "name") {
                taken.insert(casefold::simple(&model::attr_or(label, "val")));
            }
        }
        for (i, s) in self.styles.iter().enumerate() {
            let path = cli::index("styles", i as i64);
            if taken.contains(&casefold::simple(&s.id)) {
                return Err(reject(
                    "invalid_operation",
                    &format!("{path}.id"),
                    format!(
                        "style {} is already defined or referenced. Choose a new id.",
                        q(&s.id)
                    ),
                ));
            }
            if let Some(base) = s
                .based_on
                .as_ref()
                .filter(|b| kinds.get(*b).map_or("", String::as_str) != s.kind())
            {
                return Err(reject(
                    "invalid_operation",
                    &format!("{path}.based_on"),
                    format!(
                        "expected an existing or earlier {} style id, got {}",
                        s.kind(),
                        q(base)
                    ),
                ));
            }
            kinds.insert(s.id.clone(), s.kind().to_string());
            docx_build::add_style(&h, &s.id, s.kind(), s.based_on.as_deref(), &s.css).map_err(
                |err| {
                    refuse_at(
                        "operation_failed",
                        &path,
                        format!("style {} cannot be added", q(&s.id)),
                        fault_text(&err),
                    )
                },
            )?;
        }
        Ok(())
    }
}

/// Cannot makes the refusal of a style definition: what is wrong, and its
/// detail.
pub(crate) type Cannot<'a> = &'a dyn Fn(&str, &str) -> gostd::Error;

/// open_styles_part opens the styles part beside the main document part for
/// new definitions, and names it. A document without one gets it; one whose
/// styles part is ambiguous, misplaced or unreadable is refused.
pub(crate) fn open_styles_part(
    ws: &Rc<docx_edit::Workspace>,
    cannot: Cannot<'_>,
) -> gostd::Result<(Rc<ooxml_edit::Handle>, String)> {
    let env = Env {
        ws: Some(ws.clone()),
        ..Default::default()
    };
    let name = format!("/{}", env.styles_part());
    let pkg = ws.package();
    let rels = pkg.rels(ws.document_part()).map_err(|err| {
        cannot(
            "the document's relationships cannot be read",
            &fault_text(&err),
        )
    })?;
    let mut found = false;
    for r in rels.all() {
        if !ctypes::is(&r.type_, ctypes::REL_STYLES) {
            continue;
        }
        let target = rels.target_part(&r).ok();
        if r.external() || found || target.as_ref() != Some(&name) || !pkg.has(&name) {
            return Err(cannot(
                "the document has no single styles part",
                &format!("the main document's styles relationships do not name exactly {name}"),
            ));
        }
        found = true;
    }
    if !found {
        if pkg.has(&name) {
            return Err(cannot(
                "the document's styles part is not related to it",
                &format!("{name} exists without a styles relationship"),
            ));
        }
        // AddPart writes it in the main document's conformance class.
        ws.add_part(
            ctypes::REL_STYLES,
            ctypes::CT_WORDPROCESSINGML_STYLES,
            &name,
            &format!(r#"<w:styles xmlns:w="{}"/>"#, model::NSW),
        )
        .map_err(|err| cannot("a styles part cannot be added", &fault_text(&err)))?;
    }
    let unread = |err: Option<&gostd::Error>| {
        cannot(
            "the document's styles cannot be read",
            &root_fault(&name, err, "w:styles"),
        )
    };
    let h = ws.core().part(&name).map_err(|err| unread(Some(&err)))?;
    let root = h.elem(0);
    if !docx_edit::wml().is(root, "styles") {
        return Err(unread(None));
    }
    ws.core()
        .ensure_root_namespace(&name, "w", root.space(), false)
        .map_err(|err| {
            cannot(
                "the styles part cannot declare the WordprocessingML namespace",
                &fault_text(&err),
            )
        })?;
    Ok((h, name))
}

/// referenced_styles are the ids the document's paragraphs, text, tables,
/// lists and styles name, defined or not, in one case.
pub(crate) fn referenced_styles(
    ws: &Rc<docx_edit::Workspace>,
    name: &str,
    cannot: Cannot<'_>,
) -> gostd::Result<HashSet<String>> {
    let mut taken = HashSet::new();
    let mut parts = ws
        .story_parts()
        .map_err(|err| cannot("the document's parts cannot be listed", &fault_text(&err)))?;
    let numbering = ws.numbering_part().map_err(|err| {
        cannot(
            "the document's list definitions (numbering) cannot be read",
            &fault_text(&err),
        )
    })?;
    parts.extend(numbering);
    parts.push(name.to_string());
    let wml = docx_edit::wml();
    for part in &parts {
        let Ok(doc) = ws.tree(part) else {
            continue; // A damaged story cannot contribute readable styles.
        };
        doc.node().walk(&mut |n| {
            if model::is_element(n)
                && matches!(
                    n.local(),
                    "pStyle"
                        | "rStyle"
                        | "tblStyle"
                        | "basedOn"
                        | "next"
                        | "link"
                        | "styleLink"
                        | "numStyleLink"
                )
                && wml.has(n)
            {
                taken.insert(casefold::simple(&model::attr_or(n, "val")));
            }
            true
        });
    }
    Ok(taken)
}

impl Env {
    /// characterStyle reports whether the document has character style id,
    /// looked up once per operation; it gets a built-in one of Word it lacks
    /// (provide_style).
    pub(crate) fn character_style(&self, id: &str) -> bool {
        if self.character_styles.borrow().is_empty() {
            // The empty id, never a style, marks the styles as looked up.
            let mut found = BTreeMap::from([(String::new(), false)]);
            if let Some(root) = self.part(&self.styles_part()).and_then(|x| x.root()) {
                for n in root.children_seq() {
                    if model::is_w(n, "style") && model::attr_or(n, "type") == "character" {
                        found.insert(model::attr_or(n, "styleId").into_owned(), true);
                    }
                }
            }
            self.character_styles.replace(found);
        }
        let found = self.character_styles.borrow().get(id).copied();
        !id.is_empty()
            && found.unwrap_or_else(|| self.provide_style("html", id, "character").unwrap_or(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// style is a definition of id with css.
    fn style(id: &str, type_: Option<&str>, based_on: Option<&str>, css: &str) -> StyleDefinition {
        StyleDefinition {
            id: id.into(),
            type_: type_.map(Into::into),
            based_on: based_on.map(Into::into),
            css: css.into(),
        }
    }

    /// The document-free checks name the field at fault.
    #[test]
    fn style_error_paths() {
        let color = "color:#123456";
        let character = Some("character");
        for (mode, styles, want) in [
            (
                MODE_DIRECT,
                vec![style("Key", character, None, color)],
                &[][..],
            ),
            (
                MODE_DIRECT,
                vec![style("Key", character, None, "background-color:#FFFF00")],
                &[],
            ),
            (
                MODE_DIRECT,
                vec![style("Key", Some("table"), None, color)],
                &["styles[0].type"],
            ),
            (
                MODE_DIRECT,
                vec![style("Key", character, None, "margin-top:2pt")],
                &["styles[0].css"],
            ),
            (
                MODE_DIRECT,
                vec![style("Key", None, Some(""), color)],
                &["styles[0].based_on"],
            ),
            (MODE_DIRECT, vec![style("Callout", None, None, color)], &[]),
            (
                MODE_TRACK,
                vec![style("Callout", None, None, color)],
                &["styles"],
            ),
            (
                MODE_DIRECT,
                vec![style("A", None, None, "color:broken")],
                &["styles[0].css"],
            ),
            (
                MODE_DIRECT,
                vec![
                    style("A", None, None, "margin-top:1pt"),
                    style("a", None, None, "margin-top:2pt"),
                ],
                &["styles[1].id"],
            ),
            (
                MODE_DIRECT,
                vec![style("A", None, None, "white-space:pre")],
                &["styles[0].css"],
            ),
        ] {
            let p = Plan {
                styles,
                change_mode: ChangeMode(mode.into()),
                ..Default::default()
            };
            let got: Vec<String> = p.style_errors().into_iter().map(|d| d.path).collect();
            assert_eq!(got, want, "{:?}", p.styles);
        }
    }
}
