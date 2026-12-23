use crate::*;
use std::collections::BTreeMap;

// A minimal workbook, authored for these tests, in the shape Excel writes
// (the package layout follows testdata/xlsx/experiments).
pub(crate) const HDR: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
pub(crate) const XMLNS: &str = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
pub(crate) const REL_NS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
pub(crate) const TYPES: &str = "[Content_Types].xml";
pub(crate) const SHEET1: &str = "xl/worksheets/sheet1.xml";
pub(crate) const STYLES: &str = "xl/styles.xml";
pub(crate) const SST: &str = "xl/sharedStrings.xml";
pub(crate) const TABLE1: &str = "xl/tables/table1.xml";
const CT_NS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.";

/// Parts are the members of a workbook by name.
#[derive(Clone)]
pub(crate) struct Parts(pub(crate) BTreeMap<String, String>);

/// relationships is a relationships part of (id, type, target) entries.
pub(crate) fn relationships(list: &[(&str, &str, &str)]) -> String {
    let mut out = format!(
        r#"{HDR}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#
    );
    for (id, typ, target) in list {
        out += &format!(r#"<Relationship Id="{id}" Type="{REL_NS}{typ}" Target="{target}"/>"#);
    }
    out + "</Relationships>"
}

/// override_ is a part's content type entry.
pub(crate) fn override_(part: &str, typ: &str) -> String {
    format!(r#"<Override PartName="/{part}" ContentType="{CT_NS}{typ}+xml"/>"#)
}

pub(crate) fn base_parts() -> Parts {
    let types = [
        ("xl/workbook.xml", "sheet.main"),
        (SHEET1, "worksheet"),
        (STYLES, "styles"),
        (SST, "sharedStrings"),
        (TABLE1, "table"),
    ]
    .map(|(part, typ)| override_(part, typ))
    .concat();
    Parts(BTreeMap::new())
        .set(
            TYPES,
            format!(
                r#"{HDR}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{types}</Types>"#
            ),
        )
        .set("_rels/.rels", relationships(&[("rId1", "officeDocument", "xl/workbook.xml")]))
        .set("xl/workbook.xml", workbook(r#"<sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets>"#))
        .set(
            "xl/_rels/workbook.xml.rels",
            relationships(&[("rId1", "worksheet", "worksheets/sheet1.xml"), ("rId2", "styles", "styles.xml"), ("rId3", "sharedStrings", "sharedStrings.xml")]),
        )
        .set(
            STYLES,
            format!(
                r#"{HDR}<styleSheet {XMLNS}><fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs></styleSheet>"#
            ),
        )
        .set(SST, sst(r#"count="2" uniqueCount="2""#, "<si><t>Name</t></si><si><r><t>Va</t></r><r><t>lue</t></r><rPh><t>ignored</t></rPh></si>"))
        .set(
            SHEET1,
            sheet(
                r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row r="2"><c r="A2" s="1"><v>1</v></c><c r="B2"><f>A2*2</f><v>2</v></c></row>"#,
                "",
            ),
        )
}

/// workbook is a workbook part with the given children.
pub(crate) fn workbook(children: &str) -> String {
    format!("{HDR}<workbook {XMLNS}>{children}</workbook>")
}

/// sst is a shared strings part.
pub(crate) fn sst(attrs: &str, items: &str) -> String {
    format!("{HDR}<sst {XMLNS} {attrs}>{items}</sst>")
}

/// worksheet is a worksheet part with the given children.
pub(crate) fn worksheet(children: &str) -> String {
    format!("{HDR}<worksheet {XMLNS}>{children}</worksheet>")
}

/// sheet wraps rows and the elements after sheetData in a worksheet.
pub(crate) fn sheet(rows: &str, tail: &str) -> String {
    worksheet(&format!(
        r#"<dimension ref="A1:B2"/><sheetData>{rows}</sheetData>{tail}"#
    ))
}

impl Parts {
    /// with_table adds a table over A1:B2 to the base workbook's sheet, with
    /// the given extra attributes.
    pub(crate) fn with_table(self, extra: &str) -> Parts {
        self.edit(SHEET1, "</worksheet>", r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts></worksheet>"#)
            .set("xl/worksheets/_rels/sheet1.xml.rels", relationships(&[("rId1", "table", "../tables/table1.xml")]))
            .set(
                TABLE1,
                format!(
                    r#"{HDR}<table {XMLNS} id="1" name="T1" displayName="T1" ref="A1:B2" {extra}><autoFilter ref="A1:B2"/><tableColumns count="2"><tableColumn id="1" name="Name"/><tableColumn id="2" name="Value"/></tableColumns></table>"#
                ),
            )
    }

    pub(crate) fn set(mut self, name: &str, content: impl Into<String>) -> Parts {
        self.0.insert(name.into(), content.into());
        self
    }

    /// edit replaces the first old in the part name, which holds it.
    pub(crate) fn edit(self, name: &str, old: &str, new: &str) -> Parts {
        let text = &self.0[name];
        assert!(text.contains(old), "{name} has no {old}");
        let text = text.replacen(old, new, 1);
        self.set(name, text)
    }

    /// zip is the package: `[Content_Types].xml` first, the rest in order,
    /// without the empty parts.
    pub(crate) fn zip(&self) -> Vec<u8> {
        let first = [TYPES, "_rels/.rels"];
        let rest = self
            .0
            .keys()
            .map(String::as_str)
            .filter(|name| !first.contains(name));
        let members: Vec<opc::ZipMember> = first
            .into_iter()
            .chain(rest)
            .map(|name| opc::ZipMember {
                name: name.into(),
                body: self.0[name].clone(),
            })
            .filter(|m| !m.body.is_empty())
            .collect();
        opc::build_zip(&members).unwrap()
    }

    /// check is Check of the package.
    pub(crate) fn check(&self) -> std::rc::Rc<Findings> {
        check(&self.zip())
    }
}

impl Findings {
    pub(crate) fn dump(&self) -> String {
        self.kinds()
            .iter()
            .map(|k| format!("{} x{}\n", k.string(), self.count(k)))
            .collect()
    }
}

/// finding is the finding of kind in part with key.
pub(crate) fn finding(kind: &str, part: &str, key: &str) -> Finding {
    Finding {
        kind: kind.into(),
        part: part.into(),
        key: key.into(),
        ..Finding::default()
    }
}

/// refused is the kinds a gate's refusal introduces.
pub(crate) fn refused<T>(res: gostd::Result<T>) -> Vec<Kind> {
    let Err(err) = res else {
        panic!("the gate let it pass");
    };
    let kinds =
        err.with_as::<GateFailure, _>(|g| g.introduced.iter().map(|f| f.kind.clone()).collect());
    kinds.unwrap_or_else(|| panic!("not a GateFailure: {err}"))
}

/// Tab is a worksheet of a small workbook whose styles have one cell
/// format.
#[derive(Clone, Default)]
pub(crate) struct Tab {
    pub(crate) name: &'static str,
    /// rows is sheetData's content; tail the markup after it, end the
    /// markup after pageMargins.
    pub(crate) rows: String,
    pub(crate) tail: String,
    pub(crate) end: String,
    /// table is the content of a table part of the sheet ("" for none).
    pub(crate) table: String,
}

/// book is the package of a workbook of tabs, whose styles have the dxfs
/// (None: it has no styles part).
pub(crate) fn book(tabs: &[Tab], dxfs: Option<&[&str]>) -> Vec<u8> {
    let mut types = override_("xl/workbook.xml", "sheet.main");
    let mut parts = Parts(BTreeMap::new());
    let (mut sheets, mut rels) = (String::new(), Vec::new());
    for (i, tab) in tabs.iter().enumerate() {
        let n = i + 1;
        let part = format!("xl/worksheets/sheet{n}.xml");
        types += &override_(&part, "worksheet");
        sheets += &format!(
            r#"<sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#,
            tab.name
        );
        rels.push((
            format!("rId{n}"),
            "worksheet",
            format!("worksheets/sheet{n}.xml"),
        ));
        let mut table_parts = "";
        if !tab.table.is_empty() {
            let table = format!("xl/tables/table{n}.xml");
            types += &override_(&table, "table");
            table_parts = r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts>"#;
            parts = parts
                .set(
                    &format!("xl/worksheets/_rels/sheet{n}.xml.rels"),
                    relationships(&[("rId1", "table", &format!("../tables/table{n}.xml"))]),
                )
                .set(
                    &table,
                    format!(
                        "{HDR}{}",
                        tab.table
                            .replacen("<table ", &format!("<table {XMLNS} "), 1)
                    ),
                );
        }
        let body = format!(
            r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews><sheetFormatPr defaultRowHeight="15"/><sheetData>{}</sheetData>{}<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/>{}{table_parts}"#,
            tab.rows, tab.tail, tab.end
        );
        parts = parts.set(&part, worksheet(&body));
    }
    if let Some(dxfs) = dxfs {
        types += &override_(STYLES, "styles");
        rels.push(("rIdStyles".into(), "styles", "styles.xml".into()));
        let styles = format!(
            r#"{HDR}<styleSheet {XMLNS}><fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs><dxfs count="{}">{}</dxfs></styleSheet>"#,
            dxfs.len(),
            dxfs.concat()
        );
        parts = parts.set(STYLES, styles);
    }
    let rels: Vec<_> = rels
        .iter()
        .map(|(id, typ, target)| (id.as_str(), *typ, target.as_str()))
        .collect();
    let base = base_parts();
    let (head, _) = base.0[TYPES].split_once("<Override").unwrap();
    parts
        .set(TYPES, format!("{head}{types}</Types>"))
        .set("_rels/.rels", base.0["_rels/.rels"].clone())
        .set(
            "xl/workbook.xml",
            workbook(&format!("<sheets>{sheets}</sheets>")),
        )
        .set("xl/_rels/workbook.xml.rels", relationships(&rels))
        .zip()
}
