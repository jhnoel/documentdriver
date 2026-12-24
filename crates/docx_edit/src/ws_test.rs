//! Tests of the workspace over small packages.
use crate::*;
use docx_model::attr_or;
use ooxml_ctypes as ctypes;
use ooxml_tree::Node;
use std::rc::Rc;

/// NS are the namespace declarations the test parts use.
const NS: &str = r#" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml""#;

/// DOC is the main document part's name.
const DOC: &str = "/word/document.xml";

/// rels is a relationships part of (id, type, target).
fn rels(list: &[(&str, &str, &str)]) -> String {
    let list: String = list
        .iter()
        .map(|(id, typ, target)| {
            format!(r#"<Relationship Id="{id}" Type="{typ}" Target="{target}"/>"#)
        })
        .collect();
    format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{list}</Relationships>"#
    )
}

/// open is a workspace over a document of body, whose relationships are
/// list, with the parts given by name.
fn open(body: &str, list: &[(&str, &str, &str)], parts: &[(&str, String)]) -> Rc<Workspace> {
    let member = |name: &str, body: String| opc::ZipMember {
        name: name.into(),
        body,
    };
    let mut members = vec![
        member(
            "[Content_Types].xml",
            format!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{}"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="{DOC}" ContentType="{}"/></Types>"#,
                ctypes::CT_PACKAGE_RELATIONSHIPS,
                ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN
            ),
        ),
        member(
            "_rels/.rels",
            rels(&[("rId1", ctypes::REL_OFFICE_DOCUMENT, "word/document.xml")]),
        ),
        member("word/_rels/document.xml.rels", rels(list)),
        member(
            "word/document.xml",
            format!("<w:document{NS}><w:body>{body}</w:body></w:document>"),
        ),
    ];
    for (name, body) in parts {
        members.push(member(name, body.clone()));
    }
    let zip = opc::build_zip(&members).unwrap();
    let pkg = opc::open_bytes(&zip, opc::default_limits()).unwrap();
    new(&pkg, Options::default()).unwrap()
}

/// ids are the id and paraId of each child of part's root, by a space.
fn ids(ws: &Workspace, part: &str) -> String {
    let root = ws.tree(part).unwrap().root().unwrap();
    let id = |e: Node| format!("{}{}", attr_or(e, "id"), attr_or(e, "paraId"));
    root.elements_seq().map(id).collect::<Vec<_>>().join(" ")
}

