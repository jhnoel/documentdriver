use docx_build::StyleNames;
use docx_model::NSW;
use gostd::zip;
use ooxml_ctypes::*;
use std::io::Write;

pub(crate) const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

pub(crate) const DOCUMENT_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" mc:Ignorable=\"w14\"><w:body><w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/><w:cols w:space=\"720\"/><w:docGrid w:linePitch=\"360\"/></w:sectPr></w:body></w:document>";

/// headingSizes are the half-point sizes of Heading1 to Heading6.
pub(crate) static HEADING_SIZES: &[&str] = &["32", "28", "26", "24", "22", "22"];

/// stylesXML returns the XML of the new document's styles part.
pub(crate) fn styles_xml() -> String {
    let mut b = [
        &format!(r#"{XML_DECL}<w:styles xmlns:w="{NSW}"><w:docDefaults><w:rPrDefault>"#)[..],
        r#"<w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault>"#,
        r#"<w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>"#,
        r#"<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#,
    ]
    .concat();
    for (i, sz) in HEADING_SIZES.iter().enumerate() {
        let n = i + 1;
        b += &format!(
            r#"<w:style w:type="paragraph" w:styleId="Heading{n}"><w:name w:val="heading {n}"/>"#
        );
        b += r#"<w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="9"/><w:qFormat/>"#;
        b += &format!(
            r#"<w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="{i}"/></w:pPr>"#
        );
        b += &format!(
            r#"<w:rPr><w:b/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr></w:style>"#
        );
    }
    b += r#"<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/>"#;
    b += r#"<w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="10"/><w:qFormat/>"#;
    b += r#"<w:pPr><w:spacing w:after="80"/></w:pPr><w:rPr><w:sz w:val="56"/><w:szCs w:val="56"/></w:rPr></w:style>"#;
    b += r#"<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/>"#;
    b += r#"<w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="29"/><w:qFormat/>"#;
    b += r#"<w:pPr><w:ind w:left="864" w:right="864"/></w:pPr><w:rPr><w:i/></w:rPr></w:style>"#;
    b += r#"<w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/>"#;
    b +=
        r#"<w:basedOn w:val="DefaultParagraphFont"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/>"#;
    b += r#"<w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style></w:styles>"#;
    b
}

/// noteStyles returns the styles a new document's notes of the kind use,
/// Word's "footnote text" and "footnote reference" (or "endnote text" and
/// "endnote reference"), added with the first note of the kind
/// (addNoteStyles). Word writes the two kinds' styles alike but for their
/// names (the corpus's Word-written EndnoteText and EndnoteReference,
/// e.g. ooxmlexport/tdf160827.docx's family, have these properties).
pub(crate) fn note_styles(kind: docx_build::NoteKind) -> (String, String) {
    let StyleNames {
        text_name,
        text_id,
        ref_name,
        ref_id,
    } = kind.style_names();
    let text = [
        &format!(r#"<w:style w:type="paragraph" w:styleId="{text_id}"><w:name w:val="{text_name}"/>"#)[..],
        r#"<w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/>"#,
        r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
        r#"<w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr></w:style>"#,
    ]
    .concat();
    let reference = [
        &format!(r#"<w:style w:type="character" w:styleId="{ref_id}"><w:name w:val="{ref_name}"/>"#)[..],
        r#"<w:basedOn w:val="DefaultParagraphFont"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/>"#,
        r#"<w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>"#,
    ]
    .concat();
    (text, reference)
}

pub(crate) const SETTINGS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:defaultTabStop w:val=\"720\"/><w:characterSpacingControl w:val=\"doNotCompress\"/><w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>";

pub(crate) const RELS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// contentTypesXML returns the package's content types XML.
pub(crate) fn content_types_xml() -> String {
    [
        XML_DECL,
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        &format!(r#"<Default Extension="rels" ContentType="{CT_PACKAGE_RELATIONSHIPS}"/>"#),
        r#"<Default Extension="xml" ContentType="application/xml"/>"#,
        &format!(r#"<Override PartName="/word/document.xml" ContentType="{CT_WORDPROCESSINGML_DOCUMENT_MAIN}"/>"#),
        &format!(r#"<Override PartName="/word/styles.xml" ContentType="{CT_WORDPROCESSINGML_STYLES}"/>"#),
        &format!(r#"<Override PartName="/word/settings.xml" ContentType="{CT_WORDPROCESSINGML_SETTINGS}"/>"#),
        "</Types>",
    ]
    .concat()
}

/// packageRels returns the package relationships XML.
pub(crate) fn package_rels() -> String {
    let rel = format!(
        r#"<Relationship Id="rId1" Type="{REL_OFFICE_DOCUMENT}" Target="word/document.xml"/>"#
    );
    format!(r#"{XML_DECL}<Relationships xmlns="{RELS_NS}">{rel}</Relationships>"#)
}

/// documentRels returns the main document relationships XML.
pub(crate) fn document_rels() -> String {
    let styles = format!(r#"<Relationship Id="rId1" Type="{REL_STYLES}" Target="styles.xml"/>"#);
    let settings =
        format!(r#"<Relationship Id="rId2" Type="{REL_SETTINGS}" Target="settings.xml"/>"#);
    format!(r#"{XML_DECL}<Relationships xmlns="{RELS_NS}">{styles}{settings}</Relationships>"#)
}

/// templateStyles are the paragraph styles the template declares, which a
/// <p class> may name.
pub(crate) const TEMPLATE_STYLES: &[&str] = &[
    "Normal", "Title", "Quote", "Heading1", "Heading2", "Heading3", "Heading4", "Heading5",
    "Heading6",
];

/// stamp is every member's modification time: a created file is the same
/// bytes for the same HTML (1980-01-01, in seconds since the Unix epoch).
pub(crate) const STAMP: i64 = 315_532_800;

/// BLANK_PARAGRAPH is the id of the one paragraph of a blank document.
pub const BLANK_PARAGRAPH: &str = "00000001";

/// blank returns the bytes of a new document without content: one empty
/// paragraph, BLANK_PARAGRAPH.
pub fn blank() -> gostd::Result<Vec<u8>> {
    let paragraph = format!(r#"<w:body><w:p w14:paraId="{BLANK_PARAGRAPH}"/>"#);
    package(&DOCUMENT_XML.replacen("<w:body>", &paragraph, 1))
}

/// template returns the bytes of the package a body is built in, which has
/// none.
pub(crate) fn template() -> gostd::Result<Vec<u8>> {
    package(DOCUMENT_XML)
}

/// package returns the bytes of a new package whose main part is document.
fn package(document: &str) -> gostd::Result<Vec<u8>> {
    let mut zw = zip::Writer::new(Vec::new());
    for (name, body) in [
        ("[Content_Types].xml", &content_types_xml()[..]),
        ("_rels/.rels", &package_rels()),
        ("word/_rels/document.xml.rels", &document_rels()),
        ("word/document.xml", document),
        ("word/styles.xml", &styles_xml()),
        ("word/settings.xml", SETTINGS_XML),
    ] {
        zw.create_header(zip::FileHeader {
            name: name.into(),
            method: zip::DEFLATE,
            modified: Some(STAMP),
            ..Default::default()
        })?;
        zw.write_all(body.as_bytes())?;
    }
    zw.close()?;
    Ok(zw.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_bytes_every_time() {
        let b = template().unwrap();
        assert_eq!(b, template().unwrap());
        assert!(b.starts_with(b"PK"));
    }
}
