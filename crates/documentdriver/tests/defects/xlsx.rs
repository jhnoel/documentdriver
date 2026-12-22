//! Workbooks an operation cannot change as asked.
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
