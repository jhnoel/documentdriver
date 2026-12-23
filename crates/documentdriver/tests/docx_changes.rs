//! What a docx edit result lists as changed and deleted, and that diff lists
//! the same (docs/contract.md, section 5.4); and what direct mode leaves of
//! tracked changes in content it replaces or deletes whole.
use gostd::json::{self, Value};
use std::path::PathBuf;
use std::process::Command;

/// A directory of its own under the temporary one, with in.docx, removed
/// when dropped.
struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        // A directory left behind harms nothing.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14""#;

/// p is a paragraph with an id and content.
fn p(id: &str, content: &str) -> String {
    format!(r#"<w:p w14:paraId="{id}">{content}</w:p>"#)
}

/// t is a run of text.
fn t(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// ins and del are another author's tracked insertion and deletion of text.
fn ins(id: u32, text: &str) -> String {
    let run = t(text);
    format!(r#"<w:ins w:id="{id}" w:author="Bob" w:date="2020-01-01T00:00:00Z">{run}</w:ins>"#)
}
fn del(id: u32, text: &str) -> String {
    let run = t(text).replace("w:t", "w:delText");
    format!(r#"<w:del w:id="{id}" w:author="Bob" w:date="2020-01-01T00:00:00Z">{run}</w:del>"#)
}

/// body is the document the plans change: a bookmark, a comment, tracked
/// changes, a table and a footer of two paragraphs.
fn body() -> String {
    let cell = |id| format!("<w:tc><w:tcPr/>{}</w:tc>", p(id, &t(id)));
    let row = |a, b| format!("<w:tr>{}{}</w:tr>", cell(a), cell(b));
    let comment = r#"<w:commentRangeStart w:id="0"/><w:r><w:t>noted</w:t></w:r><w:commentRangeEnd w:id="0"/><w:r><w:commentReference w:id="0"/></w:r>"#;
    [
        p("0A000001", &format!("{}{comment}", t("The "))),
        p(
            "0A000002",
            &format!(
                r#"<w:bookmarkStart w:id="1" w:name="fees"/>{}<w:bookmarkEnd w:id="1"/>"#,
                t("Fees")
            ),
        ),
        p(
            "0A000003",
            &format!(
                "{}{}{}{}",
                t("Keep "),
                ins(20, "added"),
                del(21, "gone"),
                t(".")
            ),
        ),
        p("0A000004", &t("list one")),
        p("0A000005", &t("list two")),
        format!(
            "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid>{}{}</w:tbl>",
            row("0B000011", "0B000012"),
            row("0B000021", "0B000022")
        ),
        p("0A000006", &t("End")),
        r#"<w:sectPr><w:footerReference w:type="default" r:id="rId2"/></w:sectPr>"#.into(),
    ]
    .concat()
}

/// new is a directory whose in.docx is that document.
fn new(name: &str) -> Dir {
    let dir = std::env::temp_dir().join(format!("changes-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let kind = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let rels =
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;
    let part = |name: &str, of: &str| {
        format!(r#"<Override PartName="/word/{name}.xml" ContentType="{kind}.{of}+xml"/>"#)
    };
    let foot = [
        p("0F000001", &format!("{}{}", t("Page "), ins(30, "foot"))),
        p("0F000002", &del(31, "old")),
    ];
    let members = [
        ("[Content_Types].xml", format!(r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>{}{}{}</Types>"#, part("document", "document.main"), part("comments", "comments"), part("footer1", "footer"))),
        ("_rels/.rels", format!(r#"{rels}<Relationship Id="rId1" Type="{rel}/officeDocument" Target="word/document.xml"/></Relationships>"#)),
        ("word/_rels/document.xml.rels", format!(r#"{rels}<Relationship Id="rId1" Type="{rel}/comments" Target="comments.xml"/><Relationship Id="rId2" Type="{rel}/footer" Target="footer1.xml"/></Relationships>"#)),
        ("word/document.xml", format!("<w:document {NS}><w:body>{}</w:body></w:document>", body())),
        ("word/comments.xml", format!(r#"<w:comments {NS}><w:comment w:id="0" w:author="Ann">{}</w:comment></w:comments>"#, p("0C000001", &t("why?")))),
        ("word/footer1.xml", format!("<w:ftr {NS}>{}</w:ftr>", foot.concat())),
    ]
    .map(|(name, body)| opc::ZipMember { name: name.into(), body });
    std::fs::write(dir.join("in.docx"), opc::build_zip(&members).unwrap()).unwrap();
    Dir(dir)
}

impl Dir {
    /// run is the program's JSON for args, its errors when it fails.
    fn run(&self, args: &str) -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_documentdriver"))
            .args(args.split(' '))
            .current_dir(&self.0)
            .output()
            .unwrap();
        let text = match out.status.success() {
            true => out.stdout,
            false => out.stderr,
        };
        json::parse(&text).unwrap()
    }

    /// apply writes out.docx from in.docx by a plan of ops in mode and is
    /// the result.
    fn apply(&self, mode: &str, ops: &str) -> Value {
        let plan = format!(r#"{{"author":"Ann","change_mode":"{mode}","ops":[{ops}]}}"#);
        std::fs::write(self.0.join("plan.json"), plan).unwrap();
        self.run("docx apply in.docx plan.json -o out.docx")
    }

    /// part is a part of out.docx, "" for one it does not have.
    fn part(&self, name: &str) -> String {
        let pkg = opc::open(self.0.join("out.docx").to_str().unwrap()).unwrap();
        match pkg.has(name) {
            true => String::from_utf8(pkg.part(name).unwrap().bytes().unwrap().to_vec()).unwrap(),
            false => String::new(),
        }
    }
}

/// listed is a list of a result in short: each entry's address, with what
/// it was and, of the document, what changed.
fn listed(result: &Value, list: &str) -> String {
    let short = |v: &Value| {
        let text = |key: &str| v.get(key).and_then(Value::as_str);
        let Some(id) = text("id").or(v.as_str()) else {
            panic!("an entry without an address: {v:?}")
        };
        match (text("was"), id) {
            (Some(was), _) => format!("{id} was {was}"),
            (_, "document") => String::from_utf8(json::marshal(v).unwrap()).unwrap(),
            _ => id.to_string(),
        }
    };
    let entries = result.get(list).and_then(Value::as_array);
    let Some(entries) = entries else {
        panic!("no {list}: {result:?}")
    };
    entries.iter().map(short).collect::<Vec<_>>().join(", ")
}

/// Each plan with the result's changed and deleted; diff of the input and
/// the output lists the same.
#[test]
fn lists_name_each_thing_once() {
    let dir = new("lists");
    for (ops, changed, deleted) in [
        (
            r#"{"op":"bookmark.rename","at":"bookmark:fees","name":"costs"}"#,
            "bookmark:costs was bookmark:fees",
            "",
        ),
        (
            r#"{"op":"bookmark.delete","at":"bookmark:fees"}"#,
            "",
            "bookmark:fees",
        ),
        (
            r#"{"op":"bookmark.add","at":"0A000006","name":"end"}"#,
            "bookmark:end",
            "",
        ),
        (
            r#"{"op":"bookmark.add","at":"0A000006","name":"end"},{"op":"bookmark.delete","at":"bookmark:end"}"#,
            "",
            "",
        ),
        (
            r#"{"op":"document.set_properties","title":"Fees"}"#,
            r#"{"id":"document","properties":{"title":"Fees"}}"#,
            "",
        ),
        (
            r#"{"op":"comment.delete","at":"comment:0"}"#,
            "0A000001",
            "comment:0",
        ),
        // The comment only moves along its paragraph.
        (
            r#"{"op":"text.insert","at":"0A000001","position":"before","with":"See: "}"#,
            "0A000001",
            "",
        ),
        (
            r#"{"op":"list.set","at":["0A000004","0A000005"],"format":"decimal"}"#,
            "0A000004, 0A000005",
            "",
        ),
        // A section is not listed for a paragraph that goes from it.
        (
            r#"{"op":"paragraph.delete","at":["0A000004"]}"#,
            "",
            "0A000004",
        ),
        // A row, a column and a table stand for what they held.
        (
            r#"{"op":"row.delete","at":"table:1/row:1"}"#,
            "table:1",
            "table:1/row:1",
        ),
        (
            r#"{"op":"column.delete","at":"table:1/column:2"}"#,
            "table:1",
            "table:1/column:2",
        ),
        (r#"{"op":"table.delete","at":"table:1"}"#, "", "table:1"),
        (
            r#"{"op":"cell.format","at":"table:1/row:1/cell:1","fill":"FF0000"},{"op":"text.replace","at":"0A000001","select":"The","with":"A"}"#,
            "0A000001, table:1",
            "",
        ),
        (
            r#"{"op":"footer.delete","at":"section:1"}"#,
            "section:final",
            "0F000001, 0F000002",
        ),
    ] {
        let result = dir.apply("direct", ops);
        assert_eq!(listed(&result, "changed"), changed, "{ops}: changed");
        assert_eq!(listed(&result, "deleted"), deleted, "{ops}: deleted");
        if !dir.0.join("out.docx").exists() {
            continue; // the plan changes nothing
        }
        let diff = dir.run("docx diff in.docx out.docx");
        for list in ["changed", "deleted"] {
            assert_eq!(diff.get(list), result.get(list), "{ops}: {list} of diff");
        }
        std::fs::remove_file(dir.0.join("out.docx")).unwrap();
    }
}

/// Direct mode takes the tracked changes of content it replaces or deletes
/// whole along, leaves the rest as they are, and changes no part of one.
#[test]
fn whole_content_takes_its_changes() {
    let dir = new("whole");
    let revisions = |part: &str| {
        let xml = dir.part(part);
        let made = |id: &u32| xml.contains(&format!(r#"w:id="{id}" w:author"#));
        assert!(
            !xml.contains("Z\"></w:ins>") && !xml.contains("Z\"/>"),
            "{xml}"
        );
        [20, 21, 30, 31]
            .into_iter()
            .filter(made)
            .collect::<Vec<_>>()
    };
    let (doc, foot) = ("word/document.xml", "word/footer1.xml");
    for (ops, in_body, in_footer) in [
        (
            r#"{"op":"paragraph.delete","at":["0A000003"]}"#,
            vec![],
            vec![30, 31],
        ),
        (
            r#"{"op":"paragraph.replace","at":"0A000003","html":"<p>New</p>"}"#,
            vec![],
            vec![30, 31],
        ),
        (
            r#"{"op":"footer.set","at":"section:1","html":"<p>New</p>"}"#,
            vec![20, 21],
            vec![],
        ),
        (
            r#"{"op":"footer.set","at":"section:1","html":"<p>New</p><p>Two</p>"}"#,
            vec![20, 21],
            vec![],
        ),
        (
            r#"{"op":"paragraph.delete","at":["0A000004"]}"#,
            vec![20, 21],
            vec![30, 31],
        ),
    ] {
        dir.apply("direct", ops);
        assert_eq!(
            (revisions(doc), revisions(foot)),
            (in_body, in_footer),
            "{ops}"
        );
    }

    // What read shows of the paragraph is not a change of it.
    std::fs::remove_file(dir.0.join("out.docx")).unwrap();
    let same = r#"{"op":"paragraph.replace","at":"0A000003","html":"<p>Keep added.</p>"}"#;
    assert_eq!(listed(&dir.apply("direct", same), "changed"), "");
    assert!(!dir.0.join("out.docx").exists());

    let part = r#"{"op":"text.replace","at":"0A000003","select":"add","with":"X"}"#;
    let refused = json::marshal(&dir.apply("direct", part)).unwrap();
    let refused = String::from_utf8(refused).unwrap();
    for word in ["operation_failed", "revision.accept", "revision.reject"] {
        assert!(refused.contains(word), "{word}: {refused}");
    }
}

/// A footer no section names any more goes from the package.
#[test]
fn deleted_footer_leaves_no_part() {
    let dir = new("footer");
    dir.apply("direct", r#"{"op":"footer.delete","at":"section:1"}"#);
    assert_eq!(dir.part("word/footer1.xml"), "");
    for part in ["[Content_Types].xml", "word/_rels/document.xml.rels"] {
        let xml = dir.part(part);
        assert!(!xml.is_empty() && !xml.contains("footer"), "{part}: {xml}");
    }
}

/// at is one address or a list of them, for deleting and for lists.
#[test]
fn one_paragraph_stands_without_a_list() {
    for (rest, key) in [
        (r#""op":"paragraph.delete""#, "deleted"),
        (r#""op":"list.set","format":"decimal""#, "changed"),
    ] {
        let answers = ["\"0A000004\"", "[\"0A000004\"]"].map(|at| {
            let dir = new("one");
            let result = dir.apply("direct", &format!(r#"{{{rest},"at":{at}}}"#));
            (listed(&result, key), dir.part("word/document.xml"))
        });
        assert_eq!(answers[0], answers[1]);
        assert!(answers[0].0.contains("0A000004"), "{}", answers[0].0);
    }
}

/// A section break made and removed by two plans leaves its paragraph as it
/// was.
#[test]
fn removed_section_break_leaves_no_properties() {
    let dir = new("break");
    std::fs::copy(dir.0.join("in.docx"), dir.0.join("out.docx")).unwrap();
    let before = dir.part("word/document.xml");
    for remove in ["false", "true"] {
        let op = format!(r#"{{"op":"section.set_boundary","at":"0A000004","remove":{remove}}}"#);
        dir.apply("direct", &op);
        std::fs::copy(dir.0.join("out.docx"), dir.0.join("in.docx")).unwrap();
    }
    assert_eq!(dir.part("word/document.xml"), before);
}
