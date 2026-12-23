//! The laws of comments.
use crate::laws_test::*;
use crate::testbook::{Book, NS_MAIN, Part, Sheet};
use laws::{Suite, Target};
use ooxml_ctypes as ctypes;
use std::collections::HashMap;
use std::rc::Rc;
use xlsx_ops::{CommentAdd, CommentDelete, CommentSet, at_cell};

/// THREADED_REL and THREADED_CT are the types of a threaded comments part,
/// which the ctypes table does not hold.
const THREADED_REL: &str =
    "http://schemas.microsoft.com/office/2017/10/relationships/threadedComment";
const THREADED_CT: &str = "application/vnd.ms-excel.threadedcomments+xml";
/// THREADED_NS is the namespace of the threaded comments and persons parts.
const THREADED_NS: &str = "http://schemas.microsoft.com/office/spreadsheetml/2018/threadedcomments";
/// XML_DECL starts the parts as Excel writes them.
const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// cm_note is a note shape on (row0, col0), 0-based, with id n.
pub(crate) fn cm_note(n: i64, row0: i64, col0: i64) -> String {
    format!(
        r##"<v:shape id="_x0000_s{n}" type="#_x0000_t202" style='position:absolute;
  margin-left:59.25pt;margin-top:1.5pt;width:96pt;height:55.5pt;z-index:1;
  visibility:hidden' fillcolor="#ffffe1" o:insetmode="auto">
  <v:fill color2="#ffffe1"/>
  <v:textbox style='mso-direction-alt:auto'>
   <div style='text-align:left'></div>
  </v:textbox>
  <x:ClientData ObjectType="Note">
   <x:MoveWithCells/>
   <x:SizeWithCells/>
   <x:Anchor>
    1, 15, 0, 2, 3, 15, 4, 5</x:Anchor>
   <x:AutoFill>False</x:AutoFill>
   <x:Row>{row0}</x:Row>
   <x:Column>{col0}</x:Column>
  </x:ClientData>
 </v:shape>"##
    )
}

/// CM_BUTTON is a form button shape (closedxml CommentAndButton.xlsx).
const CM_BUTTON: &str = r##"<v:shape id="_x0000_s1027" type="#_x0000_t201" style='position:absolute;
  margin-left:27.75pt;margin-top:10.5pt;width:38.25pt;height:19.5pt;z-index:2'
  fillcolor="buttonFace [67]" strokecolor="windowText [64]" o:insetmode="auto">
  <x:ClientData ObjectType="Button">
   <x:SizeWithCells/>
   <x:Anchor>
    0, 37, 0, 14, 1, 24, 2, 0</x:Anchor>
  </x:ClientData>
 </v:shape>"##;

/// cm_vml is a VML drawing with id block block holding shapes.
pub(crate) fn cm_vml(block: i64, shapes: &str) -> String {
    format!(
        r#"<xml xmlns:v="urn:schemas-microsoft-com:vml"
 xmlns:o="urn:schemas-microsoft-com:office:office"
 xmlns:x="urn:schemas-microsoft-com:office:excel">
 <o:shapelayout v:ext="edit">
  <o:idmap v:ext="edit" data="{block}"/>
 </o:shapelayout><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202"
  path="m,l,21600r21600,l21600,xe">
  <v:stroke joinstyle="miter"/>
  <v:path gradientshapeok="t" o:connecttype="rect"/>
 </v:shapetype>{shapes}</xml>"#
    )
}

