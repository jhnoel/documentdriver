use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ResolveAlias resolves raw to the address it names, replacing a
/// leading $name with the address an earlier operation bound to name
/// and keeping what follows it: the suffix the named address takes
/// ($r/prop:Cost, $r/field:1, $p/s5, $p/layer:Name). A raw that is no
/// alias is kept. A $name no earlier operation defined is not_found
/// at field, naming the alias ($undefined), not the whole raw.
pub fn resolve_alias(raw: &str, aliases: &std::collections::BTreeMap<String, String>, field: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// splitAlias splits an alias address into its name and the suffix
/// that follows it ("" for a bare $name). It reports false when s is
/// no alias: it does not start with $, or its name is not a valid
/// alias name.
pub(crate) fn split_alias(s: &str) -> Option<(String, String)> {
    todo!()
}

/// aliasChar reports whether c may appear in an alias name:
/// [A-Za-z0-9_], as cli.ValidAlias allows after the first letter.
pub(crate) fn alias_char(c: u8) -> bool {
    todo!()
}

/// suffixValid reports whether suffix is a syntactically valid
/// continuation of a page or shape address: what may follow page0 or
/// page0/s1. An empty suffix (a bare $name) is valid.
pub(crate) fn suffix_valid(suffix: &str) -> bool {
    todo!()
}

/// suffixShapeValid reports whether suffix could leave a shape
/// address: page0 plus suffix or page0/s1 plus suffix parses as a
/// shape (a page alias's /s5, or a shape alias's ~dup, among others).
pub(crate) fn suffix_shape_valid(suffix: &str) -> bool {
    todo!()
}
