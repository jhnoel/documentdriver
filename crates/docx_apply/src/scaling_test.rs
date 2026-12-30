//! The scaling gate of docx: read, find and each operation cost at most
//! linearly more on a document of four times the paragraphs, in memory and,
//! with LAWS_TIME_VERDICT=1, in time.
use crate::boxcopies_test::{para, two_copies};
use crate::laws_test::{view_opt, write_docx};
use crate::*;
use gostd::Result;
use laws::{DIRECT, Setup, TRACK, TempDir};
use ooxml_ctypes as ctypes;
use std::fmt::Write as _;

/// W is the declaration of the w namespace, W14 of w14's.
const W: &str = r#" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
const W14: &str = r#" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml""#;
const IGNORABLE: &str =
    r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14""#;

/// check runs both scaling checks of name; test is the calling test.
fn check(test: &str, name: &str, setup: Setup) {
    let test = format!("scaling_test::{test}");
    laws::scales(&test, name, setup);
    laws::time_scales(&test, name, setup);
}

/// types is the content types part, overrides beside the main document's.
fn types(overrides: &[(&str, &str)]) -> String {
    let mut s = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{}"/><Default Extension="xml" ContentType="application/xml"/>"#,
        ctypes::CT_PACKAGE_RELATIONSHIPS
    );
    for (part, ct) in [("document", ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN)]
        .iter()
        .chain(overrides)
    {
        write!(
            s,
            r#"<Override PartName="/word/{part}.xml" ContentType="{ct}"/>"#
        )
        .unwrap();
    }
    s + "</Types>"
}

/// rels is a relationships part holding items.
fn rels(items: &str) -> String {
    format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{items}</Relationships>"#
    )
}

/// rel is one relationship.
fn rel(id: &str, kind: &str, target: &str, mode: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{kind}" Target="{target}"{mode}/>"#)
}

/// package writes parts to doc.docx in a new directory.
fn package(parts: &[(&str, String)]) -> (TempDir, String) {
    let members: Vec<opc::ZipMember> = parts
        .iter()
        .map(|(name, body)| opc::ZipMember {
            name: name.to_string(),
            body: format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>{body}"),
        })
        .collect();
    let dir = TempDir::new();
    let path = dir.file("doc.docx");
    std::fs::write(&path, opc::build_zip(&members).unwrap()).unwrap();
    (dir, path)
}

/// docx writes a document of body whose root declares ns.
fn docx(ns: &str, body: &str) -> (TempDir, String) {
    package(&[
        ("[Content_Types].xml", types(&[])),
        (
            "_rels/.rels",
            rels(&rel(
                "rId1",
                ctypes::REL_OFFICE_DOCUMENT,
                "word/document.xml",
                "",
            )),
        ),
        (
            "word/document.xml",
            format!("<w:document{ns}><w:body>{body}<w:sectPr/></w:body></w:document>"),
        ),
    ])
}

