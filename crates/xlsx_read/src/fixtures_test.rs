use std::collections::BTreeMap;

// Fixture workbooks, authored for these tests in the shape Excel writes.
const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
pub(crate) const XMLNS: &str = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
const CT_NS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.";
const PKG_RELS: &str =
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;

/// Fx is a fixture workbook.
#[derive(Clone, Default)]
pub(crate) struct Fx {
    pub(crate) sheets: Vec<FxSheet>,
    /// sst are the shared string items' inner XML ("<t>Name</t>"); empty
    /// for no shared strings part. sst_raw replaces the whole part.
    pub(crate) sst: Vec<&'static str>,
    pub(crate) sst_raw: &'static str,
    /// num_fmts are custom formats by id; xfs the numFmtId of each cellXfs
    /// entry (empty: one General xf).
    pub(crate) num_fmts: BTreeMap<i64, &'static str>,
    pub(crate) xfs: Vec<i64>,
    /// defined_names is a raw workbook element.
    pub(crate) defined_names: &'static str,
}

/// FxSheet is one sheet of a fixture.
#[derive(Clone, Default)]
pub(crate) struct FxSheet {
    pub(crate) name: &'static str,
    pub(crate) state: &'static str,
    /// kind is "" (worksheet), "chartsheet" or "missing" (a relationship to
    /// a part the zip lacks).
    pub(crate) kind: &'static str,
    /// rows is sheetData's content; raw replaces the whole part.
    pub(crate) rows: String,
    pub(crate) raw: String,
    /// table is a table part's content, referenced from this sheet ("" for
    /// none).
    pub(crate) table: String,
}

