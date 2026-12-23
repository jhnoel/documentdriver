//! Tests of scan and skim.
use super::*;
use std::cell::RefCell;

const NS: &str = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:x14ac="http://schemas.microsoft.com/office/spreadsheetml/2009/9/ac""#;

/// ws builds a worksheet from its head (before sheetData), rows and tail.
fn ws(head: &str, rows: &str, tail: &str) -> &'static str {
    let decl = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    leak(format!(
        "{decl}\n<worksheet {NS}>{head}<sheetData>{rows}</sheetData>{tail}</worksheet>"
    ))
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// band_rows scans src and returns copies of the band's rows (the whole
/// sheet when opt has no band).
fn band_rows(src: &'static str, opt: ScanOptions) -> gostd::Result<(Rc<Index>, Vec<Row>)> {
    let got = RefCell::new(Vec::new());
    let row = |r: &Row| {
        got.borrow_mut().push(Row {
            index: None,
            ..r.clone()
        });
        Ok(())
    };
    let (from, to) = if opt.to == 0 {
        (1, MAX_ROWS)
    } else {
        (opt.from, opt.to)
    };
    let ix = scan(
        src,
        &ScanOptions {
            from,
            to,
            row: Some(Rc::new(row)),
            ..opt
        },
    )?;
    Ok((ix, got.take()))
}

fn cells(rows: &[Row]) -> impl Iterator<Item = &RawCell> {
    rows.iter().flat_map(|r| &r.cells)
}

fn name(row: i64, col: i64) -> String {
    format!("{}{row}", xlsx_formula::column_name(col))
}

fn cell(row: i64, col: i64) -> RawCell {
    RawCell {
        row,
        col,
        sok: true,
        ..Default::default()
    }
}

