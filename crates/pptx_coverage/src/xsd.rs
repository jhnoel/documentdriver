use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SchemaZipSHA256 is the SHA-256 of OfficeOpenXML-XMLSchema-Transitional.zip
/// in Apache POI at commit 1243387d (the commit pinned by
/// eval/corpus/fetch.sh), the same file internal/ooxml/schema's tables are
/// generated from (schema.ZipSHA256).
pub const SCHEMA_ZIP_SHA256: &str = "d34187520749998af306faf1b730e568b0ca6d88ad24638a407c0a9bb4ca04fc";

/// SchemaURL is where the pinned schema zip is fetched from (schema.ZipURL).
pub const SCHEMA_URL: &str = "https://raw.githubusercontent.com/apache/poi/1243387d7ffbac84d361323673f1b75a5b3c26f3/poi-ooxml-full/src/main/xmlschema/org/apache/poi/schemas/OfficeOpenXML-XMLSchema-Transitional.zip";

pub(crate) const XSD_NS: &str = "http://www.w3.org/2001/XMLSchema";

/// Canonical prefixes of the namespaces the universe spans.
pub(crate) static NS_PREFIX: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("http://schemas.openxmlformats.org/drawingml/2006/chart", "c"),
    ("http://schemas.openxmlformats.org/drawingml/2006/chartDrawing", "cdr"),
    ("http://schemas.openxmlformats.org/drawingml/2006/diagram", "dgm"),
    ("http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas", "lc"),
    ("http://schemas.openxmlformats.org/drawingml/2006/main", "a"),
    ("http://schemas.openxmlformats.org/drawingml/2006/picture", "pic"),
    ("http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing", "xdr"),
    ("http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing", "wp"),
    ("http://schemas.openxmlformats.org/officeDocument/2006/math", "m"),
    ("http://schemas.openxmlformats.org/officeDocument/2006/relationships", "r"),
    ("http://schemas.openxmlformats.org/officeDocument/2006/sharedTypes", "s"),
    ("http://schemas.openxmlformats.org/presentationml/2006/main", "p"),
]));

/// schemaFiles are the schemas loaded: PresentationML, DrawingML main and
/// the shared types they import. Graphic frame content (charts, SmartArt,
/// tables' outer frame aside) is xsd:any in a:graphicData and is not
/// followed.
pub(crate) static SCHEMA_FILES: &'static [&'static str] = &[
    "pml.xsd",
    "dml-main.xsd",
    "shared-commonSimpleTypes.xsd",
    "shared-relationshipReference.xsd",
];

/// Root is one starting point of the universe: an element and its complex
/// type, with the subtrees not followed below it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct Root {
    /// Path is the element path of the root, such as "p:sp" or
    /// "p:presentation/p:sldSz".
    #[tag(json = "path")]
    pub path: String,
    /// qualified complex type, such as "p:CT_Shape"
    #[tag(json = "type")]
    pub type_: String,
    /// Kind is the object kind for object roots (shape, connector, group,
    /// picture, other), "slide" for slide-level context, "factored" for
    /// the pseudo-root of a factored type.
    #[tag(json = "kind")]
    pub kind: String,
}

/// Roots are the object kinds of the design's primitive model and the
/// slide-level context the read model reads.
// PORT: the Go variable Roots (xsd.go:66); use a LazyLock or thread_local if building it per call costs.
pub fn roots() -> Vec<Root> {
    todo!()
}

/// objectElems are the elements that are objects of their own: below a
/// group or shape tree they are recorded but not expanded, since each is
/// a root.
pub(crate) static OBJECT_ELEMS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("p:contentPart", true),
    ("p:cxnSp", true),
    ("p:graphicFrame", true),
    ("p:grpSp", true),
    ("p:pic", true),
    ("p:sp", true),
]));

/// stopElems are slide-level subtrees recorded as one item and not
/// expanded: animations and transitions are non-goals, and the slide
/// background is not read.
pub(crate) static STOP_ELEMS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("p:sld/p:cSld/p:bg", "the slide background is not part of the diagram model"),
    ("p:sld/p:timing", "animations are a non-goal"),
    ("p:sld/p:transition", "transitions are a non-goal"),
]));

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Xschema {
    pub(crate) uri: String,
    pub(crate) prefix: String,
    /// complexType by name
    pub(crate) types: std::collections::BTreeMap<String, Node>,
    /// simpleType by name
    pub(crate) simple: std::collections::BTreeMap<String, Node>,
    pub(crate) groups: std::collections::BTreeMap<String, Node>,
    pub(crate) agroup: std::collections::BTreeMap<String, Node>,
    /// top-level attributes
    pub(crate) attrs: std::collections::BTreeMap<String, Node>,
    /// top-level elements
    pub(crate) elems: std::collections::BTreeMap<String, Node>,
}

#[derive(Clone, Default)]
pub(crate) struct XsdSet {
    pub(crate) by_uri: std::collections::BTreeMap<String, Rc<Xschema>>,
}

