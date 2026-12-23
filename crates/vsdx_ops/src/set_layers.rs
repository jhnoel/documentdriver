use crate::*;
use gostd::Result;
use gostd::fmt::q;
use gostd::strconv::{format_float, itoa};
use ooxml_tree::{Kind, Node};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use vsdx_edit::{EditCell, LayerEdit};
use vsdx_vsd as vsd;

/// An edit that stores v in the cell n.
fn cell(n: &str, v: impl Into<String>) -> EditCell {
    EditCell {
        n: n.to_string(),
        v: v.into(),
        ..Default::default()
    }
}

/// The layer of cur that l names by its index; none for a new layer.
fn kept_layer<'a>(
    l: &LayerSpec,
    cur: &'a [vsdx_inherit::Layer],
    by_index: &BTreeMap<i64, i64>,
) -> Option<&'a vsdx_inherit::Layer> {
    cur.get(*by_index.get(&l.index?)? as usize)
}

/// pageLayerState is a page's Layer section as the working tree holds
/// it: the layers read shows (inherit.PageLayers), how many rows it
/// leaves out and the page sheet's index.
#[derive(Clone, Default)]
pub(crate) struct PageLayerState {
    pub(crate) layers: Vec<vsdx_inherit::Layer>,
    pub(crate) skipped: i64,
    pub(crate) sheet: Option<Rc<vsdx_sheet::Sheet>>,
}

/// loadPageLayers reads the Layer section of the page at page (page0,
/// a resolved page address) from the working pages.xml, so a layer an
/// earlier op added is seen. A missing page is not_found at at.
pub(crate) fn load_page_layers(ws: &vsdx_edit::Workspace, page: &str) -> Result<PageLayerState> {
    let a = vsd::parse(page)
        .ok()
        .filter(|a| a.kind == vsd::KIND_PAGE && !a.in_master);
    let Some(a) = a else {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{page} is not a page address"
        )
        .into());
    };
    let root = ws.pages_root()?;
    let Some(elem) = root.and_then(|root| page_elem(root, a.container, a.page_dup)) else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no {page}: not found").into());
    };
    let sheet = page_sheet_of(elem).map(|ps| vsdx_sheet::index(ps).0);
    let (layers, skipped) = vsdx_inherit::page_layers(sheet.as_deref());
    Ok(PageLayerState {
        layers,
        skipped,
        sheet,
    })
}

/// setPageLayers writes want as the layers of the page at page (a
/// resolved page address) and reports whether it wrote anything
/// (docs/contract.md §3, Layers). The list read shows, sent back,
/// writes nothing. Otherwise an entry with an index sets the members
/// it gives on that layer (a new name renames it, keeping its index,
/// so its members stay; NameUniv follows the name, as page.rename sets
/// NameU); an entry without one is a new layer; a layer the list
/// leaves out is deleted, and objects on it lose that membership.
/// While the kept layers keep read's order and their indices (new
/// ones last, only the last layers deleted), indices stay and a new
/// layer takes the next one; a list in another order, or deleting a
/// layer below one that stays, renumbers the page's layers 0, 1, 2,
/// ... in the list's order and rewrites every membership of the page
/// that names a renumbered or deleted layer (memberRewrites). Refused,
/// operation_failed: an index the page has no layer of (not_found at
/// layers[i].index), a section with rows read does not show (layers),
/// a name another layer of the result has (ignoring case;
/// layers[i].name), a cell to write bound to a formula, and a
/// membership that cannot be rewritten (memberRewrites). Besides
/// whether it wrote, it reports the objects whose layers read shows
/// differently (members of a deleted or renamed layer) and the
/// addresses of the layers deleted or renamed away (pageLayerChange).
pub(crate) fn set_page_layers(
    ws: &vsdx_edit::Workspace,
    r: &vsdx_inherit::Resolver,
    page: &str,
    want: &[LayerSpec],
) -> Result<PageLayerChange> {
    let st = load_page_layers(ws, page)?;
    if page_layers_equal(&ws.doc(), want, &st.layers) {
        return Ok(PageLayerChange::default());
    }
    let (wrote, objects, gone) = write_page_layer_rows(ws, r, page, &st, want)?;
    let by_index = st.layers.iter().enumerate();
    let by_index = by_index.map(|(i, l)| (l.index, i as i64)).collect();
    let names: Vec<_> = want
        .iter()
        .map(|l| {
            let was = kept_layer(l, &st.layers, &by_index).map(|c| c.name.clone());
            let name = l.name.clone().or_else(|| was.clone());
            (name.unwrap_or_default(), was)
        })
        .collect();
    ws.relist_layers(page, &names);
    Ok(PageLayerChange {
        wrote,
        objects,
        gone,
    })
}

