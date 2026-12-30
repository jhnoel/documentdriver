use crate::place::Spot;
use crate::structure::given;
use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::Node;

impl Handle {
    /// place_copy places the detached copy n of a property under element e:
    /// where the schema puts it (place_new), or, when the schema table does
    /// not list it, after the others and before the record named last
    /// (place_unlisted).
    pub fn place_copy(&self, e: Node, n: Node, last: &Name) -> Result<()> {
        match self.place_new(e, n) {
            Err(err) if err.is(&err_not_a_child()) => self.place_unlisted(e, n, last),
            placed => placed,
        }
    }

    /// place_unlisted places the detached element n (from Workspace.Copy),
    /// whose name the schema table of e's type does not list, such as a w14
    /// text effect among run properties, under element e of the handle's
    /// content: after e's children, before its child named last, the record
    /// that ends e's content. Elements placed one after another keep their
    /// order.
    pub fn place_unlisted(
        &self,
        e: impl Into<Option<Node>>,
        n: impl Into<Option<Node>>,
        last: &Name,
    ) -> Result<()> {
        let e = self.holds(e)?;
        let n = given(n)?;
        if n.parent().is_some() {
            return Err(errorf!("edit: PlaceUnlisted takes a detached element"));
        }
        let mut sp = Spot::First;
        for c in e.elements_seq() {
            if !last.matches(c) {
                sp = Spot::After(c);
            }
        }
        self.w.put_at(&self.part, e, sp, n)
    }
}
