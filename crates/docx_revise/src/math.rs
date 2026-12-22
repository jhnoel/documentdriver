use crate::*;
use ooxml_tree::Node;

/// mathControl returns the Office Math structure (m:f, m:sSup, m:m, ...)
/// whose own revision mark w is: a w:ins or w:del in the m:ctrlPr of the
/// structure's properties (CT_MathCtrlIns, CT_MathCtrlDel), which records
/// the structure itself as inserted or deleted. It returns nil for any
/// other wrapper, and for a mark in an argument's own m:ctrlPr.
pub(crate) fn math_control(w: Node) -> Option<Node> {
    let ctrl = w.parent()?;
    if !docx_model::is_local(ctrl, "ctrlPr") || docx_model::is_w(ctrl, "ctrlPr") {
        return None;
    }
    let props = ctrl.parent()?;
    let st = props.parent()?;
    if !docx_model::is_element(st)
        || props.local().strip_suffix("Pr") != Some(st.local())
        || props.space() != st.space()
    {
        return None;
    }
    Some(st)
}

impl Settler {
    /// noteMath records the equation (m:oMath) that holds n, so that
    /// emptiedMath can remove it if settling leaves it without content.
    pub(crate) fn note_math(&mut self, n: Node) {
        let math = ancestor_where(n, &mut |p| {
            docx_model::is_local(p, "oMath") && !docx_model::is_w(p, "oMath")
        });
        // Wrappers are settled in document order, so an equation's
        // come one after another.
        if let Some(p) = math
            && self.maths.last() != Some(&p)
        {
            self.maths.push(p);
        }
    }

    /// removeControl removes Office Math structure st, whose revision goes
    /// (an accepted deletion or a rejected insertion of the structure): the
    /// content of its arguments, a matrix's through its rows, stays in the
    /// structure's place in order, and the revisions that content carries
    /// are settled in their turn; the structure, its properties and its
    /// arguments' own properties go.
    pub(crate) fn remove_control(&self, st: Node) -> std::result::Result<(), gostd::Error> {
        let promote = |arg: Node| -> std::result::Result<(), gostd::Error> {
            for c in arg.elements() {
                if !docx_model::is_local(c, "argPr") && !docx_model::is_local(c, "ctrlPr") {
                    wrap(self.h.put_before(c, st))?;
                }
            }
            Ok(())
        };
        for c in st.elements() {
            if c.local().strip_suffix("Pr") == Some(st.local()) {
                continue;
            }
            if docx_model::is_local(c, "mr") {
                for arg in c.elements() {
                    promote(arg)?;
                }
            } else {
                promote(c)?;
            }
        }
        self.remove(st)
    }

    /// emptiedMath removes each equation that held a settled revision whose
    /// content went and is left with no element: an equation deleted whole
    /// (every run and structure of it under the author's w:del) leaves no
    /// empty m:oMath, which Word shows as an empty equation box. An
    /// m:oMathPara left without an equation goes with its last one. An empty
    /// equation the input had held no such revision and stays.
    pub(crate) fn emptied_math(&self) -> std::result::Result<(), gostd::Error> {
        for &eq in &self.maths {
            if !attached(eq) || eq.has_elements() {
                continue;
            }
            let para = eq.parent();
            self.remove(eq)?;
            if let Some(para) = para
                && docx_model::is_local(para, "oMathPara")
                && !docx_model::is_w(para, "oMathPara")
                && attached(para)
                && !para
                    .elements_seq()
                    .any(|n| docx_model::is_local(n, "oMath"))
            {
                self.remove(para)?;
            }
        }
        Ok(())
    }
}
