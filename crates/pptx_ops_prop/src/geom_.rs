use std::collections::HashSet;
use std::rc::Rc;
use std::sync::LazyLock;

use gostd::Result;
use pptx_derive::Val;
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;
use pptx_show as show;

use crate::*;

gostd::sentinel! {
    /// ErrReadOnly is returned for properties shown but not yet writable.
    pub fn err_read_only = "not writable"
}

/// GeomVal is an object's geometry as the views show it: a preset with its
/// adjust values in stored order, or a custom geometry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GeomVal {
    pub preset: String,
    pub adj: Vec<pptx_derive::Adjust>,
    pub custom: bool,
}

pub(crate) static PATH_SP_PR: LazyLock<edit::Path> =
    LazyLock::new(|| ooxml_edit::Path(vec![edit::p("spPr")]));
pub(crate) static PATH_PRST: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_SP_PR, edit::a("prstGeom")));
pub(crate) static PATH_AV_LST: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_PRST, edit::a("avLst")));

/// Geometry returns the geometry codec. Its read half is derive.ReadGeom
/// over the object's inheritance chain, as in the read model. Writes go to
/// the object's own a:prstGeom: the preset name, then the adjust values
/// exactly as given (guides not in the value are removed, existing ones
/// keep their place, new ones are appended in the order given). A preset
/// written over a custom geometry replaces it (the explicit switch from
/// custGeom to prstGeom); custom geometry itself is written by Path.
pub fn geometry() -> Codec<GeomVal> {
    Codec {
        name: "geom".into(),
        read: Rc::new(read_geom),
        write: Rc::new(write_geom),
        show: Rc::new(|g: &GeomVal| {
            let shown = pptx_derive::Geom {
                preset: g.preset.clone(),
                custom: g.custom,
                ..Default::default()
            };
            let mut s = format!("geom={}", show::geom(&shown));
            if !g.adj.is_empty() {
                s += " adj=";
                s += show::adj(&g.adj).as_str();
            }
            s
        }),
    }
}

/// readGeom reads branch i's geometry through its inheritance chain.
pub(crate) fn read_geom(h: &Handle, i: i64) -> Val<GeomVal> {
    let chain = match h.chain(i) {
        Ok(chain) => chain,
        Err(err) => return pptx_derive::missing(&err.to_string()),
    };
    match pptx_derive::read_geom(&chain) {
        Some((g, origin)) => pptx_derive::got(
            &GeomVal {
                preset: g.preset,
                adj: g.adj,
                custom: g.custom,
            },
            &origin,
        ),
        None => pptx_derive::missing("no prstGeom or custGeom on the object or its placeholders"),
    }
}

/// own reports whether branch i has a geometry element of its own (not
/// inherited from a placeholder), and whether it is custom.
pub(crate) fn own_geom(h: &Handle, i: i64) -> (bool, bool) {
    if h.find_in(i, &PATH_PRST).is_some() {
        return (true, false);
    }
    let custom = h.find_in(i, &PATH_CUST).is_some();
    (custom, custom)
}

/// writeGeom writes the wanted preset geometry and its adjust values onto the object.
pub(crate) fn write_geom(h: &Handle, want: &GeomVal) -> Result<()> {
    if want.custom {
        let e = err_read_only();
        gostd::bail!(wrap e; "{e}: a custom geometry is written through its path (the path codec)");
    }
    if want.preset.is_empty() {
        gostd::bail!("no preset name");
    }
    edit::check_attr("a:CT_PresetGeometry2D", "prst", &want.preset)?;
    for i in 0..h.branches() {
        if h.find_in(i, &PATH_SP_PR).is_none() {
            gostd::bail!("{} has no shape properties", h.elem(i).name());
        }
    }
    h.ensure(&PATH_SP_PR, &edit::a("prstGeom"))?;
    h.set_attr(&PATH_PRST, "prst", &want.preset)?;
    write_adj(h, &want.adj)
}

/// writeAdj makes every branch's avLst hold exactly adj: guides not named
/// in adj are removed, existing ones get their formula, new ones are
/// appended in order. An object without guides and no avLst gets none.
pub(crate) fn write_adj(h: &Handle, adj: &[pptx_derive::Adjust]) -> Result<()> {
    if adj.is_empty() {
        if (0..h.branches()).any(|i| h.find_in(i, &PATH_AV_LST).is_some()) {
            return h.remove_children(&PATH_AV_LST, &mut |_| true);
        }
        return Ok(());
    }
    h.ensure(&PATH_PRST, &edit::a("avLst"))?;
    let want: HashSet<&str> = adj.iter().map(|a| a.name.as_str()).collect();
    h.remove_children(&PATH_AV_LST, &mut |n| {
        !want.contains(&*n.attr("name").unwrap_or_default())
            || !pptx_derive::is(n, pptx_derive::DML, "gd")
    })?;
    let have = pptx_derive::read_adj(h.find_in(0, &PATH_AV_LST));
    let have: HashSet<&str> = have.iter().map(|a| a.name.as_str()).collect();
    let added: Vec<_> = adj
        .iter()
        .filter(|a| !have.contains(a.name.as_str()))
        .map(|a| {
            vec![
                ["name".into(), a.name.clone()],
                ["fmla".into(), a.fmla.clone()],
            ]
        })
        .collect();
    if !added.is_empty() {
        h.append_all(&PATH_AV_LST, &edit::a("gd"), &added)?;
    }
    // Existing guides: their formula, by name, in every branch.
    let guides: Vec<_> = adj
        .iter()
        .map(|a| [a.name.clone(), a.fmla.clone()])
        .collect();
    h.set_guides(&PATH_AV_LST, &guides)
}

/// Name returns the codec of the object's name (cNvPr name), shown as the
/// views show it.
pub fn name() -> Codec<String> {
    Codec {
        name: "name".into(),
        read: Rc::new(|h: &Handle, i| match h.c_nv_pr(i) {
            Some(n) => pptx_derive::got(
                &n.attr("name").unwrap_or_default().into_owned(),
                pptx_derive::FROM_SLIDE,
            ),
            None => pptx_derive::missing("no cNvPr"),
        }),
        write: Rc::new(|h: &Handle, v: &String| h.set_c_nv_pr_attr("name", v)),
        show: Rc::new(String::clone),
    }
}