/// pageLayerChange is what a page.set layers wrote: whether it wrote
/// anything, the objects of the page whose layers read shows
/// differently afterwards (in document order), and the addresses of
/// the layers that no longer exist under their input name (deleted, or
/// renamed), for the result's changed and deleted (docs/contract.md §4).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PageLayerChange {
    pub(crate) wrote: bool,
    pub(crate) objects: Vec<String>,
    pub(crate) gone: Vec<String>,
}

/// writePageLayerRows is setPageLayers past its no-op check: it
/// validates want against st and writes it, and returns whether it
/// wrote, the objects whose shown layers change and the layer addresses
/// that go (layerChangeOf, found before anything is written).
pub(crate) fn write_page_layer_rows(
    ws: &vsdx_edit::Workspace,
    r: &vsdx_inherit::Resolver,
    page: &str,
    st: &PageLayerState,
    want: &[LayerSpec],
) -> Result<(bool, Vec<String>, Vec<String>)> {
    if st.skipped > 0 {
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, "layers", "{page} has {} Layer rows read does not show (deleted, or with no Name): its layers are not edited in v1", st.skipped).into());
    }
    // layer index -> place in st.layers
    let by_index: BTreeMap<i64, i64> = st
        .layers
        .iter()
        .enumerate()
        .map(|(i, l)| (l.index, i as i64))
        .collect();
    let mut kept: BTreeSet<i64> = BTreeSet::new();
    let (mut last, mut saw_new, mut reorder) = (-1, false, false);
    for (i, l) in want.iter().enumerate() {
        let Some(index) = l.index else {
            saw_new = true;
            continue;
        };
        let Some(&at) = by_index.get(&index) else {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                cli::index("layers", i as i64) + ".index",
                "{page} has no layer with index {index}"
            )
            .into());
        };
        if saw_new || at < last {
            reorder = true;
        }
        last = at;
        kept.insert(index);
    }
    for (i, l) in want.iter().enumerate() {
        let Some(c) = kept_layer(l, &st.layers, &by_index) else {
            continue;
        };
        if l.name.as_deref() == Some("") && !c.name.is_empty() {
            let id = vsd::layer_id(page, &c.name);
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                cli::index("layers", i as i64) + ".name",
                "a layer name may not be empty: {id} keeps its name or takes another"
            )
            .into());
        }
    }
    layer_names_free(want, &st.layers, &by_index)?;
    let removed: Vec<vsdx_inherit::Layer> = st
        .layers
        .iter()
        .filter(|l| !kept.contains(&l.index))
        .cloned()
        .collect();
    let adding = want.iter().any(|l| l.index.is_none());
    let renamed = renamed_layers(st, want, &by_index);
    let (mut refs, mut order) = (BTreeMap::new(), Vec::new());
    if !removed.is_empty() || !renamed.is_empty() || adding || reorder {
        (refs, order) = page_layer_refs(ws, r, page)?;
    }
    let (objects, gone_addrs) = layer_change_of(page, &removed, &renamed, &refs, &order);
    let gone: BTreeSet<i64> = removed.iter().map(|l| l.index).collect();
    // Deleting a layer below one that stays renumbers.
    if let (Some(lowest), Some(highest)) = (gone.first(), kept.last()) {
        reorder = reorder || highest > lowest;
    }
    if reorder {
        renumber_page_layers(ws, r, page, st, want, &by_index, &removed)?;
        return Ok((true, objects, gone_addrs));
    }
    // Deleting only the last layers keeps every index; members of a
    // deleted layer lose that membership.
    let mut writes = Vec::new();
    if gone.iter().any(|ix| refs.contains_key(ix)) {
        writes = member_rewrites(ws, r, page, &BTreeMap::new(), &gone, 0)?;
    }
    // A new layer takes the index after every kept layer and every
    // index an object of the page names: a stored index with no layer
    // row (which read leaves out, with a note) must not come to mean
    // the new layer.
    let mut next = 0i64;
    for ix in &kept {
        next = next.max(ix.wrapping_add(1));
    }
    for (ix, addrs) in &refs {
        if !kept.contains(ix) && !gone.contains(ix) && !addrs.is_empty() {
            next = next.max(ix.wrapping_add(1));
        }
    }
    let edits = layer_edits(&ws.doc(), page, st, want, &by_index, &mut |_| {
        let n = next;
        next = next.wrapping_add(1);
        n
    })?;
    // Removals first: a new layer may take the index of one deleted
    // at the end.
    let mut all: Vec<LayerEdit> = removed
        .iter()
        .map(|l| LayerEdit {
            ix: l.index,
            remove: true,
            ..Default::default()
        })
        .collect();
    all.extend(edits);
    if all.is_empty() {
        return Ok((false, Vec::new(), Vec::new()));
    }
    if let Err(err) = ws.set_layers(page, &all) {
        if err.is(&vsdx_edit::err_no_page_sheet()) {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "layers",
                "{page} has no page sheet; its layers cannot be set"
            )
            .into());
        }
        return Err(err);
    }
    write_members(ws, &writes)?;
    Ok((true, objects, gone_addrs))
}

