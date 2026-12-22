use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Item is one element or attribute path of the universe.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct Item {
    /// Path is the prefix:local chain from the root, attributes as a last
    /// "@name" step, xsd:any as "*": "p:sp/p:spPr/a:ln/@w".
    #[tag(json = "path")]
    pub path: String,
    /// Node is element, attribute or any.
    #[tag(json = "node")]
    pub node: String,
    /// Type is the XSD type, qualified (a:ST_LineWidth, xsd:boolean).
    #[tag(json = "type,omitempty")]
    pub type_: String,
    /// Enum names the enumeration (a key of Universe.Enums) when Type is
    /// one.
    #[tag(json = "enum,omitempty")]
    pub enum_: String,
    /// Choice names the choice the element is an alternative of: a named
    /// group (a:EG_FillProperties) or "<type>#choiceN".
    #[tag(json = "choice,omitempty")]
    pub choice: String,
    /// Min and Max are the occurrence bounds in the parent (an element in a
    /// choice or optional group has Min 0; Max "unbounded" when it or its
    /// group repeats). Attributes have Min 1 when required.
    #[tag(json = "min")]
    pub min: i64,
    #[tag(json = "max")]
    pub max: String,
    #[tag(json = "default,omitempty")]
    pub default: Option<String>,
    /// Root is the root path the item belongs to.
    #[tag(json = "root")]
    pub root: String,
    /// Object marks an object element below a group or shape tree: it is a
    /// root of its own and not expanded here.
    #[tag(json = "object,omitempty")]
    pub object: bool,
    /// Recursive marks an element whose type already occurs on its path:
    /// recorded, not expanded.
    #[tag(json = "recursive,omitempty")]
    pub recursive: bool,
    /// Stop says why a slide-level subtree is recorded but not expanded.
    #[tag(json = "stop,omitempty")]
    pub stop: String,
    /// Factored names the pseudo-root ("(a:CT_SchemeColor)") under which
    /// the element's content is enumerated once for every position.
    #[tag(json = "factored,omitempty")]
    pub factored: String,
}

/// Universe is the generated enumeration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[derive(godrive::ToJson)]
pub struct Universe {
    #[tag(json = "schema")]
    pub schema: String,
    #[tag(json = "sha256")]
    pub sha256: String,
    #[tag(json = "recursion_rule")]
    pub rule: String,
    #[tag(json = "roots")]
    pub roots: Vec<Root>,
    #[tag(json = "enums")]
    pub enums: std::collections::BTreeMap<String, Vec<String>>,
    /// Simple gives the built-in base and bounds of every other simple
    /// type an item uses.
    #[tag(json = "simple")]
    pub simple: std::collections::BTreeMap<String, SimpleType>,
    #[tag(json = "items")]
    pub items: Vec<Item>,
}

/// SimpleType is a simple type's built-in base (xsd:int...) and the
/// bounds and pattern of its restriction, as written ("" when none).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct SimpleType {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "min,omitempty")]
    pub min: String,
    #[tag(json = "max,omitempty")]
    pub max: String,
    #[tag(json = "pattern,omitempty")]
    pub pattern: String,
}

/// RecursionRule is the cap documented in the universe file.
pub const RECURSION_RULE: &str = "A complex type is not expanded below an element whose path already holds an element of the same type: the element is recorded with recursive=true. Object elements below a group or shape tree are recorded (object=true) and expanded only as roots. Slide transitions, timing and background are recorded (stop) but not expanded. xsd:any is one item named *. Value types (colours, gradient and pattern fill bodies, effect containers, 3D, list-style levels, blips) are enumerated once under a pseudo-root \"(type)\"; at each position only the element is an item, with factored naming the pseudo-root.";

/// LoadUniverse reads a universe file.
pub fn load_universe(path: &str) -> std::result::Result<Universe, gostd::Error> {
    todo!()
}

/// loadJSON reads the JSON file at path and unmarshals it into a new T.
pub(crate) fn load_json<T: Clone + 'static>(path: &str) -> std::result::Result<T, gostd::Error> {
    todo!()
}

/// MarshalStable writes v, a struct, as JSON with one line per top-level
/// field, and one line per element of a top-level slice or map (maps in
/// key order), so that diffs of the generated files show one changed line
/// per changed item. HTML escaping is off.
pub fn marshal_stable(v: &dyn std::any::Any) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// compact marshals v without HTML escaping or a trailing newline.
pub(crate) fn compact(v: &dyn std::any::Any) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

impl Universe {
    /// ByPath indexes the universe's items.
    pub fn by_path(&self) -> std::collections::BTreeMap<String, Item> {
        todo!()
    }
}
