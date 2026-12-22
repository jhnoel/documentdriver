use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// tablePrefixes are the table prefixes the model uses, by namespace.
pub(crate) static TABLE_PREFIXES: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing", "wp"),
    ("http://schemas.openxmlformats.org/officeDocument/2006/math", "m"),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships", "r"),
    ("http://schemas.openxmlformats.org/officeDocument/2006/sharedTypes", "s"),
    ("http://schemas.openxmlformats.org/schemaLibrary/2006/main", "sl"),
    ("http://schemas.openxmlformats.org/wordprocessingml/2006/main", "w"),
    ("http://www.w3.org/2001/XMLSchema", "xsd"),
    ("http://www.w3.org/XML/1998/namespace", "xml"),
]));

/// namespaceOf returns the namespace URI for prefix, or empty when unknown.
pub(crate) fn namespace_of(prefix: &str) -> String {
    todo!()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Qname {
    pub(crate) ns: String,
    pub(crate) local: String,
}

/// compareQNames orders qualified names by namespace then local name.
pub(crate) fn compare_q_names(a: &Qname, b: &Qname) -> i64 {
    todo!()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ChildModel {
    /// schema.NoRank: none
    pub(crate) rank: i64,
    /// schema.Unbounded or a count
    pub(crate) max: i64,
    pub(crate) kind: String,
    pub(crate) required: bool,
    /// the child's position in its typeModel's order
    pub(crate) index: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AttrModel {
    pub(crate) simple: String,
    pub(crate) required: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TypeModel {
    pub(crate) children: std::collections::BTreeMap<Qname, ChildModel>,
    /// the children's names, sorted, for stable reporting
    pub(crate) order: Vec<Qname>,
    pub(crate) any_ns: Vec<String>,
    pub(crate) attrs: std::collections::BTreeMap<Qname, AttrModel>,
    pub(crate) attr_keys: Vec<Qname>,
    pub(crate) any_attr: bool,
}

/// contentModel reads the tables for one check, caching the complex types
/// it adapted and the patterns it compiled.
#[derive(Clone, Default)]
pub(crate) struct ContentModel {
    pub(crate) types: RefCell<std::collections::BTreeMap<String, Rc<TypeModel>>>,
    pub(crate) patterns: RefCell<std::collections::BTreeMap<String, Rc<()>>>,
}

/// newContentModel returns an empty schema content model.
pub(crate) fn new_content_model() -> Rc<ContentModel> {
    todo!()
}

impl ContentModel {
    /// typeModel returns the model of complex type kind ("w:CT_P").
    pub(crate) fn type_model(&self, kind: &str) -> Option<Rc<TypeModel>> {
        todo!()
    }
}

/// rootType returns the complex type of a part's root element.
pub(crate) fn root_type(ns: &str, local: &str) -> Option<String> {
    todo!()
}

impl ContentModel {
    /// pattern returns a compiled pattern facet. The tables hold only
    /// patterns their generator compiled, so the error branch matches what
    /// docxdriver did with a pattern it could not compile: everything.
    pub(crate) fn pattern(&self, p: &str) -> Option<Rc<()>> {
        todo!()
    }
}

/// label names an element or attribute by the table prefix of its
/// namespace, or {namespace}local.
pub(crate) fn label(ns: &str, local: &str) -> String {
    todo!()
}
