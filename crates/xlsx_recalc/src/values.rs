use gostd::{Error, Result, errorf, errors, strconv};
use std::cell::RefCell;
use std::rc::Rc;
use xlsx_edit::SheetKind;
use xlsx_sheet::{Row, ScanOptions};

gostd::sentinel! {
    /// ErrUnavailable is returned by Compute when LibreOffice cannot be run:
    /// no soffice binary, or a build without process support (wasip1). The
    /// CLI refuses `--recalc` with it (operation_failed, path --recalc, a
    /// hint naming DD_SOFFICE).
    pub fn err_unavailable = "recalc: LibreOffice (soffice) is not available"
}

/// Options control Compute.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Options {
    /// Soffice is the soffice binary; "" looks at $DD_SOFFICE, then PATH.
    pub soffice: String,
    /// Timeout bounds the conversion (0: two minutes); a run past it is
    /// killed and is an error.
    pub timeout: gostd::time::Duration,
}

/// Value is one formula cell's value as LibreOffice computed it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Value {
    /// Sheet is the sheet's name; Row and Col the cell.
    pub sheet: String,
    pub row: i64,
    pub col: i64,
    /// T is the cell's t as LibreOffice wrote it ("" for a number, "str",
    /// "b", "e"); V its <v> text.
    pub t: String,
    pub v: String,
}

/// Values returns the formula cells' values of xlsx, LibreOffice's
/// converted workbook (chunk K10): every worksheet, every cell with an
/// <f> and a <v>, in sheet then row-major order. Shared strings are
/// resolved (a t="s" value becomes t="str" with its text), so the values
/// can be spliced into a workbook with other shared strings.
pub fn values(xlsx: &[u8]) -> Result<Vec<Value>> {
    let pkg = opc::open_bytes(xlsx, opc::Limits::default())
        .map_err(|e| errorf!(wrap e; "recalc: open workbook: {e}"))?;
    let values = formula_values(&pkg);
    // An in-memory package has no file to close.
    drop(pkg.close());
    values
}

/// formula_values is Values of the open package.
fn formula_values(pkg: &Rc<opc::Package>) -> Result<Vec<Value>> {
    let w = xlsx_edit::new(pkg).map_err(|e| errorf!(wrap e; "recalc: read workbook: {e}"))?;
    let values = Rc::new(RefCell::new(Vec::new()));
    for sheet in w.sheets() {
        let name = gostd::fmt::q(&sheet.name);
        let fail = |e: Error| errorf!(wrap e; "recalc: sheet {name}: {e}");
        match sheet.kind {
            SheetKind::KindMissing => gostd::bail!("recalc: sheet {name} is missing"),
            SheetKind::KindWorksheet => {}
            _ => continue,
        }
        let part = pkg.part(&sheet.part).map_err(fail)?;
        let Some(src) = part.original_shared().map_err(fail)? else {
            gostd::bail!("recalc: sheet {name} has no content");
        };
        let problem: Rc<RefCell<Option<Error>>> = Rc::default();
        let (told, found, w) = (problem.clone(), values.clone(), w.clone());
        let opt = ScanOptions {
            from: 1,
            to: xlsx_formula::MAX_ROWS,
            problem: Some(Rc::new(move |p, _, _, detail: &str| {
                // A merge holds no value.
                if p != xlsx_sheet::PROBLEM_MERGE {
                    told.replace(Some(errors::new(detail)));
                }
            })),
            row: Some(Rc::new(move |row: &Row| {
                for c in row.cells.iter().filter(|c| c.f.present && c.has_v) {
                    let mut v = Value {
                        sheet: sheet.name.clone(),
                        row: c.row,
                        col: c.col,
                        t: c.t.to_string(),
                        v: c.v.to_string(),
                    };
                    if c.t == "s" {
                        v.v = shared_string(&w, &c.v)?;
                        v.t = "str".into();
                    }
                    found.borrow_mut().push(v);
                }
                Ok(())
            })),
            ..ScanOptions::default()
        };
        src.text()
            .and_then(|src| xlsx_sheet::scan(src, &opt))
            .map_err(fail)?;
        if let Some(e) = problem.take() {
            return Err(fail(e));
        }
        part.forget();
    }
    Ok(values.take())
}

