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

/// effectiveStoryChildren returns container's children named one of names,
/// looking through content controls, custom XML and alternate content (its
/// effective branch), but never into paragraphs, tables or properties. It
/// recurses only over a tree the tokenizer built.
pub fn effective_story_children(container: Node, names: &[&str]) -> Vec<Node> {
    /// collect adds the ones under n to out.
    fn collect(n: Node, names: &[&str], out: &mut Vec<Node>) {
        for c in n.children_seq() {
            if is_any_w(c, names) {
                out.push(c);
            } else if is_local(c, "AlternateContent") {
                if let Some(b) = alternate_content_branch(c) {
                    collect(b, names, out);
                }
            } else if is_w(c, "sdt") {
                if let Some(sc) = child_w(c, "sdtContent") {
                    collect(sc, names, out);
                }
            } else if is_w(c, "sdtContent") || is_w(c, "customXml") {
                collect(c, names, out);
            }
        }
    }
    let mut out = Vec::new();
    collect(container, names, &mut out);
    out
}

/// isAnyW reports whether n is a W element named one of names.
pub(crate) fn is_any_w(n: impl Into<Option<Node>>, names: &[&str]) -> bool {
    let n = n.into();
    names.iter().any(|name| is_w(n, name))
}

/// SectPrNodes returns every w:sectPr of the body's sections in order: those
/// body blocks carry, then a final body-level one.
pub fn sect_pr_nodes(x: &XML) -> Vec<Node> {
    let Some(body) = x.body() else {
        return Vec::new();
    };
    let own = |c: Node| {
        if is_w(c, "sectPr") {
            Some(c)
        } else {
            find_sect_pr(c)
        }
    };
    effective_story_children(body, &["p", "tbl", "sectPr"])
        .into_iter()
        .filter_map(own)
        .collect()
}