/// GenerateUniverse reads the pinned schema zip and enumerates every
/// element and attribute path reachable from Roots.
///
/// Recursion rule: a complex type is not expanded below an element whose
/// path already contains an element of the same type (the item is
/// recorded with Recursive set). This cuts true recursion
/// (a:effectDag/a:cont/a:cont..., a:grpSp inside a:grpSp...) after one
/// level and keeps every distinct schema position once. Object elements
/// below a group or shape tree, and the slide-level subtrees in
/// stopElems, are recorded without expansion. xsd:any (extension bodies,
/// graphic data) is recorded as an item named "*".
pub fn generate_universe(zip_bytes: &[u8]) -> std::result::Result<Universe, gostd::Error> {
    todo!()
}

impl XsdSet {
    /// resolve splits a QName written in schema node n's scope (or a canonical
    /// "p:CT_x" when n is nil) into its schema and local name.
    pub(crate) fn resolve(&self, n: impl Into<Option<Node>>, qname: &str) -> std::result::Result<(Option<Rc<Xschema>>, String), gostd::Error> {
        todo!()
    }
}

#[derive(Clone)]
pub(crate) struct Gen {
    pub(crate) xs: Rc<XsdSet>,
    pub(crate) u: Universe,
    pub(crate) seen: std::collections::BTreeMap<String, bool>,
    pub(crate) queued: std::collections::BTreeMap<String, bool>,
    pub(crate) pending: Vec<Root>,
}

/// Factored are value types whose content is enumerated once, under a
/// pseudo-root named "(type)", instead of at every position: at each
/// position only the element itself is an item (with Factored naming the
/// pseudo-root). Each is read by one function wherever it is read, or not
/// read anywhere, so its content means the same at every position:
/// colours (derive.ParseColor; the modifiers apply in order everywhere),
/// gradient and pattern fill bodies (shown as raw XML wherever shown),
/// effect containers and 3D (non-goals, preserved), list-style levels
/// (one resolver, levelProps, for every list style) and blips. Without
/// this the universe has three million paths, almost all repeats.
pub static FACTORED: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("a:CT_Blip", true),
    ("a:CT_EffectContainer", true),
    ("a:CT_EffectList", true),
    ("a:CT_GradientFillProperties", true),
    ("a:CT_HslColor", true),
    ("a:CT_PatternFillProperties", true),
    ("a:CT_PresetColor", true),
    ("a:CT_SRgbColor", true),
    ("a:CT_ScRgbColor", true),
    ("a:CT_Scene3D", true),
    ("a:CT_SchemeColor", true),
    ("a:CT_Shape3D", true),
    ("a:CT_SystemColor", true),
    ("a:CT_TextListStyle", true),
]));

/// PseudoRoot names the root a factored type is enumerated under.
pub fn pseudo_root(typ: &str) -> String {
    todo!()
}

impl Gen {
    /// add appends an item to the universe unless already seen.
    pub(crate) fn add(&mut self, it: &Item) {
        todo!()
    }
}

/// particleCtx carries what an enclosing model group says about a
/// particle: the choice it belongs to and whether the group makes it
/// optional or repeating.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ParticleCtx {
    pub(crate) choice: String,
    pub(crate) optional: bool,
    pub(crate) repeated: bool,
    /// unnamed choices seen in the current complex type
    pub(crate) ordinal: i64,
}

impl Gen {
    /// complex enumerates attributes and content of a complex type.
    pub(crate) fn complex(&mut self, path: &str, root: &str, s: &Xschema, ct: Node, types: &[String]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// attributes enumerates the attributes of a complex type node.
    pub(crate) fn attributes(&mut self, path: &str, root: &str, s: &Xschema, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// simpleType returns the qualified type name of an attribute or element
    /// declaration and, when it is an enumeration, the enumeration's name
    /// (its values are recorded in the universe's Enums).
    pub(crate) fn simple_type(&mut self, decl: impl Into<Option<Node>>, _arg1: &Xschema) -> (String, String) {
        todo!()
    }

    /// simpleInfo resolves a simple type to its built-in base and its
    /// inclusive bounds, following restriction bases; a union takes its first
    /// member.
    pub(crate) fn simple_info(&self, s: &Xschema, local: &str, depth: i64) -> SimpleType {
        todo!()
    }

    /// enumValues returns the enumeration values of a simple type, following
    /// restriction bases and unions whose members are all enumerations.
    pub(crate) fn enum_values(&self, s: &Xschema, local: &str, depth: i64) -> Vec<String> {
        todo!()
    }
}

/// occurs returns the min and max occurrence of element n.
pub(crate) fn occurs(n: Node) -> (i64, String) {
    todo!()
}

impl Gen {
    /// particle enumerates one content-model particle under path.
    pub(crate) fn particle(&mut self, path: &str, root: &str, s: &Xschema, p: impl Into<Option<Node>>, ctx: &mut ParticleCtx, types: &[String]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// particleNamed handles the alternatives of a named choice group, where
    /// a nested choice or group keeps the outer group's name.
    pub(crate) fn particle_named(&mut self, path: &str, root: &str, s: &Xschema, p: impl Into<Option<Node>>, ctx: &ParticleCtx, types: &[String]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// element enumerates one element declaration under path, recursing into complex types.
    pub(crate) fn element(&mut self, path: &str, root: &str, s: &Xschema, e: impl Into<Option<Node>>, ctx: &ParticleCtx, types: &[String]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
