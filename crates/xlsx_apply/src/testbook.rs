//! The small workbooks of the write laws and the scaling tests: the part
//! of internal/xlsx/xlsxtest they use. The markup follows the source the
//! Go package names; what a test puts in a sheet is authored by the test.
use laws::TempDir;
use ooxml_ctypes as ctypes;
use ooxml_xmlscan::escape_attr;
use opc::ZipMember;
use std::collections::BTreeMap;
use xlsx_sml::NS_REL;

pub(crate) use xlsx_sml::NS_MAIN;

/// NS_PKG_REL is the namespace of a relationships part.
const NS_PKG_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
/// XML_DECL starts every part the book writes.
const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// Sheet is one worksheet of a Book.
#[derive(Default, Clone)]
pub(crate) struct Sheet {
    /// name is the sheet's name.
    pub name: String,
    /// rows is sheetData's content (the row elements, as written).
    pub rows: String,
    /// dimension is dimension@ref ("" writes no dimension element).
    pub dimension: String,
    /// views is the sheetViews element written in place of the default one
    /// ("": one view of workbook view 0).
    pub views: String,
    /// head is markup between sheetFormatPr and sheetData (cols).
    pub head: String,
    /// tail is markup after sheetData and before pageMargins (mergeCells,
    /// conditionalFormatting, dataValidations, hyperlinks).
    pub tail: String,
    /// end is markup after pageMargins other than tableParts, which tables
    /// write.
    pub end: String,
    /// tables are the table parts on the sheet, each a whole table element
    /// without its namespace, written as xl/tables/tableN.xml.
    pub tables: Vec<String>,
    /// rels are more Relationship elements for the sheet's relationships
    /// part, as written (targets relative to xl/worksheets/).
    pub rels: Vec<String>,
}

/// Book is a workbook to build.
#[derive(Default, Clone)]
pub(crate) struct Book {
    /// sheets are the worksheets in tab order.
    pub sheets: Vec<Sheet>,
    /// sst are the shared strings' si contents; None writes no shared
    /// strings part.
    pub sst: Option<Vec<String>>,
    /// xfs are the cellXfs entries' numFmtIds (none: one General xf).
    pub xfs: Vec<i64>,
    /// dxfs are the dxfs entries, each a whole dxf element.
    pub dxfs: Vec<String>,
    /// defined_names is the content of definedNames ("" for none).
    pub defined_names: String,
    /// calc_pr is the calcPr element ("" for none).
    pub calc_pr: String,
    /// calc_chain is the calcChain part's content ("" for no part).
    pub calc_chain: String,
    /// active_tab, when not 0, writes workbookView@activeTab.
    pub active_tab: i64,
    /// parts are more package parts, each with its content type override.
    pub parts: Vec<Part>,
    /// rels are more Relationship elements of the workbook's relationships
    /// part, as written (targets relative to xl/).
    pub rels: Vec<String>,
}

/// Part is a package part a test adds: its name without the leading slash
/// ("xl/media/image1.png"), its content type and its body.
#[derive(Default, Clone)]
pub(crate) struct Part {
    pub name: String,
    pub content_type: String,
    pub body: String,
}

