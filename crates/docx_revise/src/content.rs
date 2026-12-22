use crate::*;
use ooxml_tree::Node;

/// rangeMarkers keep their place, collapsed, when the content around them
/// goes: their counterpart may sit outside the removed content.
pub(crate) static RANGE_MARKERS: &[&str] = &[
    "bookmarkStart",
    "bookmarkEnd",
    "commentRangeStart",
    "commentRangeEnd",
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
    "permStart",
    "permEnd",
];

/// is_any_w reports whether n is one of the WordprocessingML elements names.
pub(crate) fn is_any_w(n: Node, names: &[&str]) -> bool {
    names.iter().any(|l| docx_model::is_w(n, l))
}

/// isRangeMarker reports whether n is one of the range markers.
pub(crate) fn is_range_marker(n: Node) -> bool {
    is_any_w(n, RANGE_MARKERS)
}

/// below reports whether some node from n up to (not including) top
/// satisfies is.
pub(crate) fn below(n: Node, top: Option<Node>, is: &mut dyn FnMut(Node) -> bool) -> bool {
    let mut at = Some(n);
    while let Some(a) = at.filter(|_| at != top) {
        if is(a) {
            return true;
        }
        at = a.parent();
    }
    false
}

/// otherStory reports whether a is a textbox story or fallback branch.
pub(crate) fn other_story(a: Node) -> bool {
    docx_model::is_w(a, "txbxContent") || docx_model::is_local(a, "Fallback")
}

impl Settler {
    /// removeContent removes n and its content without breaking what pairs
    /// with it from outside (segments.rs remove_content): range markers stay in
    /// place, comment references stay in a bare run, and a field n cuts in two
    /// loses its remaining field characters and code.
    pub(crate) fn remove_content(&self, n: Node) -> std::result::Result<(), gostd::Error> {
        let in_own_story = |d: Node| !below(d, Some(n), &mut other_story);
        let markers = docx_model::descendants(n, &mut |d| {
            is_range_marker(d)
                && in_own_story(d)
                && !below(d, Some(n), &mut |a| docx_model::is_w(a, "r"))
        });
        let refs = docx_model::descendants(n, &mut |d| {
            docx_model::is_w(d, "commentReference") && in_own_story(d)
        });
        let orphans = broken_field_parts(n);
        if n.parent().is_none() {
            return Ok(());
        }
        for m in markers {
            wrap(self.h.put_before(m, n))?;
        }
        for r in refs {
            wrap(self.h.put_before(r, n))?;
            wrap(self.h.wrap(r, r, &docx_edit::w("r"), &[]))?;
        }
        self.remove(n)?;
        for part in orphans {
            let run = part.parent().filter(|&p| docx_model::is_w(p, "r"));
            self.remove(part)?;
            if let Some(run) = run.filter(|&r| only_run_properties(r)) {
                self.remove(run)?;
            }
        }
        Ok(())
    }
}

/// onlyRunProperties reports whether a run holds only run properties.
pub(crate) fn only_run_properties(run: Node) -> bool {
    run.elements_seq().all(|c| docx_model::is_w(c, "rPr"))
}

/// brokenFieldParts returns the field characters and code outside n of the
/// fields n cuts in two (some, but not all, of their begin, separate and end
/// inside it).
pub(crate) fn broken_field_parts(n: Node) -> Vec<Node> {
    // n cuts no field when it holds none of a field's characters.
    let mut cuts = false;
    n.walk(&mut |d| {
        cuts = cuts || docx_model::is_w(d, "fldChar");
        !cuts
    });
    if !cuts {
        return Vec::new();
    }
    let story =
        ancestor_where(n, &mut |a| docx_model::is_w(a, "txbxContent")).or_else(|| root_of(n));
    let Some(story) = story else {
        return Vec::new();
    };
    let inside = |d: Node| below(d, None, &mut |a| a == n);
    #[derive(Default)]
    struct Field {
        own: Vec<Node>,
        code: Vec<Node>,
        separated: bool,
    }
    let mut fields: Vec<Field> = Vec::new();
    // The open fields, as indexes into fields.
    let mut open: Vec<usize> = Vec::new();
    story.walk(&mut |d| {
        if d == story {
            return true;
        }
        let field_char = docx_model::is_w(d, "fldChar");
        let code = docx_model::is_w(d, "instrText") || docx_model::is_w(d, "delInstrText");
        if !field_char && !code {
            return true;
        }
        if below(d, Some(story), &mut other_story) {
            return true;
        }
        for &f in &open {
            if !fields[f].separated {
                fields[f].code.push(d);
            }
        }
        if !field_char {
            return true;
        }
        match docx_model::attr_or(d, "fldCharType").as_ref() {
            "begin" => {
                open.push(fields.len());
                fields.push(Field {
                    own: vec![d],
                    ..Field::default()
                });
            }
            "separate" => {
                if let Some(&f) = open.last() {
                    let f = &mut fields[f];
                    f.code.pop();
                    f.own.push(d);
                    f.separated = true;
                }
            }
            "end" => {
                if let Some(f) = open.pop() {
                    let f = &mut fields[f];
                    if !f.separated {
                        f.code.pop();
                    }
                    f.own.push(d);
                }
            }
            _ => {}
        }
        true
    });
    let mut parts = Vec::new();
    for f in fields {
        if !f.own.iter().any(|&d| inside(d)) || f.own.iter().all(|&d| inside(d)) {
            continue;
        }
        for d in f.own.into_iter().chain(f.code) {
            if !inside(d) && !parts.contains(&d) {
                parts.push(d);
            }
        }
    }
    parts
}

/// ancestorWhere returns the nearest ancestor of n (excluding n) that is
/// satisfies, or nil.
pub(crate) fn ancestor_where(n: Node, is: &mut dyn FnMut(Node) -> bool) -> Option<Node> {
    std::iter::successors(n.parent(), |a| a.parent()).find(|&a| is(a))
}

impl Settler {
    /// undeleteLeaves turns the deleted text and field code under root back
    /// into live w:t and w:instrText (segments.rs mark_deleted_leaves), except
    /// inside text boxes. root itself is not renamed.
    pub(crate) fn undelete_leaves(&self, root: Node) -> std::result::Result<(), gostd::Error> {
        wrap(mark_leaves(&self.h, root, false))
    }
}

/// markLeaves renames the run leaves under root (root excluded) for a
/// tracked deletion (del: w:t to w:delText, w:instrText to w:delInstrText)
/// or its rejection (the reverse). A text box is its own story with its own
/// revisions, so leaves inside one are left alone.
pub(crate) fn mark_leaves(
    h: &ooxml_edit::Handle,
    root: Node,
    del: bool,
) -> std::result::Result<(), gostd::Error> {
    let names = if del {
        [("t", "delText"), ("instrText", "delInstrText")]
    } else {
        [("delText", "t"), ("delInstrText", "instrText")]
    };
    let mut leaves = Vec::new();
    root.walk(&mut |d| {
        if d == root {
            return true;
        }
        if let Some((_, to)) = names.iter().find(|(from, _)| docx_model::is_w(d, from))
            && !below(d, Some(root), &mut |a| docx_model::is_w(a, "txbxContent"))
        {
            leaves.push((d, *to));
        }
        true
    });
    for (n, to) in leaves {
        if n.parent().is_some() {
            h.rename(n, to)?;
        }
    }
    Ok(())
}
