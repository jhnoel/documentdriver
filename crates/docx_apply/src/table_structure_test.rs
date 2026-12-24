//! The structural table operations on rows and cells that hold text
//! boxes, namespace declarations and markers.
use crate::laws_test::{
    LAW_AUTHOR, main_xml, project, project_no_source, read_file, refusal, run_plan, settle_file,
    write_docx,
};
use laws::{DIRECT, TRACK};

/// GRID_BODY is a plain 2x2 table between two paragraphs.
const GRID_BODY: &str = concat!(
    r#"<w:p w14:paraId="0000000A"/><w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr>"#,
    r#"<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="3000"/></w:tblGrid>"#,
    r#"<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p w14:paraId="00000011"><w:r><w:t>A1</w:t></w:r></w:p></w:tc><w:tc><w:p w14:paraId="00000012"><w:r><w:t>B1</w:t></w:r></w:p></w:tc></w:tr>"#,
    r#"<w:tr><w:tc><w:p w14:paraId="00000021"><w:r><w:t>A2</w:t></w:r></w:p></w:tc><w:tc><w:p w14:paraId="00000022"><w:r><w:t>B2</w:t></w:r></w:p></w:tc></w:tr>"#,
    r#"</w:tbl><w:p w14:paraId="0000000B"/>"#,
);

/// after is the main part after the operation op runs in mode on body, or
/// its refusal ("code path").
fn after(body: &str, mode: &str, op: &str) -> Result<String, String> {
    let (_dir, path) = write_docx(body);
    if let Err(e) = run_plan(&path, &path, mode, &format!("[{op}]")) {
        let d = refusal(&e).unwrap_or_else(|| panic!("{op}: {e}"));
        return Err(format!("{} {}", d.code, d.path));
    }
    let d = docx_model::open_document(&read_file(&path)).unwrap();
    Ok(String::from_utf8(d.xml.root().unwrap().bytes().to_vec()).unwrap())
}

/// A tracked deletion of a row, or of its table, takes the author's own
/// inserted text box away with its paragraphs and marks the rest deleted.
#[test]
fn delete_row_with_inserted_text_box() {
    let run = "<w:r><w:t>A1</w:t></w:r>";
    let boxed = format!(
        r#"<w:ins w:id="5" w:author="{LAW_AUTHOR}" w:date="2020-01-01T00:00:00Z"><w:r><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent><w:p w14:paraId="0000BBBB"><w:r><w:t>in a box</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:ins>{run}"#
    );
    let body = GRID_BODY.replacen(run, &boxed, 1);
    for op in [
        r#"{"op":"table.delete","at":"table:1"}"#,
        r#"{"op":"row.delete","at":"table:1/row:1","count":1}"#,
    ] {
        let got = after(&body, TRACK, op).unwrap_or_else(|e| panic!("{op}: {e}"));
        assert!(
            !got.contains("in a box") && got.contains("<w:delText>A1</w:delText>"),
            "{op}: the text box is left or the text is not deleted:\n{got}"
        );
    }
}

