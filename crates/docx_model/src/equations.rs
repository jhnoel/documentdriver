use crate::*;
use ooxml_tree::Node;

/// CurrentEquations returns the paragraph's current equations in document
/// order: every m:oMath and m:oMathPara (by local name) inside it that is
/// not inside a deletion, another m:oMathPara or a nested paragraph.
pub fn current_equations(p: Node) -> Vec<Node> {
    descendants(p, &mut |n| {
        if !is_local(n, "oMath") && !is_local(n, "oMathPara") {
            return false;
        }
        for a in std::iter::successors(n.parent(), |a| a.parent()) {
            if a == p {
                return true;
            }
            if is_rev_del(a) || is_local(a, "oMathPara") || is_w(a, "p") {
                return false;
            }
        }
        false
    })
}
