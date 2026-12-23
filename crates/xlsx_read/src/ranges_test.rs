//! CellsReader::ranges against cells: what one scan of a sheet returns for
//! many ranges is what a read of each returns.
use crate::fixtures_test::{Fx, FxSheet, XMLNS};
use crate::*;
use xlsx_formula::column_name;
use xlsx_model::Shows;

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

/// asked is a request of shows of each of ids.
fn asked<'a>(ids: &[&'a str], shows: Shows) -> Vec<RangeRequest<'a>> {
    ids.iter().map(|&at| RangeRequest { at, shows }).collect()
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
        let shows = match hyperlinks {
            true => Shows::CELLS.or(Shows::HYPERLINKS),
            false => Shows::CELLS,
        };
        let mut got = vec![None; ids.len()];
        CellsReader::new(data, &opt)
            .ranges(&asked(&ids, shows), limit, |i, read| {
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

/// Every fact of ranges read together is that of a read of each on its own.
#[test]
fn every_list() {
    let data = book();
    let shows = [
        Shows::CELLS,
        Shows::MERGES,
        Shows::HYPERLINKS,
        Shows::VALIDATIONS,
        Shows::CONDITIONAL_FORMATS,
        Shows::AUTO_FILTER,
        Shows::STYLES,
    ]
    .into_iter()
    .fold(Shows::default(), Shows::or);
    let ids = ranges_of(40, &["Busy"], 3);
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let opt = Options::default();
    let mut seen = 0;
    CellsReader::new(&data, &opt)
        .ranges(&asked(&ids, shows), 0, |i, read| {
            let req = CellsRequest {
                range: ids[i].into(),
                styles: true,
                ..CellsRequest::default()
            };
            let (read, alone) = (read?, cells(&data, &req, &opt)?);
            let text = |v: &dyn gostd::json::ToJson| String::from_utf8(cli::marshal(v).unwrap());
            assert_eq!(read.merges, alone.merges, "{}", ids[i]);
            assert_eq!(read.hyperlinks, alone.hyperlinks, "{}", ids[i]);
            assert_eq!(text(&read.validations), text(&alone.validations));
            assert_eq!(
                text(&read.conditional_formats),
                text(&alone.conditional_formats)
            );
            assert_eq!(read.auto_filter, alone.auto_filter);
            assert_eq!(Some(read.styles), alone.styles, "{}", ids[i]);
            seen += read.merges.len() + read.hyperlinks.len();
            Ok(())
        })
        .unwrap();
    assert!(seen > 0);
}

/// Sizes set by hand and hidden lines, of a run of columns or rows and of a
/// sheet with --detail styles.
#[test]
fn line_sizes_of_runs() {
    let raw = format!(
        "<worksheet {XMLNS}><cols>{}</cols><sheetData>{}</sheetData></worksheet>",
        concat!(
            r#"<col min="1" max="1" width="9.5"/>"#,
            r#"<col min="2" max="3" width="20" customWidth="1"/>"#,
            r#"<col min="4" max="4" width="20" customWidth="1" hidden="1"/>"#
        ),
        concat!(
            r#"<row r="1" ht="12"><c r="A1"><v>1</v></c></row>"#,
            r#"<row r="2" ht="30" customHeight="1"/><row r="3" ht="30" customHeight="1"/>"#,
            r#"<row r="5" ht="30" customHeight="1" hidden="1"/>"#
        ),
    );
    let data = Fx {
        sheets: vec![FxSheet {
            name: "Z",
            raw,
            ..FxSheet::default()
        }],
        ..Fx::default()
    }
    .zip();
    let opt = Options::default();
    let ids = ["Z!C:E", "Z!3:5"];
    let mut got = [String::new(), String::new()];
    let show = |columns: &[ColumnEntry], rows: &[RowEntry], hidden: &[String]| {
        let columns = columns.iter().map(|c| format!("{} {}", c.at, c.width));
        let rows = rows.iter().map(|r| format!("{} {}", r.at, r.height));
        let hidden = hidden.iter().map(|at| format!("{at} hidden"));
        columns
            .chain(rows)
            .chain(hidden)
            .collect::<Vec<_>>()
            .join(", ")
    };
    CellsReader::new(&data, &opt)
        .ranges(&asked(&ids, Shows::SIZES), 0, |i, read| {
            let read = read?;
            got[i] = show(&read.columns, &read.rows, &read.hidden);
            assert!(read.cells.len() == 0 && read.truncated.is_none());
            Ok(())
        })
        .unwrap();
    assert_eq!(got[0], "Z!C:D 20, Z!D:D hidden");
    assert_eq!(got[1], "Z!3:3 30, Z!5:5 30, Z!5:5 hidden");
    let req = CellsRequest {
        sheet: "sheet:Z".into(),
        styles: true,
        ..CellsRequest::default()
    };
    let read = cells(&data, &req, &opt).unwrap();
    assert_eq!(
        show(&read.columns.unwrap(), &read.rows.unwrap(), &read.hidden),
        "Z!B:D 20, Z!2:3 30, Z!5:5 30, Z!5:5 hidden, Z!D:D hidden"
    );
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
        .ranges(&asked(&ids, Shows::CELLS), DEFAULT_LIMIT, |i, read| {
            let c = 1600 - 2 * i;
            assert_eq!(
                read?.cells.marshal_json()?,
                format!(r#"{{"{}2":{c}}}"#, column_name(c as i64)).into_bytes()
            );
            n += 1;
            Ok(())
        })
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