/// pageLayersEqual reports whether want is the list read shows, cur:
/// the same layers by index in order, each given member equal to the
/// layer's (a member left out is equal; a colour as layerColorIs
/// compares it through d), and no new layer.
pub(crate) fn page_layers_equal(
    d: &vsdx_doc::Document,
    want: &[LayerSpec],
    cur: &[vsdx_inherit::Layer],
) -> bool {
    if want.len() != cur.len() {
        return false;
    }
    want.iter().zip(cur).all(|(l, c)| {
        l.index == Some(c.index)
            && l.name.as_ref().is_none_or(|n| *n == c.name)
            && bool_is(l.visible.as_ref(), c.visible)
            && bool_is(l.print.as_ref(), c.print)
            && bool_is(l.lock.as_ref(), c.lock)
            && l.color.as_ref().is_none_or(|color| {
                layer_color_cells(color, &vsdx_inherit::layer_color(d, c)).is_empty()
            })
    })
}

/// layerColorCells returns the Layer cells to write so that a layer
/// whose colour read shows as cur shows want: "none" is Color 255
/// (none when it is stored); a colour is Color #RRGGBB when the shown
/// colour differs, and ColorTrans, the percent as a fraction, when the
/// shown transparency (0 when read shows none) differs. Nothing to
/// write is an empty list.
pub(crate) fn layer_color_cells(
    want: &ClearColorSpec,
    cur: &vsdx_inherit::LayerPaint,
) -> Vec<vsdx_edit::EditCell> {
    if want.none {
        if cur.none {
            return Vec::new();
        }
        return vec![cell(vsd::CELL_LAYER_COLOR, vsdx_inherit::NO_LAYER_COLOR)];
    }
    let trans = want.transparency.unwrap_or_default();
    let mut cells = Vec::new();
    if cur.hex != want.hex {
        cells.push(cell(vsd::CELL_LAYER_COLOR, want.hex.as_str()));
    }
    let shown = if !cur.hex.is_empty() && cur.has_trans {
        cur.trans
    } else {
        0.0
    };
    if geom::format_num(shown) != geom::format_num(trans) {
        cells.push(cell(vsd::CELL_LAYER_COLOR_TRANS, trans_fraction(trans)));
    }
    cells
}

/// transFraction returns a transparency in percent as the fraction
/// Visio stores in a ...Trans cell.
pub(crate) fn trans_fraction(percent: f64) -> String {
    format_float(percent / 100.0, 'f', -1, 64)
}