#[test]
fn scan_cells() {
    let src = ws(
        r#"<dimension ref="A1:D3"/>"#,
        concat!(
            r##"<row r="1" spans="1:4" x14ac:dyDescent="0.25"><c r="A1" t="s"><v>0</v></c><c r="B1" s="3"><v>1.5</v></c><c r="C1" t="b"><v>1</v></c><c r="D1" t="e"><v>#N/A</v></c></row>"##,
            r#"<row r="2"><c r="A2" t="inlineStr"><is><r><rPr><b/></rPr><t>Va</t></r><r><t xml:space="preserve">lue </t></r><rPh sb="0" eb="1"><t>ignored</t></rPh></is></c>"#,
            r#"<c r="B2" t="str"><f>"a"&amp;"b"</f><v>ab</v></c><c r="C2" s="1"/><c r="D2" t="d"><v>2024-03-01T00:00:00</v></c></row>"#,
            r#"<row r="3"><c r="A3" cm="1" vm="2"><f t="array" ref="A3:A5">SEQUENCE(3)</f><v>1</v></c></row>"#
        ),
        "",
    );
    let (ix, rows) = band_rows(src, ScanOptions::default()).unwrap();
    assert!(ix.has_dimension.get() && ix.ordered.get());
    assert_eq!((ix.dimension.borrow().as_str(), ix.rows()), ("A1:D3", 3));
    let value = |row, col, t: &str, v: &str| RawCell {
        t: t.into(),
        v: v.into(),
        has_v: true,
        ..cell(row, col)
    };
    let formula = |text: &str| Formula {
        present: true,
        text: text.into(),
        ..Default::default()
    };
    let want = [
        vec![
            value(1, 1, "s", "0"),
            RawCell {
                s: 3,
                ..value(1, 2, "", "1.5")
            },
            value(1, 3, "b", "1"),
            value(1, 4, "e", "#N/A"),
        ],
        vec![
            RawCell {
                t: "inlineStr".into(),
                is: "Value ".into(),
                has_is: true,
                rich: true,
                ..cell(2, 1)
            },
            RawCell {
                f: formula(r#""a"&"b""#),
                ..value(2, 2, "str", "ab")
            },
            RawCell { s: 1, ..cell(2, 3) },
            value(2, 4, "d", "2024-03-01T00:00:00"),
        ],
        vec![RawCell {
            cm: 1,
            vm: 2,
            f: Formula {
                type_: FormulaType::Array,
                ref_: "A3:A5".into(),
                ..formula("SEQUENCE(3)")
            },
            ..value(3, 1, "", "1")
        }],
    ];
    assert_eq!(rows.into_iter().map(|r| r.cells).collect::<Vec<_>>(), want);
    assert_eq!(
        ix.used_range(),
        Some((1, 1, 3, 4)),
        "the style-only C2 must not count"
    );
}

#[test]
fn implicit_positions() {
    let src = ws(
        "",
        r#"<row><c><v>1</v></c><c><v>2</v></c><c r="E1"><v>3</v></c><c><v>4</v></c></row><row><c><v>5</v></c></row><row r="7"><c><v>6</v></c></row>"#,
        "",
    );
    let (_, rows) = band_rows(src, ScanOptions::default()).unwrap();
    let got: Vec<_> = cells(&rows)
        .map(|c| format!("{}={}", name(c.row, c.col), c.v))
        .collect();
    assert_eq!(got.join(" "), "A1=1 B1=2 E1=3 F1=4 A2=5 A7=6");
}

#[test]
fn problems() {
    let src = ws(
        "",
        concat!(
            r#"<row r="2"><c r="A2"><v>1</v></c><c r="A2"><v>dup</v></c><c r="B3"><v>wrongrow</v></c><c r="XFE2"><v>off</v></c><c r="C2"><v>2</v></c></row>"#,
            r#"<row r="1"><c r="A1"><v>early</v></c></row><row r="1048577"><c><v>off</v></c></row><row r="x"/><row r="3"><c r="Z"><v>bad</v></c><c r="B3"><v>3</v></c></row>"#
        ),
        r#"<mergeCells count="2"><mergeCell ref="A1:B2"/><mergeCell ref="nonsense"/></mergeCells>"#,
    );
    let probs = RefCell::new(Vec::new());
    let problem = |p: Problem, row: i64, col: i64, _: &str| {
        probs.borrow_mut().push(format!("{}@{row},{col}", p.0))
    };
    let opt = ScanOptions {
        problem: Some(Rc::new(problem)),
        ..Default::default()
    };
    let (ix, rows) = band_rows(src, opt).unwrap();
    assert_eq!(
        cells(&rows).map(|c| c.v.as_str()).collect::<Vec<_>>(),
        ["1", "2", "3"]
    );
    assert!(!ix.ordered.get());
    assert_eq!(
        probs.take(),
        [
            "1@2,1", "2@2,2", "2@2,0", "1@1,0", "2@0,0", "2@0,0", "2@3,0", "3@0,0"
        ]
    );
    assert_eq!(
        ix.merges().iter().map(|m| m.string()).collect::<Vec<_>>(),
        ["A1:B2"]
    );
}

#[test]
fn bands() {
    let rows: String = (1..=10)
        .map(|r| {
            format!(r#"<row r="{r}"><c r="A{r}"><v>{r}</v></c><c r="B{r}"><v>{r}0</v></c><c r="C{r}"><v>{r}00</v></c></row>"#)
        })
        .collect();
    let src = ws(
        "",
        &rows,
        r#"<mergeCells><mergeCell ref="B9:C10"/></mergeCells>"#,
    );
    let opt = ScanOptions {
        from: 3,
        to: 5,
        col_from: 2,
        col_to: 2,
        ..Default::default()
    };
    let (ix, got) = band_rows(src, opt).unwrap();
    assert_eq!(
        cells(&got).map(|c| c.v.as_str()).collect::<Vec<_>>(),
        ["30", "40", "50"]
    );
    // The Index covers the whole sheet whatever the band.
    assert_eq!(
        (ix.used_range(), ix.rows(), ix.merges().len()),
        (Some((1, 1, 10, 3)), 10, 1)
    );

    // err_stop_rows ends the band but not the index.
    let n = Cell::new(0);
    let stop = |_: &Row| {
        n.set(n.get() + 1);
        if n.get() == 2 {
            Err(err_stop_rows())
        } else {
            Ok(())
        }
    };
    let ix = scan(
        src,
        &ScanOptions {
            from: 1,
            to: 10,
            row: Some(Rc::new(stop)),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((n.get(), ix.rows(), ix.merges().len()), (2, 10, 1));

    // Another error stops scan.
    let boom = gostd::errors::new("boom");
    let row = |_: &Row| Err(boom.clone());
    let opt = ScanOptions {
        from: 1,
        to: 10,
        row: Some(Rc::new(row)),
        ..Default::default()
    };
    assert!(scan(src, &opt).err().unwrap().is(&boom));

    // Row offsets point at the row's start tag.
    for i in 0..ix.rows() {
        let (num, _, off) = ix.row(i);
        assert!(src[off as usize..].starts_with(&format!(r#"<row r="{num}""#)));
    }
}

#[test]
fn hidden() {
    let src = ws(
        r#"<cols><col min="5" max="6" hidden="1"/><col min="1" max="1" width="9"/><col min="3" max="3" hidden="true"/><col min="7" max="7" hidden="1"/></cols>"#,
        r#"<row r="2" hidden="1"/><row r="3" hidden="1"><c r="A3"><v>1</v></c></row><row r="4" ht="0" customHeight="1"><c r="A4"><v>2</v></c></row><row r="6" hidden="1"/>"#,
        "",
    );
    let (ix, _) = band_rows(src, ScanOptions::default()).unwrap();
    assert_eq!(
        ix.hidden_rows(1, 100),
        [[2, 3], [6, 6]],
        "a zero-height row is not hidden"
    );
    assert_eq!(ix.hidden_rows(3, 5), [[3, 3]]);
    assert_eq!(ix.hidden_cols(1, MAX_COLS), [[3, 3], [5, 7]]);
    assert_eq!(ix.hidden_cols(6, 6), [[6, 6]]);
}

#[test]
fn anchors() {
    let src = ws(
        "",
        concat!(
            r#"<row r="1"><c r="A1" cm="1"><f t="array" ref="A1:B3">SEQUENCE(3,2)</f><v>1</v></c><c r="B1"><v>2</v></c><c r="C1"><f t="array" ref="C1">SUM(A1:A3*B1:B3)</f><v>9</v></c><c r="D1"><v>x</v></c></row>"#,
            r#"<row r="2"><c r="A2"><v>3</v></c><c r="B2"><v>4</v></c><c r="E2"><f t="dataTable" ref="E2:F3" dt2D="1" dtr="1" r1="A1" r2="B1"/><v>5</v></c><c r="F2"><v>6</v></c></row>"#,
            r#"<row r="3"><c r="A3"><v>5</v></c><c r="B3"><f>A3</f><v>5</v></c><c r="E3"><v>7</v></c><c r="F3"><v>8</v></c></row>"#,
            r#"<row r="4"><c r="A4"><v>none</v></c><c r="F4"><v>none</v></c></row>"#
        ),
        "",
    );
    let members = |rows: &[Row]| {
        let ins: Vec<_> = cells(rows)
            .map(|c| format!("{}:{}", name(c.row, c.col), c.in_))
            .collect();
        ins.join(" ")
    };
    let (ix, rows) = band_rows(
        src,
        ScanOptions {
            from: 2,
            to: 4,
            ..Default::default()
        },
    )
    .unwrap();
    let an = ix.anchors();
    assert_eq!(
        an.iter().map(|a| a.ref_.string()).collect::<Vec<_>>(),
        ["A1:B3", "C1", "E2:F3"]
    );
    assert_eq!(
        (an[0].cm, an[2].type_, an[2].row, an[2].col),
        (1, FormulaType::DataTable, 2, 5)
    );
    // B3 has its own formula; E2 is the anchor.
    assert_eq!(
        members(&rows),
        "A2:1 B2:1 E2:0 F2:3 A3:1 B3:0 E3:3 F3:3 A4:0 F4:0"
    );
    let (_, rows) = band_rows(
        src,
        ScanOptions {
            from: 1,
            to: 1,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(members(&rows), "A1:0 B1:1 C1:0 D1:0");
}

/// Many anchors active at once (single-row arrays beside long column
/// arrays) stay correct.
#[test]
fn many_anchors() {
    let n = 300;
    let mut b = String::new();
    for r in 1..=n {
        b += &format!(r#"<row r="{r}">"#);
        for c in 1..=50 {
            let at = name(r, c);
            if r == 1 && c % 2 == 1 {
                b += &format!(
                    r#"<c r="{at}"><f t="array" ref="{at}:{}">X()</f><v>0</v></c>"#,
                    name(n, c)
                );
            } else {
                b += &format!(r#"<c r="{at}"><v>{c}</v></c>"#);
            }
        }
        b += &format!(
            r#"<c r="BA{r}"><f t="array" ref="BA{r}:BB{r}">Y()</f><v>0</v></c><c r="BB{r}"><v>m</v></c></row>"#
        );
    }
    let (_, rows) = band_rows(ws("", &b, ""), ScanOptions::default()).unwrap();
    assert_eq!(cells(&rows).count(), 52 * n as usize);
    for c in cells(&rows) {
        let want = if c.col <= 50 {
            c.col % 2 == 1 && c.row > 1
        } else {
            c.col == 54
        };
        assert_eq!(c.in_ != 0, want, "{}", name(c.row, c.col));
    }
}

#[test]
fn shared_masters() {
    let src = ws(
        "",
        concat!(
            r#"<row r="1"><c r="A1"><f t="shared" ref="A1:A3" si="0">B1*2</f><v>2</v></c></row>"#,
            r#"<row r="2"><c r="A2"><f t="shared" si="0"/><v>4</v></c><c r="B2"><f t="shared" ref="B2:C2" si="7">A2&amp;"x"</f></c></row>"#
        ),
        "",
    );
    let (ix, rows) = band_rows(
        src,
        ScanOptions {
            from: 2,
            to: 2,
            ..Default::default()
        },
    )
    .unwrap();
    let m = ix.master(0).unwrap();
    assert_eq!((m.row, m.col, &*m.text, m.ref_ok), (1, 1, "B1*2", true));
    assert_eq!(m.ref_.string(), "A1:A3");
    assert_eq!(&*ix.master(7).unwrap().text, r#"A2&"x""#);
    assert!(ix.master(1).is_none());
    assert_eq!(rows.len(), 1);
    assert!(rows[0].cells[0].f.siok);
}

/// An si reused within one row resolves each child to the master before
/// it, not to the row's last master.
#[test]
fn reused_si() {
    let src = ws(
        "",
        concat!(
            r#"<row r="1"><c r="A1"><f t="shared" ref="A1:B1" si="0">X1+1</f></c><c r="B1"><f t="shared" si="0"/></c>"#,
            r#"<c r="C1"><f t="shared" ref="C1:D1" si="0">Z1*2</f></c><c r="D1"><f t="shared" si="0"/></c><c r="E1"><f t="shared" si="3"/></c></row>"#,
            r#"<row r="2"><c r="A2"><f t="shared" si="0"/></c></row>"#
        ),
        "",
    );
    let got = RefCell::new(Vec::new());
    let row = |r: &Row| {
        for c in &r.cells {
            let master = match c.master {
                0 => "none".to_string(),
                i => {
                    let m = r.index.as_ref().unwrap().masters()[i as usize - 1].clone();
                    format!("{}:{}", name(m.row, m.col), m.text)
                }
            };
            got.borrow_mut()
                .push(format!("{}={master}", name(c.row, c.col)));
        }
        Ok(())
    };
    scan(
        src,
        &ScanOptions {
            from: 1,
            to: 2,
            row: Some(Rc::new(row)),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        got.take(),
        [
            "A1=A1:X1+1",
            "B1=A1:X1+1",
            "C1=C1:Z1*2",
            "D1=C1:Z1*2",
            "E1=none",
            "A2=C1:Z1*2"
        ]
    );
}

#[test]
fn namespaces() {
    for (src, want) in [
        (
            r#"<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:sheetData><x:row r="1"><x:c r="A1" t="inlineStr"><x:is><x:t>hi</x:t></x:is></x:c><y:c xmlns:y="urn:other" r="B1"><y:v>no</y:v></y:c></x:row></x:sheetData></x:worksheet>"#,
            "A1:hi",
        ),
        (
            r#"<worksheet xmlns="http://purl.oclc.org/ooxml/spreadsheetml/main"><sheetData><row r="1"><c r="A1" t="d"><v>2024-01-02</v></c></row></sheetData></worksheet>"#,
            "A1:2024-01-02",
        ),
    ] {
        let (_, rows) = band_rows(src, ScanOptions::default()).unwrap();
        let got: Vec<_> = cells(&rows)
            .map(|c| format!("{}:{}{}", name(c.row, c.col), c.v, c.is))
            .collect();
        assert_eq!(got.join(" "), want);
    }
    for src in [
        r#"<chartsheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"/>"#,
        r#"<worksheet xmlns="urn:not-sml"><sheetData/></worksheet>"#,
    ] {
        assert!(
            scan(src, &ScanOptions::default())
                .err()
                .unwrap()
                .is(&err_not_worksheet()),
            "{src}"
        );
    }
    assert!(
        !scan("<worksheet", &ScanOptions::default())
            .err()
            .unwrap()
            .is(&err_not_worksheet())
    );
}

/// The scan records the spans of the elements read later, after a band
/// the reader stopped too.
#[test]
fn element_spans() {
    let dv = r#"<dataValidations count="1"><dataValidation sqref="A1"/></dataValidations>"#;
    let ext = r#"<extLst><ext uri="u"/></extLst>"#;
    let af = r#"<autoFilter ref="A1:B2"/>"#;
    let tail = format!(r#"{af}{dv}<pageMargins left="0.7"/>{ext}"#);
    let src = ws("", r#"<row r="1"><c r="A1"><v>1</v></c></row>"#, &tail);
    let stop = |_: &Row| Err(err_stop_rows());
    let ix = scan(
        src,
        &ScanOptions {
            from: 1,
            to: 1,
            row: Some(Rc::new(stop)),
            ..Default::default()
        },
    )
    .unwrap();
    let texts = |spans: Vec<[i64; 2]>| -> Vec<&str> {
        spans.iter().map(|s| sub(src, s[0], s[1])).collect()
    };
    let (validations, ext_lsts) = ix.validation_spans();
    assert_eq!(texts(validations), [dv]);
    assert_eq!(texts(ext_lsts), [ext]);
    assert_eq!(texts(ix.auto_filter_spans()), [af]);
}

#[test]
fn heads() {
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let with_dimension = ws(
        r#"<sheetPr><tabColor rgb="FF0000"/></sheetPr><dimension ref="A1:D9"/>"#,
        r#"<row r="1"/>"#,
        "",
    );
    assert_eq!(head(with_dimension).unwrap().as_deref(), Some("A1:D9"));
    assert_eq!(head(ws("", r#"<row r="1"/>"#, "")).unwrap(), None);
    // Malformed after sheetData starts: not read, not an error.
    let cut = leak(format!(
        r#"<worksheet xmlns="{main}"><dimension ref="A1"/><sheetData><row>"#
    ));
    assert_eq!(head(cut).unwrap().as_deref(), Some("A1"));
    assert!(head(leak(format!(r#"<chartsheet xmlns="{main}"/>"#))).is_err());
    assert!(
        head(leak(format!(
            r#"<worksheet xmlns="{main}"><dimension ref="A1""#
        )))
        .is_err()
    );
    let panes = r#"<sheetViews><sheetView topLeftCell="B2"><pane xSplit="1" ySplit="2" state="frozen"/></sheetView><sheetView topLeftCell="Z9"/></sheetViews>"#;
    let want = HeadInfo {
        view: true,
        view_top_left: "B2".into(),
        pane: true,
        x_split: "1".into(),
        y_split: "2".into(),
        pane_state: "frozen".into(),
        ..Default::default()
    };
    assert_eq!(read_head(ws(panes, "", "")).unwrap(), want);
}

/// skim_fields is what skim_after_band's doc comment says is complete:
/// the same as a full scan's.
fn skim_fields(ix: &Index) -> String {
    format!(
        "{:?} {:?}\n{:?}\n{:?}\n{:?}\n{:?} {:?}\n{:?}\n{:?} {:?}",
        ix.dimension.borrow(),
        ix.has_dimension.get(),
        ix.used_range(),
        ix.merges(),
        ix.hyperlinks.borrow(),
        ix.hidden_cols(1, MAX_COLS),
        ix.styled_cols(1, MAX_COLS),
        ix.validation_spans(),
        ix.conditional_format_spans(),
        ix.auto_filter_spans()
    )
}

/// skim_agrees compares a skim_after_band scan of rows from..to with a
/// full one, and reports whether the full scan passed.
fn skim_agrees(src: &'static str, from: i64, to: i64) -> bool {
    let opt = ScanOptions {
        from,
        to,
        ..Default::default()
    };
    let Ok((full, full_rows)) = band_rows(src, opt.clone()) else {
        return false;
    };
    let (skim, skim_rows) = band_rows(
        src,
        ScanOptions {
            skim_after_band: true,
            ..opt
        },
    )
    .unwrap();
    let view = |rows: &[Row]| {
        rows.iter()
            .map(|r| (r.num, r.hidden, r.styled, r.cells.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(view(&skim_rows), view(&full_rows), "rows {from}-{to}");
    assert_eq!(skim_fields(&skim), skim_fields(&full), "rows {from}-{to}");
    true
}

#[test]
fn skim_after_band() {
    let tail = concat!(
        r#"<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="C9:D9"/></mergeCells>"#,
        r#"<conditionalFormatting sqref="A1:A9"><cfRule type="expression" priority="1"><formula>A1</formula></cfRule></conditionalFormatting>"#,
        r#"<dataValidations count="1"><dataValidation sqref="B5"/></dataValidations>"#,
        r#"<hyperlinks><hyperlink ref="E7" r:id="rId1"/></hyperlinks><extLst><ext uri="{x}"/></extLst>"#
    );
    let after = format!(
        r#"<cols><col min="2" max="4" hidden="1" style="3"/></cols><sheetData><row r="8"><c r="M8"><v>1</v></c></row></sheetData>{tail}"#
    );
    let first = r#"<row r="1"><c r="A1"><v>1</v></c></row>"#;
    let past = |rows: &str| ws("", &format!("{first}{rows}"), tail);
    for src in [
        // Used cells past the band.
        ws(
            r#"<dimension ref="A1:F9"/>"#,
            &format!(
                r#"{first}<row r="2"/><row r="5"><c r="B5"/><c r="F5" t="inlineStr"><is><t>x</t></is></c></row><row r="9"><c r="C9"><f>1</f></c></row>"#
            ),
            tail,
        ),
        // Empty cells only.
        past(r#"<row r="4"><c r="Z4"/><c r="AA4" s="1"/></row>"#),
        // Skipped rows and cells.
        ws(
            "",
            r#"<row r="3"><c r="A3"><v>1</v></c></row><row r="2"><c r="H2"><v>1</v></c></row><row r="x"><c><v>1</v></c></row><row r="4"><c r="B5"><v>1</v></c><c r="C4"><v>1</v></c><c r="B4"><v>1</v></c><c><v>2</v></c></row><row><c><v>1</v></c></row><row r="6"><c r="Z7"><v>1</v></c></row><row r="1048577"><c r="A1"><v>1</v></c></row>"#,
            tail,
        ),
        // Foreign and nested elements.
        past(
            r#"<row r="2"><c r="A2"><r:v>1</r:v></c><c r="B2"><x14ac:foo><v>1</v></x14ac:foo></c><x14ac:c r="C2"><v>1</v></x14ac:c><c r="AZ2"><r:v>1</r:v></c><c r="BA2"><x14ac:foo><v>1</v></x14ac:foo></c></row><r:row r="3"><c r="D3"><v>1</v></c></r:row><extra><row r="4"><c r="E4"><v>1</v></c></row></extra><!-- <row r="9"><c r="J9"><v>1</v></c></row> --><?pi x?><row r="5"><c r="G5"><v><![CDATA[1]]></v></c></row>"#,
        ),
        // An entity in r.
        past(r#"<row r="&#55;"><c r="&#72;7"><v>1</v></c></row>"#),
        // A prefixed main namespace.
        r#"<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:sheetData><x:row r="1"><x:c r="A1"><x:v>1</x:v></x:c></x:row><x:row r="6"><x:c r="Q6"><x:v>1</x:v></x:c></x:row></x:sheetData><x:mergeCells><x:mergeCell ref="Q6:R6"/></x:mergeCells></x:worksheet>"#,
        // A namespace declared past the band.
        past(
            r#"<row r="2"><c r="B2"><v>1</v></c></row><row r="3" xmlns="urn:other"><c r="AD3"><v>1</v></c></row><row r="4"><c xmlns:m="urn:m" r="L4"><v>1</v></c></row>"#,
        ),
        // cols and a second sheetData after the first.
        ws(
            "",
            &format!(r#"{first}<row r="3"><c r="C3"><v>1</v></c></row>"#),
            &after,
        ),
        // No rows after the band.
        past(""),
    ] {
        for (from, to) in [(1, 1), (1, 2), (2, 3), (1, 4), (5, 5)] {
            assert!(skim_agrees(src, from, to), "the full scan failed on {src}");
        }
    }
}

/// A malformed tag after the band fails a full scan but not a skim; a
/// malformed tail fails both.
#[test]
fn skim_stops_tokenizing() {
    let first = r#"<row r="1"><c r="A1"><v>1</v></c></row>"#;
    let rows = format!(r#"{first}<row r="2"><c r="B2"><v>1</v></c></row2>"#);
    let src = ws(
        "",
        &rows,
        r#"<mergeCells><mergeCell ref="A1:B2"/></mergeCells>"#,
    );
    assert!(scan(src, &ScanOptions::default()).is_err());
    let opt = ScanOptions {
        from: 1,
        to: 1,
        skim_after_band: true,
        ..Default::default()
    };
    assert_eq!(band_rows(src, opt.clone()).unwrap().0.merges().len(), 1);
    let rows = format!(r#"{first}<row r="2"/>"#);
    let bad = ws(
        "",
        &rows,
        r#"<mergeCells><mergeCell ref="A1:B2"></mergeCells>"#,
    );
    assert!(band_rows(bad, opt).is_err());
}