/// A row or cell made like its neighbour declares the prefixes the
/// neighbour's w:trPr and w:tcPr declare themselves.
#[test]
fn copied_container_namespaces() {
    let body = GRID_BODY
        .replacen(
            r#"<w:tcPr><w:tcW w:w="2000" w:type="dxa"/>"#,
            r#"<w:tcPr xmlns:q="urn:q&amp;r"><w:tcW w:w="2000" w:type="dxa"/><q:z/>"#,
            1,
        )
        .replacen(
            "<w:trPr><w:cantSplit/>",
            r#"<w:trPr xmlns:q="urn:q"><w:cantSplit/><q:y/>"#,
            1,
        );
    for (op, rows) in [
        (
            r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":1}"#,
            2,
        ),
        (
            r#"{"op":"column.insert","at":"table:1/column:1","position":"after","count":1}"#,
            1,
        ),
    ] {
        let got = after(&body, DIRECT, op).unwrap_or_else(|e| panic!("{op}: {e}"));
        let count = |s: &str| got.matches(s).count();
        assert_eq!(
            (
                count(r#"<w:tcPr xmlns:q="urn:q&amp;r">"#),
                count(r#"<w:trPr xmlns:q="urn:q">"#)
            ),
            (2, rows),
            "{op}:\n{got}"
        );
    }
}

/// The counts of a new table come from its cells, and rows and columns may
/// only repeat them.
#[test]
fn insert_table_counts_and_header() {
    let op = |rest: &str| {
        format!(r#"{{"op":"table.insert","at":"0000000A","position":"after",{rest}}}"#)
    };
    let new = |rest: &str| {
        let got = after(GRID_BODY, DIRECT, &op(rest)).unwrap_or_else(|e| panic!("{rest}: {e}"));
        got.split_once("</w:tbl>").unwrap().0.to_string()
    };
    let got = new(r#""cells":[["a","b"],["c"]],"column_widths":[72,144.5],"header":true"#);
    assert_eq!(
        (got.matches("<w:tr>").count(), got.matches("<w:tc>").count()),
        (2, 4),
        "{got}"
    );
    assert!(
        got.contains(r#"<w:gridCol w:w="1440"/><w:gridCol w:w="2890"/></w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr>"#),
        "{got}"
    );
    assert_eq!(got.matches("tblHeader").count(), 1, "{got}");
    let got = new(r#""rows":3,"columns":1"#);
    assert_eq!(got.matches("<w:tc>").count(), 3, "{got}");
    new(r#""rows":1,"columns":2,"cells":[["a","b"]]"#);
    for (rest, path) in [
        (r#""rows":2"#, "ops[0].columns"),
        (r#""header":true"#, "ops[0].cells"),
        (r#""cells":[]"#, "ops[0].cells"),
        (r#""cells":[[]]"#, "ops[0].cells"),
        (r#""rows":3,"cells":[["a"]]"#, "ops[0].rows"),
        (r#""columns":3,"cells":[["a"]]"#, "ops[0].columns"),
        (
            r#""cells":[["a"]],"column_widths":[1,2]"#,
            "ops[0].column_widths",
        ),
        (
            r#""cells":[["a"]],"column_widths":[0]"#,
            "ops[0].column_widths[0]",
        ),
    ] {
        assert_eq!(
            after(GRID_BODY, DIRECT, &op(rest)),
            Err(format!("invalid_operation {path}")),
            "{rest}"
        );
    }
}

/// A table inserted after the last paragraph of a cell is followed by a
/// new one, also with a bookmark's end behind the paragraph; tracked it is
/// refused in both cases.
#[test]
fn insert_table_before_markers() {
    let op = r#"{"op":"table.insert","at":"00000022","position":"after","rows":1,"columns":1}"#;
    let end = r#"<w:bookmarkEnd w:id="1"/>"#;
    let marked = GRID_BODY
        .replacen(
            r#"<w:p w14:paraId="00000022">"#,
            r#"<w:bookmarkStart w:id="1" w:name="x"/><w:p w14:paraId="00000022">"#,
            1,
        )
        .replacen(
            "<w:t>B2</w:t></w:r></w:p>",
            &format!("<w:t>B2</w:t></w:r></w:p>{end}"),
            1,
        );
    for (body, end) in [(GRID_BODY, ""), (&marked, end)] {
        assert_eq!(
            after(body, TRACK, op),
            Err("refused_in_mode ops[0]".to_string()),
            "tracked before {end:?}"
        );
        let got = after(body, DIRECT, op).unwrap_or_else(|e| panic!("before {end:?}: {e}"));
        let (_, close) = got
            .rsplit_once("</w:tbl>")
            .and_then(|(table, _)| table.rsplit_once(&format!("</w:tbl>{end}<w:p ")))
            .unwrap_or_else(|| panic!("no paragraph after the table and {end:?}:\n{got}"));
        let (paragraph, _) = close.split_once("</w:tc>").unwrap();
        assert!(
            paragraph.ends_with("/>") || paragraph.ends_with("</w:p>"),
            "before {end:?} the cell does not end in a paragraph:\n{got}"
        );
    }
}

/// A row like the rows of a table narrower than its grid would not span
/// the grid: row.insert refuses it.
#[test]
fn insert_row_in_a_loose_grid() {
    let col = r#"<w:gridCol w:w="3000"/>"#;
    let body = GRID_BODY.replacen(col, &format!("{col}{col}"), 1);
    let op = r#"{"op":"row.insert","at":"table:1/row:1","position":"after","count":1}"#;
    for mode in [DIRECT, TRACK] {
        assert_eq!(
            after(&body, mode, op),
            Err("operation_failed ops[0].at".to_string())
        );
    }
}

/// row.insert fills its new row from cells, the cells left out empty, and
/// a later operation of the plan writes to a cell's paragraph by its
/// alias. read shows the row as written; tracked, rejecting it gives the
/// input back.
#[test]
fn insert_row_cells() {
    let (dir, path) = write_docx(GRID_BODY);
    let ops = r#"[{"op":"row.insert","at":"table:1/row:1","position":"after","count":1,"cells":["<b>new</b> text"],"as":"r"},{"op":"text.insert","at":"$r/row:1/cell:2","position":"after","with":"filled"}]"#;
    for mode in [DIRECT, TRACK] {
        let mut out = dir.file("out.docx");
        run_plan(&path, &out, mode, ops).unwrap_or_else(|e| panic!("{mode}: {e}"));
        if mode == TRACK {
            let settled = dir.file("settled.docx");
            settle_file(&out, &settled, false).unwrap();
            assert_eq!(main_xml(&settled), main_xml(&path), "rejected");
            assert!(main_xml(&out).matches("<w:ins ").count() >= 3, "recorded");
            settle_file(&out, &settled, true).unwrap();
            out = settled;
        }
        let xml = main_xml(&out);
        let row = xml.split("<w:tr>").nth(2).unwrap();
        let (first, second) = row.split_once("</w:tc><w:tc>").unwrap();
        assert!(
            first.starts_with("<w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW")
                && first.contains("<w:rPr><w:b/></w:rPr><w:t>new</w:t>")
                && first.contains("> text</w:t>")
                && second.contains("<w:r><w:t>filled</w:t></w:r></w:p></w:tc></w:tr>"),
            "{mode}: {row}"
        );
        let shown = project(&out).unwrap();
        assert!(shown.contains("<b>new</b> text"), "{mode}: {shown}");
    }
    let refused = |cells: &str| {
        let op = format!(
            r#"{{"op":"row.insert","at":"table:1/row:1","position":"after","count":1,"cells":{cells}}}"#
        );
        after(GRID_BODY, TRACK, &op).unwrap_err()
    };
    for (cells, want) in [
        (r#"["a","b","c"]"#, "operation_failed ops[0].cells"),
        (
            r#"["a","<foo>b</foo>"]"#,
            "invalid_operation ops[0].cells[1]",
        ),
    ] {
        assert_eq!(refused(cells), want);
    }
}

/// column.insert fills its new column from cells, from the top, the cells
/// left out empty, and a later operation writes to a cell's paragraph by
/// its alias.
#[test]
fn insert_column_cells() {
    let (dir, path) = write_docx(GRID_BODY);
    let out = dir.file("out.docx");
    let ops = r#"[{"op":"column.insert","at":"table:1/column:1","position":"after","count":1,"cells":["<b>new</b>"],"as":"c"},{"op":"text.insert","at":"$c/row:2/cell:1","position":"after","with":"filled"}]"#;
    run_plan(&path, &out, DIRECT, ops).unwrap();
    let xml = main_xml(&out);
    for want in [
        r#"<w:t>new</w:t></w:r></w:p></w:tc><w:tc><w:p w14:paraId="00000012">"#,
        r#"<w:t>filled</w:t></w:r></w:p></w:tc><w:tc><w:p w14:paraId="00000022">"#,
    ] {
        assert!(xml.contains(want), "no {want} in {xml}");
    }
    let shown = project(&out).unwrap();
    assert!(
        shown.contains("<b>new</b>") && shown.contains("filled"),
        "{shown}"
    );
    let more = r#"{"op":"column.insert","at":"table:1/column:1","position":"after","count":1,"cells":["a","b","c"]}"#;
    assert_eq!(
        after(GRID_BODY, DIRECT, more),
        Err("operation_failed ops[0].cells".to_string())
    );
}

/// row.insert in a table with merged cells: a new row spans the columns the
/// row at spans and is in no vertical merge. Only a place inside a vertical
/// merge, or a row that leaves out cells, is refused.
#[test]
fn insert_row_among_merged_cells() {
    let cell = |props: &str| {
        format!("<w:tc><w:tcPr>{props}</w:tcPr><w:p><w:r><w:t>old</w:t></w:r></w:p></w:tc>")
    };
    let wide = cell(r#"<w:gridSpan w:val="2"/>"#);
    let top = cell(r#"<w:vMerge w:val="restart"/>"#);
    let (down, plain) = (cell("<w:vMerge/>"), cell(""));
    let body = format!(
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol/><w:gridCol/><w:gridCol/></w:tblGrid>\
<w:tr>{wide}{plain}</w:tr><w:tr>{top}{plain}{plain}</w:tr><w:tr>{down}{plain}{plain}</w:tr>\
<w:tr><w:trPr><w:gridBefore w:val=\"1\"/></w:trPr>{plain}{plain}</w:tr></w:tbl><w:p/>"
    );
    let failed = Err("operation_failed ops[0].at".to_string());
    for mode in [DIRECT, TRACK] {
        for (row, position, want) in [
            (1, "before", Ok((0, 2))),
            (1, "after", Ok((1, 2))),
            (2, "before", Ok((1, 3))),
            (2, "after", failed.clone()),
            (3, "before", failed.clone()),
            (3, "after", Ok((3, 3))),
            (4, "before", failed.clone()),
            (4, "after", failed.clone()),
        ] {
            let op = format!(
                r#"{{"op":"row.insert","at":"table:1/row:{row}","position":"{position}","count":1}}"#
            );
            let got = after(&body, mode, &op).map(|xml| {
                let rows: Vec<&str> = xml.split("<w:tr>").skip(1).collect();
                assert_eq!(rows.len(), 5, "{mode} {op}");
                let made = rows.iter().position(|r| !r.contains("old")).unwrap();
                assert!(
                    !rows[made].contains("vMerge"),
                    "{mode} {op}: {}",
                    rows[made]
                );
                (made, rows[made].matches("<w:tc>").count())
            });
            assert_eq!(got, want, "{mode} {op}");
        }
    }
}

/// blocks is the tables (T) and paragraphs (P) of a main part in order,
/// without those inside tables.
fn blocks(xml: &str) -> String {
    let d = xml.replace("<w:tblP", "").replace("<w:pPr", "");
    let (mut out, mut depth) = (String::new(), 0);
    for (i, _) in d.match_indices('<') {
        let tag = &d[i..];
        if tag.starts_with("</w:tbl>") {
            depth -= 1;
        } else if tag.starts_with("<w:tbl>") {
            if depth == 0 {
                out.push('T');
            }
            depth += 1;
        } else if depth == 0 && (tag.starts_with("<w:p ") || tag.starts_with("<w:p/>")) {
            out.push('P');
        }
    }
    out
}

/// Word shows two tables with nothing between them as one, so a table
/// placed beside another gets an empty paragraph between them, whichever
/// side the other is on and whatever marker stands between; tracked, it is
/// part of the insertion, and rejecting takes it away.
#[test]
fn insert_table_beside_table() {
    let ins = |at: &str, position: &str| {
        format!(
            r#"{{"op":"table.insert","at":"{at}","position":"{position}","rows":1,"columns":1}}"#
        )
    };
    let marker = r#"<w:bookmarkStart w:id="1" w:name="x"/><w:bookmarkEnd w:id="1"/>"#;
    let marked = GRID_BODY
        .replacen("<w:tbl>", &format!("{marker}<w:tbl>"), 1)
        .replacen(
            "</w:tbl>",
            &format!("</w:tbl>{}", marker.replace('1', "2").replace('x', "y")),
            1,
        );
    for body in [GRID_BODY, marked.as_str()] {
        for (ops, want) in [
            (vec![ins("0000000A", "before")], "TPTP"),
            (vec![ins("0000000A", "after")], "PTPTP"),
            (vec![ins("0000000B", "before")], "PTPTP"),
            (vec![ins("0000000B", "after")], "PTPT"),
            (
                vec![ins("0000000B", "after"), ins("0000000B", "after")],
                "PTPTPT",
            ),
            (
                vec![ins("0000000B", "before"), ins("0000000B", "before")],
                "PTPTPTP",
            ),
            (
                vec![ins("0000000A", "after"), ins("0000000A", "after")],
                "PTPTPTP",
            ),
        ] {
            let ops = ops.join(",");
            for mode in [DIRECT, TRACK] {
                let got = after(body, mode, &ops).unwrap_or_else(|e| panic!("{mode} {ops}: {e}"));
                assert_eq!(blocks(&got), want, "{mode} {ops}:\n{got}");
            }
            let (_dir, path) = write_docx(body);
            let out = format!("{path}.out.docx");
            let settled = format!("{path}.settled.docx");
            run_plan(&path, &out, TRACK, &format!("[{ops}]")).unwrap();
            settle_file(&out, &settled, true).unwrap();
            let direct = after(body, DIRECT, &ops).unwrap();
            assert_eq!(blocks(&main_xml(&settled)), blocks(&direct), "accept {ops}");
            settle_file(&out, &settled, false).unwrap();
            assert_eq!(
                project_no_source(&settled).unwrap(),
                project_no_source(&path).unwrap(),
                "reject {ops}"
            );
        }
    }
}

/// The paragraph between two tables has an id of its own and is reported
/// with what the operation made; in a table cell the tables are kept apart
/// too.
#[test]
fn insert_table_beside_table_ids_and_cells() {
    let op = r#"{"op":"table.insert","at":"0000000B","position":"before","rows":1,"columns":1}"#;
    let got = after(GRID_BODY, DIRECT, op).unwrap();
    let between = got.split("</w:tbl>").nth(1).unwrap();
    assert!(between.contains(r#"<w:p w14:paraId=""#), "{between}");
    let op = r#"{"op":"table.insert","at":"00000022","position":"before","rows":1,"columns":1}"#;
    let got = after(GRID_BODY, DIRECT, &format!("{op},{op}")).unwrap();
    let cell = got.split("<w:tc>").nth(4).unwrap();
    assert!(cell.starts_with("<w:tbl>"), "{got}");
    assert_eq!(got.matches("</w:tbl><w:p ").count(), 3, "{got}");
}