/// boolIs reports whether an optional boolean is absent or equal to
/// cur.
pub(crate) fn bool_is(b: Option<&bool>, cur: bool) -> bool {
    b.is_none_or(|b| *b == cur)
}

/// layerNamesFree refuses (operation_failed at layers[i].name) a new
/// or changed layer name that another layer of the result has, Name or
/// a kept layer's NameUniv, ignoring case (casefold.Simple); names left
/// as stored are not checked, so a drawing whose layers already share a
/// name can still be edited.
pub(crate) fn layer_names_free(
    want: &[LayerSpec],
    cur: &[vsdx_inherit::Layer],
    by_index: &BTreeMap<i64, i64>,
) -> Result<()> {
    #[derive(Default)]
    struct Entry<'a> {
        name: &'a str,
        univ: &'a str,
        changed: bool,
    }
    let mut result = Vec::with_capacity(want.len());
    for l in want {
        let mut e = Entry::default();
        if let Some(c) = kept_layer(l, cur, by_index) {
            e = Entry {
                name: &c.name,
                univ: &c.name_univ,
                changed: false,
            };
        }
        if let Some(name) = &l.name
            && (l.index.is_none() || name != e.name)
        {
            e = Entry {
                name,
                univ: name,
                changed: true,
            };
        }
        result.push(e);
    }
    for (i, e) in result.iter().enumerate() {
        if !e.changed {
            continue;
        }
        let folded = casefold::simple(e.name);
        for (j, o) in result.iter().enumerate() {
            if j == i {
                continue;
            }
            if casefold::simple(o.name) == folded || casefold::simple(o.univ) == folded {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    cli::index("layers", i as i64) + ".name",
                    "layer name {} is already used on this page",
                    q(e.name)
                )
                .into());
            }
        }
    }
    Ok(())
}

/// LayerRefs maps a layer index to the objects that name it, and lists
/// every object that names one.
pub(crate) type LayerRefs = (BTreeMap<i64, Vec<String>>, Vec<String>);

/// pageLayerRefs returns, for each layer index an object of the page
/// at page names in its effective LayerMember (its own, else its
/// master's, as read resolves it), the objects that name it, in
/// document order. An index with no layer row is included: it is what
/// read notes and leaves out.
pub(crate) fn page_layer_refs(
    ws: &vsdx_edit::Workspace,
    r: &vsdx_inherit::Resolver,
    page: &str,
) -> Result<LayerRefs> {
    let a = vsd::parse(page)?;
    let (_, root) = page_contents(ws, &a)?;
    let mut refs: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    let mut order = Vec::new();
    let key = vsdx_sheet::shape_cell(vsd::CELL_LAYER_MEMBER);
    walk_page_shapes(root, page, &mut |addr, n| {
        let Some((cell, _)) = r.cell(Some(&text_shape_of(n)), &key) else {
            return;
        };
        let mut named = false;
        for ix in vsdx_inherit::member_tokens(&cell.v).filter_map(vsdx_inherit::member_index) {
            let at = refs.entry(ix).or_default();
            // Each address is visited once, so a repeat is the last one.
            if at.last().is_none_or(|l| l != addr) {
                at.push(addr.to_string());
                named = true;
            }
        }
        if named {
            order.push(addr.to_string());
        }
    });
    Ok((refs, order))
}

/// renamedLayers returns the layers of st that want keeps under
/// another name.
pub(crate) fn renamed_layers(
    st: &PageLayerState,
    want: &[LayerSpec],
    by_index: &BTreeMap<i64, i64>,
) -> Vec<vsdx_inherit::Layer> {
    want.iter()
        .filter_map(|l| {
            let name = l.name.as_ref()?;
            kept_layer(l, &st.layers, by_index)
                .filter(|c| *name != c.name)
                .cloned()
        })
        .collect()
}

