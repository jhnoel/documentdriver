use ooxml_ctypes as ctypes;
use xlsx_sml::{NS_MAIN, NS_PACKAGE_REL, NS_REL};

/// Template returns the blank workbook (chunk K14): one empty worksheet,
/// Sheet1, no shared strings, no theme, no document properties, authored
/// in code like internal/docx/create/template.go and the same workbook
/// as experiment E8 (internal/xlsx/experiments_test.go, e8-blank.xlsx;
/// provenance there): content types and relationship types from
/// internal/ooxml/ctypes; the workbook with workbookPr, bookViews,
/// sheets and calcPr calcId="191029"; styles.xml as edit.DefaultStyles
/// (one font, Calibri 11, the two required fills, one border, one cell
/// style xf, one cellXf and the Normal cell style; range.format adds the
/// same part to a workbook that has none); a worksheet with dimension A1, sheetViews
/// (tabSelected), sheetFormatPr defaultRowHeight="15", an empty
/// sheetData and pageMargins. Members are deflated with a fixed time
/// (1980-01-01), in a fixed order, so the bytes are reproducible. It
/// passes integrity.Check with no finding.
pub fn template() -> std::result::Result<Vec<u8>, gostd::Error> {
    const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    let member = |name: &str, body: &[&str]| opc::ZipMember {
        name: name.into(),
        body: body.concat(),
    };
    opc::build_zip(&[
        member(
            "[Content_Types].xml",
            &[
                DECL,
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
                r#"<Default Extension="rels" ContentType=""#,
                ctypes::CT_PACKAGE_RELATIONSHIPS,
                r#""/><Default Extension="xml" ContentType="application/xml"/>"#,
                r#"<Override PartName="/xl/workbook.xml" ContentType=""#,
                ctypes::CT_SPREADSHEETML_SHEET_MAIN,
                r#""/>"#,
                r#"<Override PartName="/xl/worksheets/sheet1.xml" ContentType=""#,
                ctypes::CT_SPREADSHEETML_WORKSHEET,
                r#""/>"#,
                r#"<Override PartName="/xl/styles.xml" ContentType=""#,
                ctypes::CT_SPREADSHEETML_STYLES,
                r#""/></Types>"#,
            ],
        ),
        member(
            "_rels/.rels",
            &[
                DECL,
                r#"<Relationships xmlns=""#,
                NS_PACKAGE_REL,
                r#""><Relationship Id="rId1" Type=""#,
                ctypes::REL_OFFICE_DOCUMENT,
                r#"" Target="xl/workbook.xml"/></Relationships>"#,
            ],
        ),
        member(
            "xl/workbook.xml",
            &[
                DECL,
                r#"<workbook xmlns=""#,
                NS_MAIN,
                r#"" xmlns:r=""#,
                NS_REL,
                r#"">"#,
                r#"<workbookPr/><bookViews><workbookView xWindow="0" yWindow="0" windowWidth="21570" windowHeight="10215"/></bookViews>"#,
                r#"<sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets><calcPr calcId="191029"/></workbook>"#,
            ],
        ),
        member(
            "xl/_rels/workbook.xml.rels",
            &[
                DECL,
                r#"<Relationships xmlns=""#,
                NS_PACKAGE_REL,
                r#"">"#,
                r#"<Relationship Id="rId1" Type=""#,
                ctypes::REL_WORKSHEET,
                r#"" Target="worksheets/sheet1.xml"/>"#,
                r#"<Relationship Id="rId2" Type=""#,
                ctypes::REL_STYLES,
                r#"" Target="styles.xml"/></Relationships>"#,
            ],
        ),
        member("xl/styles.xml", &[&xlsx_edit::default_styles(NS_MAIN)]),
        member(
            "xl/worksheets/sheet1.xml",
            &[
                DECL,
                r#"<worksheet xmlns=""#,
                NS_MAIN,
                r#"" xmlns:r=""#,
                NS_REL,
                r#"">"#,
                r#"<dimension ref="A1"/><sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>"#,
                r#"<sheetFormatPr defaultRowHeight="15"/><sheetData></sheetData>"#,
                r#"<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/></worksheet>"#,
            ],
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn the_members_are_in_order_and_reproducible() {
        let data = template().unwrap();
        assert!(data == template().unwrap());
        let zr = gostd::zip::Reader::new(Rc::new(data)).unwrap();
        let names: Vec<_> = zr
            .file
            .iter()
            .map(|f| String::from_utf8_lossy(&f.header.name))
            .collect();
        assert_eq!(
            names,
            [
                "[Content_Types].xml",
                "_rels/.rels",
                "xl/workbook.xml",
                "xl/_rels/workbook.xml.rels",
                "xl/styles.xml",
                "xl/worksheets/sheet1.xml",
            ]
        );
        // The MS-DOS year counts from 1980.
        assert!(zr.file.iter().all(|f| f.header.method == gostd::zip::DEFLATE && f.header.modified_date >> 9 == 0));
    }
}
