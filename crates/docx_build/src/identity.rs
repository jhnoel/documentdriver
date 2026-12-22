use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
    fn placeholder(&self, ref_: &str) -> Option<docx_model::Placeholder>;
}

/// Equations is a Resolver over a fixed set of equations by address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Equations(pub std::collections::BTreeMap<String, Equation>);

impl Resolver for Equations {
    fn equation(&self, ref_: &str) -> Option<(Node, String)> {
        todo!() // PORT: call the method of the same name
    }
    fn placeholder(&self, ref_: &str) -> Option<docx_model::Placeholder> {
        todo!() // PORT: call the method of the same name
    }
}

/// Equation is one existing equation: its element and its LaTeX as read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Equation {
    pub node: Node,
    pub la_te_x: String,
}

impl Equations {
    /// Equation returns the equation ref names.
    pub fn equation(&self, ref_: &str) -> Option<(Node, String)> {
        todo!()
    }

    /// Placeholder names nothing: Equations hold equations only.
    pub fn placeholder(&self, _arg0: &str) -> Option<docx_model::Placeholder> {
        todo!()
    }
}

/// Existing is a Resolver over the equations and placeholders of the
/// content being replaced, by address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Existing {
    pub equations: Equations,
    pub placeholders: std::collections::BTreeMap<String, docx_model::Placeholder>,
}

impl Resolver for Existing {
    fn equation(&self, ref_: &str) -> Option<(Node, String)> {
        todo!() // PORT: call the method of the same name
    }
    fn placeholder(&self, ref_: &str) -> Option<docx_model::Placeholder> {
        todo!() // PORT: call the method of the same name
    }
}

impl Existing {
    /// Equation returns the equation ref names.
    pub fn equation(&self, ref_: &str) -> Option<(Node, String)> {
        todo!()
    }

    /// Placeholder returns the placeholder ref names.
    pub fn placeholder(&self, ref_: &str) -> Option<docx_model::Placeholder> {
        todo!()
    }
}

impl Builder {
    /// placeholder places placeholder atom a in container before at: its
    /// original nodes, moved (never copied: a placeholder is that content),
    /// and an object of a run in a new run of its own that carries a copy of
    /// the original run's properties. Its text must be the content's as read
    /// shows it: a placeholder is not edited through its rendering.
    pub(crate) fn placeholder(&mut self, container: impl Into<Option<Node>>, at: impl Into<Option<Node>>, a: &docx_html::Atom) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!()
    }

    /// put moves n, an element of the handle's content, into container before
    /// at (at its end when at is nil).
    pub(crate) fn put(&self, container: impl Into<Option<Node>>, at: impl Into<Option<Node>>, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// Textless reports whether kind is a placeholder kind read renders
/// without the content's text (a picture, a note reference's label, an
/// empty <opaque>), whose text content is not compared.
pub fn textless(kind: &str) -> bool {
    todo!()
}

impl Builder {
    /// equation returns the detached element for equation atom a, to place
    /// under container: a copy of the original's bytes when a carries a
    /// data-ref (its LaTeX must be the original's, as read shows it: the text
    /// of a placeholder is not an edit), else the LaTeX converted with the
    /// formatting template.
    pub(crate) fn equation(&self, container: Node, a: &docx_html::Atom) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}

/// SameLaTeX reports whether two LaTeX texts write the same equation:
/// equal, or equal in the grammar's canonical form.
pub fn same_la_te_x(a: &str, b: &str, display: bool) -> bool {
    todo!()
}
