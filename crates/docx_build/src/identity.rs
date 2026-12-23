use crate::*;
use docx_html::Atom;
use docx_model::Placeholder;
use ooxml_tree::Node;
use std::collections::BTreeMap;

/// Resolver resolves the existing identities items carry (contract.md
/// section 7, placeholders): the content an operation replaces, by the
/// addresses read gave it. An item with an identity is that content,
/// moved where the HTML puts it, never a reconversion of it.
pub trait Resolver {
    /// Equation returns the m:oMath or m:oMathPara element ref names in
    /// the content being replaced, and its LaTeX as read shows it; false
    /// when ref names no equation there.
    fn equation(&self, ref_: &str) -> Option<(Node, String)>;
    /// Placeholder returns the placeholder ref names in the content being
    /// replaced (model.Placeholders); false when ref names none there.
    fn placeholder(&self, ref_: &str) -> Option<Placeholder>;
}

/// Equations is a Resolver over a fixed set of equations by address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Equations(pub BTreeMap<String, Equation>);

/// Equation is one existing equation: its element and its LaTeX as read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Equation {
    pub node: Node,
    pub la_te_x: String,
}

impl Resolver for Equations {
    /// Equation returns the equation ref names.
    fn equation(&self, ref_: &str) -> Option<(Node, String)> {
        self.0.get(ref_).map(|q| (q.node, q.la_te_x.clone()))
    }

    /// Placeholder names nothing: Equations hold equations only.
    fn placeholder(&self, _ref: &str) -> Option<Placeholder> {
        None
    }
}

/// Existing is a Resolver over the equations and placeholders of the
/// content being replaced, by address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Existing {
    pub equations: Equations,
    pub placeholders: BTreeMap<String, Placeholder>,
}

impl Resolver for Existing {
    /// Equation returns the equation ref names.
    fn equation(&self, ref_: &str) -> Option<(Node, String)> {
        self.equations.equation(ref_)
    }

    /// Placeholder returns the placeholder ref names.
    fn placeholder(&self, ref_: &str) -> Option<Placeholder> {
        self.placeholders.get(ref_).cloned()
    }
}

impl Builder<'_> {
    /// placeholder places placeholder atom a in container before at: its
    /// original nodes, moved (never copied: a placeholder is that content),
    /// and an object of a run in a new run of its own that carries a copy of
    /// the original run's properties. Its text must be the content's as read
    /// shows it: a placeholder is not edited through its rendering.
    pub(crate) fn placeholder(
        &mut self,
        container: Node,
        at: Option<Node>,
        a: &Atom,
    ) -> std::result::Result<Vec<Node>, gostd::Error> {
        let ref_ = object_of(a).ref_.clone();
        let Some(ph) = self
            .opt
            .identity
            .as_ref()
            .and_then(|id| id.placeholder(&ref_))
        else {
            return Err(RefError { ref_ }.into());
        };
        if self.moved.contains(&ph.key) {
            return Err(content_err(format!(
                "placeholder {ref_} appears twice: existing content is moved, never copied"
            )));
        }
        if a.text != docx_model::placeholder_text(&ph) && !textless(&ph.kind) {
            return Err(content_err(format!(
                "placeholder {ref_}: its text differs from the document's; the content of a {} is not editable through html",
                ph.kind
            )));
        }
        self.moved.insert(ph.key);
        if !ph.in_run {
            for &n in &ph.nodes {
                self.put(container, at, n)?;
                self.kept.insert(n);
            }
            return Ok(ph.nodes);
        }
        let r = self.elem(container, "<w:r/>")?;
        self.h.place_at(container, r, at)?;
        let object = one_node(Ok(ph.nodes), "build: a placeholder in a run is one element")?;
        if let Some(rpr) = object
            .parent()
            .and_then(|orig| docx_model::child_w(orig, "rPr"))
        {
            let ws = self.h.workspace();
            let copy = one_node(
                ws.parse(r, &rpr.bytes(), &BTreeMap::new()),
                "build: copying a placeholder's run properties",
            )?;
            ws.record_copy(copy, rpr);
            self.h.place_new(r, copy)?;
        }
        self.h.append(r, object)?;
        self.kept.insert(r);
        Ok(vec![r])
    }

    /// put moves n, an element of the handle's content, into container before
    /// at (at its end when at is nil).
    pub(crate) fn put(
        &self,
        container: Node,
        at: Option<Node>,
        n: Node,
    ) -> std::result::Result<(), gostd::Error> {
        match at {
            Some(at) => self.h.put_before(n, at),
            None => self.h.append(container, n),
        }
    }
}

