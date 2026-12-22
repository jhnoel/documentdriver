use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// propTypeNames is the Property Type code table: the Type cell holds
/// one of these codes and the Value cell renders by it. It matches
/// internal/vsdx/model's table (string 0, fixed_list 1, number 2,
/// boolean 3, variable_list 4, date 5, duration 6, currency 7).
pub(crate) static PROP_TYPE_NAMES: &'static [&'static str] = &[
    "string",
    "fixed_list",
    "number",
    "boolean",
    "variable_list",
    "date",
    "duration",
    "currency",
];

/// PropTypeCode returns the Type code for a type name ("string",
/// "fixed_list", "number", "boolean", "variable_list", "date",
/// "duration", "currency"), and false when there is none.
pub fn prop_type_code(name: &str) -> Option<i64> {
    todo!()
}

/// PropTypeName returns the type name for a Type code, and false when
/// the code is outside the table.
pub fn prop_type_name(code: i64) -> Option<String> {
    todo!()
}

/// PropState is the effective shape data row of a shape: whether the
/// row exists, its type, whether it is data-linked (DataLinked 1), the
/// Value cell's unit and its formula.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PropState {
    pub exists: bool,
    pub type_name: String,
    pub type_code: i64,
    pub linked: bool,
    pub unit: String,
    pub formula: String,
    pub has_formula: bool,
}

/// PropAdd is a new shape data row to add: its name, label, format,
/// type code and the Value cell's stored V and U (already encoded by
/// the caller from the plan value).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PropAdd {
    pub name: String,
    pub label: String,
    pub format: String,
    pub type_code: i64,
    pub v: String,
    pub u: String,
    /// overrideOnlyValue marks a row holding only the Value cell (an
    /// instance override), set by SetProp and never by callers.
    pub(crate) override_only_value: bool,
}

impl Workspace {
    /// PropState returns the effective shape data row of the shape at
    /// shape: whether it exists, its type (from the Type cell, string when
    /// absent), whether DataLinked is 1, the Value cell's U and its
    /// formula (absent when no sheet stores the cell). A missing shape is
    /// an ErrNotFound error.
    pub fn prop_state(&self, shape: &str, row: &str) -> std::result::Result<PropState, gostd::Error> {
        todo!()
    }

    /// AddProp adds a new shape data row to the shape at shape: a full
    /// Property row (Value, Prompt, Label, Format, SortKey, Type,
    /// Invisible, Verify, DataLinked, LangID, Calendar in Visio's order)
    /// appended to the shape's Property section, creating the section when
    /// the shape has none. A local row of the same name stored with
    /// Del="1" is removed first, so the new row is the only one of its
    /// name. A missing shape is an ErrNotFound error.
    pub fn add_prop(&self, shape: &str, p: &PropAdd) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// SetProp sets the Value cell of the shape data row row of the shape
    /// at shape to V and U: it updates the shape's own Value cell in
    /// place (removing any local formula) or, when the shape stores no
    /// such row (the row comes only from its master), creates a local row
    /// holding only the Value cell, as Visio writes instance overrides.
    /// A missing shape is an ErrNotFound error.
    pub fn set_prop(&self, shape: &str, row: &str, v: &str, u: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// shapeForProp resolves a shape address to its page part and its
    /// working Shape element, as SetCells does for a shape.
    pub(crate) fn shape_for_prop(&self, shape: &str) -> std::result::Result<(String, Node), gostd::Error> {
        todo!()
    }
}

/// findChild returns the direct child of parent of local name elem
/// with N equal to name, or nil.
pub(crate) fn find_child(parent: Node, elem: &str, name: &str) -> Option<Node> {
    todo!()
}

impl Workspace {
    /// ensurePropertySection returns the shape's Property Section,
    /// creating it in schema order when the shape has none
    /// (ensureSection).
    pub(crate) fn ensure_property_section(&self, part: &str, shape_node: Node) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// ensureSection returns the shape's Section named name, creating it in
    /// schema order when the shape has none: the existing section when
    /// there is one, else a new Section created by a Parse and a SlotEnd
    /// insert, as SetText does for sections.
    pub(crate) fn ensure_section(&self, part: &str, shape_node: Node, name: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}

/// propRowFragment returns the Row element of p as XML: the full row
/// of AddProp (Value, Prompt, Label, Format, SortKey, Type, Invisible,
/// Verify, DataLinked, LangID, Calendar), or, when p carries only
/// a value, the instance override row holding only the Value cell.
pub(crate) fn prop_row_fragment(p: &PropAdd) -> Vec<u8> {
    todo!()
}

/// propCellFragment returns one Cell with N name, V v and U u (when u
/// is not empty) as XML.
pub(crate) fn prop_cell_fragment(name: &str, v: &str, u: &str) -> String {
    todo!()
}
