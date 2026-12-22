use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Check returns the error kinds of a .docx package, reading it within
/// opc.DefaultLimits.
pub fn check(data: &[u8]) -> Rc<Findings> {
    todo!()
}

/// CheckWithLimits is Check with explicit reading limits; zero fields take
/// their opc.DefaultLimits value. An entry that exceeds a limit is a
/// finding, not an error.
pub fn check_with_limits(data: &[u8], l: opc::Limits) -> Rc<Findings> {
    todo!()
}

/// check checks a package read by unzip. A nil scope checks every part, as docxdriver
/// did. Otherwise only the parts in scope and their partners are parsed
/// and checked part by part: the relationships parts (always), the main
/// document (whether it parses decides what runs), the sources of the
/// relationships parts in scope, and, when any WordprocessingML part that
/// refers to another is in scope, all of those (wmlParts), on which the
/// cross-part checks run. The package-level checks (container, content
/// types, relationships) always run. Findings of parts outside the scope
/// are incomplete; Gate compares scoped findings of two packages whose
/// out-of-scope parts are identical.
pub(crate) fn check_(a: &Archive, scope: &std::collections::BTreeMap<String, bool>) -> Rc<Findings> {
    todo!()
}

/// isRelsName reports whether name ends in .rels.
pub(crate) fn is_rels_name(name: &str) -> bool {
    todo!()
}

impl Pkg {
    /// expandScope adds a scope's partners (see check), and the main document's
    /// parts when the package relationships changed, and returns the main
    /// document, which is parsed even when out of scope. The relationships
    /// parts are parsed.
    pub(crate) fn expand_scope(&mut self, scope: &std::collections::BTreeMap<String, bool>) -> (std::collections::BTreeMap<String, bool>, String) {
        todo!()
    }

    /// stories returns the parts holding the main document's stories.
    pub(crate) fn stories(&mut self, main: &str) -> Vec<Story> {
        todo!()
    }

    /// wmlParts returns every part the cross-part checks read: the stories, the
    /// styles, numbering and settings parts and the comment extension parts.
    pub(crate) fn wml_parts(&mut self, main: &str) -> Vec<String> {
        todo!()
    }

    /// checkWML runs the WordprocessingML checks across the main document's
    /// stories and the parts they refer to.
    pub(crate) fn check_wml(&mut self, main: &str) {
        todo!()
    }
}

/// story is a part holding WordprocessingML stories, and its kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Story {
    pub(crate) part: String,
    pub(crate) kind: String,
}

/// withDefaults fills unset OPC limits with the defaults.
pub(crate) fn with_defaults(l: opc::Limits) -> opc::Limits {
    todo!()
}

impl Pkg {
    /// checkContainer reports invalid part names and case-duplicate names.
    pub(crate) fn check_container(&self) {
        todo!()
    }

    /// checkContentTypes validates the content types part and reports whether it parsed.
    pub(crate) fn check_content_types(&mut self) -> bool {
        todo!()
    }
}

/// isXMLContentType reports whether content type ct denotes XML.
pub(crate) fn is_xml_content_type(ct: &str) -> bool {
    todo!()
}

impl Pkg {
    /// parseXMLParts parses the XML parts filter admits, in zip order.
    pub(crate) fn parse_xml_parts(&mut self, filter: &mut dyn FnMut(&str) -> bool) {
        todo!()
    }

    /// checkRelationships validates every .rels part's targets and sources.
    pub(crate) fn check_relationships(&mut self) {
        todo!()
    }
}

/// isImageType reports whether a content type's top-level media type is
/// image.
pub(crate) fn is_image_type(ct: &str) -> bool {
    todo!()
}

/// referenceType returns the relationship type an r: attribute of e must
/// name, if any.
pub(crate) fn reference_type(e: &Element, attr: &str) -> Option<String> {
    todo!()
}

impl Pkg {
    /// checkReferences reports dangling relationship references in part.
    pub(crate) fn check_references(&mut self, part: &str) {
        todo!()
    }
}

/// visible yields e and its descendants in document order, without
/// mc:Fallback subtrees: Word reads one branch of mc:AlternateContent, and
/// textbox content repeated in the Fallback legitimately duplicates ids.
pub(crate) fn visible(e: &Element) -> impl Iterator<Item = Rc<Element>> {
    if true {
        todo!()
    }
    std::iter::empty()
}

impl Pkg {
    /// checkMarkupCompatibility validates markup-compatibility annotations in part.
    pub(crate) fn check_markup_compatibility(&self, part: &str) {
        todo!()
    }
}

/// inChoice reports whether n lies inside an mc:Choice element.
pub(crate) fn in_choice(n: &Element) -> bool {
    todo!()
}
