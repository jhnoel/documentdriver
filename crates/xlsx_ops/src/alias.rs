use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ResolveAliases replaces every "$name" SheetAddress in spec (a field of
/// the op struct, or a set optional *SheetAddress field) with the sheet it names in aliases (name to
/// "sheet:Name"). An alias no earlier op defined is not_found at the
/// field.
pub fn resolve_aliases(spec: &dyn Spec, aliases: &std::collections::BTreeMap<String, String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// AliasOf returns the `as` name a spec defines, "" for none: the As
/// field of an op struct (sheet.add, sheet.duplicate).
pub fn alias_of(spec: &dyn Spec) -> String {
    todo!()
}