/// layerChangeOf returns what deleting removed and renaming renamed
/// does to read's view of page: the objects on any of those layers
/// (refs maps a stored index to the objects naming it, order is every
/// such object in document order), which lose the layer or show its
/// new name, and the layer addresses (vsd.LayerID, by name) of those
/// layers' old names. A name a new layer takes again still resolves:
/// apply drops such addresses against the output (outputLacks).
pub(crate) fn layer_change_of(
    page: &str,
    removed: &[vsdx_inherit::Layer],
    renamed: &[vsdx_inherit::Layer],
    refs: &BTreeMap<i64, Vec<String>>,
    order: &[String],
) -> (Vec<String>, Vec<String>) {
    let mut hit: HashSet<&str> = HashSet::new();
    let mut gone = Vec::new();
    for l in removed.iter().chain(renamed) {
        hit.extend(refs.get(&l.index).into_iter().flatten().map(String::as_str));
        gone.push(vsd::layer_id(page, &l.name));
    }
    let objects = order
        .iter()
        .filter(|a| hit.contains(a.as_str()))
        .cloned()
        .collect();
    (objects, gone)
}

/// walkPageShapes calls visit for every Shape element of the page
/// contents root, groups' children included, in document order, with
/// its address on page (stored ID and ~n for a repeated one).
pub(crate) fn walk_page_shapes(root: Node, page: &str, visit: &mut dyn FnMut(&str, Node)) {
    let mut seen: HashMap<u32, i64> = HashMap::new();
    root.walk(&mut |n| {
        if n.kind() != Kind::ElementNode || n.local() != vsd::ELEM_SHAPE || !vsd::is_main(n.space())
        {
            return true;
        }
        if vsd::deleted(n) {
            return false;
        }
        let Some(id) = shape_id_of(n) else {
            return true;
        };
        let dup = seen.entry(id).or_insert(0);
        *dup += 1;
        visit(&vsd::shape_id(page, id, *dup), n);
        true
    });
}

