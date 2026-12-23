use crate::*;
use ooxml_tree::Node;
use pptx_derive::{DML, PML, child, is};

/// PictureFallback reports whether another mc:AlternateContent version of
/// the object is a picture of its text, for programs that cannot show its
/// equations: PowerPoint fills the fallback shape, or the table cell, with
/// the picture and leaves its text one transparent space. The text
/// operations leave such a version alone, so after an edit its picture
/// shows the text as it was.
pub fn picture_fallback(o: &dyn Object) -> bool {
    picture_branches(o).contains(&true)
}

/// pictureBranches reports, for each branch of the object, whether it is a
/// picture of the projected branch's text: that text holds an equation, and
/// the branch is a picture, or filled with one, and shows no text itself.
pub(crate) fn picture_branches(o: &dyn Object) -> Vec<bool> {
    let n = o.branches();
    let held = n > 1 && !held_in(o.text_body(0)).eqs.is_empty() && !pictured(o, 0);
    (0..n)
        .map(|i| held && i > 0 && pictured(o, i) && blank(o.text_body(i)))
        .collect()
}

/// pictured reports whether branch i of the object is a picture (p:pic), or
/// a shape or table cell with a picture fill of its own.
fn pictured(o: &dyn Object, i: i64) -> bool {
    let Some(body) = o.text_body(i) else {
        return is(o.elem(i), PML, "pic");
    };
    body.parent()
        .and_then(|e| child(e, PML, "spPr").or_else(|| child(e, DML, "tcPr")))
        .is_some_and(|props| child(props, DML, "blipFill").is_some())
}

/// blank reports whether a text body (or none) holds nothing but spaces.
fn blank(body: Option<Node>) -> bool {
    body.is_none_or(|body| {
        read_body(body)
            .paras
            .iter()
            .flat_map(|p| &p.runs)
            .all(|r| !r.held() && r.text.trim().is_empty())
    })
}