/// large_body is n paragraphs of two runs, an insertion in every tenth and
/// a table after every hundredth.
fn large_body(n: usize) -> String {
    let mut b = String::new();
    for i in 1..=n {
        write!(b, r#"<w:p w14:paraId="{i:08X}"><w:pPr><w:spacing w:after="120"/><w:jc w:val="both"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Paragraph {i} opens </w:t></w:r><w:r><w:t>with some ordinary text that runs on for a while.</w:t></w:r>"#).unwrap();
        if i % 10 == 0 {
            write!(b, r#"<w:ins w:id="{i}" w:author="Bob" w:date="2020-01-01T00:00:00Z"><w:r><w:t> Inserted.</w:t></w:r></w:ins>"#).unwrap();
        }
        b += "</w:p>";
        if i % 100 == 0 {
            b += r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#;
            for r in 0..2 {
                b += "<w:tr>";
                for c in 0..2 {
                    write!(b, r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p w14:paraId="{:08X}"><w:r><w:t>cell</w:t></w:r></w:p></w:tc>"#, 0x1000_0000 + i * 4 + r * 2 + c).unwrap();
                }
                b += "</w:tr>";
            }
            b += "</w:tbl>";
        }
    }
    b
}

/// large is the large document of n paragraphs.
fn large(n: usize) -> (TempDir, String) {
    docx(&[W, W14, IGNORABLE].concat(), &large_body(n))
}

/// base is the hash a plan names the document at path by.
fn base(path: &str) -> String {
    docx_read::source_hash(&std::fs::read(path).unwrap())
}

/// NOTHING is what a plan that leaves the document as it was changes.
const NOTHING: &str = "nothing";

/// applying is the operation to measure: the plan ops on the document doc,
/// committed to another file. want is a part it must change, "" for any and
/// NOTHING for a plan whose operations undo each other.
fn applying(
    doc: (TempDir, String),
    mode: &str,
    ops: &str,
    want: &'static str,
) -> Result<Box<dyn Fn() -> Result<()>>> {
    let text = format!(
        r#"{{"base":"{}","author":"Ann","change_mode":"{mode}","ops":[{ops}]}}"#,
        base(&doc.1)
    );
    let out = doc.0.file("out.docx");
    Ok(Box::new(move || {
        let doc = &doc; // all of it: its directory goes when it does
        let (plan, errs) = docx_ops::parse_plan(text.as_bytes());
        let plan = plan.ok_or_else(|| gostd::errorf!("{}", errs))?;
        let r = run(
            &doc.1,
            plan,
            &Options {
                commit: true,
                out: out.clone(),
                now: "2026-01-01T00:00:00Z".into(),
                view: view_opt(),
                ..Default::default()
            },
        )?;
        let changed = match want {
            NOTHING => r.parts.is_empty(),
            "" => !r.parts.is_empty(),
            want => r.parts.iter().any(|p| p == want),
        };
        if r.outcome != COMMITTED || !changed {
            return Err(gostd::errorf!(
                "{} {:?}: {:?}",
                r.outcome,
                r.parts,
                r.diagnostic
            ));
        }
        Ok(())
    }))
}

#[test]
fn reads() {
    let opt = || docx_read::Options {
        equation: view_opt().equation,
        ..Default::default()
    };
    let input = |n| std::fs::read(large(n).1).unwrap();
    check("reads", "docx read", &|n| {
        let b = input(n);
        Ok(Box::new(move || {
            docx_read::read(&b, "document", "", &opt()).map(drop)
        }))
    });
    // Half of the paragraphs, so that the cut grows with the document. The
    // setup does not read the document: the run would reuse the memory
    // that read freed, and its peak would not show it.
    check("reads", "docx read --limit", &|n| {
        let b = input(n);
        Ok(Box::new(move || {
            let mut res = docx_read::read(&b, "document", "", &opt())?;
            let half = docx_view::Window {
                offset: 1,
                count: n / 2,
            };
            docx_read::page(&mut res, "document", half);
            assert!(res.value.contains_key("truncated"), "nothing was cut");
            Ok(())
        }))
    });
    check("reads", "docx find", &|n| {
        let b = input(n);
        Ok(Box::new(move || {
            docx_read::find(
                &b,
                &docx_read::FindRequest {
                    query: "ordinary text".into(),
                    ..Default::default()
                },
                &opt(),
            )
            .map(drop)
        }))
    });
}

/// find with every match in one paragraph beside a field, in one text
/// element, one run or a run each.
#[test]
fn find_many_matches() {
    let shapes: [(&str, fn(usize) -> String); 3] = [
        ("one text", |n| {
            format!("<w:r><w:t>{}</w:t></w:r>", "ab cd ".repeat(n))
        }),
        ("one run", |n| {
            format!("<w:r>{}</w:r>", "<w:t>ab cd</w:t><w:tab/>".repeat(n))
        }),
        ("many runs", |n| "<w:r><w:t>ab cd</w:t></w:r>".repeat(n)),
    ];
    for (name, content) in shapes {
        check("find_many_matches", &format!("docx find, {name}"), &|n| {
            let field = r#"<w:fldSimple w:instr="PAGE"><w:r><w:t>9</w:t></w:r></w:fldSimple>"#;
            let doc = write_docx(&format!(
                r#"<w:p w14:paraId="0000000A">{}{field}</w:p>"#,
                content(n * 20)
            ));
            let b = std::fs::read(&doc.1).unwrap();
            Ok(Box::new(move || {
                let req = docx_read::FindRequest {
                    query: "cd".into(),
                    ..Default::default()
                };
                docx_read::find(&b, &req, &Default::default()).map(drop)
            }))
        });
    }
}

/// The operations on the large document. MID is the paragraph in its
/// middle, NEXT the one after it (the middle one holds Bob's insertion,
/// which paragraph.replace refuses), NUM the middle one's number and TABLE
/// the table after it.
#[test]
fn operations() {
    const COMMENT: &str = r#"{"op":"comment.add","at":"MID","text":"A comment."},"#;
    let direct = ["document.set_even_odd_headers"];
    for (name, before, fields) in [
        ("paragraph.format", "", r#""at":"MID","alignment":"center""#),
        (
            "paragraph.insert",
            "",
            r#""at":"MID","position":"after","html":"<b>new</b> text""#,
        ),
        ("paragraph.delete", "", r#""at":["MID"]"#),
        (
            "paragraph.split",
            "",
            r#""at":"MID","select":"ordinary","position":"before""#,
        ),
        ("paragraph.join", "", r#""at":"NEXT""#),
        (
            "paragraph.replace",
            "",
            r#""at":"NEXT","html":"new <i>text</i>""#,
        ),
        (
            "header.set",
            "",
            r#""at":"section:1","html":"<p>Header <b>text</b></p>""#,
        ),
        ("list.set", "", r#""at":["MID"],"format":"bullet""#),
        (
            "cell.format",
            "",
            r##""at":"TABLE/row:1/cell:1","fill":"#ABCDEF""##,
        ),
        (
            "text.replace",
            "",
            r#""at":"MID","select":"ordinary text","with":"plain words""#,
        ),
        (
            "text.replace",
            "",
            r#""at":"document","select":"ordinary","with":"plain","all":true"#,
        ),
        (
            "text.revise",
            "",
            r#""all":true,"within":"Paragraph NUM opens","edits":[{"select":"opens","with":"starts"}]"#,
        ),
        (
            "text.format",
            "",
            r#""at":"MID","select":"ordinary","italic":true"#,
        ),
        (
            "bookmark.add",
            "",
            r#""at":"MID","name":"Middle","select":"ordinary""#,
        ),
        ("section.set_margins", "", r#""top":36,"left":90"#),
        (
            "section.set_layout",
            "",
            r#""orientation":"landscape","columns":2"#,
        ),
        ("section.set_first_page", "", r#""enabled":true"#),
        (
            "document.set_even_odd_headers",
            "",
            r#""even_and_odd":true"#,
        ),
        ("revision.convert_to_formatting", "", r#""all":true"#),
        ("revision.accept", "", r#""all":true,"author":"Bob""#),
        ("revision.reject", "", r#""at":["MID"]"#),
        (
            "comment.add",
            "",
            r#""at":"MID","select":"ordinary","to":"NEXT","to_select":"text","text":"c""#,
        ),
        (
            "comment.reply",
            COMMENT,
            r#""at":"comment:0","text":"reply""#,
        ),
        (
            "comment.set_status",
            COMMENT,
            r#""at":"comment:0","status":"resolved""#,
        ),
        ("comment.delete", COMMENT, r#""at":"comment:0""#),
    ] {
        check("operations", &format!("docx apply {name}"), &|n| {
            let mid = n / 2;
            let ops = format!(r#"{before}{{"op":"{name}",{fields}}}"#)
                .replace("MID", &format!("{mid:08X}"))
                .replace("NEXT", &format!("{:08X}", mid + 1))
                .replace("NUM", &mid.to_string())
                .replace("TABLE", &format!("table:{}", mid / 100));
            let want = if name == "comment.delete" {
                NOTHING
            } else {
                ""
            };
            applying(
                large(n),
                if direct.contains(&name) {
                    DIRECT
                } else {
                    TRACK
                },
                &ops,
                want,
            )
        });
    }
}

/// A revision of every paragraph costs in proportion to their number:
/// neither finding nor settling one paragraph's edits goes through them all.
#[test]
fn revisions() {
    check(
        "revisions",
        "docx apply text.revise, every paragraph",
        &|n| {
            applying(
                large(n),
                TRACK,
                r#"{"op":"text.revise","all":true,"edits":[{"select":"ordinary","with":"plain","all":true}]}"#,
                "",
            )
        },
    );
}

/// Read, and an edit of every text box, cost in proportion to the number
/// of boxes.
#[test]
fn text_boxes() {
    let boxes = |n: usize| {
        let mut b = String::new();
        for i in 0..n {
            let p = para(&format!("{:08X}", 2 * i + 2), "at it", "");
            b += &para(
                &format!("{:08X}", 2 * i + 1),
                "host",
                &two_copies(i + 1, &p, &p),
            );
        }
        docx(&format!("{W}{W14}{IGNORABLE}"), &b)
    };
    check("text_boxes", "docx read, text boxes", &|n| {
        let b = std::fs::read(boxes(n).1).unwrap();
        let opt = docx_read::Options {
            equation: view_opt().equation,
            ..Default::default()
        };
        Ok(Box::new(move || {
            docx_read::read(&b, "document", "", &opt).map(drop)
        }))
    });
    check("text_boxes", "docx apply text.revise, text boxes", &|n| {
        applying(
            boxes(n),
            DIRECT,
            r#"{"op":"text.revise","all":true,"edits":[{"select":"t","with":"T","all":true}]}"#,
            "",
        )
    });
}

/// Edits of one paragraph cost in proportion to their number: neither making
/// one nor settling it reads the paragraph again, be its text one run or
/// many, in a hyperlink or not.
#[test]
fn revisions_of_one_paragraph() {
    let run = "<w:r><w:t>old</w:t></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>";
    for (name, mode, open, one, close) in [
        ("one run", TRACK, "<w:r><w:t>", "old ", "end</w:t></w:r>"),
        ("many runs", DIRECT, "", run, ""),
        (
            "one run of texts and tabs",
            DIRECT,
            "<w:r>",
            "<w:t>old</w:t><w:tab/>",
            "</w:r>",
        ),
        (
            "a hyperlink",
            TRACK,
            "<w:hyperlink w:anchor=\"a\">",
            run,
            "</w:hyperlink>",
        ),
    ] {
        let name = format!("docx apply text.revise, one paragraph, {name}");
        check("revisions_of_one_paragraph", &name, &|n| {
            applying(
                docx(W, &format!("<w:p>{open}{}{close}</w:p>", one.repeat(n))),
                mode,
                r#"{"op":"text.revise","all":true,"edits":[{"select":"old","with":"new","all":true}]}"#,
                "",
            )
        });
    }
}

/// Splitting a paragraph costs in proportion to its content, and so do many
/// splits of one paragraph when its content is long.
#[test]
fn split_one_paragraph() {
    let run = "<w:r><w:t>old</w:t></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>";
    for (name, open, close) in [
        ("runs", "", ""),
        (
            "a hyperlink",
            "<w:hyperlink w:anchor=\"a\">",
            "</w:hyperlink>",
        ),
    ] {
        let name = format!("docx apply paragraph.split, one paragraph, {name}");
        check("split_one_paragraph", &name, &|n| {
            let half = run.repeat(n / 2);
            applying(
                docx(
                    &[W, W14, IGNORABLE].concat(),
                    &format!(
                        r#"<w:p w14:paraId="0000000A">{open}{half}<w:r><w:t>here</w:t></w:r>{half}{close}</w:p>"#
                    ),
                ),
                TRACK,
                r#"{"op":"paragraph.split","at":"0000000A","select":"here","position":"before"}"#,
                "",
            )
        });
    }
}

/// The exact redline of a paragraph costs in proportion to its content: its
/// edits, or what parts its text (bookmarks) or does not (proofing marks).
#[test]
fn exact_redline() {
    let revise = r#"{"op":"text.revise","redline":"exact","all":true,"edits":[{"select":"old","with":"new old","all":true}]}"#;
    let one = "<w:r><w:t xml:space=\"preserve\">a </w:t></w:r>";
    for (name, between) in [
        (
            "bookmarks",
            "<w:bookmarkStart w:id=\"N\" w:name=\"bN\"/><w:bookmarkEnd w:id=\"N\"/>",
        ),
        ("proofing marks", "<w:proofErr w:type=\"spellStart\"/>"),
    ] {
        let name = format!("docx apply paragraph.replace exact over n {name}");
        check("exact_redline", &name, &|n| {
            let units: String = (1..=n)
                .map(|i| one.to_string() + &between.replace('N', &i.to_string()))
                .collect();
            applying(
                docx(
                    &[W, W14, IGNORABLE].concat(),
                    &format!(
                        r#"<w:p w14:paraId="00000001">{units}<w:r><w:t>end</w:t></w:r></w:p>"#
                    ),
                ),
                TRACK,
                &format!(
                    r#"{{"op":"paragraph.replace","redline":"exact","at":"00000001","html":"{}done"}}"#,
                    "a ".repeat(n)
                ),
                "",
            )
        });
    }
    check(
        "exact_redline",
        "docx apply text.revise exact, one paragraph",
        &|n| {
            applying(
                docx(
                    W,
                    &format!(
                        "<w:p><w:r><w:t>{}end</w:t></w:r></w:p>",
                        "old text ".repeat(n)
                    ),
                ),
                TRACK,
                revise,
                "",
            )
        },
    );
}

/// A plan costs what its operations do, not the document once for each.
#[test]
fn bulk() {
    let at = |n: usize| {
        (0..n / 50)
            .map(|k| format!(r#""{:08X}""#, 1 + k * 50))
            .collect::<Vec<_>>()
    };
    check("bulk", "docx apply bulk paragraph.format", &|n| {
        applying(
            large(n),
            TRACK,
            &format!(
                r#"{{"op":"paragraph.format","at":[{}],"alignment":"center"}}"#,
                at(n).join(",")
            ),
            "",
        )
    });
    check(
        "bulk",
        "docx apply paragraph.format by operation count",
        &|n| {
            let ops: Vec<String> = at(n)
                .iter()
                .map(|id| format!(r#"{{"op":"paragraph.format","at":{id},"alignment":"center"}}"#))
                .collect();
            applying(large(n), TRACK, &ops.join(","), "")
        },
    );
}

/// A paragraph inserted into a document whose root declares w14 without an
/// mc:Ignorable list makes the edit core record the list it adds; one walk
/// of the part decides whether it stays.
#[test]
fn root_namespaces() {
    for (name, alias, delete) in [
        ("kept", "", ""),
        (
            "made and deleted",
            r#","as":"n""#,
            r#",{"op":"paragraph.delete","at":["$n"]}"#,
        ),
    ] {
        check(
            "root_namespaces",
            &format!("docx apply paragraph.insert, root without mc:Ignorable, {name}"),
            &|n| {
                // The deletion leaves nothing to write, which is a success too.
                let ops = format!(
                    r#"{{"op":"paragraph.insert","at":"{:08X}","position":"after","html":"new text"{alias}}}{delete}"#,
                    n / 2
                );
                let doc = docx(&[W, W14].concat(), &large_body(n));
                if delete.is_empty() {
                    return applying(doc, DIRECT, &ops, "");
                }
                let text = format!(
                    r#"{{"base":"{}","change_mode":"direct","ops":[{ops}]}}"#,
                    base(&doc.1)
                );
                Ok(Box::new(move || {
                    let doc = &doc;
                    let plan = docx_ops::parse_plan(text.as_bytes())
                        .0
                        .expect("the plan is valid");
                    let r = run(
                        &doc.1,
                        plan,
                        &Options {
                            commit: true,
                            out: doc.0.file("out.docx"),
                            view: view_opt(),
                            ..Default::default()
                        },
                    )?;
                    if r.outcome == COMMITTED {
                        Ok(())
                    } else {
                        Err(gostd::errorf!("{}: {:?}", r.outcome, r.diagnostic))
                    }
                }))
            },
        );
    }
}

/// The sibling walks: text.replace over a paragraph of n runs that never
/// merge, and revision.convert_to_formatting over n alternating insertions
/// and deletions.
#[test]
fn siblings() {
    let doc = |units: String| {
        docx(
            &[W, W14, IGNORABLE].concat(),
            &format!(r#"<w:p w14:paraId="00000001">{units}</w:p>"#),
        )
    };
    check("siblings", "docx apply text.replace over n runs", &|n| {
        let runs = (0..n)
            .map(|i| {
                format!(
                    r#"<w:r><w:rPr><w:sz w:val="{}"/></w:rPr><w:t>a</w:t></w:r>"#,
                    20 + i
                )
            })
            .collect();
        applying(
            doc(runs),
            TRACK,
            &format!(
                r#"{{"op":"text.replace","at":"00000001","select":"{}","with":"{}"}}"#,
                "a".repeat(n),
                "b".repeat(n)
            ),
            "",
        )
    });
    check(
        "siblings",
        "docx apply revision.convert_to_formatting over n revisions",
        &|n| {
            let revisions = (1..=n)
            .map(|i| {
                let (tag, text) = if i % 2 == 1 { ("ins", "t") } else { ("del", "delText") };
                format!(r#"<w:{tag} w:id="{i}" w:author="Bob" w:date="2020-01-01T00:00:00Z"><w:r><w:{text}>a</w:{text}></w:r></w:{tag}>"#)
            })
            .collect();
            applying(
                doc(revisions),
                TRACK,
                r#"{"op":"revision.convert_to_formatting","all":true}"#,
                "",
            )
        },
    );
}

/// story_docx writes a package whose default header holds n paragraphs,
/// each of its own paragraph style and holding a hyperlink of its own
/// relationship, so a read of either part per paragraph costs
/// quadratically.
fn story_docx(n: usize) -> (TempDir, String) {
    let each = |f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<String>();
    let r = r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    let ns = [W, W14, IGNORABLE].concat();
    let header = each(&|i| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="S{i}"/></w:pPr><w:hyperlink r:id="rId{i}"><w:r><w:t>link {i}</w:t></w:r></w:hyperlink></w:p>"#
        )
    });
    let styles = each(&|i| {
        format!(
            r#"<w:style w:type="paragraph" w:styleId="S{i}"><w:name w:val="S{i}"/><w:pPr><w:jc w:val="center"/></w:pPr></w:style>"#
        )
    });
    let links = each(&|i| {
        rel(
            &format!("rId{i}"),
            ctypes::REL_HYPERLINK,
            &format!("http://example.com/{i}"),
            r#" TargetMode="External""#,
        )
    });
    package(&[
        (
            "[Content_Types].xml",
            types(&[
                ("styles", ctypes::CT_WORDPROCESSINGML_STYLES),
                ("header1", ctypes::CT_WORDPROCESSINGML_HEADER),
            ]),
        ),
        (
            "_rels/.rels",
            rels(&rel(
                "rId1",
                ctypes::REL_OFFICE_DOCUMENT,
                "word/document.xml",
                "",
            )),
        ),
        (
            "word/_rels/document.xml.rels",
            rels(
                &(rel("rId1", ctypes::REL_HEADER, "header1.xml", "")
                    + &rel("rId2", ctypes::REL_STYLES, "styles.xml", "")),
            ),
        ),
        (
            "word/document.xml",
            format!(
                r#"<w:document{ns}{r}><w:body><w:p w14:paraId="0000000A"><w:r><w:t>body</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId1"/></w:sectPr></w:body></w:document>"#
            ),
        ),
        (
            "word/styles.xml",
            format!("<w:styles{ns}>{styles}</w:styles>"),
        ),
        ("word/_rels/header1.xml.rels", rels(&links)),
        (
            "word/header1.xml",
            format!("<w:hdr{ns}{r}>{header}</w:hdr>"),
        ),
    ])
}

/// header.set of read's own markup of n paragraphs with one word changed
/// pairs and compares every paragraph.
#[test]
fn story_keep() {
    check(
        "story_keep",
        "docx apply header.set (kept paragraphs)",
        &|n| {
            let doc = story_docx(n);
            let opt = docx_read::Options {
                equation: view_opt().equation,
                ..Default::default()
            };
            let read =
                docx_read::read(&std::fs::read(&doc.1).unwrap(), "document", "", &opt)?.object();
            let Some(gostd::json::Value::String(markup)) = read.get("markup") else {
                panic!("read has no markup")
            };
            let header = markup
                .split_once("<header")
                .and_then(|(_, m)| m.split_once('>'))
                .and_then(|(_, m)| m.split_once("</header>"))
                .expect("read shows the header")
                .0;
            let edited = header.replacen(">link 0<", ">linked 0<", 1);
            assert_ne!(edited, header, "read's markup has no first link text");
            let html = docx_read::encode(&gostd::json::Value::String(edited), false)?;
            applying(
                doc,
                DIRECT,
                &format!(
                    r#"{{"op":"header.set","at":"section:1","kind":"default","html":{html}}}"#
                ),
                "/word/header1.xml",
            )
        },
    );
}

/// header.set of one section where a section for every forty of n shares a
/// header of n paragraphs: the header is rendered for the result once, not
/// for each section, marking its paragraphs deleted costs the same for each,
/// and so does finding their markup.
#[test]
fn shared_story() {
    let docx = |n: usize| {
        let sect = r#"<w:sectPr><w:headerReference w:type="default" r:id="rId1"/></w:sectPr>"#;
        let r = r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
        let main = rel("rId1", ctypes::REL_OFFICE_DOCUMENT, "word/document.xml", "");
        let sections = format!("<w:p><w:pPr>{sect}</w:pPr></w:p>").repeat(n / 40 - 1);
        let paragraphs: String = (1..=n)
            .map(|i| format!(r#"<w:p w14:paraId="{i:08X}"/>"#))
            .collect();
        package(&[
            (
                "[Content_Types].xml",
                types(&[("header1", ctypes::CT_WORDPROCESSINGML_HEADER)]),
            ),
            ("_rels/.rels", rels(&main)),
            (
                "word/_rels/document.xml.rels",
                rels(&rel("rId1", ctypes::REL_HEADER, "header1.xml", "")),
            ),
            (
                "word/document.xml",
                format!("<w:document{W}{r}><w:body>{sections}<w:p/>{sect}</w:body></w:document>"),
            ),
            (
                "word/header1.xml",
                format!("<w:hdr{W}{W14}{IGNORABLE}>{paragraphs}</w:hdr>"),
            ),
        ])
    };
    for mode in [DIRECT, TRACK] {
        let name = format!("docx apply header.set (shared header), {mode}");
        check("shared_story", &name, &|n| {
            applying(
                docx(n),
                mode,
                r#"{"op":"header.set","at":"section:1","html":"<p>Own</p>"}"#,
                "",
            )
        });
    }
}

/// header.set with the text of every linked paragraph of the header
/// changed: each paragraph is replaced and keeps its link's relationship.
#[test]
fn story_links() {
    check(
        "story_links",
        "docx apply header.set (every linked paragraph changed)",
        &|n| {
            let doc = story_docx(n);
            let opt = docx_read::Options {
                equation: view_opt().equation,
                ..Default::default()
            };
            let read =
                docx_read::read(&std::fs::read(&doc.1).unwrap(), "document", "", &opt)?.object();
            let Some(gostd::json::Value::String(markup)) = read.get("markup") else {
                panic!("read has no markup")
            };
            let header = markup
                .split_once("<header")
                .and_then(|(_, m)| m.split_once('>'))
                .and_then(|(_, m)| m.split_once("</header>"))
                .expect("read shows the header")
                .0;
            let edited = header.replace(">link ", ">linked ");
            assert_ne!(edited, header, "read's markup has no link text");
            let html = docx_read::encode(&gostd::json::Value::String(edited), false)?;
            applying(
                doc,
                DIRECT,
                &format!(
                    r#"{{"op":"header.set","at":"section:1","kind":"default","html":{html}}}"#
                ),
                "/word/header1.xml",
            )
        },
    );
}

/// insert_items checks paragraph.insert of a quarter as many paragraphs as
/// the document has, each the one item returns.
fn insert_items(test: &str, name: &str, item: fn(usize) -> String) {
    check(test, name, &|n| {
        let items = (0..n / 4).map(|i| item(i).into()).collect();
        let html = docx_read::encode(&gostd::json::Value::Array(items), false)?;
        let op = format!(
            r#"{{"op":"paragraph.insert","at":"00000001","position":"after","html":{html}}}"#
        );
        applying(large(n), TRACK, &op, "")
    });
}

/// paragraph.insert of many paragraphs into a large document reads the
/// paragraph ids in use once, not once for each new paragraph.
#[test]
fn inserted_paragraphs() {
    let name = "docx apply paragraph.insert of n/4 paragraphs";
    insert_items("inserted_paragraphs", name, |i| format!("Item {i}"));
}

/// The styles of new paragraphs, and of a new note's, each of its own, are
/// looked up in one read of the styles part, not one for each paragraph.
#[test]
fn inserted_styles() {
    for (name, open, close) in [
        ("docx apply paragraph.insert of n styles", "", ""),
        (
            "docx apply paragraph.insert of a note of n styles",
            r#"<p>x<sup data-note="footnote" data-note-id="1"></sup></p><aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p><opaque data-kind="note-mark"></opaque>Note</p>"#,
            "</div></aside>",
        ),
    ] {
        check("inserted_styles", name, &|n| {
            let items = (0..n).map(|i| format!(r#"<p class="S{i}">Item</p>"#));
            let html = match open {
                "" => items.map(Into::into).collect(),
                _ => vec![[open, &items.collect::<String>(), close].concat().into()],
            };
            let html = docx_read::encode(&gostd::json::Value::Array(html), false)?;
            let op = format!(
                r#"{{"op":"paragraph.insert","at":"0000000A","position":"after","html":{html}}}"#
            );
            applying(story_docx(n), TRACK, &op, "")
        });
    }
}

/// Many links to different targets.
#[test]
fn link_targets() {
    insert_items(
        "link_targets",
        "docx apply paragraph.insert of n/4 links",
        |i| format!(r#"<a href="https://example.com/{i}">link</a>"#),
    );
}

/// The edges of n fields that end together are found in one walk of the
/// paragraph, not one for each field or each pair of edges.
#[test]
fn nested_fields() {
    let mark = |kind: &str| format!(r#"<w:r><w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    for (name, op) in [
        (
            "docx apply text.insert after n nested fields",
            r#"{"op":"text.insert","at":"00000001","select":"res","position":"after","with":"Z"}"#,
        ),
        (
            "docx apply comment.add on n nested fields",
            r#"{"op":"comment.add","at":"00000001","select":"res","text":"c"}"#,
        ),
    ] {
        check("nested_fields", name, &|n| {
            let body = format!(
                r#"<w:p w14:paraId="00000001">{}<w:r><w:t>res</w:t></w:r>{}<w:r><w:t>tail</w:t></w:r></w:p>"#,
                (mark("begin") + &mark("separate")).repeat(n),
                mark("end").repeat(n)
            );
            applying(docx(&[W, W14, IGNORABLE].concat(), &body), TRACK, op, "")
        });
    }
}

/// The comments anchored in a note that goes with its last reference are
/// looked up in one reading of the comment parts, not one for each.
#[test]
fn note_comments() {
    let name = "docx apply paragraph.delete with a note of n comments";
    check("note_comments", name, &|n| {
        let ns = [W, W14, IGNORABLE].concat();
        let (mut refs, mut comments) = (String::new(), String::new());
        for i in 0..n {
            write!(refs, r#"<w:r><w:commentReference w:id="{i}"/></w:r>"#).unwrap();
            write!(comments, r#"<w:comment w:id="{i}" w:author="Bob"><w:p w14:paraId="{:08X}"><w:r><w:t>c</w:t></w:r></w:p></w:comment>"#, i + 16).unwrap();
        }
        let main = rel("rId1", ctypes::REL_OFFICE_DOCUMENT, "word/document.xml", "");
        let notes = rel("rId1", ctypes::REL_FOOTNOTES, "footnotes.xml", "")
            + &rel("rId2", ctypes::REL_COMMENTS, "comments.xml", "");
        let doc = package(&[
            (
                "[Content_Types].xml",
                types(&[
                    ("footnotes", ctypes::CT_WORDPROCESSINGML_FOOTNOTES),
                    ("comments", ctypes::CT_WORDPROCESSINGML_COMMENTS),
                ]),
            ),
            ("_rels/.rels", rels(&main)),
            ("word/_rels/document.xml.rels", rels(&notes)),
            (
                "word/document.xml",
                format!(
                    r#"<w:document{ns}><w:body><w:p w14:paraId="00000001"><w:r><w:footnoteReference w:id="1"/></w:r></w:p><w:p w14:paraId="00000002"><w:r><w:t>x</w:t></w:r></w:p></w:body></w:document>"#
                ),
            ),
            (
                "word/footnotes.xml",
                format!(
                    r#"<w:footnotes{ns}><w:footnote w:id="1"><w:p w14:paraId="00000003">{refs}</w:p></w:footnote></w:footnotes>"#
                ),
            ),
            (
                "word/comments.xml",
                format!("<w:comments{ns}>{comments}</w:comments>"),
            ),
        ]);
        applying(
            doc,
            DIRECT,
            r#"{"op":"paragraph.delete","at":["00000001"]}"#,
            "/word/comments.xml",
        )
    });
}
