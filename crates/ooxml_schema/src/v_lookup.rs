use crate::*;

/// vTables returns the generated Visio tables for the lookups that
/// dispatch by table prefix.
pub(crate) fn v_tables() -> (Types, Attrs, Simples) {
    (V_TYPES, V_ATTRS, V_SIMPLE)
}

/// vRootType returns the type of the global Visio element local and
/// whether it is one of the 12 roots.
pub(crate) fn v_root_type(local: &str) -> Option<&'static str> {
    lookup(V_ROOTS, local).copied()
}
