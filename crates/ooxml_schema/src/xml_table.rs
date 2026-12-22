use crate::*;

/// xmlTypes holds each tabulated the XML namespace complex type's children in schema
/// order.
pub(crate) static XML_TYPES: Types = &[];

/// xmlAttrs maps the tabulated the XML namespace complex types, and the types of
/// tabulated types' children, to their attributes' simple types (xsd: for
/// built-ins).
pub(crate) static XML_ATTRS: Attrs = &[];

/// xmlSimple holds the the XML namespace simple types the attribute tables use,
/// each resolved through its restriction chain: the built-in it ends in,
/// union members, enumeration, inclusive integer bounds, patterns (each
/// must match) and lengths.
pub(crate) static XML_SIMPLE: Simples = &[
    ("xml:space", Simple { base: "xsd:NCName", union: &[], list: "", enum_: &["default", "preserve"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
];
