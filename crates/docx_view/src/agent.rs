use crate::*;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// noteKey names a footnote or endnote by kind and id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NoteKey {
    pub(crate) kind: String,
    pub(crate) id: String,
}

/// sink collects, for one stretch of agent markup (a part's body, a
/// header or footer, a note body), what the full markup's later string
/// passes would find in it: the note links it holds, the style ids its
/// paragraphs and runs name, and whether agent mode left anything of the full
/// markup out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sink {
    pub(crate) refs: RefCell<BTreeMap<NoteKey, bool>>,
    pub(crate) classes: RefCell<BTreeMap<String, bool>>,
    pub(crate) sources: RefCell<BTreeMap<String, bool>>,
    pub(crate) omitted: Cell<bool>,
}

/// newSink returns an empty sink for collecting agent-markup references, classes and sources.
pub(crate) fn new_sink() -> Rc<Sink> {
    Rc::default()
}

impl Sink {
    /// add merges what s holds into d.
    pub(crate) fn add(&self, s: &Sink) {
        self.refs
            .borrow_mut()
            .extend(s.refs.borrow().iter().map(|(k, v)| (k.clone(), *v)));
        self.classes
            .borrow_mut()
            .extend(s.classes.borrow().iter().map(|(k, v)| (k.clone(), *v)));
        self.sources
            .borrow_mut()
            .extend(s.sources.borrow().iter().map(|(k, v)| (k.clone(), *v)));
    }
}

impl Renderer {
    /// decoded is an attribute value as AgentHTML reads it back from the
    /// markup: escapeAttr(v) parsed as a double-quoted XML attribute, which
    /// normalises white space (decodeAttr), false when it does not parse.
    pub(crate) fn decoded<'a>(&self, v: &'a str) -> Option<Cow<'a, str>> {
        if plain_ascii(v) {
            return Some(Cow::Borrowed(v));
        }
        if let Some(d) = self.decoded_attrs.borrow().get(v) {
            return d.ok.then(|| Cow::Owned(d.v.clone()));
        }
        let s = decode_attr(&escape_attr(v)).map(Cow::into_owned);
        let d = DecodedAttr {
            ok: s.is_some(),
            v: s.clone().unwrap_or_default(),
        };
        self.decoded_attrs.borrow_mut().insert(v.to_string(), d);
        s.map(Cow::Owned)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct DecodedAttr {
    pub(crate) v: String,
    pub(crate) ok: bool,
}

/// plainASCII reports whether v is printable ASCII, which an attribute
/// reads back unchanged.
pub(crate) fn plain_ascii(v: &str) -> bool {
    v.bytes().all(|c| (0x20..0x7f).contains(&c))
}

impl PartCtx {
    /// agentStyle is the style attribute agent markup gives a paragraph whose
    /// full markup has style css (built from the declarations m) and names
    /// style class when hasClass: only the declarations that differ from the
    /// named style's, with "unset" for one the style has and the paragraph
    /// lacks (cssDelta), the full css when the style is unknown, and none
    /// when nothing differs.
    pub(crate) fn agent_style(
        &self,
        css: &str,
        m: &BTreeMap<String, String>,
        class: &str,
        has_class: bool,
    ) -> String {
        let s = &self.r.styles;
        let base = if has_class {
            self.r.decoded(class).and_then(|dec| s.catalog_decls(&dec))
        } else if s.has_def {
            s.catalog_decls(&s.def)
        } else {
            None
        };
        let style = |css: &str| format!(" style=\"{}\"", escape_attr(css));
        let Some(base) = base else { return style(css) };
        let quoted = |css: &str| css.contains(['\'', '"']);
        let delta = if quoted(css) || quoted(&base.css) || !plain_ascii(css) {
            // cssPairs splits only outside quotes; read back as the
            // reference does.
            let Some(dec) = self.r.decoded(css) else {
                return style(css);
            };
            css_delta(&dec, &base.css)
        } else {
            decl_delta(m, &base.decls)
        };
        if delta.is_empty() {
            self.sink.omitted.set(true);
            return delta;
        }
        style(&delta)
    }
}

/// declDelta is cssDelta on declaration maps: the declarations of e that
/// b does not already give, and "unset" for those of b e lacks.
pub(crate) fn decl_delta(e: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> String {
    let changed = e
        .iter()
        .filter(|(k, v)| b.get(*k) != Some(*v))
        .map(|(k, v)| (k.as_str(), v.as_str()));
    let unset = b
        .keys()
        .filter(|k| !e.contains_key(*k))
        .map(|k| (k.as_str(), "unset"));
    let delta: BTreeMap<&str, &str> = changed.chain(unset).collect();
    let mut out = String::new();
    for (k, v) in delta {
        put(&mut out, &[k, ":", v, ";"]);
    }
    out
}

impl Styles {
    /// catalogDecls is style id's resolved declarations (Catalog's entry) as
    /// a map and as CSS, and false when there is no such style. The maps are
    /// shared: callers must not modify them.
    pub(crate) fn catalog_decls(&self, id: &str) -> Option<Rc<CatalogEntry>> {
        let &style = self.nodes.get(id)?;
        let known = self.catalog.borrow().get(id).cloned();
        if known.is_some() {
            return known;
        }
        let mut decls = BTreeMap::new();
        if docx_model::attr_or(style, "type") != "character" {
            self.paragraph_cascade(id, true, None, &mut decls);
            self.defaults(true, &mut decls);
        }
        self.apply_chain(id, true, true, &mut decls);
        let e = Rc::new(CatalogEntry {
            css: css_string(&decls),
            decls,
        });
        self.catalog.borrow_mut().insert(id.to_string(), e.clone());
        Some(e)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CatalogEntry {
    pub(crate) decls: BTreeMap<String, String>,
    pub(crate) css: String,
}

/// RenderAgent renders the document in view v as the markup agents read:
/// Render's markup as AgentHTML leaves it, emitted directly. StyleIDs of
/// the result are the style ids its markup names (StyleIDs).
pub fn render_agent(
    d: &Rc<docx_model::Document>,
    v: View,
    opt: &Options,
) -> std::result::Result<Rc<Rendered>, gostd::Error> {
    render_view(d, v, opt, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declaration_deltas() {
        let decls = |css: &[(&str, &str)]| {
            css.iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        let (e, b) = (
            decls(&[("a", "1"), ("c", "3"), ("d", "4")]),
            decls(&[("a", "1"), ("b", "2"), ("c", "2")]),
        );
        assert_eq!(decl_delta(&e, &b), "b:unset;c:3;d:4;");
        assert_eq!(decl_delta(&e, &e), "");
        assert!(plain_ascii("a b~") && !plain_ascii("a\tb") && !plain_ascii("\u{e9}"));
    }
}
