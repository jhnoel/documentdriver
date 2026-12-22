use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ZipSHA256 is the SHA-256 of OfficeOpenXML-XMLSchema-Transitional.zip in
/// Apache POI at commit 1243387d (the commit pinned by
/// eval/corpus/fetch.sh), the file the tables are generated from.
pub const ZIP_SHA256: &str = "d34187520749998af306faf1b730e568b0ca6d88ad24638a407c0a9bb4ca04fc";

/// ZipURL is where the pinned schema zip is fetched from.
pub const ZIP_URL: &str = "https://raw.githubusercontent.com/apache/poi/1243387d7ffbac84d361323673f1b75a5b3c26f3/poi-ooxml-full/src/main/xmlschema/org/apache/poi/schemas/OfficeOpenXML-XMLSchema-Transitional.zip";

/// Child is one element a complex type allows: its table prefix (p, a or
/// w; another prefix such as m or wp for an element of a schema that is
/// not tabulated), local name, and complex type ("" when the type is not
/// a tabulated vocabulary's complex type).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Child {
    pub prefix: &'static str,
    pub local: &'static str,
    pub type_: &'static str,
}

/// Slot is one position in a complex type's content: a single element, or
/// a choice of alternatives of which at most one is present. Multi marks
/// a position that may repeat (in which the alternatives' order is free).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Slot {
    pub names: &'static [Child],
    pub multi: bool,
}

/// Simple is a simple type resolved through its restriction chain: the
/// XSD built-in it ends in ("" for a union or a list), union members, the
/// item type of a list (whitespace-separated items), enumeration,
/// inclusive integer bounds, patterns (each derivation step's must match)
/// and lengths (0 when absent).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Simple {
    pub base: &'static str,
    pub union: &'static [&'static str],
    pub list: &'static str,
    pub enum_: &'static [&'static str],
    pub min: i64,
    pub max: i64,
    pub has_min: bool,
    pub has_max: bool,
    pub patterns: &'static [&'static str],
    pub length: i64,
    pub min_len: i64,
    pub max_len: i64,
}

/// tables returns the generated tables of the vocabulary a qualified name
/// belongs to.
pub(crate) fn tables(qname: &str) -> (&'static [(&'static str, &'static [Slot])], &'static [(&'static str, &'static [(&'static str, &'static str)])], &'static [(&'static str, Simple)]) {
    todo!()
}

/// Slots returns the children of complex type ctype in schema order, slot
/// by slot, and whether ctype is tabulated. The result is the generated
/// table itself: callers must not modify it.
pub fn slots(ctype: &str) -> Option<&'static [Slot]> {
    todo!()
}

/// Untabulated returns why a WordprocessingML or SpreadsheetML complex
/// type that exists in the schema has no child order (its content model is
/// not expressible as slots), and whether it is such a type.
pub fn untabulated(ctype: &str) -> Option<&'static str> {
    todo!()
}

/// Find returns the slot of slots holding the child prefix:local and that
/// child, or -1 and the zero Child.
pub fn find(slots: &[Slot], prefix: &str, local: &str) -> (i64, Child) {
    todo!()
}

/// ChildType returns the complex type of child (a qualified name such as
/// "a:lumMod") in the tabulated complex type ctype. For the Visio table
/// (keyed by element name) an unqualified child is taken to be in that
/// same vocabulary, as ChildType("v:Shape", "Shapes") returns "v:Shapes".
pub fn child_type(ctype: &str, child: &str) -> Option<&'static str> {
    todo!()
}

/// ChildOrder returns the children the schema allows in complex type
/// ctype, slot by slot in schema order, each slot the names of a choice as
/// prefix:local ("a:buChar"), and whether ctype is tabulated. It is a
/// fresh copy of the table.
pub fn child_order(ctype: &str) -> Option<&'static [&'static [&'static str]]> {
    todo!()
}

/// AttrType returns the simple type of attribute attr of complex type
/// ctype ("a:CT_LineProperties", "w"), as tabulated: the tabulated
/// complex types and the types of their children. WordprocessingML
/// attributes are qualified in documents (w:val) and tabulated by their
/// local name (val).
pub fn attr_type(ctype: &str, attr: &str) -> Option<&'static str> {
    todo!()
}

/// SimpleType returns the tabulated simple type typ ("a:ST_LineWidth").
/// Its slices are the table's own: callers must not modify them.
pub fn simple_type(typ: &str) -> Option<Simple> {
    todo!()
}

/// Enum returns the enumeration of simple type typ (nil when it has none).
pub fn enum_(typ: &str) -> &'static [&'static str] {
    todo!()
}
