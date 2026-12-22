//! Workbooks with defects, and operations whose result does not fit.
use crate::files::*;

/// text.replace that makes a cell's text longer than a cell holds is refused
/// at its field, naming the cell.
#[test]
fn text_replace_past_a_cells_length() {
    let f = FORMATS.iter().find(|f| f.name == "xlsx").unwrap();
    let (book, long) = ((f.base)(), "x".repeat(20000));
    let plan = f.plan(&format!(
        r#"{{"ops":[{{"op":"cell.set","at":"Sheet1!B2","value":"aa"}},{{"op":"text.replace","at":"Sheet1!B2","select":"a","with":"{long}","all":true}}]}}"#
    ));
    let out = f.out();
    let got = fails("a long text", &["xlsx", "apply", &book, &plan, "-o", &out]);
    assert_eq!(got.code, "operation_failed");
    assert_eq!(got.path, "ops[1].with");
    assert!(got.detail.contains("Sheet1!B2"), "{}", got.detail);
}

/// A sheet whose name an earlier one has, in any case, gets a note: an
/// address with that name means the first.
#[test]
fn sheets_with_one_name() {
    let f = FORMATS.iter().find(|f| f.name == "xlsx").unwrap();
    let book = (f.base)();
    let xml = String::from_utf8(parts(&book)["xl/workbook.xml"].clone()).unwrap();
    let at = xml.find("<sheet ").unwrap();
    let end = at + xml[at..].find("/>").unwrap() + 2;
    let sheet = &xml[at..end];
    for (name, want) in [("SHEET1", 1), ("Other", 0)] {
        let second = sheet.replace("\"Sheet1\"", &format!("\"{name}\""));
        let two = format!("{}{second}{}", &xml[..end], &xml[end..]);
        let text = ok(
            name,
            &[
                "xlsx",
                "read",
                &changed(&book, &[("xl/workbook.xml", Some(&two))]),
            ],
        );
        let same: Vec<_> = notes(&text)
            .into_iter()
            .filter(|n| n.1.contains("the same name"))
            .collect();
        assert_eq!(same.len(), want, "{text}");
        assert!(same.iter().all(|n| n.0 == "sheet:SHEET1"), "{same:?}");
    }
}
