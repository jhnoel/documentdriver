use crate::*;

/// relTypes holds each tabulated the relationship reference complex type's children in schema
/// order.
pub(crate) static REL_TYPES: Types = &[];

/// relAttrs maps the tabulated the relationship reference complex types, and the types of
/// tabulated types' children, to their attributes' simple types (xsd: for
/// built-ins).
pub(crate) static REL_ATTRS: Attrs = &[];

/// relSimple holds the the relationship reference simple types the attribute tables use,
/// each resolved through its restriction chain: the built-in it ends in,
/// union members, enumeration, inclusive integer bounds, patterns (each
/// must match) and lengths.
pub(crate) static REL_SIMPLE: Simples = &[
    ("r:ST_RelationshipId", Simple { base: "xsd:string", union: &[], list: "", enum_: &[], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
];
