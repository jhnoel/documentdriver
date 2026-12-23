//! What an edit result says of each kind of effect: every one is in changed,
//! as read shows it, or in deleted.
use crate::laws_test::refusal;
use crate::testbook::{Book, Sheet};
use crate::*;
use laws::TempDir;

/// The sheets Data (three rows of two columns) and Other.
fn book() -> Vec<u8> {
    let row = |r: i64| {
        format!(r#"<row r="{r}"><c r="A{r}"><v>{r}</v></c><c r="B{r}"><v>{r}0</v></c></row>"#)
    };
    let sheet = |name: &str, rows: String| Sheet {
        name: name.into(),
        rows,
        ..Default::default()
    };
    let book = Book {
        sheets: vec![
            sheet("Data", (1..4).map(row).collect()),
            sheet("Other", String::new()),
        ],
        ..Default::default()
    };
    book.bytes().unwrap()
}

/// edited applies each plan to what the one before made of book, and returns
/// what the last one did: changed, deleted and the hazards' kinds.
fn edited(plans: &[&str]) -> gostd::Result<(Vec<String>, Vec<String>, Vec<String>)> {
    let dir = TempDir::new();
    let path = dir.file("in.xlsx");
    std::fs::write(&path, book()).unwrap();
    let mut last = Default::default();
    for text in plans {
        let (plan, errs) = xlsx_ops::parse_plan(text.as_bytes());
        let res = run(
            &path,
            &mut plan.unwrap_or_else(|| panic!("{text}: {errs:?}")),
            &Options::default(),
        )?;
        let changed = res.changed.iter();
        let text = |raw: &gostd::json::RawMessage| String::from_utf8(raw.0.to_vec()).unwrap();
        last = (
            changed.map(text).collect(),
            res.deleted,
            res.hazards.into_iter().map(|h| h.kind).collect(),
        );
    }
    Ok(last)
}

/// changed is what the last of plans says changed; it deletes nothing.
fn changed(plans: &[&str]) -> Vec<String> {
    let (changed, deleted, _) = edited(plans).unwrap();
    assert_eq!(deleted, [""; 0], "{plans:?}");
    changed
}

/// An effect on something that has no address of its own is in the entry of
/// its cells, rows or columns, also when it went.
#[test]
fn effects_without_an_address() {
    let link =
        r#"{"ops":[{"op":"range.set_hyperlink","at":"Data!A1","url":"https://a.example/"}]}"#;
    let comment = r#"{"author":"Ann","ops":[{"op":"comment.add","at":"Data!A1","text":"hi"}]}"#;
    let merge = r#"{"ops":[{"op":"cell.merge","at":"Data!D1:E1"}]}"#;
    let filter = r#"{"ops":[{"op":"range.set_auto_filter","at":"Data!A1:B1"}]}"#;
    let list = r#"{"ops":[{"op":"range.set_validation","at":"Data!A1","type":"whole","operator":"greater_than","formula1":"=1"}]}"#;
    for (plans, want) in [
        (
            vec![link],
            r#"{"id":"Data!A1","cells":{"A1":1},"hyperlinks":[{"at":"Data!A1","url":"https://a.example/"}]}"#,
        ),
        (
            vec![
                link,
                r#"{"ops":[{"op":"range.delete_hyperlink","at":"Data!A1"}]}"#,
            ],
            r#"{"id":"Data!A1","cells":{"A1":1},"hyperlinks":[]}"#,
        ),
        (
            vec![comment],
            r#"{"id":"Data!A1","cells":{"A1":1},"comments":[{"at":"Data!A1","author":"Ann","text":"hi"}]}"#,
        ),
        (
            vec![
                comment,
                r#"{"ops":[{"op":"comment.set","at":"Data!A1","text":"ho"}]}"#,
            ],
            r#"{"id":"Data!A1","cells":{"A1":1},"comments":[{"at":"Data!A1","author":"Ann","text":"ho"}]}"#,
        ),
        (
            vec![
                comment,
                r#"{"ops":[{"op":"comment.delete","at":"Data!A1"}]}"#,
            ],
            r#"{"id":"Data!A1","cells":{"A1":1},"comments":[]}"#,
        ),
        (
            vec![merge],
            r#"{"id":"Data!D1:E1","cells":{},"merges":["Data!D1:E1"]}"#,
        ),
        (
            vec![merge, r#"{"ops":[{"op":"cell.split","at":"Data!D1:E1"}]}"#],
            r#"{"id":"Data!D1:E1","cells":{},"merges":[]}"#,
        ),
        (
            vec![
                filter,
                r#"{"ops":[{"op":"range.delete_auto_filter","at":"sheet:Data"}]}"#,
            ],
            r#"{"id":"Data!A1:B1","cells":{"A1":1,"B1":10},"auto_filter":{}}"#,
        ),
        (
            vec![
                list,
                r#"{"ops":[{"op":"range.delete_validation","at":"Data!A1"}]}"#,
            ],
            r#"{"id":"Data!A1","cells":{"A1":1},"validations":[]}"#,
        ),
        (
            vec![r#"{"ops":[{"op":"range.format","at":"Data!A1","bold":true}]}"#],
            r#"{"id":"Data!A1","cells":{"A1":1},"styles":[{"at":"Data!A1","bold":true}]}"#,
        ),
        (
            vec![r#"{"ops":[{"op":"column.format","at":"Data!B:C","width":20}]}"#],
            r#"{"id":"Data!B:C","columns":[{"at":"Data!B:C","width":20}],"hidden":[]}"#,
        ),
        (
            vec![r#"{"ops":[{"op":"row.format","at":"Data!2:2","height":30,"hidden":true}]}"#],
            r#"{"id":"Data!2:2","rows":[{"at":"Data!2:2","height":30}],"hidden":["Data!2:2"]}"#,
        ),
        (
            vec![r#"{"ops":[{"op":"document.set_properties","title":"T"}]}"#],
            r#"{"id":"document","properties":{"title":"T"}}"#,
        ),
    ] {
        assert_eq!(changed(&plans), [want], "{plans:?}");
    }
}

/// A sheet's entry is read's, with its settings; a rename says what the sheet
/// and the names of its scope were, and deletes nothing.
#[test]
fn sheets_and_renames() {
    let sheet = r#""dimension":"Data!A1:B3""#;
    let set = r#"{"ops":[{"op":"sheet.set","at":"sheet:Other","state":"hidden"},{"op":"sheet.set","at":"sheet:Data","freeze":"A2"}]}"#;
    let got = changed(&[set]).concat();
    for want in [r#""name":"Other","state":"hidden""#, r#""freeze":"A2""#] {
        assert!(got.contains(want), "{got}");
    }
    let name =
        r#"{"ops":[{"op":"name.add","name":"Loc","scope":"sheet:Data","refers_to":"=Data!$A$1"}]}"#;
    let rename = |old: &str, new: &str| {
        format!(r#"{{"op":"sheet.rename","at":"sheet:{old}","name":"{new}"}}"#)
    };
    let plan = |ops: &[String]| format!(r#"{{"ops":[{}]}}"#, ops.join(","));
    let got = changed(&[name, &plan(&[rename("Data", "New")])]);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got[0].starts_with(r#"{"id":"sheet:New","#), "{got:?}");
    assert!(got[0].contains(r#""was":"sheet:Data""#), "{got:?}");
    let want = r#"{"id":"name:New!Loc","was":"name:Data!Loc","name":"Loc","scope":"sheet:New","refers_to":"=New!$A$1"}"#;
    assert_eq!(got[1], want);
    // There and back is no rename; two sheets that trade names are two.
    let back = plan(&[rename("Data", "T"), rename("T", "Data")]);
    assert_eq!(changed(&[&back]), [""; 0]);
    let trade = [("Data", "T"), ("Other", "Data"), ("T", "Other")];
    let got = changed(&[&plan(&trade.map(|(a, b)| rename(a, b)))]).concat();
    for was in ["sheet:Data", "sheet:Other"] {
        assert!(got.contains(&format!(r#""was":"{was}""#)), "{got}");
    }
    assert!(!got.contains(sheet), "{got}");
    // A sheet renamed and then deleted is deleted under its input address.
    let gone = plan(&[
        rename("Data", "T"),
        r#"{"op":"sheet.delete","at":"sheet:T"}"#.into(),
    ]);
    let (changed_, deleted, _) = edited(&[name, &gone]).unwrap();
    assert_eq!(
        (changed_.len(), deleted),
        (0, vec!["sheet:Data".to_string()])
    );
    // A sheet that only moved is listed beside other operations too.
    let moved = r#"{"ops":[{"op":"sheet.reorder","at":"sheet:Data","to":"sheet:Other","position":"after"},{"op":"cell.set","at":"Other!A1","value":1}]}"#;
    assert!(changed(&[moved])[1].starts_with(r#"{"id":"sheet:Data","#));
}

/// A cell is listed once, in its final state, and stale values are said of
/// every save of a workbook that asks for a recalculation.
#[test]
fn once_and_stale() {
    let plan = r#"{"ops":[{"op":"cell.set","at":"Data!B2","value":3},{"op":"range.format","at":"Data!A2:B2","bold":true},{"op":"cell.set","at":"Data!B2","value":4}]}"#;
    let want =
        r#"{"id":"Data!A2:B2","cells":{"A2":2,"B2":4},"styles":[{"at":"Data!A2:B2","bold":true}]}"#;
    assert_eq!(changed(&[plan]), [want]);
    let format = r#"{"ops":[{"op":"range.format","at":"Data!A1","bold":true}]}"#;
    assert_eq!(edited(&[format]).unwrap().2, [""; 0]);
    assert_eq!(edited(&[plan, format]).unwrap().2, ["stale_values"]);
}

/// A name may refer to a formula written without its =.
#[test]
fn a_name_without_the_equals_sign() {
    let add = |to: &str| {
        let plan = format!(r#"{{"ops":[{{"op":"name.add","name":"Rate","refers_to":"{to}"}}]}}"#);
        changed(&[&plan])
    };
    assert_eq!(add("Data!$A$1"), add("=Data!$A$1"));
    let set = r#"{"ops":[{"op":"name.set","at":"name:Rate","refers_to":"0.2"}]}"#;
    let plan = r#"{"ops":[{"op":"name.add","name":"Rate","refers_to":"=1"}]}"#;
    assert!(changed(&[plan, set])[0].contains(r#""refers_to":"=0.2""#));
}

/// A row or column edit that would move comments names them, and says what a
/// plan can do.
#[test]
fn comments_in_the_way() {
    let add = r#"{"author":"Ann","ops":[{"op":"comment.add","at":"Data!B3","text":"b"},{"op":"comment.add","at":"Data!A2","text":"a"},{"op":"comment.add","at":"Data!A1","text":"c"}]}"#;
    for (op, want) in [
        (
            r#""row.insert","at":"Data!2:2","position":"before""#,
            "the comments at Data!A2, Data!B3",
        ),
        (
            r#""row.insert","at":"Data!3:3","position":"after""#,
            "the boxes of the comments at Data!A1, Data!A2, Data!B3",
        ),
        (
            r#""column.delete","at":"Data!B:B""#,
            "the comment at Data!B3",
        ),
    ] {
        let err = edited(&[add, &format!(r#"{{"ops":[{{"op":{op}}}]}}"#)]).unwrap_err();
        let e = refusal(&err).expect("a contract error");
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            (cli::CODE_OPERATION_FAILED, "ops[0].at")
        );
        assert_eq!(e.detail, want);
        assert!(
            e.message.ends_with(want) && e.hint.contains("comment.delete"),
            "{e:?}"
        );
    }
    let after = r#"{"ops":[{"op":"row.insert","at":"Data!99:99","position":"after"}]}"#;
    assert!(edited(&[add, after]).is_ok());
}

/// Both lists are in the workbook's order, a sheet before what is on it,
/// whatever the order of the operations.
#[test]
fn lists_in_order() {
    let ids = |plans: &[&str]| -> (Vec<String>, Vec<String>) {
        let (changed, deleted, _) = edited(plans).unwrap();
        let id = |entry: &String| entry.split('"').nth(3).unwrap().to_string();
        (changed.iter().map(id).collect(), deleted)
    };
    let add = r#"{"ops":[{"op":"name.add","name":"Rate","refers_to":"=1"},{"op":"name.add","name":"Loc","scope":"sheet:Data","refers_to":"=1"},{"op":"cell.set","at":"Other!A1","value":1},{"op":"cell.set","at":"Other!C1","value":"H"},{"op":"table.add","at":"Other!C1:C2","name":"T","header":true},{"op":"cell.set","at":"Data!B3","value":"x"},{"op":"cell.set","at":"Data!A2","value":1.5},{"op":"sheet.set","at":"sheet:Other","freeze":"A2"},{"op":"sheet.set","at":"sheet:Data","freeze":"A2"},{"op":"document.set_properties","title":"T"}]}"#;
    let want = [
        "document",
        "sheet:Data",
        "Data!A2",
        "Data!B3",
        "name:Data!Loc",
        "sheet:Other",
        "Other!A1",
        "Other!C1",
        "table:T",
        "name:Rate",
    ];
    assert_eq!(ids(&[add]).0, want);
    let delete = r#"{"ops":[{"op":"name.delete","at":"name:Rate"},{"op":"table.delete","at":"table:T"},{"op":"row.delete","at":"Data!3:3"},{"op":"name.delete","at":"name:Data!Loc"},{"op":"row.delete","at":"Data!1:1"}]}"#;
    let want = [
        "Data!1:1",
        "Data!3:3",
        "name:Data!Loc",
        "table:T",
        "name:Rate",
    ];
    assert_eq!(ids(&[add, delete]).1, want);
    // A deleted sheet stands for its table.
    let sheet = r#"{"ops":[{"op":"name.delete","at":"name:Rate"},{"op":"sheet.delete","at":"sheet:Other"}]}"#;
    assert_eq!(ids(&[add, sheet]).1, ["sheet:Other", "name:Rate"]);
}

/// Of the document's properties, those that changed are listed.
#[test]
fn changed_properties() {
    let set = |fields: &str| format!(r#"{{"ops":[{{"op":"document.set_properties",{fields}}}]}}"#);
    let first = set(r#""title":"T","subject":"S""#);
    let got = changed(&[&first, &set(r#""title":"T","subject":"U""#)]);
    assert_eq!(got, [r#"{"id":"document","properties":{"subject":"U"}}"#]);
}

/// Where only a sheet, rows or columns fit, a bare sheet name and a single
/// row or column are other spellings of them.
#[test]
fn short_addresses() {
    for (short, long) in [
        (
            r#""sheet.set","at":"Other","state":"hidden""#,
            r#""sheet.set","at":"sheet:Other","state":"hidden""#,
        ),
        (
            r#""sheet.rename","at":"'Other'","name":"N""#,
            r#""sheet.rename","at":"sheet:Other","name":"N""#,
        ),
        (
            r#""sheet.reorder","at":"Data","to":"Other","position":"after""#,
            r#""sheet.reorder","at":"sheet:Data","to":"sheet:Other","position":"after""#,
        ),
        (
            r#""column.format","at":"Data!A","width":9"#,
            r#""column.format","at":"Data!A:A","width":9"#,
        ),
        (
            r#""column.delete","at":"Data!B""#,
            r#""column.delete","at":"Data!B:B""#,
        ),
        (
            r#""row.insert","at":"Data!2","position":"after""#,
            r#""row.insert","at":"Data!2:2","position":"after""#,
        ),
    ] {
        let plan = |op: &str| format!(r#"{{"ops":[{{"op":{op}}}]}}"#);
        assert_eq!(
            edited(&[&plan(short)]).unwrap(),
            edited(&[&plan(long)]).unwrap()
        );
    }
    for (op, hint) in [
        (
            r#""cell.set","at":"Q1 plan!B2","value":1"#,
            "write 'Q1 plan'!B2",
        ),
        (
            r#""range.clear","at":"Q1 plan!B2:C3""#,
            "write 'Q1 plan'!B2:C3",
        ),
        (
            r#""range.clear","at":"Data!A""#,
            "write a sheet-qualified range, such as Budget!A1:D10",
        ),
    ] {
        let (_, errs) = xlsx_ops::parse_plan(format!(r#"{{"ops":[{{"op":{op}}}]}}"#).as_bytes());
        assert_eq!(errs.0[0].hint, hint);
    }
}
