//! Where sheet.add puts a sheet.
use crate::laws_test::*;
use laws::TempDir;
use xlsx_ops::{Position, SheetAdd, SheetAddress, at_sheet};

/// The names of the sheets, in tab order, after sheet.add of New at to.
fn order(to: Option<SheetAddress>, position: &str) -> gostd::Result<Vec<String>> {
    let dir = TempDir::new();
    let (src, dst) = (v2_book().write(&dir, "in.xlsx")?, dir.file("out.xlsx"));
    let add = law_op(SheetAdd {
        name: "New".into(),
        position: to.is_some().then(|| Position(position.into())),
        to,
        ..SheetAdd::default()
    });
    law_run(&src, &dst, &[add])?;
    let data = std::fs::read(&dst)?;
    let read = xlsx_read::workbook(&data, &Default::default())?;
    Ok(read.sheets.into_iter().map(|s| s.name).collect())
}

/// Without to a new sheet is the last; with it, before or after that sheet.
#[test]
fn sheet_add_to() {
    let last = order(None, "").unwrap();
    let (new, old) = last.split_last().unwrap();
    assert_eq!(new, "New");
    for (i, name) in old.iter().enumerate() {
        for (position, at) in [("before", i), ("after", i + 1)] {
            let mut want = old.to_vec();
            want.insert(at, "New".into());
            let to = Some(at_sheet(&format!("sheet:{name}")));
            assert_eq!(order(to, position).unwrap(), want, "{position} {name}");
        }
    }
    let e = refusal(&order(Some(at_sheet("sheet:Nope")), "after").unwrap_err()).unwrap();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        (cli::CODE_NOT_FOUND, "ops[0].to")
    );
}
