use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

impl Env {
    /// equationTarget resolves an equation address (equations.rs replace and
    /// delete): the paragraph, its current equation N (or its only one when
    /// the address names the paragraph alone), editable only where it stands
    /// directly in the paragraph, and a region over the paragraph. It
    /// returns the paragraph's id and the equation's 1-based number. op
    /// names the operation (bodyParagraph), verb its action in messages.
    pub(crate) fn equation_target(
        &self,
        at: &EquationAddress,
        op: &str,
        verb: &str,
    ) -> std::result::Result<(Rc<ooxml_edit::Handle>, Node, Node, String, i64), gostd::Error> {
        let (part, _) = self.main()?;
        let (p, id) = self.body_paragraph(&at.paragraph, op)?;
        let eqs = docx_model::current_equations(p);
        let count = eqs.len();
        let n = match at.n {
            _ if count == 0 => {
                return Err(reject(
                    "not_found",
                    "at",
                    format!("paragraph {id} has no current equations"),
                ));
            }
            None if count > 1 => {
                let msg = format!(
                    "paragraph {id} has {count} equations; choose one: {id}/equation:1 to {id}/equation:{count}"
                );
                return Err(with_matches(reject("ambiguous", "at", msg), count as i64));
            }
            None => 1,
            Some(n) => n as usize,
        };
        let Some(&eq) = n.checked_sub(1).and_then(|i| eqs.get(i)) else {
            return Err(reject(
                "not_found",
                "at",
                format!(
                    "equation {n} is out of range; paragraph {id} has {count} current equations"
                ),
            ));
        };
        if eq.parent() != Some(p) {
            let msg = format!(
                "equation {id}/equation:{n} is inside a revision or structured wrapper; settle its tracked changes or unwrap it before {verb}"
            );
            return Err(reject("operation_failed", "at", msg));
        }
        let h = self
            .work()
            .core()
            .range(&part, &format!("equation at {id}"), p, p)?;
        Ok((h, p, eq, id, n as i64))
    }
}