/// layerEdits builds the edits for the kept and new layers of want:
/// the members that differ on each kept layer (Name and NameUniv
/// together; booleans "1" or "0"), refusing a cell to write that is
/// bound to a formula (the formula refusal form at layers[i]), and
/// each new layer as a full row in vsd.LayerCells order with the index
/// newIndex gives for its place i in want (the next index, one past
/// the highest kept layer, so a layer deleted at the end is not left
/// as a gap, or its place when the layers are renumbered). A kept
/// layer's edit names it by its stored index; the caller renumbers
/// after applying it. Color 255 (no layer
/// colour) or the colour given, Status 0, Active 0, Snap 1, Glue 1,
/// NameUniv the name and ColorTrans 0 or the transparency given, as
/// Visio writes a layer it adds. A kept layer's colour is compared
/// through d (layerColorCells).
pub(crate) fn layer_edits(
    d: &vsdx_doc::Document,
    page: &str,
    st: &PageLayerState,
    want: &[LayerSpec],
    by_index: &BTreeMap<i64, i64>,
    new_index: &mut dyn FnMut(i64) -> i64,
) -> Result<Vec<vsdx_edit::LayerEdit>> {
    let mut edits = Vec::new();
    for (i, l) in want.iter().enumerate() {
        let Some(c) = kept_layer(l, &st.layers, by_index) else {
            let name = l.name.as_deref().unwrap_or("");
            let (mut color, mut trans) =
                (vsdx_inherit::NO_LAYER_COLOR.to_string(), "0".to_string());
            if let Some(given) = l.color.as_ref().filter(|c| !c.none) {
                color = given.hex.clone();
                trans = trans_fraction(given.transparency.unwrap_or_default());
            }
            let cells = vsd::LAYER_CELLS
                .iter()
                .map(|&n| {
                    let v = match n {
                        vsd::CELL_LAYER_NAME | vsd::CELL_LAYER_NAME_UNIV => name.to_string(),
                        vsd::CELL_LAYER_COLOR => color.clone(),
                        vsd::CELL_LAYER_COLOR_TRANS => trans.clone(),
                        vsd::CELL_LAYER_VISIBLE => link_bool(l.visible.unwrap_or(true)),
                        vsd::CELL_LAYER_PRINT => link_bool(l.print.unwrap_or(true)),
                        vsd::CELL_LAYER_LOCK => link_bool(l.lock.unwrap_or(false)),
                        vsd::CELL_LAYER_STATUS | vsd::CELL_LAYER_ACTIVE => "0".to_string(),
                        vsd::CELL_LAYER_SNAP | vsd::CELL_LAYER_GLUE => "1".to_string(),
                        _ => String::new(),
                    };
                    cell(n, v)
                })
                .collect();
            edits.push(LayerEdit {
                ix: new_index(i as i64),
                cells,
                new: true,
                ..Default::default()
            });
            continue;
        };
        let mut cells = Vec::new();
        if let Some(name) = l.name.as_ref().filter(|n| **n != c.name) {
            cells.push(cell(vsd::CELL_LAYER_NAME, name.as_str()));
            cells.push(cell(vsd::CELL_LAYER_NAME_UNIV, name.as_str()));
        }
        for (want, cur, n) in [
            (l.visible, c.visible, vsd::CELL_LAYER_VISIBLE),
            (l.print, c.print, vsd::CELL_LAYER_PRINT),
            (l.lock, c.lock, vsd::CELL_LAYER_LOCK),
        ] {
            if let Some(want) = want.filter(|w| *w != cur) {
                cells.push(cell(n, link_bool(want)));
            }
        }
        if let Some(color) = &l.color {
            cells.extend(layer_color_cells(color, &vsdx_inherit::layer_color(d, c)));
        }
        if cells.is_empty() {
            continue;
        }
        let mut bound = Vec::new();
        for cell in &cells {
            let key = vsdx_sheet::indexed_row_cell(vsd::SECTION_LAYER, -1, c.index, cell.n.clone());
            let Some(stored) = st.sheet.as_ref().and_then(|s| s.cell(&key)) else {
                continue;
            };
            if stored.has_f && stored.f != vsd::FORMULA_INHERITED && stored.f != vsd::FORMULA_NONE {
                bound.push(FormulaCell {
                    name: format!("Layer[{}].{}", c.index.wrapping_add(1), cell.n),
                    formula: stored.f.into_owned(),
                });
            }
        }
        // An error whenever a cell is bound.
        formula_refusal(page, &cli::index("layers", i as i64), &bound)?;
        edits.push(LayerEdit {
            ix: c.index,
            cells,
            ..Default::default()
        });
    }
    Ok(edits)
}

