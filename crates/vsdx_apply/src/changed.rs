//! What of a drawing read shows differently after a plan.
use crate::*;
use gostd::Result;
use gostd::json::{RawMessage, raw_array, raw_object};
use std::collections::{BTreeMap, HashMap, HashSet};
use vsdx_edit::LayerNames;
use vsdx_read::PageEntry;

/// The drawing's own entry in changed: the properties the plan changed.
#[derive(cli::ToJson)]
pub(crate) struct DocumentEntry {
    #[tag(json = "id")]
    pub(crate) id: &'static str,
    #[tag(json = "properties")]
    pub(crate) properties: BTreeMap<String, String>,
}

/// The pages of the input and the output, by address.
pub(crate) struct PageChanges<'a> {
    before: HashMap<&'a str, &'a PageEntry>,
    after: HashMap<&'a str, &'a PageEntry>,
    order: Vec<&'a str>,
    /// Whether the pages both have are in another order.
    moved: bool,
}

impl<'a> PageChanges<'a> {
    pub(crate) fn of(before: &'a [PageEntry], after: &'a [PageEntry]) -> PageChanges<'a> {
        let by_id = |pages: &'a [PageEntry]| -> HashMap<&'a str, &'a PageEntry> {
            pages.iter().map(|e| (e.id.as_str(), e)).collect()
        };
        let (was, now) = (by_id(before), by_id(after));
        let kept = before.iter().filter(|e| now.contains_key(e.id.as_str()));
        let stay = after.iter().filter(|e| was.contains_key(e.id.as_str()));
        PageChanges {
            moved: !kept.map(|e| &e.id).eq(stay.map(|e| &e.id)),
            order: after.iter().map(|e| e.id.as_str()).collect(),
            before: was,
            after: now,
        }
    }

    /// The entry of the page at address a in the output.
    pub(crate) fn entry(&self, a: &str) -> Option<&'a PageEntry> {
        self.after.get(a).copied()
    }

    /// Whether the page at address a is new or its entry differs, the number
    /// of its objects aside: they have addresses of their own.
    fn differs(&self, a: &str) -> bool {
        let Some(after) = self.after.get(a) else {
            return false;
        };
        self.before.get(a).is_none_or(|before| {
            PageEntry {
                objects: after.objects,
                ..(*before).clone()
            } != **after
        })
    }
}

/// all_changed is what the operations report as changed, in their order, then
/// everything else read shows differently: pages, and on the pages they
/// touched layers, objects and shape data, each once. A page is left out when
/// only something on it changed; so is an object when only its shape data did,
/// whose rows are listed. On a new page only what the operations report is
/// listed, and of a new object not its rows.
pub(crate) fn all_changed(
    changed: &[String],
    pages: &PageChanges,
    out: &BTreeMap<String, PageParts>,
    in_: &BTreeMap<String, PageParts>,
    layers: &LayerNames,
) -> Vec<String> {
    let mut listed = HashSet::new();
    let mut res = Vec::with_capacity(changed.len());
    let mut add = |a: &str| {
        if listed.insert(a.to_string()) {
            res.push(a.to_string());
        }
    };
    for a in changed {
        // A page an operation wrote to, though read shows it as it was, is
        // one it moved.
        if pages.moved || !pages.after.contains_key(a.as_str()) || pages.differs(a) {
            add(a);
        }
    }
    for a in &pages.order {
        if pages.differs(a) {
            add(a);
        }
    }
    for (page, now) in out {
        let was = in_.get(page);
        for a in &now.layer_order {
            let same = was.is_some_and(|was| was.layers.get(a) == now.layers.get(a));
            let name = a.get(page.len() + "/layer:".len()..).unwrap_or_default();
            let renamed = layers
                .get(page)
                .and_then(|names| names.get(name)?.as_ref())
                .is_some_and(|old| old != name);
            if !same || renamed {
                add(a);
            }
        }
        let Some(was) = was else { continue };
        for a in &now.order {
            let (Some(after), before) = (now.objects.get(a), was.objects.get(a)) else {
                continue;
            };
            let Some(before) = before else {
                add(a);
                continue;
            };
            if before == after {
                continue;
            }
            let (Ok(mut before), Ok(mut after)) = (raw_object(before), raw_object(after)) else {
                add(a);
                continue;
            };
            let rows = after.remove("props");
            before.remove("props");
            if before != after {
                add(a);
            }
            let rows = rows.and_then(|rows| raw_array(&rows).ok());
            for row in rows.unwrap_or_default() {
                let id = raw_object(&row).and_then(|row| text_member(&row, "id"));
                if let Ok(id) = id
                    && was.props.get(&id) != Some(&row)
                {
                    add(&id);
                }
            }
        }
    }
    res
}

/// keeps_layer reports whether a is the address of a layer the plan kept,
/// under this name or another: it is not deleted.
pub(crate) fn keeps_layer(layers: &LayerNames, a: &str) -> bool {
    let Ok(addr) = vsdx_vsd::parse(a) else {
        return false;
    };
    addr.kind == vsdx_vsd::KIND_LAYER
        && layers
            .get(&container_of(&addr))
            .is_some_and(|names| names.values().flatten().any(|old| *old == addr.name))
}

/// with_was is raw, the entry read shows of a, with was, the address it had.
pub(crate) fn with_was(raw: &RawMessage, a: &str, was: Option<&str>) -> Result<RawMessage> {
    let Some(was) = was else {
        return Ok(raw.clone());
    };
    let id = [br#"{"id":"#.to_vec(), cli::marshal(a)?].concat();
    let rest = raw.strip_prefix(&*id).unwrap_or_default();
    Ok([&id, br#","was":"#.as_slice(), &cli::marshal(was)?, rest]
        .concat()
        .into())
}