/// Textless reports whether kind is a placeholder kind read renders
/// without the content's text (a picture, a note reference's label, an
/// empty <opaque>), whose text content is not compared.
pub fn textless(kind: &str) -> bool {
    !matches!(
        kind,
        "field" | "content-control" | "ruby" | "alternate-content" | "unknown"
    )
}

impl Builder<'_> {
    /// equation returns the detached element for equation atom a, to place
    /// under container: a copy of the original's bytes when a carries a
    /// data-ref (its LaTeX must be the original's, as read shows it: the text
    /// of a placeholder is not an edit), else the LaTeX converted with the
    /// formatting template.
    pub(crate) fn equation(
        &self,
        container: Node,
        a: &Atom,
    ) -> std::result::Result<Node, gostd::Error> {
        let o = object_of(a);
        if !o.ref_.is_empty() {
            let Some((orig, latex)) = self
                .opt
                .identity
                .as_ref()
                .and_then(|id| id.equation(&o.ref_))
            else {
                return Err(RefError {
                    ref_: o.ref_.clone(),
                }
                .into());
            };
            if !same_la_te_x(&latex, &a.text, o.display) {
                return Err(content_err(format!(
                    "equation {}: its LaTeX differs from the document's; change an equation with equation.replace, or leave out data-ref to write a new one",
                    o.ref_
                )));
            }
            return self.h.workspace().copy(orig);
        }
        if self.p.space() == docx_model::NS_STRICT_W {
            return Err(err_strict());
        }
        let opt = docx_math::Options {
            run_properties: self.opt.equation_run_properties.clone(),
        };
        let omml = docx_math::la_te_x_to_omml_with(&a.text, o.display, &opt)
            .map_err(|err| content_err(format!("invalid LaTeX equation: {err}")))?;
        self.elem(container, &omml)
    }
}