/// comment is a w:comment whose paragraph has id para.
fn comment(id: &str, para: &str) -> String {
    format!(r#"<w:comment w:id="{id}"><w:p w14:paraId="{para}"/></w:comment>"#)
}

/// commentEx is a part of w15:commentEx records (paraId, parent).
fn comments_ex(list: &[(&str, &str)]) -> String {
    let list: String = list
        .iter()
        .map(|(para, parent)| {
            format!(
                r#"<w15:commentEx w15:paraId="{para}"{}/>"#,
                parent_attr(parent)
            )
        })
        .collect();
    format!(
        r#"<w15:commentsEx xmlns:w15="{}">{list}</w15:commentsEx>"#,
        w15().uris[0]
    )
}

/// A new definition takes no id the document uses without one: the
/// content that names it would become the new list's, comment's, note's or
/// link's.
#[test]
fn new_ids_pass_over_used_ones() {
    let ws = open(
        r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr></w:p><w:p><w:commentRangeStart w:id="0"/><w:r><w:commentReference w:id="0"/><w:footnoteReference w:id="1"/><w:endnoteReference w:id="2"/></w:r><w:hyperlink r:id="rId2"/><w:hyperlink r:id="rId3"/><w:bookmarkStart w:id="1" w:name="rId4"/></w:p>"#,
        &[
            ("rIdN", ctypes::REL_NUMBERING, "numbering.xml"),
            ("rIdS", ctypes::REL_STYLES, "styles.xml"),
            ("rIdF", ctypes::REL_FOOTNOTES, "footnotes.xml"),
            ("rIdE", ctypes::REL_ENDNOTES, "endnotes.xml"),
        ],
        &[
            (
                "word/numbering.xml",
                format!(
                    r#"<w:numbering{NS}><w:abstractNum w:abstractNumId="3"/><w:num w:numId="2"><w:abstractNumId w:val="4"/></w:num></w:numbering>"#
                ),
            ),
            (
                "word/styles.xml",
                format!(
                    r#"<w:styles{NS}><w:style><w:pPr><w:numPr><w:numId w:val="3"/></w:numPr></w:pPr></w:style></w:styles>"#
                ),
            ),
            ("word/footnotes.xml", format!("<w:footnotes{NS}/>")),
            (
                "word/endnotes.xml",
                format!(r#"<w:endnotes{NS}><w:endnote w:id="1"/></w:endnotes>"#),
            ),
        ],
    );
    assert_eq!(ws.num_id("/word/numbering.xml").unwrap(), "4"); // list 3 is a style's
    assert_eq!(ws.abstract_num_id("/word/numbering.xml").unwrap(), "5"); // list 2 names 4
    assert_eq!(ws.comment_id().unwrap(), "1");
    for (rel, part, want) in [
        (ctypes::REL_FOOTNOTES, "/word/footnotes.xml", 2),
        (ctypes::REL_ENDNOTES, "/word/endnotes.xml", 3),
    ] {
        let mut ids = ws.note_ids(rel, part).unwrap();
        assert_eq!([ids.next_id(), ids.next_id()], [want, want + 1], "{part}");
    }
    let rels = ws.package().rels(DOC).unwrap();
    let got = ["https://a.example/", "https://b.example/"]
        .map(|target| rels.add(ctypes::REL_HYPERLINK, target, true).unwrap());
    assert_eq!(got, ["rId1", "rId4"]);
}

/// An id the plan names is taken once, and not when it is below the part's
/// next one or used without a definition.
#[test]
fn claimed_ids() {
    let ws = open(
        r#"<w:p><w:pPr><w:numPr><w:numId w:val="7"/></w:numPr></w:pPr></w:p>"#,
        &[("rId1", ctypes::REL_NUMBERING, "numbering.xml")],
        &[(
            "word/numbering.xml",
            format!(r#"<w:numbering{NS}><w:num w:numId="3"/></w:numbering>"#),
        )],
    );
    let mut ids = ws.num_ids("/word/numbering.xml").unwrap();
    assert_eq!(
        [ids.claim(3), ids.claim(5), ids.claim(5), ids.claim(7)],
        [false, true, false, false]
    );
    assert_eq!([ids.next_id(), ids.next_id()], [4, 6]);
}

/// Deleting a comment leaves another one whose last paragraph has the same
/// paragraph id, with its records, and still takes the replies.
#[test]
fn shared_comment_para_id() {
    let ws = open(
        "<w:p/>",
        &[
            ("rId1", ctypes::REL_COMMENTS, "comments.xml"),
            (
                "rId2",
                ctypes::REL_COMMENTS_EXTENDED,
                "commentsExtended.xml",
            ),
        ],
        &[
            (
                "word/comments.xml",
                format!(
                    "<w:comments{NS}>{}{}{}</w:comments>",
                    comment("0", "0000000A"),
                    comment("1", "0000000a"),
                    comment("2", "0000000B")
                ),
            ),
            (
                "word/commentsExtended.xml",
                comments_ex(&[("0000000A", ""), ("0000000B", "0000000A")]),
            ),
        ],
    );
    let root = ws.comment("0").unwrap().unwrap();
    let thread = ws.comment_thread(&root).unwrap();
    let got: Vec<&str> = thread.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(got, ["0", "2"]);
    ws.remove_comments(&thread).unwrap();
    assert_eq!(ids(&ws, "/word/comments.xml"), "1");
    assert_eq!(ids(&ws, "/word/commentsExtended.xml"), "0000000A");
}

/// A note whose last reference goes takes the comments anchored in it,
/// with their replies, and leaves one the main document references too.
#[test]
fn removed_note_takes_its_comments() {
    let reference = |id: &str| format!(r#"<w:r><w:commentReference w:id="{id}"/></w:r>"#);
    let ws = open(
        &format!(
            r#"<w:p><w:r><w:footnoteReference w:id="1"/></w:r></w:p><w:p>{}</w:p>"#,
            reference("1")
        ),
        &[
            ("rId1", ctypes::REL_FOOTNOTES, "footnotes.xml"),
            ("rId2", ctypes::REL_COMMENTS, "comments.xml"),
            (
                "rId3",
                ctypes::REL_COMMENTS_EXTENDED,
                "commentsExtended.xml",
            ),
        ],
        &[
            (
                "word/footnotes.xml",
                format!(
                    r#"<w:footnotes{NS}><w:footnote w:id="1"><w:p>{}{}</w:p></w:footnote></w:footnotes>"#,
                    reference("0"),
                    reference("1")
                ),
            ),
            (
                "word/comments.xml",
                format!(
                    "<w:comments{NS}>{}{}{}{}</w:comments>",
                    comment("0", "0000000A"),
                    comment("1", "0000000B"),
                    comment("2", "0000000C"),
                    comment("3", "0000000D")
                ),
            ),
            (
                "word/commentsExtended.xml",
                comments_ex(&[("0000000A", ""), ("0000000C", "0000000A")]),
            ),
        ],
    );
    let root = ws.tree(DOC).unwrap().root().unwrap();
    let body = root.first_element().unwrap();
    let p = body.first_element().unwrap();
    let run = p.first_element().unwrap();
    ws.target(DOC, "p", p).remove_node(run).unwrap();
    ws.drop_unreferenced_notes().unwrap();
    assert_eq!(ids(&ws, "/word/footnotes.xml"), "");
    assert_eq!(ids(&ws, "/word/comments.xml"), "1 3");
    assert_eq!(ids(&ws, "/word/commentsExtended.xml"), "");
    ws.verify().unwrap();
}

/// New ids stay in the 32-bit signed range: a larger id in the part does
/// not count, and after the largest come the smallest unused ones.
#[test]
fn ids_stay_in_range() {
    for (defined, want) in [
        ("7", [8, 9, 10]),
        ("7 2147483648 18446744073709551615", [8, 9, 10]),
        ("2 2147483646", [2147483647, 1, 3]),
        ("1 2147483647", [2, 3, 4]),
    ] {
        let nums: String = defined
            .split(' ')
            .map(|id| format!(r#"<w:num w:numId="{id}"/>"#))
            .collect();
        let ws = open(
            "<w:p/>",
            &[("rId1", ctypes::REL_NUMBERING, "numbering.xml")],
            &[(
                "word/numbering.xml",
                format!("<w:numbering{NS}>{nums}</w:numbering>"),
            )],
        );
        let mut ids = ws.num_ids("/word/numbering.xml").unwrap();
        assert_eq!([(); 3].map(|()| ids.next_id()), want, "beside {defined}");
    }
}

/// A comments part that is not one, and a relationship to a comment part
/// the package lacks, are named as unreadable before anything changes.
#[test]
fn unreadable_comment_parts() {
    let comments = ("rId1", ctypes::REL_COMMENTS, "comments.xml");
    let part = |body: String| vec![("word/comments.xml", body)];
    for (rels, parts, want) in [
        (
            vec![comments],
            part(format!("<w:styles{NS}/>")),
            "word/comments.xml has no w:comments root",
        ),
        (
            vec![("rId1", ctypes::REL_COMMENTS, "c.xml")],
            vec![],
            "word/c.xml is missing, though the main document's relationships name it",
        ),
        (
            vec![("rId2", ctypes::REL_COMMENTS_EXTENDED, "comments.xml")],
            part(format!("<w:document{NS}/>")),
            "word/comments.xml has no commentsEx root",
        ),
        (
            vec![comments, ("rId2", ctypes::REL_COMMENTS_EXTENDED, "x.xml")],
            part(format!("<w:comments{NS}/>")),
            "word/x.xml is missing, though the main document's relationships name it",
        ),
    ] {
        let ws = open("<w:p/>", &rels, &parts);
        let err = ws.ensure_comment_parts().unwrap_err();
        assert!(err.find::<UnreadablePartError>().is_some());
        assert!(err.to_string().ends_with(want), "{err}, want {want}");
        assert!(ws.package().changed_parts().unwrap().is_empty());
    }
}

/// Paragraph ids for comments come from one scan of the package, and
/// after drop_para_ids from a new one, which passes over the ids the
/// document had when it opened.
#[test]
fn comment_para_ids_scan_once() {
    let ws = open(
        r#"<w:p w14:paraId="00000005"/>"#,
        &[("rId1", ctypes::REL_COMMENTS, "comments.xml")],
        &[(
            "word/comments.xml",
            format!("<w:comments{NS}>{}</w:comments>", comment("0", "00000010")),
        )],
    );
    let id = || ws.comment_para_id().unwrap();
    assert_eq!([id(), id()], ["00000011", "00000012"]);
    let c = ws.comment("0").unwrap().unwrap();
    ws.remove_comments(&[c]).unwrap();
    assert_eq!(id(), "00000013");
    ws.drop_para_ids();
    assert_eq!(id(), "00000011");
}
