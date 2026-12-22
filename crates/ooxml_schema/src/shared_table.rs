use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// sharedTypes holds each tabulated the shared common simple types complex type's children in schema
/// order.
pub(crate) static SHARED_TYPES: &'static [(&'static str, &'static [Slot])] = &[];

/// sharedAttrs maps the tabulated the shared common simple types complex types, and the types of
/// tabulated types' children, to their attributes' simple types (xsd: for
/// built-ins).
pub(crate) static SHARED_ATTRS: &'static [(&'static str, &'static [(&'static str, &'static str)])] = &[];

/// sharedSimple holds the the shared common simple types simple types the attribute tables use,
/// each resolved through its restriction chain: the built-in it ends in,
/// union members, enumeration, inclusive integer bounds, patterns (each
/// must match) and lengths.
pub(crate) static SHARED_SIMPLE: &'static [(&'static str, Simple)] = &[
    ("s:ST_AlgClass", Simple { base: "xsd:string", union: &[], list: "", enum_: &["hash", "custom"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_AlgType", Simple { base: "xsd:string", union: &[], list: "", enum_: &["typeAny", "custom"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_CalendarType", Simple { base: "xsd:string", union: &[], list: "", enum_: &[
    "gregorian",
    "gregorianUs",
    "gregorianMeFrench",
    "gregorianArabic",
    "hijri",
    "hebrew",
    "taiwan",
    "japan",
    "thai",
    "korea",
    "saka",
    "gregorianXlitEnglish",
    "gregorianXlitFrench",
    "none",
], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_ConformanceClass", Simple { base: "xsd:string", union: &[], list: "", enum_: &["strict", "transitional"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_CryptProv", Simple { base: "xsd:string", union: &[], list: "", enum_: &["rsaAES", "rsaFull", "custom"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_FixedPercentage", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &["-?[0-9]+(\\.[0-9]+)?%", "-?((100)|([0-9][0-9]?))(\\.[0-9][0-9]?)?%"], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_Guid", Simple { base: "xsd:token", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &["\\{[0-9A-F]{8}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{12}\\}"], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_HexColorRGB", Simple { base: "xsd:hexBinary", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 3, min_len: 0, max_len: 0 }),
    ("s:ST_Lang", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_OnOff", Simple { base: "", union: &["xsd:boolean", "s:ST_OnOff1"], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_OnOff1", Simple { base: "xsd:string", union: &[], list: "", enum_: &["on", "off"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_Panose", Simple { base: "xsd:hexBinary", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 10, min_len: 0, max_len: 0 }),
    ("s:ST_Percentage", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &["-?[0-9]+(\\.[0-9]+)?%"], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_PositiveFixedPercentage", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &["-?[0-9]+(\\.[0-9]+)?%", "((100)|([0-9][0-9]?))(\\.[0-9][0-9]?)?%"], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_PositivePercentage", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &["-?[0-9]+(\\.[0-9]+)?%", "[0-9]+(\\.[0-9]+)?%"], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_PositiveUniversalMeasure", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &["-?[0-9]+(\\.[0-9]+)?(mm|cm|in|pt|pc|pi)", "[0-9]+(\\.[0-9]+)?(mm|cm|in|pt|pc|pi)"], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_String", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_TwipsMeasure", Simple { base: "", union: &["s:ST_UnsignedDecimalNumber", "s:ST_PositiveUniversalMeasure"], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_UniversalMeasure", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &["-?[0-9]+(\\.[0-9]+)?(mm|cm|in|pt|pc|pi)"], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_UnsignedDecimalNumber", Simple { base: "xsd:unsignedLong", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_VerticalAlignRun", Simple { base: "xsd:string", union: &[], list: "", enum_: &["baseline", "superscript", "subscript"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_XAlign", Simple { base: "xsd:string", union: &[], list: "", enum_: &["left", "center", "right", "inside", "outside"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_XmlName", Simple { base: "xsd:NCName", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 1, max_len: 255 }),
    ("s:ST_Xstring", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("s:ST_YAlign", Simple { base: "xsd:string", union: &[], list: "", enum_: &["inline", "top", "center", "bottom", "inside", "outside"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
];