/// SameLaTeX reports whether two LaTeX texts write the same equation:
/// equal, or equal in the grammar's canonical form.
pub fn same_la_te_x(a: &str, b: &str, display: bool) -> bool {
    if a == b {
        return true;
    }
    let canonical = |s| docx_math::canonical_la_te_x(s, display).ok();
    canonical(a).is_some_and(|ca| canonical(b) == Some(ca))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inline::tests::{DOC, atoms, bytes, fixture_of};
    use std::rc::Rc;

    /// Options resolving identities through id.
    fn resolving(id: impl Resolver + 'static) -> Options {
        Options {
            identity: Some(Rc::new(id)),
            ..Default::default()
        }
    }

    /// An equation sent back with its data-ref keeps its original bytes (its
    /// run formatting included); one whose LaTeX changed is refused; an
    /// unknown ref is a RefError; a new equation takes the formatting
    /// template.
    #[test]
    fn equation_identity() {
        let (h, p, old) = fixture_of(DOC);
        let orig = old.elements()[1];
        let opt = resolving(Equations(BTreeMap::from([(
            "0000000A/equation:1".to_string(),
            Equation {
                node: orig,
                la_te_x: "y".into(),
            },
        )])));
        inline(
            &h,
            p,
            None,
            &atoms(r#"<equation display="inline" data-ref="0000000A/equation:1">y</equation>"#),
            &opt,
        )
        .unwrap();
        assert_eq!(bytes(p.elements()[0]), bytes(orig));

        let (h, p, _) = fixture_of(DOC);
        let err = inline(
            &h,
            p,
            None,
            &atoms(r#"<equation display="inline" data-ref="0000000A/equation:1">z</equation>"#),
            &opt,
        )
        .err()
        .unwrap();
        assert!(err.is(&err_content()), "{err}");
        let err = inline(
            &h,
            p,
            None,
            &atoms(r#"<equation display="inline" data-ref="0000000A/equation:2">y</equation>"#),
            &opt,
        )
        .err()
        .unwrap();
        assert!(err.find::<RefError>().is_some(), "{err}");

        let (h, p, _) = fixture_of(DOC);
        let opt = Options {
            equation_run_properties: docx_math::run_properties(orig),
            ..Default::default()
        };
        inline(
            &h,
            p,
            None,
            &atoms(r#"<equation display="inline">z</equation>"#),
            &opt,
        )
        .unwrap();
        let got = bytes(p);
        assert!(
            got.contains(r#"<m:r><w:rPr><w:sz w:val="30"/></w:rPr><m:t>z</m:t></m:r>"#),
            "{got}"
        );
    }

    const PH_DOC: &str = concat!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>a</w:t><w:sym w:font="Symbol" w:char="F020"/></w:r>"#,
        r#"<w:fldSimple w:instr="AUTHOR"><w:r><w:t>Ada</w:t></w:r></w:fldSimple></w:p>"#,
        r#"</w:body></w:document>"#
    );

    /// A region over a private copy of PH_DOC's body, its paragraph, a new
    /// empty paragraph after it, and options resolving the paragraph's
    /// placeholders.
    fn placeholders() -> (Rc<ooxml_edit::Handle>, Node, Node, Options) {
        let (h, p, old) = fixture_of(PH_DOC);
        let (list, blocked) = docx_model::placeholders(old);
        assert_eq!((list.len(), blocked.is_empty()), (2, true));
        let placeholders = list
            .into_iter()
            .zip(1..)
            .map(|(ph, i)| (format!("0000000A/opaque:{i}"), ph))
            .collect();
        (
            h,
            old,
            p,
            resolving(Existing {
                placeholders,
                ..Default::default()
            }),
        )
    }

    /// A placeholder sent back moves the original nodes (an object of a run
    /// into a new run with the run's properties), is left out of the
    /// insertion groups, and cannot appear twice; its text must be the
    /// content's; an unknown ref is a RefError.
    #[test]
    fn placeholder_moves() {
        let (h, old, p, opt) = placeholders();
        let run = old.elements()[0];
        let sym = run.elements()[2];
        let html = r#"x<span data-field="AUTHOR" data-ref="0000000A/opaque:2" contenteditable="false">Ada</span><opaque data-ref="0000000a/opaque:1" data-kind="symbol"></opaque>y"#;
        let c = inline(&h, p, None, &atoms(html), &opt).unwrap();
        let want = r#"<w:p><w:r><w:t>x</w:t></w:r><w:fldSimple w:instr="AUTHOR"><w:r><w:t>Ada</w:t></w:r></w:fldSimple><w:r><w:rPr><w:b/></w:rPr><w:sym w:font="Symbol" w:char="F020"/></w:r><w:r><w:t>y</w:t></w:r></w:p>"#;
        assert_eq!(bytes(p), want);
        assert_ne!(sym.parent(), Some(run), "the symbol was copied, not moved");
        assert_eq!(c.groups.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1]);

        let refused = |html: &str| {
            let (h, _, p, opt) = placeholders();
            inline(&h, p, None, &atoms(html), &opt).err().unwrap()
        };
        let one = r#"<opaque data-ref="0000000A/opaque:1"></opaque>"#;
        assert!(refused(&one.repeat(2)).is(&err_content()));
        assert!(
            refused(r#"<span data-field="AUTHOR" data-ref="0000000A/opaque:2">Bob</span>"#)
                .to_string()
                .contains("not editable")
        );
        assert!(
            refused(r#"<opaque data-ref="0000000A/opaque:3"></opaque>"#)
                .find::<RefError>()
                .is_some()
        );
        let (h, _, p, _) = placeholders();
        let err = inline(&h, p, None, &atoms(one), &Options::default())
            .err()
            .unwrap();
        assert!(err.find::<RefError>().is_some());
    }
}
