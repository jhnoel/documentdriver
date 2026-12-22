//! The row and cell addresses read's markup shows and the table
//! operations take.
use crate::laws_test::{read_file, refusal, run_plan, write_docx};
use laws::{DIRECT, TRACK};

/// cell is a table cell of the content before and a paragraph whose id
/// ends in id.
fn cell(id: &str, before: &str) -> String {
    format!(r#"<w:tc>{before}<w:p w14:paraId="000000{id}"><w:r><w:t>{id}</w:t></w:r></w:p></w:tc>"#)
}

/// row is a table row of two cells.
fn row(a: &str, b: &str) -> String {
    format!("<w:tr>{}{}</w:tr>", cell(a, ""), cell(b, ""))
}

/// table is a table of two columns and the given rows.
fn table(rows: &str) -> String {
    format!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/><w:gridCol w:w="100"/></w:tblGrid>{rows}</w:tbl>"#
    )
}

/// control is a content control holding content.
fn control(content: &str) -> String {
    format!("<w:sdt><w:sdtContent>{content}</w:sdtContent></w:sdt>")
}

/// tables are bodies whose tables hold rows and cells a table operation's
/// address counts and others, inside content controls and custom XML, it
/// does not. No row or cell has properties.
fn tables() -> [(&'static str, String); 5] {
    let (r1, r2, r3) = (row("11", "12"), row("21", "22"), row("31", "32"));
    let inner = table(&format!("{}{}", control(&row("41", "42")), row("51", "52")));
    [
        ("plain", table(&format!("{r1}{r2}"))),
        ("control row", table(&format!("{}{r2}{r3}", control(&r1)))),
        (
            "custom XML row",
            table(&format!(
                r#"{r1}<w:customXml w:element="e">{r2}</w:customXml>{r3}"#
            )),
        ),
        (
            "control cell",
            table(&format!(
                "<w:tr>{}{}</w:tr>{r2}",
                control(&cell("11", "")),
                cell("12", "")
            )),
        ),
        (
            "nested",
            format!(
                "{}{}",
                table(&format!(
                    "<w:tr>{}{}</w:tr>{r2}",
                    cell("11", &inner),
                    cell("12", "")
                )),
                table(&row("61", "62"))
            ),
        ),
    ]
}

/// main_xml is the main document part of the file at path.
fn main_xml(path: &str) -> String {
    let d = docx_model::open_document(&read_file(path)).unwrap();
    String::from_utf8(d.xml.root().unwrap().bytes().to_vec()).unwrap()
}

/// markup is read's HTML of the file at path.
fn markup(path: &str) -> String {
    let read = docx_read::read(&read_file(path), "document", "", &Default::default());
    let read = read.unwrap().object();
    read["markup"].as_str().unwrap().to_string()
}

/// until is s up to the first end.
fn until<'a>(s: &'a str, end: &str) -> &'a str {
    s.split_once(end).map_or(s, |(head, _)| head)
}

