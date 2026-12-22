use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CheckHTML checks every html field of p (text.set's html, and
/// object.add's when it is set) against the vsdx text grammar, with no
/// document open: it is the plan's document-independent html pass, so a
/// plan whose html is bad is refused before the drawing is read. It
/// returns every fault, in op order, each an invalid_operation at
/// ops[n].html with the element or attribute at fault on the path:
/// ops[n].html<a> for an element, ops[n].html@bogus for an attribute,
/// ops[n].html@style with the CSS property in the message for a style
/// property, and ops[n].html@data-color for a data-color. It returns
/// none when every html field is in the grammar. Chunk CC5.
pub fn check_html(p: Option<&Plan>) -> cli::Errors {
    todo!()
}

/// htmlOf returns the html field of s and whether s carries one:
/// text.set's html (required) and object.add's html when set.
pub(crate) fn html_of(s: &dyn Spec) -> Option<String> {
    todo!()
}

/// htmlFault checks html against the vsdx text grammar and reports the
/// first fault: its message (text.ParseHTML's error without the "text: "
/// prefix) and its path field, "html" with the element or attribute at
/// fault after it, or false when html is in the grammar.
pub(crate) fn html_fault(html: &str) -> Option<(String, String)> {
    todo!()
}

/// htmlFieldOf returns the path suffix naming what a grammar error is
/// about, from its message: "<a>" for an element, "@bogus" for an
/// attribute, "@data-color" for a data attribute the grammar reads by
/// name (a data-color, data-ref, data-kind, data-char), and "@style"
/// for a CSS style property, whose name stays in the message. Anything
/// else has no suffix: bare "html".
pub(crate) fn html_field_of(msg: &str) -> String {
    todo!()
}

/// hasCSSPropertyLead reports whether msg opens with a CSS property the
/// grammar reads, as a style value error words it ("color:red: ...",
/// "font-weight:normal inside <b>").
pub(crate) fn has_css_property_lead(msg: &str) -> bool {
    todo!()
}

/// cssPropertyLeads are the CSS properties of the text grammar, as the
/// style value errors name them.
pub(crate) static CSS_PROPERTY_LEADS: &'static [&'static str] = &[
    "color",
    "font-size",
    "font-weight",
    "font-style",
    "font-family",
    "text-decoration",
    "text-align",
    "line-height",
    "margin-top",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "text-indent",
];

/// htmlAttr, htmlElement and htmlDataAttr find what a grammar error is
/// about in its message, as internal/vsdx/text words it.
// PORT: the Go variable htmlAttr (htmlcheck.go:111); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn html_attr() -> Rc<()> {
    todo!()
}

// PORT: the Go variable htmlElement (htmlcheck.go:112); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn html_element() -> Rc<()> {
    todo!()
}

// PORT: the Go variable htmlDataAttr (htmlcheck.go:113); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn html_data_attr() -> Rc<()> {
    todo!()
}