/// content_override is the content types' entry for the part name.
fn content_override(name: &str, content_type: &str) -> String {
    format!(r#"<Override PartName="/{name}" ContentType="{content_type}"/>"#)
}

/// relationship is a Relationship element inside the package.
fn relationship(id: &str, rel_type: &str, target: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{rel_type}" Target="{target}"/>"#)
}

/// relationships is a relationships part holding list.
fn relationships(list: &str) -> String {
    format!(r#"{XML_DECL}<Relationships xmlns="{NS_PKG_REL}">{list}</Relationships>"#)
}

/// element is the element name around content, "" without content.
fn element(name: &str, content: &str) -> String {
    if content.is_empty() {
        String::new()
    } else {
        format!("<{name}>{content}</{name}>")
    }
}

impl Book {
    /// bytes returns the workbook as an .xlsx package: deflated, with a
    /// fixed time, members in a fixed order.
    pub(crate) fn bytes(&self) -> gostd::Result<Vec<u8>> {
        let mut ct = format!(
            r#"<Default Extension="rels" ContentType="{}"/><Default Extension="xml" ContentType="{}"/>"#,
            ctypes::CT_PACKAGE_RELATIONSHIPS,
            ctypes::CT_APPLICATION_XML
        );
        ct += &content_override("xl/workbook.xml", ctypes::CT_SPREADSHEETML_SHEET_MAIN);
        ct += &content_override("xl/styles.xml", ctypes::CT_SPREADSHEETML_STYLES);
        let mut rels = relationship("rIdStyles", ctypes::REL_STYLES, "styles.xml");
        let mut out = Vec::new();
        let mut add = |name: String, body: String| out.push(ZipMember { name, body });
        let (mut sheets, mut table) = (String::new(), 0);
        for (i, s) in self.sheets.iter().enumerate() {
            let n = i + 1;
            let part = format!("worksheets/sheet{n}.xml");
            ct += &content_override(&format!("xl/{part}"), ctypes::CT_SPREADSHEETML_WORKSHEET);
            rels += &relationship(&format!("rId{n}"), ctypes::REL_WORKSHEET, &part);
            sheets += &format!(
                r#"<sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#,
                escape_attr(&s.name, b'"')
            );
            let (mut srels, mut table_parts) = (String::new(), String::new());
            for t in &s.tables {
                table += 1;
                let part = format!("tables/table{table}.xml");
                ct += &content_override(&format!("xl/{part}"), ctypes::CT_SPREADSHEETML_TABLE);
                srels += &relationship(
                    &format!("rIdT{table}"),
                    ctypes::REL_TABLE,
                    &format!("../{part}"),
                );
                table_parts += &format!(r#"<tablePart r:id="rIdT{table}"/>"#);
                add(
                    format!("xl/{part}"),
                    format!(
                        "{XML_DECL}{}",
                        t.replacen("<table ", &format!(r#"<table xmlns="{NS_MAIN}" "#), 1)
                    ),
                );
            }
            if !table_parts.is_empty() {
                table_parts = format!(
                    r#"<tableParts count="{}">{table_parts}</tableParts>"#,
                    s.tables.len()
                );
            }
            srels += &s.rels.concat();
            if !srels.is_empty() {
                add(
                    format!("xl/worksheets/_rels/sheet{n}.xml.rels"),
                    relationships(&srels),
                );
            }
            let dimension = if s.dimension.is_empty() {
                String::new()
            } else {
                format!(r#"<dimension ref="{}"/>"#, s.dimension)
            };
            let views = if s.views.is_empty() {
                r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews>"#
            } else {
                &s.views
            };
            add(
                format!("xl/{part}"),
                format!(
                    r#"{XML_DECL}<worksheet xmlns="{NS_MAIN}" xmlns:r="{NS_REL}">{dimension}{views}<sheetFormatPr defaultRowHeight="15"/>{}<sheetData>{}</sheetData>{}<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/>{}{table_parts}</worksheet>"#,
                    s.head, s.rows, s.tail, s.end
                ),
            );
        }
        if let Some(sst) = &self.sst {
            ct += &content_override(
                "xl/sharedStrings.xml",
                ctypes::CT_SPREADSHEETML_SHARED_STRINGS,
            );
            rels += &relationship("rIdSST", ctypes::REL_SHARED_STRINGS, "sharedStrings.xml");
            let (n, si) = (
                sst.len(),
                sst.iter()
                    .map(|s| format!("<si>{s}</si>"))
                    .collect::<String>(),
            );
            add(
                "xl/sharedStrings.xml".into(),
                format!(
                    r#"{XML_DECL}<sst xmlns="{NS_MAIN}" count="{n}" uniqueCount="{n}">{si}</sst>"#
                ),
            );
        }
        if !self.calc_chain.is_empty() {
            ct += &content_override("xl/calcChain.xml", ctypes::CT_SPREADSHEETML_CALC_CHAIN);
            rels += &relationship("rIdCalc", ctypes::REL_CALC_CHAIN, "calcChain.xml");
            add(
                "xl/calcChain.xml".into(),
                format!(
                    r#"{XML_DECL}<calcChain xmlns="{NS_MAIN}">{}</calcChain>"#,
                    self.calc_chain
                ),
            );
        }
        for p in &self.parts {
            ct += &content_override(&p.name, &p.content_type);
            add(p.name.clone(), p.body.clone());
        }
        rels += &self.rels.concat();
        let names = element("definedNames", &self.defined_names);
        let tab = if self.active_tab == 0 {
            String::new()
        } else {
            format!(r#" activeTab="{}""#, self.active_tab)
        };
        let workbook = format!(
            r#"{XML_DECL}<workbook xmlns="{NS_MAIN}" xmlns:r="{NS_REL}"><workbookPr/><bookViews><workbookView xWindow="0" yWindow="0" windowWidth="21570" windowHeight="10215"{tab}/></bookViews><sheets>{sheets}</sheets>{names}{}</workbook>"#,
            self.calc_pr
        );
        let mut all: Vec<ZipMember> = [
            ("[Content_Types].xml", format!(r#"{XML_DECL}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{ct}</Types>"#)),
            ("_rels/.rels", relationships(&relationship("rId1", ctypes::REL_OFFICE_DOCUMENT, "xl/workbook.xml"))),
            ("xl/workbook.xml", workbook),
            ("xl/_rels/workbook.xml.rels", relationships(&rels)),
            ("xl/styles.xml", self.styles()),
        ]
        .map(|(name, body)| ZipMember { name: name.into(), body })
        .into();
        all.append(&mut out);
        opc::build_zip(&all)
    }

    /// styles returns the styles part.
    fn styles(&self) -> String {
        let xfs = if self.xfs.is_empty() {
            &[0][..]
        } else {
            &self.xfs
        };
        let xf: String = xfs
            .iter()
            .map(|id| {
                let apply = if *id != 0 {
                    r#" applyNumberFormat="1""#
                } else {
                    ""
                };
                format!(
                    r#"<xf numFmtId="{id}" fontId="0" fillId="0" borderId="0" xfId="0"{apply}/>"#
                )
            })
            .collect();
        let dxfs = match self.dxfs.len() {
            0 => r#"<dxfs count="0"/>"#.to_string(),
            n => format!(r#"<dxfs count="{n}">{}</dxfs>"#, self.dxfs.concat()),
        };
        format!(
            concat!(
                r#"{}<styleSheet xmlns="{}"><fonts count="1"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts>"#,
                r#"<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>"#,
                r#"<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>"#,
                r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#,
                r#"<cellXfs count="{}">{}</cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>"#,
                r#"{}<tableStyles count="0" defaultTableStyle="TableStyleMedium2" defaultPivotStyle="PivotStyleLight16"/></styleSheet>"#
            ),
            XML_DECL,
            NS_MAIN,
            xfs.len(),
            xf,
            dxfs
        )
    }

    /// write writes the workbook to name in dir and returns the path.
    pub(crate) fn write(&self, dir: &TempDir, name: &str) -> gostd::Result<String> {
        let path = dir.file(name);
        std::fs::write(&path, self.bytes()?)?;
        Ok(path)
    }
}

/// grid returns sheetData rows for a rows x cols grid of numbers (cell
/// value row*1000+col), for scaling and memory tests: about 35 B of XML a
/// cell, as Excel writes them.
pub(crate) fn grid(rows: usize, cols: usize) -> String {
    let mut b = String::with_capacity(rows * cols * 36);
    for r in 1..=rows {
        b += &format!(r#"<row r="{r}">"#);
        for c in 1..=cols {
            b += r#"<c r=""#;
            xlsx_formula::append_column_name(&mut b, c as i64);
            b += &format!(r#"{r}"><v>{}</v></c>"#, r * 1000 + c);
        }
        b += "</row>";
    }
    b
}

/// parts returns the members of an .xlsx's bytes by name.
pub(crate) fn parts(data: &[u8]) -> gostd::Result<BTreeMap<String, Vec<u8>>> {
    let p = opc::open_bytes(data, opc::default_limits())?;
    p.names()
        .into_iter()
        .map(|n| Ok((n.trim_start_matches('/').to_string(), p.part(&n)?.bytes()?)))
        .collect()
}
