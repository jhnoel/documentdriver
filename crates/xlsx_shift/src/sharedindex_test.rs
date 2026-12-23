use crate::*;
use std::rc::Rc;
use xlsx_formula::{Edit, EditKind::InsertRows, Sheets};

// A shared group is followed whatever its si, and the part of a split that
// no si is left for is written out.
#[test]
fn shared_index_range() {
    let sh = Rc::new(Sheets {
        own: "Info".into(),
        order: vec!["Data".into(), "Info".into()],
    });
    let e = Edit {
        sheet: "Data".into(),
        kind: InsertRows,
        at: 5,
        count: 1,
    };
    for (si, next) in [
        (999999999, Some(1000000000)),
        (4294967294, Some(4294967295)),
        (4294967295, None),
    ] {
        let mut rows = String::new();
        for row in 1..=5 {
            let (ref_, text) = if row == 1 {
                (r#" ref="B1:B5""#, "Data!A3")
            } else {
                ("", "")
            };
            rows += &format!(
                r#"<row r="{row}"><c r="B{row}"><f t="shared"{ref_} si="{si}">{text}</f></c></row>"#
            );
        }
        let src = format!(
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{rows}</sheetData></worksheet>"#
        );
        let edit = |row, text: &str, ref_: &str, si: Option<i64>| FormulaEdit {
            row,
            col: 2,
            text: text.into(),
            plain: si.is_none(),
            shared: si.is_some(),
            si: si.unwrap_or(0),
            ref_: ref_.into(),
        };
        let mut want = vec![edit(1, "Data!A3", "B1:B2", Some(si))];
        want.extend(match next {
            Some(_) => [
                edit(3, "Data!A6", "B3:B5", next),
                edit(4, "", "", next),
                edit(5, "", "", next),
            ],
            None => [
                edit(3, "Data!A6", "", None),
                edit(4, "Data!A7", "", None),
                edit(5, "Data!A8", "", None),
            ],
        });
        let (edits, _) = other_sheet(&src, &sh, &e).unwrap();
        assert_eq!(edits, want, "si {si}");
    }
}
