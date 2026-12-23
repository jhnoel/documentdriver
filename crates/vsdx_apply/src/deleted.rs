use crate::*;
use gostd::Result;
use std::collections::{BTreeMap, BTreeSet};
use vsdx_read::Input;
use vsdx_vsd::Address;

/// inputDeleted returns the addresses of deleted, in order and each
/// once, that the input drawing had (docs/contract.md §4: deleted lists
/// only what the input had). A page, object or shape data row an earlier
/// op of the plan made and a later one deleted is left out. A field
/// address is kept when its object is in the input (fields are
/// positional). An address on an input page that cannot be read is
/// kept. The input is read only when something was deleted, and
/// only the pages the deletions are on.
pub(crate) fn input_deleted(
    input: Input,
    base: &str,
    units: &str,
    deleted: &[String],
) -> Result<Vec<String>> {
    let mut out = Vec::with_capacity(deleted.len());
    if deleted.is_empty() {
        return Ok(out);
    }
    let summary = vsdx_read::document(input, base)?;
    let pages: BTreeSet<&str> = summary.pages.iter().map(|e| e.id.as_str()).collect();
    // A page that cannot be read is None: what was deleted from it is kept.
    let mut page_read = BTreeMap::new();
    let mut drawing = None;
    let mut listed = BTreeSet::new();
    for a in deleted {
        if listed.contains(a) {
            continue;
        }
        // Not an address this check models: kept as the op gave it.
        if let Ok(addr) = vsdx_vsd::parse(a) {
            let page = container_of(&addr);
            if !pages.contains(page.as_str()) {
                continue;
            }
            if addr.kind != vsdx_vsd::KIND_PAGE {
                let drawing = match &mut drawing {
                    Some(d) => d,
                    none => none.insert(vsdx_read::open_pages(input)?),
                };
                let in_ = page_read
                    .entry(page)
                    .or_insert_with_key(|page| read_page_parts(drawing, base, page, units).ok());
                if in_.as_ref().is_some_and(|in_| !input_has(in_, &addr, a)) {
                    continue;
                }
            }
        }
        listed.insert(a);
        out.push(a.clone());
    }
    Ok(out)
}

/// inputHas reports whether the input page in has the object, shape data
/// row or field a (parsed as addr).
pub(crate) fn input_has(in_: &PageParts, addr: &Address, a: &str) -> bool {
    match addr.kind {
        vsdx_vsd::KIND_LAYER => in_.layers.contains(a),
        vsdx_vsd::KIND_PROP => in_.props.contains_key(a),
        vsdx_vsd::KIND_FIELD => in_.objects.contains_key(&vsdx_vsd::shape_id(
            &container_of(addr),
            addr.shape,
            addr.dup,
        )),
        _ => in_.objects.contains_key(a),
    }
}

/// outputLacks returns deleted without the layer addresses the output
/// drawing (sealed) still has: a layer is addressed by its name, so a
/// layer deleted or renamed and then added or renamed back under the
/// same name is not deleted (docs/contract.md §4: addresses that no
/// longer exist). Other addresses are kept as they are; an output page
/// that cannot be read keeps its layer addresses. Only the pages of
/// layer addresses are read, once each; a drawing that cannot be opened
/// keeps them all.
pub(crate) fn output_lacks(
    sealed: Input,
    base: &str,
    units: &str,
    deleted: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    // A page that cannot be read is None: the deletion is kept.
    let mut page_read = BTreeMap::new();
    let mut drawing = None;
    for a in deleted {
        if let Ok(addr) = vsdx_vsd::parse(a)
            && addr.kind == vsdx_vsd::KIND_LAYER
        {
            // None: the drawing cannot be opened.
            let drawing = drawing.get_or_insert_with(|| vsdx_read::open_pages(sealed).ok());
            let in_ = page_read
                .entry(container_of(&addr))
                .or_insert_with_key(|page| {
                    read_page_parts(drawing.as_mut()?, base, page, units).ok()
                });
            if in_.as_ref().is_some_and(|in_| in_.layers.contains(a)) {
                continue;
            }
        }
        out.push(a.clone());
    }
    out
}

/// markDeadAliases marks, in dead, each alias of aliases whose address
/// one op just deleted (del), or lies under one it deleted (an object on
/// a deleted page, a row of a deleted object): an alias to what a later
/// op deleted leaves the result's aliases. Aliases an op defines after
/// the deletion are not marked.
pub(crate) fn mark_dead_aliases(
    aliases: &BTreeMap<String, String>,
    del: &[String],
    dead: &mut BTreeSet<String>,
) {
    if del.is_empty() {
        return;
    }
    let gone: BTreeSet<&str> = del.iter().map(String::as_str).collect();
    for (name, a) in aliases {
        let mut p = a.as_str();
        while !p.is_empty() {
            if gone.contains(p) {
                dead.insert(name.clone());
                break;
            }
            let Some((parent, _)) = p.rsplit_once('/') else {
                break;
            };
            p = parent;
        }
    }
}

/// dropAliases removes the aliases dead names from aliases.
pub(crate) fn drop_aliases(aliases: &mut BTreeMap<String, String>, dead: &BTreeSet<String>) {
    aliases.retain(|name, _| !dead.contains(name));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An alias dies with its unit or with a unit above it.
    #[test]
    fn dead_aliases() {
        let mut aliases = [("p", "page1"), ("s", "page1/s2"), ("t", "page10/s2")]
            .map(|(k, v)| (k.into(), v.into()))
            .into();
        let mut dead = BTreeSet::new();
        mark_dead_aliases(&aliases, &[], &mut dead);
        assert!(dead.is_empty());
        mark_dead_aliases(&aliases, &["page1".to_string()], &mut dead);
        drop_aliases(&mut aliases, &dead);
        assert_eq!(aliases.into_keys().collect::<Vec<_>>(), ["t"]);
    }
}