/// shared_string is the text of the shared string a t="s" cell's value v
/// names.
fn shared_string(w: &xlsx_edit::Workspace, v: &str) -> Result<String> {
    let idx = match strconv::atoi(v) {
        Ok(idx) if idx >= 0 => idx,
        _ => gostd::bail!("invalid shared string index {}", gostd::fmt::q(v)),
    };
    match w.sst()? {
        Some(sst) => Ok(sst.text(idx)?.to_string()),
        None => gostd::bail!("missing shared strings"),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// book is a workbook of sheets (name, rows) with the shared strings
    /// sst and the markup calc_pr after its sheets.
    pub(crate) fn book(sheets: &[(&str, &str)], sst: &[&str], calc_pr: &str) -> Vec<u8> {
        const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
        const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        const CT: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
        const RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;
        let ns = format!(
            r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{REL}""#
        );
        let mut types = format!(
            r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{CT}.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="{CT}.styles+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="{CT}.sharedStrings+xml"/>"#
        );
        let mut rels = format!(
            r#"<Relationship Id="rIdStyles" Type="{REL}/styles" Target="styles.xml"/><Relationship Id="rIdSST" Type="{REL}/sharedStrings" Target="sharedStrings.xml"/>"#
        );
        let (mut entries, mut members) = (String::new(), Vec::new());
        for (i, (name, rows)) in sheets.iter().enumerate() {
            let n = i + 1;
            types += &format!(
                r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="{CT}.worksheet+xml"/>"#
            );
            rels += &format!(
                r#"<Relationship Id="rId{n}" Type="{REL}/worksheet" Target="worksheets/sheet{n}.xml"/>"#
            );
            entries += &format!(r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#);
            members.push((
                format!("xl/worksheets/sheet{n}.xml"),
                format!("<worksheet {ns}><sheetData>{rows}</sheetData></worksheet>"),
            ));
        }
        let items: String = sst.iter().map(|s| format!("<si>{s}</si>")).collect();
        let n = sst.len();
        members.splice(
            0..0,
            [
                ("[Content_Types].xml", format!(r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{types}</Types>"#)),
                ("_rels/.rels", format!(r#"{RELS}<Relationship Id="rId1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#)),
                ("xl/workbook.xml", format!("<workbook {ns}><sheets>{entries}</sheets>{calc_pr}</workbook>")),
                ("xl/_rels/workbook.xml.rels", format!("{RELS}{rels}</Relationships>")),
                (
                    "xl/styles.xml",
                    format!(
                        r#"<styleSheet {ns}><fonts count="1"><font/></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs></styleSheet>"#
                    ),
                ),
                ("xl/sharedStrings.xml", format!(r#"<sst {ns} count="{n}" uniqueCount="{n}">{items}</sst>"#)),
            ]
            .map(|(name, body)| (name.to_string(), body)),
        );
        let members: Vec<_> = members
            .into_iter()
            .map(|(name, body)| opc::ZipMember {
                name,
                body: format!("{DECL}{body}"),
            })
            .collect();
        opc::build_zip(&members).unwrap()
    }

    fn value(sheet: &str, row: i64, col: i64, t: &str, v: &str) -> Value {
        Value {
            sheet: sheet.into(),
            row,
            col,
            t: t.into(),
            v: v.into(),
        }
    }

    #[test]
    fn formula_cells() {
        let rows = r#"<row r="1"><c r="A1"><v>2</v></c><c r="B1"><f>A1*2</f><v>4</v></c><c r="C1" t="s"><f>"s"</f><v>0</v></c></row>"#;
        let got = values(&book(&[("A", rows)], &["<t>s</t>"], "")).unwrap();
        assert_eq!(
            got,
            [value("A", 1, 2, "", "4"), value("A", 1, 3, "str", "s")]
        );
    }

    #[test]
    fn sheets_and_types() {
        let first = r#"<row r="2"><c r="A2" t="b"><f>TRUE()</f><v>1</v></c><c r="B2"><f>1</f></c><c r="C2"><v>7</v></c></row>"#;
        let second = r#"<row r="1"><c r="A1" t="s"><f>"x"</f><v>0</v></c><c r="B1" t="e"><f>1/0</f><v>#DIV/0!</v></c></row>"#;
        let data = book(
            &[("First", first), ("Second", second)],
            &["<r><t>one</t></r><r><t>&amp;two</t></r>"],
            "",
        );
        let want = [
            value("First", 2, 1, "b", "1"),
            value("Second", 1, 1, "str", "one&two"),
            value("Second", 1, 2, "e", "#DIV/0!"),
        ];
        assert_eq!(values(&data).unwrap(), want);
        assert!(values(b"").is_err(), "invalid workbook accepted");
    }
}
