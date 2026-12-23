//! Made-up workbooks and plans that change many places in them: what the
//! `xlsxapply` target runs both programs on.

use crate::mutate::{self, Rng};
use parity::Case;
use std::collections::BTreeMap;
use std::fmt::Write as _;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SHEET_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";

/// The sheets of every workbook, as an address names them.
const SHEETS: [&str; 3] = ["One", "'Two 2'", "Three"];

/// The columns most cells are in.
const COLS: usize = 9;

/// The name of the column with this number, from 1.
fn column(n: usize) -> String {
    if n > 26 {
        column((n - 1) / 26) + &column((n - 1) % 26 + 1)
    } else {
        char::from(b'A' + (n as u8 - 1)).to_string()
    }
}

/// A case: its command line, its workbook and its plan.
pub fn case(r: &mut Rng) -> std::io::Result<(Case, BTreeMap<String, Vec<u8>>)> {
    let last = *r.pick(&[3, 12, 40, 40, 40, 90]);
    let large = r.below(12) == 0;
    let mut members = vec![package(r)];
    members.extend(fixed());
    for i in 1..=SHEETS.len() {
        let mut xml = sheet(r, if large && i == 1 { 2600 } else { last });
        if r.below(6) == 0 {
            for _ in 0..1 + r.below(2) {
                xml = String::from_utf8_lossy(&mutate::markup(r, xml.into_bytes())).into_owned();
            }
        }
        members.push((format!("xl/worksheets/sheet{i}.xml"), xml));
    }
    let members: Vec<_> = members
        .into_iter()
        .map(|(name, body)| opc::ZipMember { name, body })
        .collect();
    let book = opc::build_zip(&members).map_err(|e| std::io::Error::other(e.to_string()))?;
    let plan = plan(r, last, large);
    let mut args =
        "xlsx apply in.xlsx plan.json -o out.xlsx --clock 2020-01-02T03:04:05Z".to_string();
    args += r.pick(&["", "", "", " --changed ids"]);
    let c = Case {
        id: "xlsx/apply/made-up".into(),
        args: args.split(' ').map(String::from).collect(),
        ..Case::default()
    };
    Ok((
        c,
        BTreeMap::from([
            ("in.xlsx".into(), book),
            ("plan.json".into(), plan.into_bytes()),
        ]),
    ))
}