/// cm_book is the comments workbook: Budget with two notes (A1 by Ada,
/// rich text; C3 by Bob, plain) and a button in its VML drawing, Other
/// without comments, Thread with a threaded comment on B2 and a note on D4
/// (the note alone in its drawing). It is modelled on Excel-authored files
/// of the corpus: the comments part on apache-poi 45544.xlsx (a bold
/// author run, then the text), the VML drawing on closedxml
/// CommentAndButton.xlsx (a note beside a form button in one drawing), and
/// the threaded comment on apache-poi 64759.xlsx (a threaded comment's
/// legacy placeholder, authored "tc={id}", beside a plain note).
pub(crate) fn cm_book() -> Book {
    let rel = |id: &str, rel_type: &str, target: &str| {
        format!(r#"<Relationship Id="{id}" Type="{rel_type}" Target="{target}"/>"#)
    };
    let part = |name: &str, content_type: &str, body: String| Part {
        name: name.into(),
        content_type: content_type.into(),
        body,
    };
    let comments = |authors: &str, list: &str| {
        format!(
            r#"{XML_DECL}<comments xmlns="{NS_MAIN}"><authors>{authors}</authors><commentList>{list}</commentList></comments>"#
        )
    };
    let budget = concat!(
        r#"<comment ref="A1" authorId="0"><text><r><rPr><b/><sz val="8"/><color indexed="81"/><rFont val="Tahoma"/><charset val="1"/></rPr><t>Ada:</t></r>"#,
        r#"<r><rPr><sz val="8"/><color indexed="81"/><rFont val="Tahoma"/><charset val="1"/></rPr><t xml:space="preserve">"#,
        "\nCheck the total</t></r></text></comment>",
        r#"<comment ref="C3" authorId="1"><text><t>Plain note</t></text></comment>"#
    );
    let thread = concat!(
        r#"<comment ref="B2" authorId="0" shapeId="0"><text><t>[Threaded comment]</t></text></comment>"#,
        r#"<comment ref="D4" authorId="1" shapeId="0"><text><t>Lone note</t></text></comment>"#
    );
    let replies = concat!(
        r#"<threadedComment ref="B2" dT="2026-01-01T00:00:00.00" personId="{P1}" id="{T1}"><text>Thread start</text></threadedComment>"#,
        r#"<threadedComment ref="B2" dT="2026-01-02T00:00:00.00" personId="{P1}" id="{T2}" parentId="{T1}"><text>A reply</text></threadedComment>"#
    );
    Book {
        sheets: vec![
            Sheet {
                name: "Budget".into(),
                dimension: "A1:C3".into(),
                rows: r#"<row r="1"><c r="A1"><v>100</v></c></row><row r="3"><c r="C3"><v>3</v></c></row>"#.into(),
                end: r#"<legacyDrawing r:id="rIdV1"/>"#.into(),
                rels: vec![rel("rIdC1", ctypes::REL_COMMENTS, "../comments1.xml"), rel("rIdV1", ctypes::REL_VML_DRAWING, "../drawings/vmlDrawing1.vml")],
                ..Default::default()
            },
            Sheet { name: "Other".into(), dimension: "A1".into(), rows: r#"<row r="1"><c r="A1"><v>5</v></c></row>"#.into(), ..Default::default() },
            Sheet {
                name: "Thread".into(),
                dimension: "B2:D4".into(),
                rows: r#"<row r="2"><c r="B2"><v>2</v></c></row>"#.into(),
                end: r#"<legacyDrawing r:id="rIdV2"/>"#.into(),
                rels: vec![
                    rel("rIdT1", THREADED_REL, "../threadedComments/threadedComment1.xml"),
                    rel("rIdC2", ctypes::REL_COMMENTS, "../comments2.xml"),
                    rel("rIdV2", ctypes::REL_VML_DRAWING, "../drawings/vmlDrawing2.vml"),
                ],
                ..Default::default()
            },
        ],
        parts: vec![
            part("xl/comments1.xml", ctypes::CT_SPREADSHEETML_COMMENTS, comments("<author>Ada</author><author>Bob</author>", budget)),
            part("xl/drawings/vmlDrawing1.vml", ctypes::CT_VML_DRAWING, cm_vml(1, &(cm_note(1025, 0, 0) + CM_BUTTON + &cm_note(1026, 2, 2)))),
            part("xl/comments2.xml", ctypes::CT_SPREADSHEETML_COMMENTS, comments("<author>tc={T1}</author><author>Cy</author>", thread)),
            part("xl/drawings/vmlDrawing2.vml", ctypes::CT_VML_DRAWING, cm_vml(2, &(cm_note(2049, 1, 1) + &cm_note(2050, 3, 3)))),
            part("xl/threadedComments/threadedComment1.xml", THREADED_CT, format!(r#"{XML_DECL}<ThreadedComments xmlns="{THREADED_NS}">{replies}</ThreadedComments>"#)),
            part(
                "xl/persons/person.xml",
                ctypes::CTMS_EXCEL_PERSON,
                format!(r#"{XML_DECL}<personList xmlns="{THREADED_NS}"><person displayName="Dee" id="{{P1}}" userId="dee" providerId="None"/></personList>"#),
            ),
        ],
        rels: vec![rel("rIdP", ctypes::REL_PERSON, "persons/person.xml")],
        ..Default::default()
    }
}

/// comment_parts returns the comments part of each worksheet of the
/// workbook at path that has one, by sheet name.
fn comment_parts(path: &str) -> gostd::Result<HashMap<String, String>> {
    let pkg = opc::open_bytes(&file_bytes(path), opc::default_limits())?;
    let mut out = HashMap::new();
    for r in xlsx_edit::new(&pkg)?.sheets() {
        if r.part.is_empty() {
            continue;
        }
        let Ok(rels) = pkg.rels(&r.part) else {
            continue;
        };
        for rel in rels.all() {
            if ctypes::is(&rel.type_, ctypes::REL_COMMENTS)
                && !rel.external()
                && let Ok(part) = rels.target_part(&rel)
            {
                out.insert(r.name.clone(), part);
            }
        }
    }
    Ok(out)
}

/// comments_suite is the comments suite: comment.set on every legacy
/// comment read shows (its value the text), varied by a new text; its part
/// is the comments part, the only part a text change writes. Its undo pair
/// adds a comment on the target's sheet at the grid's last cell and
/// deletes it, which writes nothing.
fn comments_suite() -> Suite<'static, String, LawOp> {
    Suite {
        name: "comments".into(),
        read: Box::new(|path| {
            let parts = comment_parts(path)?;
            let mut out = Vec::new();
            for e in xlsx_read::comments(&file_bytes(path), "", &Default::default())?.comments {
                if let Some(part) = parts.get(&at_cell(&e.at).sheet).filter(|_| !e.threaded) {
                    out.push((
                        Target {
                            part: part.clone(),
                            addr: e.at,
                        },
                        e.text,
                    ));
                }
            }
            Ok(out)
        }),
        show: Box::new(|v| gostd::strconv::quote(v)),
        set: Box::new(|t, v| {
            law_op(CommentSet {
                at: at_cell(&t.addr),
                text: v.clone(),
            })
        }),
        vary: Box::new(|rng, _, cur| {
            let v = format!("law {}\nline & <b>", rng.int_n(10000));
            if v == *cur { v + "+" } else { v }
        }),
        apply: Box::new(law_apply),
        refused: Box::new(|_| false),
        units: Rc::new(xlsx_edit::Units),
        owns: Box::new(|_, _| true),
        fail: Box::new(|| {
            law_op(CommentSet {
                at: at_cell("'dd no such sheet'!A1"),
                text: "x".into(),
            })
        }),
        undo: Some(Box::new(|_, t| {
            let at = at_cell(&probe_of(&at_cell(&t.addr).sheet));
            (
                law_op(CommentAdd {
                    at: at.clone(),
                    text: "law undo".into(),
                    author: "Law".into(),
                }),
                law_op(CommentDelete { at }),
            )
        })),
        sticky: None,
        budget: 4,
    }
}

/// The comments suite on the comments workbook: every law, with varied
/// texts read back, undo pairs and sequence pairs.
#[test]
fn laws_comments() {
    let rep = check_books(&comments_suite(), &[cm_book()], 51);
    let enough = rep.inverse_ok >= 3
        && rep.identity_plans == 1
        && rep.atomic_plans > 0
        && rep.sequence_pairs > 0
        && rep.undo_plans >= 3;
    assert!(enough, "laws exercised too little: {rep:?}");
}