/// setLayerMembers writes want, layer addresses, as the layers the
/// shape at at (resolved through aliases) belongs to, and returns its
/// address when it wrote anything (docs/contract.md §3, Layers). The
/// set read shows (its layers, in any order) writes nothing, stored on
/// the shape or inherited from its master. Otherwise the shape's own
/// LayerMember cell is set to the layers' indices, in want's order,
/// joined by ";" as Visio stores it ("" for none), overriding a
/// master's value as any other cell. An address of another page is
/// operation_failed and a layer the page lacks not_found, both at
/// layers[i]; a container, list or callout is refused at at, and a
/// local LayerMember bound to a formula in the formula refusal form at
/// layers.
pub(crate) fn set_layer_members(
    ws: &vsdx_edit::Workspace,
    at: &str,
    want: &[String],
    aliases: &BTreeMap<String, String>,
) -> Result<Vec<String>> {
    let addr = resolve_shape(at, aliases)?;
    let Ok(a) = vsd::parse(&addr) else {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{addr} is not a shape address"
        )
        .into());
    };
    let page = vsd::page_id(a.container, a.page_dup);
    let ps = load_page_layers(ws, &page)?;
    let mut ixs = Vec::with_capacity(want.len());
    let mut names = Vec::with_capacity(want.len());
    let mut several = None;
    for (i, raw) in want.iter().enumerate() {
        let ip = cli::index("layers", i as i64);
        let resolved = resolve_alias(raw, aliases, &ip)?;
        let Some(la) = vsd::parse(&resolved)
            .ok()
            .filter(|la| la.kind == vsd::KIND_LAYER)
        else {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                ip,
                "{resolved} is not a layer address"
            )
            .into());
        };
        let lp = vsd::page_id(la.container, la.page_dup);
        if lp != page {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                ip,
                "{resolved} is a layer of {lp}, not of {addr}'s page {page}"
            )
            .into());
        }
        let mut found = ps.layers.iter().filter(|l| l.name == la.name);
        let Some(l) = found.next() else {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                ip,
                "{page} has no layer {}",
                q(&la.name)
            )
            .into());
        };
        let more: Vec<i64> = found.map(|l| l.index).collect();
        if !more.is_empty() && several.is_none() {
            several = Some(ambiguous_layer(&ip, &resolved, l.index, &more));
        }
        if !ixs.contains(&l.index) {
            ixs.push(l.index);
        }
        names.push(la.name);
    }
    let st = load_shape_sheet(ws, &a, &addr)?;
    let shape = st.shape.as_deref();
    let key = vsdx_sheet::shape_cell(vsd::CELL_LAYER_MEMBER);
    let stored = st
        .res
        .cell(shape, &key)
        .map(|(c, _)| c.v)
        .unwrap_or_default();
    let shown = shown_members(&stored, &ps.layers);
    if let Some(err) = several {
        // The list as read shows it is no change, whichever of the layers
        // with one name it means; any other must mean one.
        let shown: Vec<&str> = shown
            .iter()
            .filter_map(|ix| ps.layers.iter().find(|l| l.index == *ix))
            .map(|l| l.name.as_str())
            .collect();
        let same = names.iter().all(|n| shown.contains(&n.as_str()))
            && shown.iter().all(|n| names.iter().any(|m| m == n));
        return if same {
            Ok(Vec::new())
        } else {
            Err(err.into())
        };
    }
    if same_layer_set(&ixs, &shown) {
        return Ok(Vec::new());
    }
    shape_refusal(&st.res, shape, &addr, "at", false)?;
    let sheet = shape.and_then(|s| s.sheet.borrow().clone());
    if let Some(c) = sheet.and_then(|s| s.cell(&key))
        && c.has_f
        && c.f != vsd::FORMULA_INHERITED
        && c.f != vsd::FORMULA_NONE
    {
        formula_refusal(
            &addr,
            "layers",
            &[FormulaCell {
                name: vsd::CELL_LAYER_MEMBER.to_string(),
                formula: c.f.into_owned(),
            }],
        )?;
    }
    let toks: Vec<String> = ixs.iter().map(|&ix| itoa(ix)).collect();
    ws.set_cells(&addr, &[cell(vsd::CELL_LAYER_MEMBER, toks.join(";"))])?;
    Ok(vec![addr])
}

/// The error of a layer address that several layers of the page have: the one
/// of index first and those of more.
fn ambiguous_layer(path: &str, addr: &str, first: i64, more: &[i64]) -> cli::Error {
    let list: Vec<String> = std::iter::once(&first)
        .chain(more)
        .map(|&ix| itoa(ix))
        .collect();
    let mut e = cli::err!(
        cli::CODE_AMBIGUOUS,
        path,
        "{} layers are {addr}",
        list.len()
    )
    .with_hint(format!(
        "rename one with page.set, whose layers name each by its index ({})",
        list.join(", ")
    ));
    e.matches = list.len() as i64;
    e
}

/// shownMembers returns the layer indices of a stored LayerMember value
/// that read shows: each token that is an index of one of layers (the
/// first layer with it), in stored order.
pub(crate) fn shown_members(v: &str, layers: &[vsdx_inherit::Layer]) -> Vec<i64> {
    vsdx_inherit::member_tokens(v)
        .filter_map(vsdx_inherit::member_index)
        .filter(|&ix| layers.iter().any(|l| l.index == ix))
        .collect()
}

/// sameLayerSet reports whether a and b hold the same layer indices,
/// ignoring order and repeats (membership is a set).
pub(crate) fn same_layer_set(a: &[i64], b: &[i64]) -> bool {
    a.iter().all(|x| b.contains(x)) && b.iter().all(|x| a.contains(x))
}
