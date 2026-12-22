use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ErrSchema is returned for a value outside the schema type of the
/// attribute it would be written to (schema.ErrSchema).
// PORT: the Go variable ErrSchema (schema_values.go:14); use a LazyLock or thread_local if building it per call costs.
pub fn err_schema() -> gostd::Error {
    todo!()
}

/// AttrType returns the simple type of attribute attr of complex type
/// ctype ("a:CT_LineProperties", "w"), from the generated tables
/// (schema.AttrType).
pub fn attr_type(ctype: &str, attr: &str) -> Option<String> {
    todo!()
}

/// ChildType returns the complex type of child (a qualified name such as
/// "a:lumMod") in the tabulated complex type ctype (schema.ChildType).
pub fn child_type(ctype: &str, child: &str) -> Option<String> {
    todo!()
}

/// Enum returns the enumeration of simple type typ (nil when it has none).
pub fn enum_(typ: &str) -> Vec<String> {
    todo!()
}

/// CheckAttr checks v against the schema type of attribute attr of complex
/// type ctype (schema.CheckAttr). An attribute the tables do not hold
/// fails too, so that a codec never writes an attribute unchecked.
pub fn check_attr(ctype: &str, attr: &str, v: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// CheckValue checks v against simple type typ or an xsd: built-in
/// (schema.CheckValue).
pub fn check_value(typ: &str, v: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// ColorType returns the complex type of a colour kind's element (scheme
/// is a:CT_SchemeColor), from the colour choice of CT_SolidColorFillProperties.
pub fn color_type(kind: &str) -> Option<String> {
    todo!()
}

/// CheckColor checks a colour against the schema of its element: the
/// value (scheme, system or preset name, sRGB hex), a system colour's
/// lastClr, the hsl and scRGB components, and each modifier (a child the
/// colour type allows, with a val exactly when its type has one, in its
/// type's range). Errors wrap ErrSchema and name the part at fault.
pub fn check_color(c: &pptx_derive::Color) -> std::result::Result<(), gostd::Error> {
    todo!()
}

gostd::sentinel! {
    /// ErrPlaceholderColor is returned for the scheme colour phClr outside a
    /// theme's style matrix.
    pub fn err_placeholder_color = "phClr is the placeholder colour of theme style matrices, not a slide colour; give a scheme colour such as accent1"
}

/// CheckSlideColor checks a colour written on a slide: CheckColor, and
/// not phClr. phClr is in a:ST_SchemeColorVal, but means "the colour the
/// style reference supplies" and is valid only inside a theme's
/// fillStyleLst, lnStyleLst, effectStyleLst and bgFillStyleLst.
pub fn check_slide_color(c: &pptx_derive::Color) -> std::result::Result<(), gostd::Error> {
    todo!()
}