/// The workbook part, with names that lead into its sheets.
fn package(r: &mut Rng) -> (String, String) {
    let mut xml = format!(r#"<workbook xmlns="{MAIN}" xmlns:r="{OFFICE}"><sheets>"#);
    for (i, name) in SHEETS.iter().enumerate() {
        let _ = write!(
            xml,
            r#"<sheet name="{}" sheetId="{}" r:id="rId{}"/>"#,
            name.trim_matches('\''),
            i + 1,
            i + 1
        ); // a String takes any text
    }
    xml += "</sheets>";
    if r.below(2) == 0 {
        xml +=
            "<definedNames><definedName name=\"Total\">One!$A$1:$B$9</definedName></definedNames>";
    }
    ("xl/workbook.xml".into(), xml + "</workbook>")
}

/// The parts that are the same in every workbook.
fn fixed() -> Vec<(String, String)> {
    let mut types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{SHEET_TYPE}.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="{SHEET_TYPE}.styles+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="{SHEET_TYPE}.sharedStrings+xml"/>"#
    );
    let mut rels = format!(r#"<Relationships xmlns="{RELS}">"#);
    for i in 1..=SHEETS.len() {
        types += &format!(
            r#"<Override PartName="/xl/worksheets/sheet{i}.xml" ContentType="{SHEET_TYPE}.worksheet+xml"/>"#
        );
        rels += &format!(
            r#"<Relationship Id="rId{i}" Type="{OFFICE}/worksheet" Target="worksheets/sheet{i}.xml"/>"#
        );
    }
    rels += &format!(
        r#"<Relationship Id="rId8" Type="{OFFICE}/styles" Target="styles.xml"/><Relationship Id="rId9" Type="{OFFICE}/sharedStrings" Target="sharedStrings.xml"/></Relationships>"#
    );
    let styles = format!(
        r#"<styleSheet xmlns="{MAIN}"><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="49" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs></styleSheet>"#
    );
    let strings = format!(
        r#"<sst xmlns="{MAIN}" count="3" uniqueCount="3"><si><t>Item</t></si><si><r><t>a &amp; </t></r><r><t>b</t></r></si><si><t/></si></sst>"#
    );
    vec![
        ("[Content_Types].xml".into(), types + "</Types>"),
        (
            "_rels/.rels".into(),
            format!(
                r#"<Relationships xmlns="{RELS}"><Relationship Id="rId1" Type="{OFFICE}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        ),
        ("xl/_rels/workbook.xml.rels".into(), rels),
        ("xl/styles.xml".into(), styles),
        ("xl/sharedStrings.xml".into(), strings),
    ]
}

/// The formula and value of a cell; those of a shared group or an array fall
/// in with the cells before them only by chance.
fn content(r: &mut Rng, at: &str, col: usize, row: usize) -> (String, String) {
    let to = |r: &mut Rng| format!("{at}:{}{}", column(col + r.below(3)), row + r.below(12));
    match r.below(16) {
        0 => (r#" t="s""#.into(), format!("<v>{}</v>", r.below(4))),
        1 => (
            r#" t="inlineStr""#.into(),
            "<is><t> in line </t></is>".into(),
        ),
        2 => (
            r#" t="str""#.into(),
            format!("<f>A{}&amp;\"x\"</f><v>x</v>", 1 + r.below(row + 3)),
        ),
        3 => (r#" s="1""#.into(), "<v>43831.5</v>".into()),
        4 => (r#" s="2""#.into(), String::new()),
        5 => (r#" t="b""#.into(), "<v>1</v>".into()),
        6 => (r#" t="e""#.into(), "<v>#N/A</v>".into()),
        7 => (
            String::new(),
            format!(
                r#"<f t="shared" ref="{}" si="{}">A{row}*$B$2+'Two 2'!C{row}</f><v>3</v>"#,
                to(r),
                r.below(3)
            ),
        ),
        8..=10 => (
            String::new(),
            format!(r#"<f t="shared" si="{}"/><v>4</v>"#, r.below(3)),
        ),
        11 if r.below(12) == 0 => (
            r#" cm="1""#.into(),
            format!(r#"<f t="array" ref="{}">SEQUENCE(3,2)</f><v>1</v>"#, to(r)),
        ),
        12 => (String::new(), format!("<f>SUM(A1:B{row})</f><v>5</v>")),
        _ => (
            String::new(),
            format!("<v>{}</v>", r.below(100_000) as f64 / 8.0),
        ),
    }
}

/// A worksheet of about last rows with every kind of unit; one in sixteen, which
/// no plan may edit, has rows or cells out of order, repeated, off the grid or without address.
fn sheet(r: &mut Rng, last: usize) -> String {
    let untidy = r.below(16) == 0;
    let prefix = *r.pick(&["", "", "", "x:"]);
    let mut s = String::new();
    let mut row = 0;
    while row < last {
        row += if last > 1000 {
            1
        } else {
            [1, 1, 1, 1, 1, 2, 5][r.below(7)]
        };
        let num = if untidy && r.below(12) == 0 {
            *r.pick(&[1, row.saturating_sub(1), row + 3, 1_048_577, 0])
        } else {
            row
        };
        let named = !untidy || r.below(10) > 0;
        s += "<row";
        if named {
            s += &format!(r#" r="{num}""#);
        }
        s += r.pick(&[
            "",
            "",
            "",
            "",
            r#" hidden="1""#,
            r#" ht="20" customHeight="1""#,
            r#" spans="1:9""#,
        ]);
        if untidy && r.below(40) == 0 {
            s += " xmlns:late=\"urn:late\"";
        }
        s += ">";
        let mut col = 0;
        loop {
            col += [1, 1, 1, 2, 3][r.below(5)];
            if col > COLS {
                break;
            }
            let odd = untidy && r.below(20) == 0;
            let at = if odd {
                format!(
                    "{}{}",
                    column(*r.pick(&[1, col, col + 2, 16_384, 16_385])),
                    *r.pick(&[num, num, num + 1])
                )
            } else {
                format!("{}{num}", column(col))
            };
            let (attrs, inside) = content(r, &at, col, row);
            let address = if untidy && r.below(20) == 0 {
                String::new()
            } else {
                format!(r#" r="{at}""#)
            };
            s += &if inside.is_empty() {
                format!("<c{address}{attrs}/>")
            } else {
                format!("<c{address}{attrs}>{inside}</c>")
            };
        }
        s += "</row>";
    }
    let mut out = format!("<worksheet xmlns=\"{MAIN}\"><sheetData>{s}</sheetData>");
    if r.below(5) == 0 {
        out += &format!(r#"<autoFilter ref="A1:C{last}"/>"#);
    }
    let step = 2 + r.below(9);
    if r.below(2) == 0 {
        out += "<mergeCells>";
        for row in (1..=last + 5).step_by(step) {
            out += &format!(
                r#"<mergeCell ref="H{row}:{}{}"/>"#,
                column(8 + r.below(3)),
                row + 1 + r.below(step - 1)
            );
        }
        out += "</mergeCells>";
    }
    if r.below(2) == 0 {
        for priority in 1..=1 + r.below(3) {
            out += &format!(
                r#"<conditionalFormatting sqref="{} D2:D{last}"><cfRule type="expression" priority="{priority}"><formula>A1&gt;3</formula></cfRule></conditionalFormatting>"#,
                area(r, last)
            );
        }
    }
    if r.below(2) == 0 {
        out += &format!(
            r#"<dataValidations count="1"><dataValidation type="whole" sqref="{}"><formula1>1</formula1><formula2>9</formula2></dataValidation></dataValidations>"#,
            area(r, last)
        );
    }
    if r.below(2) == 0 {
        out += "<hyperlinks>";
        for row in (2..=last).step_by(step) {
            out += &format!(
                r#"<hyperlink ref="{}{row}" location="Three!A{row}" display="go {row}"/>"#,
                column(1 + row % COLS)
            );
        }
        out += "</hyperlinks>";
    }
    out += "</worksheet>";
    if prefix.is_empty() {
        out
    } else {
        prefixed(&out, prefix)
    }
}

/// The sheet with its elements named by a prefix.
fn prefixed(xml: &str, prefix: &str) -> String {
    let open = xml
        .replace("</", "\0")
        .replace('<', &format!("<{prefix}"))
        .replace('\0', &format!("</{prefix}"));
    open.replacen(
        "xmlns=",
        &format!("xmlns:{}=", prefix.trim_end_matches(':')),
        1,
    )
}

/// A small area in the first rows up to last, or one just past them.
fn area(r: &mut Rng, last: usize) -> String {
    let (row, col) = (1 + r.below(last + 4), 1 + r.below(COLS + 2));
    format!(
        "{}{row}:{}{}",
        column(col),
        column(col + r.below(4)),
        row + r.below(9)
    )
}

/// A plan of up to forty changes in places all over the workbook.
fn plan(r: &mut Rng, last: usize, large: bool) -> String {
    let one_sheet = r.below(3) == 0;
    let mut ops = Vec::new();
    let most = if large { 8 } else { *r.pick(&[4, 12, 40]) };
    for _ in 0..1 + r.below(most) {
        let sheet = SHEETS[if one_sheet { 0 } else { r.below(SHEETS.len()) }];
        let cell = format!(
            "{sheet}!{}{}",
            column(1 + r.below(COLS + 2)),
            1 + r.below(last + 4)
        );
        let area = format!("{sheet}!{}", area(r, last));
        let row = 1 + r.below(last + 4);
        let value = *r.pick(&[
            "1",
            "-2.5",
            "\"text\"",
            "\"\"",
            "true",
            "\"=A1*2\"",
            "\"=SUM(One!A1:A9)\"",
        ]);
        ops.push(match r.below(if large { 26 } else { 21 }) {
            0..=6 => format!(r#"{{"op":"cell.set","at":"{cell}","value":{value}}}"#),
            7 | 8 => format!(r#"{{"op":"range.format","at":"{area}","bold":true}}"#),
            9 => format!(r#"{{"op":"range.format","at":"{cell}","number_format":"0.00"}}"#),
            10 => format!(r#"{{"op":"range.clear","at":"{cell}"}}"#),
            11 => format!(r#"{{"op":"row.format","at":"{sheet}!{row}:{}","height":30}}"#, row + r.below(6)),
            12 => {
                let col = 1 + r.below(COLS);
                format!(r#"{{"op":"column.format","at":"{sheet}!{}:{}","width":12}}"#, column(col), column(col + r.below(3)))
            }
            13 | 14 => format!(r#"{{"op":"range.set_hyperlink","at":"{cell}","location":"{}!B2"}}"#, r.pick(&SHEETS)),
            15 => format!(r#"{{"op":"range.set_validation","at":"{cell}","type":"whole","operator":"greater_than","formula1":"=1"}}"#),
            16 => r#"{"op":"sheet.rename","at":"sheet:Three","name":"Else"},{"op":"sheet.rename","at":"sheet:Else","name":"Three"}"#.into(),
            17 => match r.below(6) {
                0 => format!(r#"{{"op":"row.insert","at":"{sheet}!{row}:{row}","position":"before","count":2}}"#),
                1 => format!(r#"{{"op":"row.delete","at":"{sheet}!{row}:{row}"}}"#),
                _ => format!(r#"{{"op":"cell.set","at":"{cell}","value":7}}"#),
            },
            18..=20 => format!(r#"{{"op":"range.set","at":"{sheet}!A{row}:B{row}","values":[[{value},{}]]}}"#, r.below(50)),
            // More cells than one read shows.
            _ => format!(r#"{{"op":"range.format","at":"One!A{}:{}{}","italic":true}}"#, 1 + r.below(200), column(7 + r.below(5)), 2300 + r.below(400)),
        });
    }
    format!(r#"{{"ops":[{}]}}"#, ops.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_model::Shows;
    use xlsx_read::{CellsReader, CellsRequest, Options, RangeRequest, cells};

    /// Many ranges read in one scan are read as each alone, whatever is
    /// wrong with their sheets.
    #[test]
    fn ranges_as_each_alone() {
        let count = std::env::var("SHEETS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(100);
        let (mut cut, mut failed) = (0, 0);
        for n in 0..count {
            let mut r = Rng::new(7, n);
            let (_, inputs) = case(&mut r).unwrap();
            let ids: Vec<String> = (0..2 + r.below(20))
                .map(|_| {
                    let (sheet, row) = (*r.pick(&SHEETS), 1 + r.below(40));
                    match r.below(5) {
                        0 => format!("{sheet}!{row}:{}", row + r.below(9)),
                        1 => format!("{sheet}!B:{}", column(2 + r.below(8))),
                        _ => format!("{sheet}!{}", area(&mut r, 40)),
                    }
                })
                .collect();
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            let opt = Options {
                max_output: *r.pick(&[0, 0, 100, 1500]),
                ..Options::default()
            };
            let (limit, hyperlinks) = (*r.pick(&[0, 1, 5, 40]), r.below(2) == 0);
            let mut together = vec![None; ids.len()];
            let shows = match hyperlinks {
                true => Shows::CELLS.or(Shows::HYPERLINKS),
                false => Shows::CELLS,
            };
            let asked: Vec<_> = ids.iter().map(|&at| RangeRequest { at, shows }).collect();
            CellsReader::new(&inputs["in.xlsx"], &opt)
                .ranges(&asked, limit, |i, read| {
                    together[i] = Some(
                        read.map(|c| (c.cells.marshal_json().unwrap(), c.truncated, c.hyperlinks))
                            .map_err(|e| e.to_string()),
                    );
                    Ok(())
                })
                .unwrap();
            for (id, together) in ids.iter().zip(together) {
                let req = CellsRequest {
                    range: id.to_string(),
                    limit,
                    cells_only: !hyperlinks,
                    ..CellsRequest::default()
                };
                let alone = cells(&inputs["in.xlsx"], &req, &opt)
                    .map(|c| (c.cells.marshal_json().unwrap(), c.truncated, c.hyperlinks))
                    .map_err(|e| e.to_string());
                cut += u32::from(alone.as_ref().is_ok_and(|c| c.1.is_some()));
                failed += u32::from(alone.is_err());
                assert_eq!(
                    together,
                    Some(alone),
                    "case {n}: {id} among {ids:?}, limit {limit}, hyperlinks {hyperlinks}"
                );
            }
        }
        assert!(cut > 100 && failed > 10, "{cut} cut, {failed} failed");
    }
}