/// Every row and cell address read's markup shows is the one row.format
/// and cell.format take: the operation changes the row or cell read shows
/// it on, and nothing else.
#[test]
fn shown_addresses_edited() {
    for (name, body) in tables() {
        let body = format!(r#"{body}<w:p w14:paraId="0000000A"/>"#);
        let (_dir, path) = write_docx(&body);
        let (before, markup) = (main_xml(&path), markup(&path));
        let mut count = 0;
        for (tag, op, format, props) in [
            (
                "tr",
                "row.format",
                r#"{"height":20}"#,
                r#"<w:trPr><w:trHeight w:val="400"/></w:trPr>"#,
            ),
            (
                "td",
                "cell.format",
                r##"{"fill":"#ABCDEF"}"##,
                r#"<w:tcPr><w:shd w:val="clear" w:fill="ABCDEF"/></w:tcPr>"#,
            ),
        ] {
            for shown in markup.split(&format!("<{tag} id=\"")).skip(1) {
                count += 1;
                let at = until(shown, "\"");
                // The first paragraph in the element that shows the address.
                let para = until(shown.split_once("<p id=\"").unwrap().1, "\"");
                let (_dir, path) = write_docx(&body);
                let ops = format!(r#"[{{"op":"{op}","at":"{at}","format":{format}}}]"#);
                run_plan(&path, &path, DIRECT, &ops)
                    .unwrap_or_else(|e| panic!("{name}: {at}: {e}"));
                let got = main_xml(&path);
                let (head, tail) = got
                    .split_once(props)
                    .unwrap_or_else(|| panic!("{name}: {at} is not changed:\n{got}"));
                assert_eq!(
                    format!("{head}{tail}"),
                    before,
                    "{name}: {at} changed something else"
                );
                let id = until(tail.split_once(r#"w14:paraId=""#).unwrap().1, "\"");
                assert_eq!(id, para, "{name}: {at} is read's on another {tag}");
            }
        }
        assert!(
            count >= 5,
            "{name}: read shows {count} addresses:\n{markup}"
        );
    }
}

/// cell.format formats every cell of a vertical merge as read shows it,
/// and refuses one with a cell inside a content control or custom XML, or
/// one such a cell moves to another column. A control elsewhere in the
/// table changes nothing.
#[test]
fn format_divided_merge() {
    let top =
        r#"<w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p w14:paraId="00000011"/></w:tc>"#;
    let on = |id: &str| {
        format!(r#"<w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="000000{id}"/></w:tc>"#)
    };
    let tr = |cells: &[&str]| format!("<w:tr>{}</w:tr>", cells.concat());
    let (c12, c22, c32) = (cell("12", ""), cell("22", ""), cell("32", ""));
    let first = tr(&[top, &c12]);
    let second = tr(&[&on("21"), &c22]);
    let custom = format!(r#"<w:customXml w:element="e">{second}</w:customXml>"#);
    for (name, rows, formatted) in [
        ("a direct merge", [&first, &second[..]].concat(), 2),
        (
            "a control behind the merge",
            [&first, &second, &control(&row("31", "32"))[..]].concat(),
            2,
        ),
        (
            "a control beside the merge",
            [&tr(&[top, &control(&c12)]), &second[..]].concat(),
            2,
        ),
        (
            "a row in a control",
            [&first, &control(&second)[..]].concat(),
            0,
        ),
        (
            "a row in a control within",
            [&first, &control(&second), &tr(&[&on("31"), &c32])[..]].concat(),
            0,
        ),
        ("a row in custom XML", [&first, &custom[..]].concat(), 0),
        (
            "a cell in a control",
            [&first, &tr(&[&control(&on("21")), &c22])[..]].concat(),
            0,
        ),
        (
            "a control before the merge",
            [
                &tr(&[&control(&c12), top]),
                &tr(&[&on("21"), &on("22")])[..],
            ]
            .concat(),
            0,
        ),
    ] {
        for mode in [TRACK, DIRECT] {
            let body = format!(r#"{}<w:p w14:paraId="0000000A"/>"#, table(&rows));
            let (_dir, path) = write_docx(&body);
            let op = r##"[{"op":"cell.format","at":"table:1/row:1/cell:1","format":{"fill":"#ABCDEF"}}]"##;
            let refused = run_plan(&path, &path, mode, op).err().map(|e| {
                let d = refusal(&e).unwrap_or_else(|| panic!("{name}: {e}"));
                format!("{} {}", d.code, d.path)
            });
            let want = (formatted == 0).then(|| "operation_failed ops[0].at".to_string());
            assert_eq!(refused, want, "{name}, {mode}");
            let got = main_xml(&path);
            assert_eq!(
                got.matches(r#"w:fill="ABCDEF""#).count(),
                formatted,
                "{name}, {mode}:\n{got}"
            );
        }
    }
}
