use crate::*;
use ooxml_tree::Node;

/// FindSectPr returns the w:sectPr a body block (w:p or w:tbl) carries:
/// a paragraph's w:pPr/w:sectPr, else the first w:sectPr anywhere below
/// the block, else nil.
pub fn find_sect_pr(block: Node) -> Option<Node> {
    if is_w(block, "p")
        && let Some(s) = child_w(block, "pPr").and_then(|ppr| child_w(ppr, "sectPr"))
    {
        return Some(s);
    }
    let mut found = None;
    block.walk(&mut |n| {
        if found.is_none() && n != block && is_w(n, "sectPr") {
            found = Some(n);
        }
        found.is_none()
    });
    found
}

/// InsidePPr reports whether n sits in a w:pPr below paragraph p (a
/// paragraph-mark or property marker, not a content wrapper); false once
/// the walk up from n reaches p or the root.
pub fn inside_p_pr(n: Node, p: Node) -> bool {
    std::iter::successors(n.parent(), |a| a.parent())
        .take_while(|&a| a != p)
        .any(|a| is_w(a, "pPr"))
}
