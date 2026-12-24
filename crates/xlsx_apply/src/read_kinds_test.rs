//! What read --kind lists, and text.replace over the whole workbook.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use laws::TempDir;

/// book is v2_book with a third sheet: text, and a bold-less format.
fn book() -> Book {
    let mut book = v2_book();
    book.xfs = vec![0, 14];
    book.sheets[1].rows =
        r#"<row r="1"><c r="A1" s="1"><v>5</v></c><c r="B1" s="1"><v>6</v></c></row>"#.into();
    book.sheets.push(Sheet {
        name: "Last".into(),
        rows: r#"<row r="1"><c r="A1" t="s"><v>2</v></c><c r="B1" s="1"><v>1</v></c></row>"#.into(),
        ..Sheet::default()
    });
    book
}

/// --kind styles is what --detail styles adds, sheet by sheet, and a cut
/// names the sheet to go on with.
#[test]
fn styles_are_those_of_each_sheet() {
    let data = book().bytes().unwrap();
    let opt = Default::default();
    let all = xlsx_read::styles(&data, "", 0, &opt).unwrap();
    let mut each = Vec::new();
    for sheet in ["Budget", "Other", "Last"] {
        let req = xlsx_read::CellsRequest {
            sheet: format!("sheet:{sheet}"),
            styles: true,
            ..Default::default()
        };
        let read = xlsx_read::cells(&data, &req, &opt).unwrap();
        each.extend(read.styles.unwrap());
        let one = xlsx_read::styles(&data, sheet, 0, &opt).unwrap();
        assert!(all.styles.ends_with(&one.styles) || sheet != "Last");
    }
    assert_eq!(all.styles, each);
    let at: Vec<&str> = all.styles.iter().map(|s| s.at.as_str()).collect();
    assert_eq!(at, ["Other!A1:B1", "Last!B1"]);
    assert_eq!(all.columns.len(), 1);
    assert!(all.truncated.is_none() && all.notes.is_empty());

    // Each limit reads on to the sheet it names; the notes say so once.
    let mut nexts = std::collections::BTreeSet::new();
    for limit in 1..20 {
        let cut = xlsx_read::styles(&data, "", limit, &opt).unwrap();
        assert!(all.styles.starts_with(&cut.styles), "{limit}");
        assert_eq!(cut.notes.len(), usize::from(cut.truncated.is_some()));
        nexts.extend(cut.truncated.map(|t| t.next));
    }
    assert!(
        nexts.contains("sheet:Other") || nexts.contains("sheet:Last"),
        "{nexts:?}"
    );
    let err = xlsx_read::styles(&data, "None", 0, &opt).unwrap_err();
    assert_eq!(refusal(&err).unwrap().path, "--sheet");
}

/// --kind names and --kind tables are the summary's lists.
#[test]
fn names_and_tables_are_the_summary_s() {
    let mut book = book();
    book.defined_names += r#"<definedName name="Mine" localSheetId="2">Last!$A$1</definedName><definedName name="Lost" localSheetId="9">1</definedName>"#;
    book.sheets[2].tables = vec![r#"<table id="1" name="T" displayName="T" ref="A1:B2"><tableColumns count="2"><tableColumn id="1" name="a"/><tableColumn id="2" name="b"/></tableColumns><tableStyleInfo name="TableStyleLight1"/></table>"#.into()];
    let data = book.bytes().unwrap();
    let opt = Default::default();
    let all = xlsx_read::workbook(&data, &opt).unwrap();
    let names = xlsx_read::names(&data, "", &opt).unwrap();
    assert_eq!(names.names, all.names);
    let ids: Vec<&str> = names.names.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids, ["name:Rate", "name:Costs", "name:Last!Mine", ""]);
    let mine = xlsx_read::names(&data, "last", &opt).unwrap().names;
    assert_eq!(mine, all.names[2..3]);
    let tables = xlsx_read::tables(&data, "", &opt).unwrap().tables;
    assert_eq!(tables, all.tables);
    assert_eq!(
        show_json(&tables[0]),
        r#"{"id":"table:T","at":"Last!A1:B2","name":"T","header":true,"style":"TableStyleLight1","columns":["a","b"]}"#
    );
    assert!(
        xlsx_read::tables(&data, "Budget", &opt)
            .unwrap()
            .tables
            .is_empty()
    );
}

/// replace runs a text.replace of "apple" over the whole workbook with more
/// fields, and returns where "pear" then is, or the error's code.
fn replace(more: &str) -> Result<Vec<String>, String> {
    let dir = TempDir::new();
    let src = book().write(&dir, "in.xlsx").unwrap();
    let json = format!(
        r#"{{"ops":[{{"op":"text.replace","at":"document","select":"apple","with":"pear"{more}}}]}}"#
    );
    let mut plan = xlsx_ops::parse_plan(json.as_bytes()).0.unwrap();
    crate::run(&src, &mut plan, &Default::default())
        .map_err(|e| refusal(&e).unwrap().code.to_string())?;
    let request = xlsx_read::FindRequest {
        query: "pear".into(),
        view: xlsx_model::VIEW_VALUES,
        ..Default::default()
    };
    let data = std::fs::read(&src).unwrap();
    let found = xlsx_read::find(&data, &request, &Default::default()).unwrap();
    Ok(found.matches.into_iter().map(|m| m.at).collect())
}

/// Matches count through the sheets in tab order.
#[test]
fn text_is_replaced_in_every_sheet() {
    let at = |list: &[&str]| Ok(list.iter().map(|s| s.to_string()).collect());
    assert_eq!(replace(""), Err(cli::CODE_AMBIGUOUS.to_string()));
    assert_eq!(
        replace(r#","all":true"#),
        at(&["Budget!A2", "Budget!A3", "Last!A1"])
    );
    assert_eq!(replace(r#","occurrence":3"#), at(&["Last!A1"]));
    assert_eq!(
        replace(r#","occurrence":4"#),
        Err(cli::CODE_NOT_FOUND.to_string())
    );
}

/// The columns of a table without a header row are those the plan gives, and
/// come back as read shows them.
#[test]
fn a_table_without_a_header_keeps_its_columns() {
    let add = |columns: &str| -> Result<String, String> {
        let dir = TempDir::new();
        let src = book().write(&dir, "in.xlsx").unwrap();
        let json = format!(
            r#"{{"ops":[{{"op":"table.add","at":"Last!D1:E2","name":"T","header":false,"columns":{columns}}}]}}"#
        );
        let mut plan = xlsx_ops::parse_plan(json.as_bytes()).0.unwrap();
        let res = crate::run(&src, &mut plan, &Default::default())
            .map_err(|e| refusal(&e).unwrap().path)?;
        Ok(show_json(&res.changed))
    };
    let shown = add(r#"["Item","Two_x000a_lines"]"#).unwrap();
    assert!(
        shown.contains(r#""columns":["Item","Two_x000a_lines"]"#),
        "{shown}"
    );
    for bad in [r#"["Item"]"#, r#"["Item","ITEM"]"#, r#"["Item",""]"#] {
        assert_eq!(add(bad), Err("ops[0].columns".into()), "{bad}");
    }
}
