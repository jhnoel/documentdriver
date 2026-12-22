use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// inputDeleted returns the addresses of deleted, in order and each
/// once, that the input drawing had (docs/contract.md §4: deleted lists
/// only what the input had). A page, object or shape data row an earlier
/// op of the plan made and a later one deleted is left out. A field
/// address is kept when its object is in the input (fields are
/// positional). An address on an input page that cannot be read is
/// kept. The input is read only when something was deleted, and
/// only the pages the deletions are on.
pub(crate) fn input_deleted(input: &[u8], base: &str, units: &str, deleted: &[String]) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}

/// inputHas reports whether the input page in has the object, shape data
/// row or field a (parsed as addr).
pub(crate) fn input_has(in_: &PageParts, addr: &vsdx_vsd::Address, a: &str) -> bool {
    todo!()
}

/// outputLacks returns deleted without the layer addresses the output
/// drawing (sealed) still has: a layer is addressed by its name, so a
/// layer deleted or renamed and then added or renamed back under the
/// same name is not deleted (docs/contract.md §4: addresses that no
/// longer exist). Other addresses are kept as they are; an output page
/// that cannot be read keeps its layer addresses. Only the pages of
/// layer addresses are read, once each.
pub(crate) fn output_lacks(sealed: &[u8], base: &str, units: &str, deleted: &[String]) -> Vec<String> {
    todo!()
}

/// markDeadAliases marks, in dead, each alias of aliases whose address
/// one op just deleted (del), or lies under one it deleted (an object on
/// a deleted page, a row of a deleted object): an alias to what a later
/// op deleted leaves the result's aliases. Aliases an op defines after
/// the deletion are not marked.
pub(crate) fn mark_dead_aliases(aliases: &std::collections::BTreeMap<String, String>, del: &[String], dead: &mut std::collections::BTreeMap<String, bool>) {
    todo!()
}

/// dropAliases removes the aliases dead names from aliases.
pub(crate) fn drop_aliases(aliases: &mut std::collections::BTreeMap<String, String>, dead: &std::collections::BTreeMap<String, bool>) {
    todo!()
}
