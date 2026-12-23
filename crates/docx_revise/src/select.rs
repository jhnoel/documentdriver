use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

/// Selection is the Options.Select of a settle narrowed to some
/// paragraphs, to one author's revisions, or to both: paragraphs, when
/// not nil, keeps the revisions that belong to one of them (Owners);
/// author, when not nil, keeps those whose w:author is *author (and a
/// table's grid change with that author's table changes). With
/// neither it returns nil, which selects every revision.
pub fn selection(
    paragraphs: Option<HashMap<Node, bool>>,
    author: Option<&str>,
) -> Option<Rc<dyn Fn(Node) -> bool>> {
    if paragraphs.is_none() && author.is_none() {
        return None;
    }
    let author = author.map(str::to_string);
    Some(Rc::new(move |n| {
        if author.as_ref().is_some_and(|a| !by_author(n, a)) {
            return false;
        }
        let Some(paragraphs) = &paragraphs else {
            return true;
        };
        owners(n).iter().any(|p| paragraphs.get(p) == Some(&true))
    }))
}

/// Owners are the paragraphs a revision element belongs to, nearest
/// first: every w:p it sits in, so that a revision in a text box belongs
/// to the text box's paragraph and to the story paragraph anchoring it
/// (where the revision listing and Settle place it). Row and cell markers
/// and table, row and cell property records belong to no paragraph (nil),
/// even in a table inside a text box: settling them changes a whole row
/// or cell. A paragraph's content wrappers, its mark's insertion or
/// deletion and the property records in its w:pPr (its section's
/// included) and runs belong to it.
pub fn owners(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    let mut at = n.parent();
    while let Some(a) = at {
        if docx_model::is_w(a, "p") {
            out.push(a);
        } else if out.is_empty() && is_any_w(a, &["tr", "tc", "tbl"]) {
            return Vec::new();
        }
        at = a.parent();
    }
    out
}

/// tableRecords are the table, row and cell revisions a table's
/// w:tblGridChange goes with.
pub(crate) static TABLE_RECORDS: &[&str] = &[
    "cellDel",
    "cellIns",
    "cellMerge",
    "tblPrChange",
    "tcPrChange",
    "trPrChange",
];

/// byAuthor reports whether revision n is author's. A w:tblGridChange
/// has no author (CT_Markup): it is the author's when its table has a
/// table, row or cell revision of theirs, so that settling those (cell
/// spans, inserted cells) settles the grid they were made against too.
pub(crate) fn by_author(n: Node, author: &str) -> bool {
    if !docx_model::is_w(n, "tblGridChange") {
        return docx_model::attr_or(n, "author") == author;
    }
    let Some(table) = ancestor(n, "tbl") else {
        return false;
    };
    first_descendant(table, &mut |d| {
        is_any_w(d, TABLE_RECORDS)
            && docx_model::attr_or(d, "author") == author
            && ancestor(d, "tbl") == Some(table)
    })
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reviser::tests::{body_of, parse, private};
    use crate::{Options, scope, settle};

    /// left settles the selected revisions of body and returns the ids of
    /// those that stay.
    fn left(body: &str, accept: bool, paras: Option<&[usize]>, author: Option<&str>) -> String {
        let x = parse(body);
        let all = docx_model::paragraphs_in(scope(&x).unwrap());
        let paras = paras.map(|at| at.iter().map(|&i| (all[i].node, true)).collect());
        settle(
            &private(&x),
            scope(&x),
            &Options {
                accept,
                select: selection(paras, author),
                ..Options::default()
            },
        )
        .unwrap();
        x.revision_elements()
            .iter()
            .map(|&n| docx_model::attr_or(n, "id").to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    // Only the selected paragraphs' revisions go, never a row or cell
    // marker in them, and the author narrows the paragraphs.
    #[test]
    fn settle_a_selection() {
        let body = r#"<w:p><w:ins w:id="1" w:author="Ann"><w:r><w:t>a</w:t></w:r></w:ins><w:del w:id="2" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del></w:p><w:tbl><w:tr><w:trPr><w:ins w:id="3" w:author="Ann"/></w:trPr><w:tc><w:tcPr><w:cellIns w:id="4" w:author="Ann"/></w:tcPr><w:p><w:ins w:id="5" w:author="Ann"><w:r><w:t>c</w:t></w:r></w:ins></w:p></w:tc></w:tr></w:tbl><w:p><w:ins w:id="6" w:author="Ann"><w:r><w:t>d</w:t></w:r></w:ins></w:p>"#;
        assert_eq!(left(body, true, Some(&[0]), None), "3,4,5,6");
        assert_eq!(left(body, true, Some(&[1]), None), "1,2,3,4,6");
        assert_eq!(left(body, true, Some(&[0]), Some("Bob")), "1,3,4,5,6");
        assert_eq!(left(body, true, None, Some("Ann")), "2");
        assert!(selection(None, None).is_none());
    }

    // Rejecting one author's formatting change of a paragraph mark keeps
    // another author's pending revision of the mark.
    #[test]
    fn rejecting_mark_formatting_keeps_the_pending_mark() {
        let x = parse(
            r#"<w:p><w:pPr><w:rPr><w:moveTo w:id="5" w:author="A"/><w:noProof/><w:rPrChange w:id="6" w:author="B"><w:rPr><w:moveTo w:id="7" w:author="A"/><w:b/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p>"#,
        );
        settle(
            &private(&x),
            scope(&x),
            &Options {
                select: selection(None, Some("B")),
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(
            body_of(&x),
            r#"<w:p><w:pPr><w:rPr><w:moveTo w:id="5" w:author="A"/><w:b/></w:rPr></w:pPr></w:p>"#
        );
    }

    // A row one author inserted and another deleted has two revisions, each
    // settled as its own author's.
    #[test]
    fn a_row_with_two_authors() {
        let body = r#"<w:tbl><w:tr><w:trPr><w:ins w:id="1" w:author="Ann"/><w:del w:id="2" w:author="Bob"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#;
        for (accept, author, want, rows) in [
            (true, "Ann", "2", 2),
            (true, "Bob", "", 1),
            (false, "Ann", "", 1),
            (false, "Bob", "1", 2),
        ] {
            let x = parse(body);
            let opt = Options {
                accept,
                select: selection(None, Some(author)),
                ..Options::default()
            };
            settle(&private(&x), scope(&x), &opt).unwrap();
            let left: Vec<String> = crate::revisions(scope(&x))
                .iter()
                .map(|&n| docx_model::attr_or(n, "id").to_string())
                .collect();
            let trs =
                docx_model::descendants(x.root().unwrap(), &mut |n| docx_model::is_w(n, "tr"));
            assert_eq!(
                (left.join(","), trs.len()),
                (want.into(), rows),
                "{accept} {author}"
            );
        }
    }

    // A w:tblGridChange has no author: it is settled with the author's cell
    // spans of its table, and not without them.
    #[test]
    fn an_author_takes_the_grid() {
        let table = |grid: &str, cell: &str, author: &str| {
            format!(
                r#"<w:tbl><w:tblGrid><w:gridCol w:w="1"/><w:tblGridChange w:id="{grid}"><w:tblGrid><w:gridCol w:w="1"/><w:gridCol w:w="1"/></w:tblGrid></w:tblGridChange></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcPrChange w:id="{cell}" w:author="{author}"><w:tcPr><w:gridSpan w:val="2"/></w:tcPr></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#
            )
        };
        let body = table("1", "2", "Ann") + &table("3", "4", "Bob") + "<w:p/>";
        assert_eq!(left(&body, false, None, Some("Ann")), "3,4");
    }
}
