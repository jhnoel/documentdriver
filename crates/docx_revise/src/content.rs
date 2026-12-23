use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;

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
        let orphans = broken_field_parts(n);
        if n.parent().is_none() {
            return Ok(());
        }
        for m in markers {
            wrap(self.h.put_before(m, n))?;
        }
        keep_references(&self.h, n)?;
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

/// keepReferences moves the comment references in n, which is about to go,
/// just before it, each in a bare run: a comment stays until it is deleted
/// itself. References in a text box go with it.
pub(crate) fn keep_references(
    h: &ooxml_edit::Handle,
    n: Node,
) -> std::result::Result<(), gostd::Error> {
    for r in docx_model::descendants(n, &mut |d| {
        docx_model::is_w(d, "commentReference") && !below(d, Some(n), &mut other_story)
    }) {
        wrap(h.put_before(r, n))?;
        wrap(h.wrap(r, r, &docx_edit::w("r"), &[]))?;
    }
    Ok(())
}

/// onlyRunProperties reports whether a run holds only run properties.
pub(crate) fn only_run_properties(run: Node) -> bool {
    run.elements_seq().all(|c| docx_model::is_w(c, "rPr"))
}

/// brokenFieldParts returns the field characters and code outside n of the
/// fields n cuts in two (some, but not all, of their begin, separate and end
/// inside it).
pub(crate) fn broken_field_parts(n: Node) -> Vec<Node> {
    if whole_fields(n) {
        return Vec::new();
    }
    let story =
        ancestor_where(n, &mut |a| docx_model::is_w(a, "txbxContent")).or_else(|| root_of(n));
    let Some(story) = story else {
        return Vec::new();
    };
    let inside = |d: Node| below(d, None, &mut |a| a == n);
    // seq is the story's field characters and code in order. A field's code
    // runs from the one after its begin up to (not including) its separate
    // or, without one, its end; until it meets one, to the end.
    struct Field {
        own: Vec<Node>,
        from: usize,
        to: Option<usize>,
    }
    let mut seq: Vec<Node> = Vec::new();
    let mut fields: Vec<Field> = Vec::new();
    // The open fields, as indexes into fields.
    let mut open: Vec<usize> = Vec::new();
    story.walk(&mut |d| {
        if d == story {
            return true;
        }
        let field_char = docx_model::is_w(d, "fldChar");
        let code = docx_model::is_w(d, "instrText") || docx_model::is_w(d, "delInstrText");
        if (!field_char && !code) || below(d, Some(story), &mut other_story) {
            return true;
        }
        let at = seq.len();
        seq.push(d);
        if !field_char {
            return true;
        }
        let kind = docx_model::attr_or(d, "fldCharType");
        let kind: &str = kind.as_ref();
        if kind == "begin" {
            open.push(fields.len());
            fields.push(Field {
                own: vec![d],
                from: at + 1,
                to: None,
            });
        }
        if kind == "separate" || kind == "end" {
            if let Some(&f) = open.last() {
                fields[f].own.push(d);
                fields[f].to.get_or_insert(at);
            }
            if kind == "end" {
                open.pop();
            }
        }
        true
    });
    // The code of the fields n cuts, as the changes of depth along seq: the
    // code of nested fields overlaps.
    let mut depth = vec![0isize; seq.len() + 1];
    let mut broken: HashSet<Node> = HashSet::new();
    for f in fields {
        if !f.own.iter().any(|&d| inside(d)) || f.own.iter().all(|&d| inside(d)) {
            continue;
        }
        broken.extend(&f.own);
        depth[f.from] += 1;
        depth[f.to.unwrap_or(seq.len())] -= 1;
    }
    let mut cut = 0;
    seq.into_iter()
        .zip(depth)
        .filter_map(|(d, change)| {
            cut += change;
            ((cut > 0 || broken.contains(&d)) && !inside(d)).then_some(d)
        })
        .collect()
}

/// wholeFields reports whether each field character in n belongs to a field
/// that begins and ends in n, or there is none: n cuts no field then.
fn whole_fields(n: Node) -> bool {
    let (mut depth, mut whole) = (0, true);
    n.walk(&mut |d| {
        if !whole || other_story(d) {
            return false;
        }
        if docx_model::is_w(d, "fldChar") {
            match docx_model::attr_or(d, "fldCharType").as_ref() {
                "begin" => depth += 1,
                "separate" => whole = depth > 0,
                "end" => {
                    depth -= 1;
                    whole = depth >= 0;
                }
                _ => {}
            }
        }
        whole
    });
    whole && depth == 0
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
/// revisions, so leaves inside one are left alone; so are those of a
/// deletion in the rejected one, which is pending until it is settled.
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
        if !del && docx_model::is_rev_del(d) {
            return false;
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reviser::tests::{body_of, parse, private};

    // The parts of nested fields that one deletion cuts are each listed
    // once, at a cost linear in the number of fields.
    #[test]
    fn broken_parts_of_deeply_nested_fields() {
        let n = 50_000;
        let x = parse(&format!(
            r#"<w:p>{}<w:del w:id="1"><w:r>{}</w:r></w:del></w:p>"#,
            r#"<w:r><w:fldChar w:fldCharType="begin"/><w:instrText>IF</w:instrText></w:r>"#
                .repeat(n),
            r#"<w:fldChar w:fldCharType="end"/>"#.repeat(n)
        ));
        let del =
            docx_model::descendants(x.body().unwrap(), &mut |d| docx_model::is_w(d, "del"))[0];
        assert_eq!(broken_field_parts(del).len(), 2 * n);
    }

    // Rejecting a deletion leaves another author's deletion in it pending,
    // its text still deleted text.
    #[test]
    fn reject_nested_deletion() {
        let x = parse(
            r#"<w:p><w:del w:id="1" w:author="Ann"><w:r><w:delText>a</w:delText></w:r><w:del w:id="2" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del><w:ins w:id="3" w:author="Bob"><w:r><w:t>c</w:t></w:r><w:del w:id="4" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del></w:ins></w:del></w:p>"#,
        );
        crate::settle(
            &private(&x),
            crate::scope(&x),
            &Options {
                select: Some(std::rc::Rc::new(|n| {
                    docx_model::attr_or(n, "author") == "Ann"
                })),
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(
            body_of(&x),
            r#"<w:p><w:r><w:t>a</w:t></w:r><w:del w:id="2" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del><w:ins w:id="3" w:author="Bob"><w:r><w:t>c</w:t></w:r><w:del w:id="4" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del></w:ins></w:p>"#
        );
    }

    // Deleting the marks of paragraphs the author inserted joins each
    // without a walk over the story around it.
    #[test]
    fn delete_many_own_marks() {
        let n = 5_000;
        let x = parse(
            &r#"<w:p><w:pPr><w:rPr><w:ins w:id="1" w:author="Ann"/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p/>"#
                .repeat(n),
        );
        let (h, r) = (private(&x), crate::reviser::tests::ann(crate::Mode::Track));
        let body = x.body().unwrap();
        for p in docx_model::paragraphs_in(body) {
            if docx_model::paragraph_mark_ins(p.node).is_some() {
                r.mark_paragraph(&h, p.node, "del").unwrap();
            }
        }
        assert_eq!(docx_model::paragraphs_in(body).len(), n);
    }
}
