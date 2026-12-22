//! CellsReader::ranges against cells: what one scan of a sheet returns for
//! many ranges is what a read of each returns.
use crate::fixtures_test::{Fx, FxSheet, XMLNS};
use crate::*;
use std::rc::Rc;
use xlsx_formula::column_name;

const ROWS: usize = 40;

/// busy_sheet is a worksheet with every kind of cell and unit a cut read
/// counts, some of them defective.
fn busy_sheet(prefix_rows: bool) -> String {
    let mut rows = String::new();
    for r in 1..=ROWS {
        if r % 11 == 0 {
            continue; // no row at all
        }
        let ns = if prefix_rows && r == 30 {
            r#" xmlns:q="urn:q""#
        } else {
            ""
        };
        rows += &format!(
            r#"<row r="{r}"{ns}{}>"#,
            if r % 7 == 0 { r#" hidden="1""# } else { "" }
        );
        rows += &format!(r#"<c r="A{r}" t="s"><v>{}</v></c>"#, r % 3);
        rows += &match r {
            2 => r#"<c r="B2" cm="1"><f t="array" ref="B2:D4">SEQUENCE(3,3)</f><v>1</v></c><c r="C2"><v>2</v></c><c r="D2"><v>3</v></c>"#.into(),
            3 | 4 => format!(r#"<c r="B{r}"><v>4</v></c><c r="C{r}"><v>5</v></c><c r="D{r}"><v>6</v></c>"#),
            _ => format!(r#"<c r="B{r}" t="inlineStr"><is><t>{}</t></is></c><c r="D{r}" s="1"/>"#, "text ".repeat(r % 5)),
        };
        // Two shared groups that use one index again, a child in a row of
        // its own range or not.
        rows += &match r {
            5 | 20 => format!(
                r#"<c r="F{r}"><f t="shared" ref="F{r}:F{}" si="0">A{r}*{r}</f><v>1</v></c>"#,
                r + 9
            ),
            6..=14 | 21..=29 => format!(r#"<c r="F{r}"><f t="shared" si="0"/><v>1</v></c>"#),
            _ => format!(r#"<c r="F{r}"><f>SUM(A{r}:D{r})</f></c>"#),
        };
        if r == 9 {
            rows += r#"<c r="E9"><v>out of order</v></c><c r="H8"><v>1</v></c>"#;
        }
        rows += "</row>";
    }
    rows += r#"<row r="3"><c r="A3"><v>again</v></c></row>"#;
    let merges: String = (1..=ROWS)
        .step_by(3)
        .map(|r| format!(r#"<mergeCell ref="A{r}:B{}"/>"#, r + r % 4))
        .collect();
    let links: String = (2..=ROWS)
        .step_by(4)
        .map(|r| {
            format!(
                r#"<hyperlink ref="{}{r}" location="Other!A{r}" display="d{r}"/>"#,
                column_name(1 + r as i64 % 6)
            )
        })
        .collect();
    format!(
        concat!(
            r#"<worksheet {}><sheetData>{}</sheetData><mergeCells>{}<mergeCell ref="H50:J60"/></mergeCells>"#,
            r#"<conditionalFormatting sqref="C3:C9 A20:B21"><cfRule type="cellIs" priority="1" operator="greaterThan"><formula>3</formula></cfRule></conditionalFormatting>"#,
            r#"<dataValidations count="1"><dataValidation type="whole" sqref="D1:D5 F12"><formula1>1</formula1><formula2>9</formula2></dataValidation></dataValidations>"#,
            r#"<hyperlinks>{}<hyperlink ref="A1" r:id="rIdNone"/></hyperlinks></worksheet>"#
        ),
        XMLNS, rows, merges, links
    )
}

/// book is a workbook of two busy sheets (one that declares a namespace in a
/// late row), a chart sheet and a sheet that stops being well formed.
fn book() -> Vec<u8> {
    let sheet = |name, raw| FxSheet {
        name,
        raw,
        ..FxSheet::default()
    };
    let broken = format!(
        r#"<worksheet {XMLNS}><sheetData><row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></row></sheetData></worksheet>"#
    );
    let chart = FxSheet {
        name: "Chart",
        kind: "chartsheet",
        ..FxSheet::default()
    };
    Fx {
        sheets: vec![
            sheet("Busy", busy_sheet(false)),
            sheet("Other", busy_sheet(true)),
            chart,
            sheet("Broken", broken),
        ],
        sst: vec!["<t>zero</t>", "<t>one &amp; one</t>", "<t></t>"],
        ..Fx::default()
    }
    .zip()
}

/// check compares a read of ids together with a read of each on its own, in
/// both forms, and returns how many were cut and how many failed.
fn check(data: &[u8], ids: &[String], limit: i64, max_output: i64) -> [usize; 2] {
    let opt = Options {
        max_output,
        ..Options::default()
    };
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut seen = [0, 0];
    for hyperlinks in [false, true] {
        let mut got = vec![None; ids.len()];
        CellsReader::new(data, &opt)
            .ranges(&ids, RangesRequest { limit, hyperlinks }, |i, read| {
                let shown = read
                    .map(|c| (c.cells.marshal_json().unwrap(), c.truncated, c.hyperlinks))
                    .map_err(|err| err.to_string());
                assert!(got[i].replace(shown).is_none(), "{} is given twice", ids[i]);
                Ok(())
            })
            .unwrap();
        for (id, got) in ids.iter().zip(got) {
            let req = CellsRequest {
                range: (*id).into(),
                limit,
                cells_only: !hyperlinks,
                ..CellsRequest::default()
            };
            let want = cells(data, &req, &opt)
                .map(|c| (c.cells.marshal_json().unwrap(), c.truncated, c.hyperlinks))
                .map_err(|err| err.to_string());
            seen[0] += usize::from(want.as_ref().is_ok_and(|w| w.1.is_some()));
            seen[1] += usize::from(want.is_err());
            assert_eq!(
                got,
                Some(want),
                "{id}, limit {limit}, output {max_output}, hyperlinks {hyperlinks}, among {ids:?}"
            );
        }
    }
    seen
}

/// ranges_of is n ranges on the sheets, of every kind and size, from a
/// fixed sequence of numbers.
fn ranges_of(n: usize, sheets: &[&str], seed: u64) -> Vec<String> {
    let mut x = seed;
    let mut next = |n: u64| {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (x >> 33) % n
    };
    let mut ids = Vec::new();
    for _ in 0..n {
        let sheet = sheets[next(sheets.len() as u64) as usize];
        let (r, c) = (1 + next(ROWS as u64 + 12), 1 + next(9));
        let (r2, c2) = (r + next(25), c + next(6));
        let name = |c: u64| column_name(c as i64);
        ids.push(match next(8) {
            0 => format!("{sheet}!{r}:{r2}"),
            1 => format!("{sheet}!{}:{}", name(c), name(c2)),
            2..=4 => format!("{sheet}!{}{r}", name(c)),
            5 => format!("{sheet}!{}{r}:{}{r}", name(c), name(c2)),
            _ => format!("{sheet}!{}{r}:{}{r2}", name(c), name(c2)),
        });
    }
    ids
}

#[test]
fn many_ranges_read_as_each_alone() {
    let data = book();
    let mut seen = [0, 0];
    for seed in 0..5 {
        for (limit, max_output) in [
            (0, 0),
            (1, 0),
            (7, 0),
            (30, 0),
            (0, 60),
            (0, 400),
            (12, 700),
        ] {
            let [cut, failed] = check(
                &data,
                &ranges_of(25, &["Busy", "Other"], seed),
                limit,
                max_output,
            );
            seen = [seen[0] + cut, seen[1] + failed];
        }
    }
    assert!(
        seen.iter().all(|&n| n > 30),
        "cut and failed reads: {seen:?}"
    );
}

#[test]
fn what_cannot_be_read_together_is_read_alone() {
    let data = book();
    let mut ids: Vec<String> = [
        "Busy!A1",
        "Chart!A1",
        "Broken!A1",
        "sheet:Other",
        "Broken!A2",
        "Missing!A1",
        "Broken!A1:A9",
        "not an address",
        "Busy!A1",
        "Chart!B2",
        "busy!F6",
    ]
    .map(String::from)
    .into();
    ids.extend(ranges_of(8, &["Other", "Broken"], 5));
    for limit in [0, 3] {
        assert!(check(&data, &ids, limit, 0)[1] > 0);
    }
    assert_eq!(
        check(b"not a package", &["A!A1".into(), "A!A2".into()], 0, 0),
        [0, 4]
    );
}

#[test]
fn many_ranges_on_one_row() {
    let cells: String = (1..=1600)
        .map(|c| format!(r#"<c r="{}2"><v>{c}</v></c>"#, column_name(c)))
        .collect();
    let rows = format!(r#"<row r="1"><c r="A1"><v>0</v></c></row><row r="2">{cells}</row>"#);
    let data = Fx {
        sheets: vec![FxSheet {
            name: "Wide",
            rows,
            ..FxSheet::default()
        }],
        ..Fx::default()
    }
    .zip();
    let ids: Vec<String> = (1..=1600)
        .rev()
        .step_by(2)
        .map(|c| format!("Wide!{0}2:{0}3", column_name(c)))
        .collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut n = 0;
    CellsReader::new(&data, &Options::default())
        .ranges(
            &ids,
            RangesRequest {
                limit: DEFAULT_LIMIT,
                hyperlinks: false,
            },
            |i, read| {
                let c = 1600 - 2 * i;
                assert_eq!(
                    read?.cells.marshal_json()?,
                    format!(r#"{{"{}2":{c}}}"#, column_name(c as i64)).into_bytes()
                );
                n += 1;
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(n, 800);
}

/// A unit that reaches far below those that begin after it is found from
/// any row it covers.
#[test]
fn a_long_unit_among_short_ones() {
    let rows: String = (1..=60)
        .map(|r| format!(r#"<row r="{r}"><c r="A{r}"><v>{r}</v></c></row>"#))
        .collect();
    let link = |at: &str| format!(r#"<hyperlink ref="{at}" location="Long!A1"/>"#);
    let links = ["A1:A50", "C2", "C3", "C40", "C41:C42", "C55"]
        .map(link)
        .concat();
    let raw = format!(
        "<worksheet {XMLNS}><sheetData>{rows}</sheetData><hyperlinks>{links}</hyperlinks></worksheet>"
    );
    let data = Fx {
        sheets: vec![FxSheet {
            name: "Long",
            raw,
            ..FxSheet::default()
        }],
        ..Fx::default()
    }
    .zip();
    let ids = [
        "Long!A20:D30",
        "Long!A50",
        "Long!A5:A60",
        "Long!C41:D60",
        "Long!20:45",
    ]
    .map(String::from);
    assert_eq!(check(&data, &ids, 0, 0), [0, 0]);
    assert!(check(&data, &ids, 4, 0)[0] > 0);
}

/// A BookReader gives what the functions give, however often it is asked, and
/// its reads share the tree of a part.
#[test]
fn a_book_reader_shares_trees() {
    let data = Rc::new(book());
    let opt = Options::default();
    let r = BookReader::new(&data, &opt);
    let shown = |v: gostd::Result<String>| v.map_err(|err| err.to_string());
    let json = |b: gostd::Result<Vec<u8>>| b.map(|b| String::from_utf8_lossy(&b).into_owned());
    for _ in 0..2 {
        assert_eq!(
            shown(r.workbook().and_then(|v| json(cli::marshal(&v)))),
            shown(workbook(&data, &opt).and_then(|v| json(cli::marshal(&v)))),
        );
        for name in ["Busy", "Chart", "Broken", "None"] {
            let req = CellsRequest {
                sheet: format!("sheet:{name}"),
                styles: true,
                ..CellsRequest::default()
            };
            assert_eq!(
                shown(r.cells(&req).and_then(|v| json(cli::marshal(&v)))),
                shown(cells(&data, &req, &opt).and_then(|v| json(cli::marshal(&v)))),
            );
            assert_eq!(
                shown(r.comments(name).and_then(|v| json(cli::marshal(&v)))),
                shown(comments(&data, name, &opt).and_then(|v| json(cli::marshal(&v)))),
            );
        }
    }
    let root = || {
        let b = r.open().unwrap();
        let wb = xlsx_sml::workbook_part(&b.pkg).unwrap();
        b.pkg.part(&wb).unwrap().tree().unwrap().root().unwrap()
    };
    assert!(root() == root());
}
