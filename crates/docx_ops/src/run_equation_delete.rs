use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// DeleteEquation is equation.delete (docxdriver's delete_equation).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct DeleteEquation {
    #[tag(
        json = "at",
        doc = "The equation, as read shows it (0A1B2C3D/equation:1)."
    )]
    pub at: EquationAddress,
}

impl Spec for DeleteEquation {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opEquationDelete is equation.delete's entry in the operation table.
pub(crate) fn op_equation_delete() -> OpDef {
    OpDef {
        name: "equation.delete".into(),
        new: Some(Rc::new(|| Box::new(DeleteEquation::default()))),
        rules: delete_equation_rules(),
        ..Default::default()
    }
}

impl DeleteEquation {
    /// Run deletes an equation that stands directly in its paragraph
    /// (equations.rs delete): the author's w:del around it in track mode,
    /// removed in direct mode (the Reviser accepts the deletion). An equation
    /// that is all its paragraph holds takes the paragraph with it, as
    /// paragraph.delete of that paragraph does (soleContent): the equation's
    /// w:del alone leaves an empty paragraph when the deletion is accepted.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (h, p, eq, id, n) = env.equation_target(&self.at, "equation.delete", "deleting")?;
        let reference = format!("{id}/equation:{n}");
        if env.sole_content(p, eq) {
            DeleteParagraphs {
                at: one_paragraph(self.at.paragraph.clone()),
            }
            .run(env)
            .map_err(|err| amend_rejection(err, |r| r.field = "at".into()))?;
            env.deleted.borrow_mut().push(reference);
            return Ok(());
        }
        env.reviser().delete(&h, &[eq])?;
        env.deleted.borrow_mut().push(reference);
        Ok(())
    }
}

impl Env {
    /// soleContent reports whether equation eq is all that paragraph p holds
    /// (its only element besides its properties) and p is a paragraph
    /// paragraph.delete takes: a top-level paragraph of the body, a header
    /// or a footer. Then equation.delete deletes the paragraph. A paragraph
    /// with any other content, or one in a table cell, a text box or a note,
    /// keeps its paragraph. In track mode what the author has already deleted
    /// is not content: direct mode has removed it by then (R9).
    pub(crate) fn sole_content(&self, p: Node, eq: Node) -> bool {
        let par = p.parent();
        if !docx_model::is_w(par, "body")
            && !docx_model::is_w(par, "hdr")
            && !docx_model::is_w(par, "ftr")
        {
            return false;
        }
        let deleted = |c| {
            self.mode.0 == MODE_TRACK
                && docx_model::is_w(c, "del")
                && docx_model::attr_or(c, "author") == self.author
        };
        p.elements()
            .into_iter()
            .all(|c| c == eq || docx_model::is_w(c, "pPr") || deleted(c))
    }
}
