use crate::*;

/// checkHTML is the extra rule that parses an op's html field: it
/// applies to text.set and to object.add, the ops that carry html, and
/// reports the grammar fault's message and path field.
pub(crate) fn check_html_(s: &dyn Spec) -> Option<(String, String)> {
    html_fault(html_of(s)?)
}
