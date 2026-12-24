use crate::*;
use docx_model as model;
use gostd::fmt::q;
use ooxml_ctypes as ctypes;
use std::collections::HashMap;

impl Env {
    /// provide_style makes style id, of kind paragraph or character, one the
    /// document defines, and reports whether it is: a built-in style of Word
    /// that it lacks gets Word's own definition. That is not done where the
    /// document has the built-in style under another id, or already names id
    /// somewhere, which the definition would change.
    pub(crate) fn provide_style(
        &self,
        field: &str,
        id: &str,
        kind: &str,
    ) -> std::result::Result<bool, gostd::Error> {
        let (styles, _) = self.read_styles();
        if style_defined(styles.as_deref(), id, kind) {
            return Ok(true);
        }
        let Some(style) = docx_build::word_style(id, kind) else {
            return Ok(false);
        };
        if named_style(styles.as_deref(), style).is_some() {
            return Ok(false);
        }
        let ws = self.work();
        let cannot = |what: &str, detail: &str| {
            unreadable(
                field,
                format!("style {} cannot be added: {what}", q(id)),
                detail,
            )
        };
        if let Some(name) = Some(self.styles_part()).filter(|name| ws.package().has(name))
            && referenced_styles(ws, &name, &cannot)?.contains(&casefold::simple(id))
        {
            return Ok(false);
        }
        let (h, _) = open_styles_part(ws, &cannot)?;
        let themed = ws.package().rels(ws.document_part()).is_ok_and(|rels| {
            rels.all()
                .iter()
                .any(|r| ctypes::is(&r.type_, ctypes::REL_THEME))
        });
        docx_build::add_word_style(&h, style, themed)?;
        self.character_styles.borrow_mut().clear();
        Ok(true)
    }

    /// undeclared is the refusal at field of paragraph style id, which the
    /// document does not define (provide_style); from is where the plan names
    /// it, "" where the field says.
    pub(crate) fn undeclared(&self, field: &str, id: &str, from: &str) -> gostd::Error {
        let own = docx_build::word_style(id, "paragraph")
            .and_then(|style| named_style(self.read_styles().0.as_deref(), style))
            .map(|own| format!("; its {} is style {}", id.to_lowercase(), q(&own)))
            .unwrap_or_default();
        reject(
            "not_found",
            field,
            format!(
                "style {}{from} is not a paragraph style of the document{own}: read --kind styles lists them",
                q(id)
            ),
        )
    }
}

/// ProvidedStyles is provide_style for the paragraph styles of many
/// paragraphs: it reads the styles part once, and asks once for each style
/// the document lacks.
#[derive(Default)]
pub(crate) struct ProvidedStyles {
    /// Whether the document defines the style, by id; None before the part
    /// is read.
    known: Option<HashMap<String, bool>>,
}

impl ProvidedStyles {
    /// provide is env.provide_style of the paragraph style id.
    pub(crate) fn provide(
        &mut self,
        env: &Env,
        field: &str,
        id: &str,
    ) -> std::result::Result<bool, gostd::Error> {
        let known = self.known.get_or_insert_with(|| {
            paragraph_styles(env.read_styles().0.as_deref())
                .into_iter()
                .map(|s| (model::attr_or(s, "styleId").into_owned(), true))
                .collect()
        });
        if let Some(&defined) = known.get(id) {
            return Ok(defined);
        }
        // Only a built-in style can be added.
        let defined = docx_build::word_style(id, "paragraph").is_some()
            && env.provide_style(field, id, "paragraph")?;
        known.insert(id.to_string(), defined);
        Ok(defined)
    }
}

/// style_defined reports whether styles has style id of kind.
fn style_defined(styles: Option<&model::XML>, id: &str, kind: &str) -> bool {
    match kind {
        "paragraph" => paragraph_style_declared(styles, id),
        _ => styles.and_then(model::XML::root).is_some_and(|root| {
            root.elements_seq().any(|s| {
                model::is_w(s, "style")
                    && model::attr_or(s, "type") == kind
                    && model::attr_or(s, "styleId") == id
            })
        }),
    }
}

/// named_style is the id under which styles has the built-in style, which
/// Word knows by its name, or None.
fn named_style(styles: Option<&model::XML>, style: &docx_build::WordStyle) -> Option<String> {
    let named = |s: &ooxml_tree::Node| {
        model::is_w(*s, "style")
            && model::child_w(*s, "name").is_some_and(|name| {
                casefold::simple(&model::attr_or(name, "val")) == casefold::simple(style.name)
            })
    };
    let s = styles?.root()?.elements_seq().find(named)?;
    Some(model::attr_or(s, "styleId").into_owned())
}
