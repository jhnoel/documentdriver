use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Namespaces.
pub(crate) const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

pub(crate) const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(crate) const MC_NS: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

pub(crate) const W14_NS: &str = "http://schemas.microsoft.com/office/word/2010/wordml";

pub(crate) const W15_NS: &str = "http://schemas.microsoft.com/office/word/2012/wordml";

pub(crate) const W16CID_NS: &str = "http://schemas.microsoft.com/office/word/2016/wordml/cid";

pub(crate) const W16CEX_NS: &str = "http://schemas.microsoft.com/office/word/2018/wordml/cex";

pub(crate) const WP_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";

pub(crate) const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

pub(crate) const PKG_RELS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

pub(crate) const PKG_TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";

pub(crate) const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// strictRelNS is the Strict vocabulary's relationships namespace; a
/// Strict relationship type is it, a slash and the type's last segment.
pub(crate) const STRICT_REL_NS: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";

/// officeExtensionPrefix starts every Office extension namespace (w14,
/// w15, ...) and every Microsoft relationship type.
pub(crate) const OFFICE_EXTENSION_PREFIX: &str = "http://schemas.microsoft.com/office/";

pub(crate) const CONTENT_TYPES_NAME: &str = "[Content_Types].xml";

pub(crate) const TRASH_PREFIX: &str = "[trash]/";

/// officeRel is the prefix of the Transitional relationship types: the
/// relationships namespace and a slash.
pub(crate) const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";

/// strictRel returns the Strict spelling of the relationship type rel.
pub(crate) fn strict_rel(rel: &str) -> String {
    todo!()
}

/// relPrefix returns rel without its last segment.
pub(crate) fn rel_prefix(rel: &str) -> String {
    todo!()
}

/// aFChunkRel is the altChunk relationship type. The ctypes table has no
/// entry for it (no Office-authored file in the corpora uses altChunk), so
/// it is spelled as the Transitional relationships namespace and its last
/// segment, as docxdriver did.
pub(crate) const A_F_CHUNK_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/aFChunk";

/// understoodPrefixes are the namespaces Word reads without mc:Ignorable:
/// ECMA-376 Transitional plus the Office extension namespaces Word
/// declares on every part it writes.
pub(crate) static UNDERSTOOD_PREFIXES: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/",
    "http://purl.oclc.org/ooxml/",
    "http://schemas.microsoft.com/office/",
    "urn:schemas-microsoft-com:",
    "http://www.w3.org/",
    "http://purl.org/dc/",
];

/// understood reports whether ns starts with a known vocabulary prefix.
pub(crate) fn understood(ns: &str) -> bool {
    todo!()
}

/// revisionElements are the w: elements whose w:id is a revision id.
pub(crate) static REVISION_ELEMENTS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("cellDel", true),
    ("cellIns", true),
    ("cellMerge", true),
    ("del", true),
    ("ins", true),
    ("moveFrom", true),
    ("moveTo", true),
    ("numberingChange", true),
    ("pPrChange", true),
    ("rPrChange", true),
    ("sectPrChange", true),
    ("tblGridChange", true),
    ("tblPrChange", true),
    ("tblPrExChange", true),
    ("tcPrChange", true),
    ("trPrChange", true),
]));

/// expectedRels are the relationship types whose targets' content types
/// are checked: the ones docxdriver checked. The content types themselves
/// come from the ctypes table (what Office-authored files use); docxdriver
/// kept its own list, and docs/docx-integrity.md lists where they differ.
pub(crate) static EXPECTED_RELS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("http://schemas.microsoft.com/office/2007/relationships/stylesWithEffects", true),
    ("http://schemas.microsoft.com/office/2011/relationships/commentsExtended", true),
    ("http://schemas.microsoft.com/office/2011/relationships/people", true),
    ("http://schemas.microsoft.com/office/2016/09/relationships/commentsIds", true),
    ("http://schemas.microsoft.com/office/2018/08/relationships/commentsExtensible", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/glossaryDocument", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/header", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/metadata/core-properties", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme", true),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships/webSettings", true),
]));

/// expectedContentTypes returns the content types Word writes for the
/// targets of relationship type rel, and whether rel is checked.
pub(crate) fn expected_content_types(rel: &str) -> Option<Vec<String>> {
    todo!()
}

/// singleSources are the relationship type prefixes under which a type may
/// occur at most once per source part (ECMA-376 Part 1 part summaries),
/// keyed by last segment so the Strict and Transitional spellings of one
/// type count together.
// PORT: the Go variable singleSources (names.go:110); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn single_sources() -> Vec<String> {
    todo!()
}

pub(crate) static SINGLE_NAMES: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("comments", true),
    ("commentsExtended", true),
    ("commentsExtensible", true),
    ("commentsIds", true),
    ("core-properties", true),
    ("endnotes", true),
    ("extended-properties", true),
    ("fontTable", true),
    ("footnotes", true),
    ("glossaryDocument", true),
    ("numbering", true),
    ("officeDocument", true),
    ("people", true),
    ("settings", true),
    ("styles", true),
    ("stylesWithEffects", true),
    ("theme", true),
    ("webSettings", true),
]));

/// singleInstance returns the key under which rel counts towards the
/// one-per-source rule, and whether it does.
pub(crate) fn single_instance(rel: &str) -> Option<String> {
    todo!()
}
