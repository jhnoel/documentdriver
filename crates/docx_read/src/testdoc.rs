//! Small packages for the tests.

/// A stored zip of the parts given as (name, content).
pub(crate) fn build(parts: &[(&str, &str)]) -> Vec<u8> {
    let (mut out, mut dir) = (Vec::new(), Vec::new());
    for (name, body) in parts {
        let mut entry = Vec::new();
        for v in [20u16, 0, 0, 0, 0x2821] {
            entry.extend(v.to_le_bytes());
        }
        for v in [
            gostd::hash::crc32(body.as_bytes()),
            body.len() as u32,
            body.len() as u32,
            name.len() as u32,
        ] {
            entry.extend(v.to_le_bytes());
        }
        dir.extend(b"PK\x01\x02\x14\x00");
        dir.extend(&entry);
        dir.extend([0; 10]);
        dir.extend((out.len() as u32).to_le_bytes());
        dir.extend(name.as_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(entry);
        out.extend(name.as_bytes());
        out.extend(body.as_bytes());
    }
    let n = (parts.len() as u16).to_le_bytes();
    let (size, at) = (dir.len() as u32, out.len() as u32);
    out.extend(dir);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([n, n].concat());
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0; 2]);
    out
}

/// A package whose document has the given body, and more parts.
pub(crate) fn doc(body: &str, more: &[(&str, &str)]) -> Vec<u8> {
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{}" Target="word/document.xml"/></Relationships>"#,
        ooxml_ctypes::REL_OFFICE_DOCUMENT
    );
    let main = format!(
        r#"<w:document xmlns:w="{}" xmlns:w14="{}" xmlns:mc="{}"><w:body>{body}</w:body></w:document>"#,
        docx_model::NSW,
        docx_model::NSW14,
        docx_model::NSMC
    );
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{}"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{}"/></Types>"#,
        ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS,
        ooxml_ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN
    );
    let mut parts = vec![
        ("[Content_Types].xml", types.as_str()),
        ("word/document.xml", main.as_str()),
        ("_rels/.rels", rels.as_str()),
    ];
    parts.extend(more);
    build(&parts)
}

/// A package that is a document alone.
pub(crate) fn doc_only(body: &str) -> Vec<u8> {
    doc(body, &[])
}
