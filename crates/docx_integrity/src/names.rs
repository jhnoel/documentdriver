use ooxml_ctypes as ctypes;
use std::collections::BTreeSet;
use std::sync::LazyLock;

/// Namespaces.
pub(crate) const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

pub(crate) const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(crate) const MC_NS: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

pub(crate) const W14_NS: &str = "http://schemas.microsoft.com/office/word/2010/wordml";

pub(crate) const W15_NS: &str = "http://schemas.microsoft.com/office/word/2012/wordml";

pub(crate) const W16CID_NS: &str = "http://schemas.microsoft.com/office/word/2016/wordml/cid";

pub(crate) const W16CEX_NS: &str = "http://schemas.microsoft.com/office/word/2018/wordml/cex";

pub(crate) const WP_NS: &str =
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";

pub(crate) const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

pub(crate) const PKG_RELS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

pub(crate) const PKG_TYPES_NS: &str =
    "http://schemas.openxmlformats.org/package/2006/content-types";

pub(crate) const XML_NS: &str = ooxml_tree::XML_NAMESPACE;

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
pub(crate) const OFFICE_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";

/// strictRel returns the Strict spelling of the relationship type rel.
pub(crate) fn strict_rel(rel: &str) -> String {
    format!("{STRICT_REL_NS}/{}", ctypes::last(rel))
}

/// relPrefix returns rel without its last segment.
pub(crate) fn rel_prefix(rel: &str) -> &str {
    rel.strip_suffix(ctypes::last(rel)).unwrap_or(rel)
}

/// aFChunkRel is the altChunk relationship type. The ctypes table has no
/// entry for it (no Office-authored file in the corpora uses altChunk), so
/// it is spelled as the Transitional relationships namespace and its last
/// segment, as docxdriver did.
pub(crate) const A_F_CHUNK_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/aFChunk";

/// understoodPrefixes are the namespaces Word reads without mc:Ignorable:
/// ECMA-376 Transitional plus the Office extension namespaces Word
/// declares on every part it writes.
pub(crate) static UNDERSTOOD_PREFIXES: &[&str] = &[
    "http://schemas.openxmlformats.org/",
    "http://purl.oclc.org/ooxml/",
    OFFICE_EXTENSION_PREFIX,
    "urn:schemas-microsoft-com:",
    "http://www.w3.org/",
    "http://purl.org/dc/",
];

/// understood reports whether ns starts with a known vocabulary prefix.
pub(crate) fn understood(ns: &str) -> bool {
    UNDERSTOOD_PREFIXES.iter().any(|p| ns.starts_with(p))
}

/// revisionElements are the w: elements whose w:id is a revision id.
pub(crate) static REVISION_ELEMENTS: LazyLock<BTreeSet<&'static str>> = LazyLock::new(|| {
    BTreeSet::from([
        "cellDel",
        "cellIns",
        "cellMerge",
        "del",
        "ins",
        "moveFrom",
        "moveTo",
        "numberingChange",
        "pPrChange",
        "rPrChange",
        "sectPrChange",
        "tblGridChange",
        "tblPrChange",
        "tblPrExChange",
        "tcPrChange",
        "trPrChange",
    ])
});

/// expectedRels are the relationship types whose targets' content types
/// are checked: the ones docxdriver checked. The content types themselves
/// come from the ctypes table (what Office-authored files use); docxdriver
/// kept its own list, and docs/docx-integrity.md lists where they differ.
pub(crate) static EXPECTED_RELS: LazyLock<BTreeSet<&'static str>> = LazyLock::new(|| {
    BTreeSet::from([
        ctypes::REL_OFFICE_DOCUMENT,
        ctypes::REL_STYLES,
        ctypes::REL_SETTINGS,
        ctypes::REL_WEB_SETTINGS,
        ctypes::REL_FONT_TABLE,
        ctypes::REL_NUMBERING,
        ctypes::REL_HEADER,
        ctypes::REL_FOOTER,
        ctypes::REL_FOOTNOTES,
        ctypes::REL_ENDNOTES,
        ctypes::REL_COMMENTS,
        ctypes::REL_GLOSSARY_DOCUMENT,
        ctypes::REL_THEME,
        ctypes::REL_EXTENDED_PROPERTIES,
        ctypes::REL_CUSTOM_PROPERTIES,
        ctypes::REL_CUSTOM_XML_PROPS,
        ctypes::REL_CHART,
        ctypes::REL_CORE_PROPERTIES,
        ctypes::REL_COMMENTS_EXTENDED,
        ctypes::REL_COMMENTS_IDS,
        ctypes::REL_COMMENTS_EXTENSIBLE,
        ctypes::REL_PEOPLE,
        ctypes::REL_STYLES_WITH_EFFECTS,
    ])
});

/// expectedContentTypes returns the content types Word writes for the
/// targets of relationship type rel, and whether rel is checked.
pub(crate) fn expected_content_types(rel: &str) -> Option<Vec<&'static str>> {
    EXPECTED_RELS
        .contains(rel)
        .then(|| ctypes::expected_content_types(rel))
}

/// singleSources are the relationship type prefixes under which a type may
/// occur at most once per source part (ECMA-376 Part 1 part summaries),
/// keyed by last segment so the Strict and Transitional spellings of one
/// type count together.
pub(crate) static SINGLE_SOURCES: LazyLock<[&'static str; 7]> = LazyLock::new(|| {
    [
        OFFICE_REL,
        "http://purl.oclc.org/ooxml/officeDocument/relationships/",
        rel_prefix(ctypes::REL_CORE_PROPERTIES),
        rel_prefix(ctypes::REL_STYLES_WITH_EFFECTS),
        rel_prefix(ctypes::REL_PEOPLE),
        rel_prefix(ctypes::REL_COMMENTS_IDS),
        rel_prefix(ctypes::REL_COMMENTS_EXTENSIBLE),
    ]
});

pub(crate) static SINGLE_NAMES: LazyLock<BTreeSet<&'static str>> = LazyLock::new(|| {
    BTreeSet::from([
        "comments",
        "commentsExtended",
        "commentsExtensible",
        "commentsIds",
        "core-properties",
        "endnotes",
        "extended-properties",
        "fontTable",
        "footnotes",
        "glossaryDocument",
        "numbering",
        "officeDocument",
        "people",
        "settings",
        "styles",
        "stylesWithEffects",
        "theme",
        "webSettings",
    ])
});

/// singleInstance returns the key under which rel counts towards the
/// one-per-source rule, and whether it does.
pub(crate) fn single_instance(rel: &str) -> Option<&str> {
    let short = SINGLE_SOURCES.iter().find_map(|p| rel.strip_prefix(p))?;
    SINGLE_NAMES.contains(short).then_some(short)
}
