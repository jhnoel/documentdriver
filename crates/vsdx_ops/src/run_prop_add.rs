use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl PropAddSpec {
    /// Run adds a shape data row to the shape at At: it encodes Value by
    /// Type, asks the edit layer for the row's effective state (a row
    /// already there, by name, is refused), and writes a full Property
    /// row. Changed: the new row's address.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// resolveShape resolves At to a canonical page shape address, through
/// a $name alias (with what may follow it, $p/s5) when At is one.
pub(crate) fn resolve_shape(at: &str, aliases: &std::collections::BTreeMap<String, String>) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// resolveProp resolves At to the shape address and row name of a shape
/// data row, through a $name alias (bare, or with what may follow it:
/// $r/prop:Cost, $p/s5/prop:Cost) when At is one.
pub(crate) fn resolve_prop(at: &str, aliases: &std::collections::BTreeMap<String, String>) -> std::result::Result<(String, String), gostd::Error> {
    todo!()
}

/// canonicalShape returns the canonical address of the shape a names.
pub(crate) fn canonical_shape(a: &vsdx_vsd::Address) -> String {
    todo!()
}

/// propValueRefusal reports whether f is a formula the writes allow:
/// absent, Inh, No Formula, THEMEVAL() or THEMEGUARD(...), or a
/// constant number with an optional unit. Anything else is refused
/// in the formula refusal form at value, with the cell and formula
/// in the detail.
pub(crate) fn prop_value_refusal(row: &str, f: &str, has_f: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// isNumberConstant reports whether f is a constant number with an
/// optional unit ("20", "-1.5", "1 MM").
pub(crate) fn is_number_constant(f: &str) -> bool {
    todo!()
}

/// encodeAddValue encodes a plan value for prop.add by its type: the
/// stored V and U. An absent value (nil) gives the type's empty
/// value.
pub(crate) fn encode_add_value(type_name: &str, value: Option<&dyn std::any::Any>) -> std::result::Result<(String, String), gostd::Error> {
    todo!()
}

/// defaultAddValue returns the stored V and U of an absent prop.add
/// value for its type.
pub(crate) fn default_add_value(type_name: &str) -> std::result::Result<(String, String), gostd::Error> {
    todo!()
}

/// encodePropValue encodes a present plan value by its type: the
/// stored V and U, with a refusal when the value is not the type's
/// form.
pub(crate) fn encode_prop_value(type_name: &str, value: &dyn std::any::Any) -> std::result::Result<(String, String), gostd::Error> {
    todo!()
}

/// propNumber returns a plan value as a number.
pub(crate) fn prop_number(value: &dyn std::any::Any) -> Option<f64> {
    todo!()
}

/// propDate returns the date text of a plan date value, which read
/// shows as {"date": "2024-03-01T00:00:00"}: the string must be
/// YYYY-MM-DDThh:mm:ss (chunk CC8, checked before open in rules, and
/// again here for a caller that builds the spec directly).
pub(crate) fn prop_date(value: &dyn std::any::Any) -> std::result::Result<String, gostd::Error> {
    todo!()
}
