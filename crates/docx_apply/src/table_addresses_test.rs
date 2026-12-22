//! The row and cell addresses read's markup shows and the table
//! operations take.
use crate::laws_test::{read_file, run_plan, write_docx};
use laws::DIRECT;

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
