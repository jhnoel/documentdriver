use crate::*;

/// The children of each complex type, by its name.
pub(crate) type Types = &'static [(&'static str, &'static [Slot])];
/// The attributes of each complex type, by its name.
pub(crate) type Attrs = &'static [(&'static str, Pairs)];
/// The simple types, by name.
pub(crate) type Simples = &'static [(&'static str, Simple)];
/// Names with what they stand for.
pub(crate) type Pairs = &'static [(&'static str, &'static str)];

/// Returns the entry of key in a generated table. Every table is sorted
/// by key.
pub(crate) fn lookup<T>(table: &'static [(&'static str, T)], key: &str) -> Option<&'static T> {
    table
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| &table[i].1)
}

/// Returns the table prefix of a qualified name: what is before its first
/// colon, or all of it.
pub(crate) fn prefix(qname: &str) -> &str {
    qname.split_once(':').map_or(qname, |(p, _)| p)
}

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
pub(crate) fn tables(qname: &str) -> (Types, Attrs, Simples) {
    match prefix(qname) {
        "p" => (PML_TYPES, PML_ATTRS, PML_SIMPLE),
        "a" => (DML_TYPES, DML_ATTRS, DML_SIMPLE),
        "w" => (WML_TYPES, WML_ATTRS, WML_SIMPLE),
        "x" => (SML_TYPES, SML_ATTRS, SML_SIMPLE),
        "s" => (SHARED_TYPES, SHARED_ATTRS, SHARED_SIMPLE),
        "r" => (REL_TYPES, REL_ATTRS, REL_SIMPLE),
        "xml" => (XML_TYPES, XML_ATTRS, XML_SIMPLE),
        "v" => v_tables(),
        _ => (&[], &[], &[]),
    }
}

/// Slots returns the children of complex type ctype in schema order, slot
/// by slot, and whether ctype is tabulated. The result is the generated
/// table itself: callers must not modify it.
pub fn slots(ctype: &str) -> Option<&'static [Slot]> {
    lookup(tables(ctype).0, ctype).copied()
}

/// Untabulated returns why a WordprocessingML or SpreadsheetML complex
/// type that exists in the schema has no child order (its content model is
/// not expressible as slots), and whether it is such a type.
pub fn untabulated(ctype: &str) -> Option<&'static str> {
    match prefix(ctype) {
        "w" => lookup(WML_UNTABULATED, ctype).copied(),
        "x" => lookup(SML_UNTABULATED, ctype).copied(),
        _ => None,
    }
}

/// Find returns the slot of slots holding the child prefix:local and that
/// child, or -1 and the zero Child.
pub fn find(slots: &[Slot], prefix: &str, local: &str) -> (i64, Child) {
    for (k, s) in slots.iter().enumerate() {
        if let Some(c) = s
            .names
            .iter()
            .find(|c| c.local == local && c.prefix == prefix)
        {
            return (k as i64, *c);
        }
    }
    (-1, Child::default())
}

/// ChildType returns the complex type of child (a qualified name such as
/// "a:lumMod") in the tabulated complex type ctype. For the Visio table
/// (keyed by element name) an unqualified child is taken to be in that
/// same vocabulary, as ChildType("v:Shape", "Shapes") returns "v:Shapes".
pub fn child_type(ctype: &str, child: &str) -> Option<&'static str> {
    let (prefix, local) = match child.split_once(':') {
        Some(q) => q,
        None if prefix(ctype) == "v" => ("v", child),
        None => return None,
    };
    let (_, c) = find(slots(ctype).unwrap_or_default(), prefix, local);
    Some(c.type_).filter(|t| !t.is_empty())
}

/// ChildOrder returns the children the schema allows in complex type
/// ctype, slot by slot in schema order, each slot the names of a choice as
/// prefix:local ("a:buChar"), and whether ctype is tabulated. It is a
/// fresh copy of the table.
pub fn child_order(ctype: &str) -> Option<Vec<Vec<String>>> {
    let slot = |s: &Slot| {
        s.names
            .iter()
            .map(|c| format!("{}:{}", c.prefix, c.local))
            .collect()
    };
    Some(slots(ctype)?.iter().map(slot).collect())
}

/// AttrType returns the simple type of attribute attr of complex type
/// ctype ("a:CT_LineProperties", "w"), as tabulated: the tabulated
/// complex types and the types of their children. WordprocessingML
/// attributes are qualified in documents (w:val) and tabulated by their
/// local name (val).
pub fn attr_type(ctype: &str, attr: &str) -> Option<&'static str> {
    lookup(lookup(tables(ctype).1, ctype)?, attr).copied()
}

/// SimpleType returns the tabulated simple type typ ("a:ST_LineWidth").
/// Its slices are the table's own: callers must not modify them.
pub fn simple_type(typ: &str) -> Option<&'static Simple> {
    lookup(tables(typ).2, typ)
}

/// Enum returns the enumeration of simple type typ (nil when it has none).
pub fn enum_(typ: &str) -> &'static [&'static str] {
    simple_type(typ).map_or(&[], |st| st.enum_)
}
