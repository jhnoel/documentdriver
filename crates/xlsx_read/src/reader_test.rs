//! BookReader against cells and comments: each of its reads is what a read
//! on its own returns.
use crate::fixtures_test::{Fx, FxSheet, XMLNS};
use crate::*;

/// Sheets read twice, a chartsheet, a sheet that does not parse, and shared
/// strings that cannot be read: the same results, notes included, whatever
/// was read before.
#[test]
fn reads_as_each_alone() {
    let busy = r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" s="1"><v>2</v></c><c r="A1"><v>3</v></c></row>"#;
    let sheet = |name, rows: &str| FxSheet {
        name,
        rows: rows.into(),
        ..FxSheet::default()
    };
    let data = Fx {
        sheets: vec![
            sheet("One", busy),
            sheet("Plain", r#"<row r="1"><c r="A1"><v>1</v></c></row>"#),
            FxSheet {
                name: "Chart",
                kind: "chartsheet",
                ..FxSheet::default()
            },
            FxSheet {
                name: "Broken",
                raw: format!("<worksheet {XMLNS}><sheetData><row></sheetData></worksheet>"),
                ..FxSheet::default()
            },
            sheet("Two", busy),
        ],
        sst_raw: "<sst><si>",
        ..Fx::default()
    }
    .zip();
    let opt = Options::default();
    let mut reader = BookReader::new(&data, &opt);
    for name in [
        "Plain", "One", "Chart", "Two", "Broken", "Two", "One", "Nope", "Plain",
    ] {
        let req = CellsRequest {
            sheet: format!("sheet:{name}"),
            styles: true,
            ..CellsRequest::default()
        };
        let show = |r: gostd::Result<CellsResult>| {
            r.map(|c| cli::marshal(&c).unwrap())
                .map_err(|e| e.to_string())
        };
        assert_eq!(
            show(reader.cells(&req)),
            show(cells(&data, &req, &opt)),
            "{name}"
        );
        let show = |r: gostd::Result<CommentsResult>| {
            r.map(|c| cli::marshal(&c).unwrap())
                .map_err(|e| e.to_string())
        };
        assert_eq!(
            show(reader.comments(name)),
            show(comments(&data, name, &opt)),
            "{name}"
        );
    }
}