/// table is a table part.
pub(crate) fn table(name: &str, ref_: &str, cols: &[&str]) -> String {
    let columns: String = cols
        .iter()
        .enumerate()
        .map(|(i, c)| format!(r#"<tableColumn id="{}" name="{c}"/>"#, i + 1))
        .collect();
    format!(
        r#"{DECL}<table {XMLNS} id="1" name="{name}" displayName="{name}" ref="{ref_}"><autoFilter ref="{ref_}"/><tableColumns count="{}">{columns}</tableColumns></table>"#,
        cols.len()
    )
}

impl Fx {
    /// zip is the fixture as a package, its content types first.
    pub(crate) fn zip(&self) -> Vec<u8> {
        let mut parts: Vec<(String, String)> = Vec::new();
        let mut types = format!(
            r#"<Override PartName="/xl/workbook.xml" ContentType="{CT_NS}sheet.main+xml"/>"#
        );
        let (mut rels, mut sheets) = (String::new(), String::new());
        for (i, sh) in self.sheets.iter().enumerate() {
            let id = i + 1;
            let state = if sh.state.is_empty() {
                String::new()
            } else {
                format!(r#" state="{}""#, sh.state)
            };
            sheets += &format!(
                r#"<sheet name="{}" sheetId="{id}"{state} r:id="rId{id}"/>"#,
                sh.name
            );
            let kind = if sh.kind == "chartsheet" {
                "chartsheet"
            } else {
                "worksheet"
            };
            let part = format!("{kind}s/sheet{id}.xml");
            rels +=
                &format!(r#"<Relationship Id="rId{id}" Type="{REL_NS}{kind}" Target="{part}"/>"#);
            if sh.kind == "missing" {
                continue;
            }
            types +=
                &format!(r#"<Override PartName="/xl/{part}" ContentType="{CT_NS}{kind}+xml"/>"#);
            let mut tail = "";
            if !sh.table.is_empty() {
                tail = r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts>"#;
                types += &format!(
                    r#"<Override PartName="/xl/tables/table{id}.xml" ContentType="{CT_NS}table+xml"/>"#
                );
                parts.push((
                    format!("xl/worksheets/_rels/sheet{id}.xml.rels"),
                    format!(r#"{DECL}{PKG_RELS}<Relationship Id="rId1" Type="{REL_NS}table" Target="../tables/table{id}.xml"/></Relationships>"#),
                ));
                parts.push((format!("xl/tables/table{id}.xml"), sh.table.clone()));
            }
            let body = if sh.kind == "chartsheet" {
                format!(
                    r#"{DECL}<chartsheet {XMLNS}><sheetViews><sheetView workbookViewId="0"/></sheetViews></chartsheet>"#
                )
            } else if sh.raw.is_empty() {
                format!(
                    "{DECL}<worksheet {XMLNS}><sheetData>{}</sheetData>{tail}</worksheet>",
                    sh.rows
                )
            } else {
                sh.raw.clone()
            };
            parts.push((format!("xl/{part}"), body));
        }
        if !self.sst.is_empty() || !self.sst_raw.is_empty() {
            types += &format!(
                r#"<Override PartName="/xl/sharedStrings.xml" ContentType="{CT_NS}sharedStrings+xml"/>"#
            );
            rels += &format!(
                r#"<Relationship Id="rIdSst" Type="{REL_NS}sharedStrings" Target="sharedStrings.xml"/>"#
            );
            let body = if self.sst_raw.is_empty() {
                let items: String = self.sst.iter().map(|s| format!("<si>{s}</si>")).collect();
                format!("{DECL}<sst {XMLNS}>{items}</sst>")
            } else {
                self.sst_raw.into()
            };
            parts.push(("xl/sharedStrings.xml".into(), body));
        }
        types +=
            &format!(r#"<Override PartName="/xl/styles.xml" ContentType="{CT_NS}styles+xml"/>"#);
        rels +=
            &format!(r#"<Relationship Id="rIdStyles" Type="{REL_NS}styles" Target="styles.xml"/>"#);
        let head = [
            (
                "[Content_Types].xml",
                format!(
                    r#"{DECL}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{types}</Types>"#
                ),
            ),
            (
                "_rels/.rels",
                format!(
                    r#"{DECL}{PKG_RELS}<Relationship Id="rId1" Type="{REL_NS}officeDocument" Target="xl/workbook.xml"/></Relationships>"#
                ),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                format!("{DECL}{PKG_RELS}{rels}</Relationships>"),
            ),
            ("xl/styles.xml", self.styles()),
            (
                "xl/workbook.xml",
                format!(
                    "{DECL}<workbook {XMLNS}><sheets>{sheets}</sheets>{}</workbook>",
                    self.defined_names
                ),
            ),
        ];
        let members: Vec<_> = head
            .map(|(name, body)| (name.to_string(), body))
            .into_iter()
            .chain(parts)
            .map(|(name, body)| opc::ZipMember { name, body })
            .collect();
        opc::build_zip(&members).unwrap()
    }

    fn styles(&self) -> String {
        let mut formats: String = self
            .num_fmts
            .iter()
            .map(|(id, code)| format!(r#"<numFmt numFmtId="{id}" formatCode="{code}"/>"#))
            .collect();
        if !formats.is_empty() {
            formats = format!(
                r#"<numFmts count="{}">{formats}</numFmts>"#,
                self.num_fmts.len()
            );
        }
        let xfs = if self.xfs.is_empty() {
            &[0][..]
        } else {
            &self.xfs
        };
        let entries: String =
            xfs.iter().map(|id| format!(r#"<xf numFmtId="{id}" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#)).collect();
        format!(
            r#"{DECL}<styleSheet {XMLNS}>{formats}<fonts count="1"><font/></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="{}">{entries}</cellXfs></styleSheet>"#,
            xfs.len()
        )
    }
}

/// values_book has every value form on sheet Values. Its cellXfs, by index:
/// 0 General, 1 date, 2 date and time, 3 time, 4 duration, 5 custom date and
/// time, 6 percent, 7 text.
pub(crate) fn values_book() -> Fx {
    let rows = concat!(
        r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1" t="s"><v>2</v></c><c r="D1" t="s"><v>3</v></c><c r="E1" t="s"><v>99</v></c></row>"#,
        r#"<row r="2"><c r="A2"><v>1200</v></c><c r="B2"><v>0.1</v></c><c r="C2"><v>1E-7</v></c><c r="D2" t="n"><v>-2.5</v></c><c r="E2"><v>NaN</v></c><c r="F2"><v>abc</v></c><c r="G2"><v>12345678901234567890</v></c></row>"#,
        r##"<row r="3"><c r="A3" t="b"><v>1</v></c><c r="B3" t="b"><v>0</v></c><c r="C3" t="b"><v>2</v></c><c r="D3" t="e"><v>#DIV/0!</v></c>"##,
        r#"<c r="E3" t="str"><v>x_x0009_y</v></c><c r="F3" t="inlineStr"><is><r><t>in</t></r><r><t>line</t></r><rPh><t>no</t></rPh></is></c><c r="G3" t="inlineStr"><is><t>=x</t></is></c><c r="H3" t="zzz"><v>1</v></c></row>"#,
        r#"<row r="4"><c r="A4" s="1"><v>45352</v></c><c r="B4" s="2"><v>45352.5625</v></c><c r="C4" s="3"><v>0.5625</v></c><c r="D4" s="4"><v>1.5</v></c>"#,
        r#"<c r="E4" s="1"><v>60</v></c><c r="F4" s="1"><v>61</v></c><c r="G4" s="6"><v>0.25</v></c><c r="H4" s="7"><v>5</v></c><c r="I4" s="99"><v>5</v></c><c r="J4" s="1"><v>-1</v></c><c r="K4" s="5"><v>45352.75</v></c></row>"#,
        r#"<row r="5"><c r="A5" t="d"><v>2024-03-01T00:00:00</v></c><c r="B5" t="d"><v>2024-03-01T13:30:00</v></c><c r="C5" t="d" s="3"><v>1899-12-31T13:30:00</v></c><c r="D5" t="d"><v>garbage</v></c><c r="E5" s="1"/><c r="F5" t="d" s="2"><v>2024-03-01</v></c></row>"#,
        r#"<row r="6"><c r="A6" t="e" vm="1"><v>#VALUE!</v></c><c r="B6" t="str"><v></v></c><c r="C6" t="s"/></row>"#,
    );
    Fx {
        sst: vec![
            "<t>Item</t>",
            r#"<r><rPr><b/></rPr><t>Va</t></r><r><t xml:space="preserve">lue </t></r><rPh sb="0" eb="1"><t>ignored</t></rPh>"#,
            "<t>=not formula</t>",
            "<t>a_x000D_b</t>",
        ],
        num_fmts: BTreeMap::from([(164, "[h]:mm"), (165, "yyyy-mm-dd hh:mm")]),
        xfs: vec![0, 14, 22, 21, 164, 165, 10, 49],
        sheets: vec![FxSheet {
            name: "Values",
            rows: rows.into(),
            ..FxSheet::default()
        }],
        ..Fx::default()
    }
}

/// FORMULA_ROWS has the formula forms, for a sheet Calc.
pub(crate) const FORMULA_ROWS: &str = concat!(
    r##"<row r="1"><c r="A1"><f>B1+C1</f><v>3</v></c><c r="B1"><f>_xlfn.XLOOKUP(1,A:A,B:B)</f></c><c r="C1" t="str"><f>"a"&amp;"b"</f><v>ab</v></c><c r="D1" t="e"><f>1/0</f><v>#DIV/0!</v></c></row>"##,
    r#"<row r="2"><c r="A2"><f t="shared" ref="A2:A4" si="0">B2*2</f><v>2</v></c><c r="B2"><f t="shared" si="5"/><v>1</v></c><c r="C2"><f>_xlfn.SINGLE(A1:A3)</f><v>0</v></c><c r="D2"><f>SUM(_xlfn.ANCHORARRAY(E5))</f><v>6</v></c><c r="E2"><f></f><v>7</v></c></row>"#,
    r#"<row r="3"><c r="A3"><f t="shared" si="0"/><v>4</v></c><c r="B3"><f>_xlfn.LET(_xlpm.x,1,_xlpm.x+1)</f><v>2</v></c></row>"#,
    r#"<row r="4"><c r="A4"><f t="shared" si="0"/><v>6</v></c><c r="B4" t="b"><f>TRUE()</f><v>1</v></c></row>"#,
);

/// address_book has sheets whose names need quoting, sheets that cannot be
/// read, and a table.
pub(crate) fn address_book() -> Fx {
    let grid: String = (1..=4)
        .map(|r| format!(r#"<row r="{r}"><c r="A{r}"><v>{r}1</v></c><c r="B{r}"><v>{r}2</v></c><c r="C{r}"><v>{r}3</v></c></row>"#))
        .collect();
    let budget = concat!(
        r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Region</t></is></c><c r="B1" t="inlineStr"><is><t>Amount</t></is></c></row>"#,
        r#"<row r="2"><c r="A2" t="inlineStr"><is><t>N</t></is></c><c r="B2"><v>5</v></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>S</t></is></c><c r="B3"><v>7</v></c></row>"#,
        r#"<row r="4"><c r="A4" t="inlineStr"><is><t>Total</t></is></c><c r="B4"><f>SUBTOTAL(109,B2:B3)</f><v>12</v></c></row>"#,
    );
    let sales = table("Sales", "A1:B4", &["Region", "Amount"]).replacen(
        r#"ref="A1:B4">"#,
        r#"ref="A1:B4" totalsRowCount="1">"#,
        1,
    );
    let plain = |name| FxSheet {
        name,
        rows: grid.clone(),
        ..FxSheet::default()
    };
    let broken = format!(
        r#"{DECL}<worksheet {XMLNS}><sheetData><row r="1"><c r="A1"><v>1</v></sheetData></worksheet>"#
    );
    Fx {
        sheets: vec![
            FxSheet {
                name: "Budget",
                rows: budget.into(),
                table: sales,
                ..FxSheet::default()
            },
            plain("Q1 Budget"),
            plain("Bob's"),
            plain("2024"),
            FxSheet {
                name: "Chart1",
                kind: "chartsheet",
                ..FxSheet::default()
            },
            FxSheet {
                name: "Gone",
                kind: "missing",
                ..FxSheet::default()
            },
            FxSheet {
                name: "Broken",
                raw: broken,
                ..FxSheet::default()
            },
        ],
        defined_names: concat!(
            r#"<definedNames><definedName name="Const" hidden="1">0.5</definedName><definedName name="Local" localSheetId="0">Budget!$B$2:$B$3</definedName>"#,
            r#"<definedName name="Rate">Budget!$B$2</definedName><definedName name="Union">Budget!$A$1,Budget!$B$2</definedName>"#,
            r#"<definedName name="Quoted">'Q1 Budget'!$A:$A</definedName><definedName name="Rows">Budget!$2:$3</definedName><definedName name="Ref">Budget!#REF!</definedName>"#,
            r#"<definedName name="_xlnm.Print_Area" localSheetId="0">Budget!$A$1:$B$4</definedName><definedName name="Bad" localSheetId="42">Budget!$A$1</definedName></definedNames>"#,
        ),
        ..Fx::default()
    }
}

/// big_book is a sheet "Big" of rows x cols numbers, cell (r, c) = r*100+c.
pub(crate) fn big_book(rows: i64, cols: i64) -> Fx {
    let mut out = String::new();
    for r in 1..=rows {
        out += &format!(r#"<row r="{r}">"#);
        for c in 1..=cols {
            out += &format!(
                r#"<c r="{}{r}"><v>{}</v></c>"#,
                xlsx_formula::column_name(c),
                r * 100 + c
            );
        }
        out += "</row>";
    }
    Fx {
        sheets: vec![FxSheet {
            name: "Big",
            rows: out,
            ..FxSheet::default()
        }],
        ..Fx::default()
    }
}
