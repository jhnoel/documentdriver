//! A paragraph inserted beside one that custom XML holds.
use crate::laws_test::{main_xml, run_plan, settle_file, write_docx};
use laws::{DIRECT, TRACK};

/// A paragraph goes in beside one that custom XML (a block w:customXml)
/// holds, in the custom XML and nothing else changed: in the body, nested,
/// in a cell and in a content control, before and after, in both modes;
/// rejecting it gives the input back.
#[test]
fn insert_in_custom_xml() {
    const OPEN: &str = r#"<w:customXml w:uri="urn:x" w:element="e">"#;
    const END: &str = "</w:customXml>";
    const ONE: &str = r#"<w:p w14:paraId="0000000A"><w:r><w:t>one</w:t></w:r></w:p>"#;
    const TAIL: &str = r#"<w:p w14:paraId="0000000B"><w:r><w:t>tail</w:t></w:r></w:p>"#;
    for (name, before, after) in [
        ("body", OPEN.to_string(), END.to_string()),
        (
            "with properties",
            format!(r#"{OPEN}<w:customXmlPr><w:placeholder w:val="p"/></w:customXmlPr>"#),
            END.to_string(),
        ),
        ("nested", format!("{OPEN}{OPEN}"), format!("{END}{END}")),
        (
            "cell",
            format!(
                r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid><w:tr><w:tc><w:tcPr/>{OPEN}"#
            ),
            format!("{END}</w:tc></w:tr></w:tbl>"),
        ),
        (
            "content control",
            format!("<w:sdt><w:sdtPr/><w:sdtContent>{OPEN}"),
            format!("{END}</w:sdtContent></w:sdt>"),
        ),
    ] {
        let after = format!("{after}{TAIL}");
        let (dir, src) = write_docx(&format!("{before}{ONE}{after}"));
        let input = main_xml(&src);
        for (position, head, end) in [
            ("before", before.clone(), format!("{ONE}{after}")),
            ("after", format!("{before}{ONE}"), after.clone()),
        ] {
            for mode in [DIRECT, TRACK] {
                let row = format!("{name} {position} {mode}");
                let out = dir.file("out.docx");
                let ops = format!(
                    r#"[{{"op":"paragraph.insert","at":"0000000A","position":"{position}","html":"<p>new</p>"}}]"#
                );
                run_plan(&src, &out, mode, &ops).unwrap_or_else(|e| panic!("{row}: {e}"));
                let got = main_xml(&out);
                let (_, rest) = got
                    .split_once(&head)
                    .unwrap_or_else(|| panic!("{row}: {got}"));
                assert!(rest.contains("<w:t>new</w:t></w:r>"), "{row}: {got}");
                assert!(got.contains(&format!("</w:p>{end}")), "{row}: {got}");
                assert_eq!(got.matches("<w:p ").count(), 3, "{row}: {got}");
                if mode == TRACK {
                    let back = dir.file("back.docx");
                    settle_file(&out, &back, false).unwrap_or_else(|e| panic!("{row}: {e}"));
                    assert_eq!(main_xml(&back), input, "{row}: rejected");
                }
            }
        }
    }
}
