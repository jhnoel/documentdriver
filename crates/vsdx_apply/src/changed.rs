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
    /// Whether the pages both have are in another order.
    moved: bool,
}

impl<'a> PageChanges<'a> {
    /// of compares the pages of the document before and after the plan.
    pub(crate) fn of(before: &'a [PageEntry], after: &'a [PageEntry]) -> PageChanges<'a> {
        let by_id = |pages: &'a [PageEntry]| -> HashMap<&'a str, &'a PageEntry> {
            pages.iter().map(|e| (e.id.as_str(), e)).collect()
        };
        let (was, now) = (by_id(before), by_id(after));
        let kept = before.iter().filter(|e| now.contains_key(e.id.as_str()));
        let stay = after.iter().filter(|e| was.contains_key(e.id.as_str()));
        PageChanges {
            moved: !kept.map(|e| &e.id).eq(stay.map(|e| &e.id)),
            before: was,
            after: now,
        }
    }

    /// The entry of the page at address a in the output.
    pub(crate) fn entry(&self, a: &str) -> Option<&'a PageEntry> {
        self.after.get(a).copied()
    }

    /// The addresses of the pages both have whose size differs.
    pub(crate) fn resized(&self) -> HashSet<&'a str> {
        let differs = |(a, now): (&&'a str, &&PageEntry)| {
            let was = self.before.get(a)?;
            (was.size != now.size).then_some(*a)
        };
        self.after.iter().filter_map(differs).collect()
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

/// all_changed is what the operations report as changed and everything else
/// read shows differently, in no order: pages, and on the pages they touched
/// layers, objects and shape data, each once. A page is left out when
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
    for &a in pages.after.keys() {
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

/// in_order is addresses in the order read shows them, a page before its
/// layers and its objects, an object before its shape data. What read does not
/// show comes after what holds it.
pub(crate) fn in_order(
    mut addresses: Vec<String>,
    pages: &[PageEntry],
    parts: &BTreeMap<String, PageParts>,
) -> Vec<String> {
    let mut place: HashMap<&str, usize> = HashMap::new();
    for page in pages {
        let of_page = std::iter::once(&page.id);
        let on_page = parts.get(&page.id);
        let layers = on_page.iter().flat_map(|p| &p.layer_order);
        let objects = on_page.iter().flat_map(|p| &p.order);
        for a in of_page.chain(layers).chain(objects) {
            let n = place.len();
            place.entry(a).or_insert(n);
        }
    }
    let rows = parts.values().flat_map(|p| &p.prop_order).enumerate();
    let rows: HashMap<&str, usize> = rows.map(|(i, a)| (a.as_str(), i)).collect();
    addresses.sort_by_cached_key(|a| {
        let known = |a: &str| place.get(a).copied();
        let mut at = a.as_str();
        while known(at).is_none()
            && let Some((parent, _)) = at.rsplit_once('/')
        {
            at = parent;
        }
        let below = at != a.as_str();
        let row = rows.get(a.as_str()).copied().unwrap_or(usize::MAX);
        (known(at).unwrap_or(usize::MAX), below, row)
    });
    addresses
}

/// changed_hazards are the hazards that are checked only where a plan changed
/// something: on the objects among addresses in the drawing input, and on
/// every object of a page among resized. One that is not there has none.
pub(crate) fn changed_hazards(
    input: vsdx_read::Input,
    addresses: &[String],
    resized: &HashSet<&str>,
) -> Result<Vec<plan::Hazard>> {
    let mut on_page: BTreeMap<String, HashSet<&str>> = BTreeMap::new();
    for a in addresses {
        if let Ok(addr) = vsdx_vsd::parse(a)
            && addr.kind == vsdx_vsd::KIND_SHAPE
        {
            on_page.entry(container_of(&addr)).or_default().insert(a);
        }
    }
    for page in resized {
        on_page.entry(page.to_string()).or_default();
    }
    let mut out = Vec::new();
    if on_page.is_empty() {
        return Ok(out);
    }
    let mut pages = vsdx_read::open_pages(input)?;
    for (page, ids) in on_page {
        for (kind, at, reason, detail) in
            pages.changed_hazards(&page, &ids, resized.contains(page.as_str()))?
        {
            out.push(plan::Hazard {
                kind: kind.into(),
                at,
                reason: reason.into(),
                detail,
                ..Default::default()
            });
        }
    }
    Ok(out)
}
