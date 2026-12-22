use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

pub(crate) const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

pub(crate) const DOCUMENT_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" mc:Ignorable=\"w14\"><w:body><w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/><w:cols w:space=\"720\"/><w:docGrid w:linePitch=\"360\"/></w:sectPr></w:body></w:document>";

/// headingSizes are the half-point sizes of Heading1 to Heading6.
pub(crate) static HEADING_SIZES: &'static [&'static str] = &["32", "28", "26", "24", "22", "22"];

/// stylesXML returns the XML of the new document's styles part.
pub(crate) fn styles_xml() -> String {
    todo!()
}

/// noteStyles returns the styles a new document's notes of the kind use,
/// Word's "footnote text" and "footnote reference" (or "endnote text" and
/// "endnote reference"), added with the first note of the kind
/// (addNoteStyles). Word writes the two kinds' styles alike but for their
/// names (the corpus's Word-written EndnoteText and EndnoteReference,
/// e.g. ooxmlexport/tdf160827.docx's family, have these properties).
pub(crate) fn note_styles(kind: docx_build::NoteKind) -> (String, String) {
    todo!()
}

pub(crate) const SETTINGS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:defaultTabStop w:val=\"720\"/><w:characterSpacingControl w:val=\"doNotCompress\"/><w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>";

pub(crate) const RELS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// contentTypesXML returns the package's content types XML.
pub(crate) fn content_types_xml() -> String {
    todo!()
}

/// packageRels returns the package relationships XML.
pub(crate) fn package_rels() -> String {
    todo!()
}

/// documentRels returns the main document relationships XML.
pub(crate) fn document_rels() -> String {
    todo!()
}

/// templateStyles are the paragraph styles the template declares, which a
/// <p class> may name.
pub(crate) static TEMPLATE_STYLES: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("Heading1", true),
    ("Heading2", true),
    ("Heading3", true),
    ("Heading4", true),
    ("Heading5", true),
    ("Heading6", true),
    ("Normal", true),
    ("Quote", true),
    ("Title", true),
]));

/// stamp is every member's modification time: a created file is the same
/// bytes for the same HTML.
// PORT: the Go variable stamp (template.go:115); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn stamp() -> gostd::time::Time {
    todo!()
}

/// template returns the blank package's bytes.
pub(crate) fn template() -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}
