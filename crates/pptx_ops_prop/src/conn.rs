use std::rc::Rc;
use std::sync::LazyLock;

use gostd::Result;
use gostd::fmt::q;
use gostd::strconv;
use pptx_derive::Val;
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;

use crate::*;

/// GlueEnd is one glued end of a connector: the glue id as written, the
/// site index and, when the id names exactly one object on the slide, its
/// short id as the views show it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GlueEnd {
    pub raw_id: String,
    pub site: i64,
    pub short: String,
}

/// ShowGlue shows a glue end as the views do: "s12:3", "#17:3" when the
/// id does not name exactly one object, or "none".
pub fn show_glue(g: Option<&GlueEnd>) -> String {
    let Some(g) = g else {
        return "none".to_string();
    };
    if g.short.is_empty() {
        format!("#{}:{}", g.raw_id, g.site)
    } else {
        format!("{}:{}", g.short, g.site)
    }
}

pub(crate) static PATH_C_NV_CXN_SP_PR: LazyLock<edit::Path> =
    LazyLock::new(|| ooxml_edit::Path(vec![edit::p("nvCxnSpPr"), edit::p("cNvCxnSpPr")]));

/// Glue returns the codec of a connector's start ("stCxn") or end
/// ("endCxn") glue. It reads the element as the read model does and
/// resolves the id with Workspace.ResolveGlue; a write sets the id and
/// site, or removes the glue for nil. The connector's geometry is not
/// touched: the agent supplies both glue and endpoints.
pub fn glue(el: &str) -> Codec<Option<GlueEnd>> {
    let el = el.to_string();
    let p = sub(&PATH_C_NV_CXN_SP_PR, edit::a(el.clone()));
    let rp = p.clone();
    let name = match el.as_str() {
        "stCxn" => "from_glue",
        "endCxn" => "to_glue",
        _ => "",
    };
    Codec {
        name: name.into(),
        read: Rc::new(move |h: &Handle, i| {
            if h.elem(i).local() != "cxnSp" {
                return pptx_derive::missing("not a connector");
            }
            let Some(n) = h.find_in(i, &rp) else {
                return pptx_derive::got(&None, pptx_derive::FROM_SLIDE);
            };
            let raw = n.attr("id").unwrap_or_default().into_owned();
            let idx = n.attr("idx").unwrap_or_default();
            let Ok(site) = strconv::atoi(&idx) else {
                return pptx_derive::missing(&format!(
                    "glue site index {} is not an integer",
                    q(&idx)
                ));
            };
            let short = h
                .resolve_glue(&raw)
                .map_or_else(|_| String::new(), |r| r.short());
            pptx_derive::got(
                &Some(GlueEnd {
                    raw_id: raw,
                    site,
                    short,
                }),
                pptx_derive::FROM_SLIDE,
            )
        }),
        write: Rc::new(move |h: &Handle, g: &Option<GlueEnd>| {
            if h.kind() != "cxnSp" {
                let e = err_no_property();
                gostd::bail!(wrap e; "{e}: only connectors are glued");
            }
            let Some(g) = g else {
                return h.remove(&p);
            };
            let site = g.site.to_string();
            edit::check_attr("a:CT_Connection", "idx", &site)
                .map_err(|err| gostd::errorf!(wrap err; "glue site: {err}"))?;
            edit::check_attr("a:CT_Connection", "id", &g.raw_id)
                .map_err(|err| gostd::errorf!(wrap err; "glue id: {err}"))?;
            h.ensure(&PATH_C_NV_CXN_SP_PR, &edit::a(el.clone()))?;
            h.set_attr(&p, "id", &g.raw_id)?;
            h.set_attr(&p, "idx", &site)
        }),
        show: Rc::new(|g: &Option<GlueEnd>| show_glue(g.as_ref())),
    }
}

/// Ends are a connector's endpoints in slide space (EMU) and, for elbow
/// connectors, the direction of the first segment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ends {
    pub from: geom::Pt,
    pub to: geom::Pt,
    pub first: String,
}

/// Endpoints returns the endpoint codec of connectors with a tabulated
/// connector preset, shown in units u. Its read half is derive.
/// ConnectorGeom over the transform the read model reads. A write inverts
/// it with derive.ConnectorXfrm under each branch's parent map, keeping the
/// stored rotation and flips when they still express the endpoints (and
/// First), else rotation 0, or 90 degrees for First "v", and stores the
/// result in whole EMU. Adjust values (elbow and curve positions, as
/// fractions of the box) are kept.
pub fn endpoints(u: &Units) -> Codec<Ends> {
    let u = u.clone();
    Codec {
        name: "endpoints".into(),
        read: Rc::new(read_ends),
        write: Rc::new(write_ends),
        show: Rc::new(move |e: &Ends| {
            let mut s = format!(
                "from=[{} {}] to=[{} {}]",
                u.length(e.from.x),
                u.length(e.from.y),
                u.length(e.to.x),
                u.length(e.to.y)
            );
            if !e.first.is_empty() {
                s += " first=";
                s += &e.first;
            }
            s
        }),
    }
}

/// readEnds derives branch i's connector endpoints from its geometry and transform.
pub(crate) fn read_ends(h: &Handle, i: i64) -> Val<Ends> {
    let Some(g) = read_geom(h, i).get() else {
        return pptx_derive::missing("no geometry");
    };
    if g.custom {
        return pptx_derive::missing("custom geometry connector: endpoints not derived");
    }
    if !pptx_derive::is_connector_preset(&g.preset) {
        return pptx_derive::missing(&format!("preset {} is not a connector preset", g.preset));
    }
    let tr = transform_read(h, i);
    if tr.stored_err.is_some() || tr.place_err.is_some() {
        return pptx_derive::missing("no slide-space transform");
    }
    let s = tr.stored.float();
    match pptx_derive::connector_geom(&g.preset, &g.adj, s.w, s.h, tr.placed.m) {
        Ok(c) => pptx_derive::got(
            &Ends {
                from: c.from,
                to: c.to,
                first: c.first,
            },
            &tr.origin,
        ),
        Err(err) => pptx_derive::missing(&err.to_string()),
    }
}

/// LocalFrame returns the projected branch's local-to-slide map and its
/// stored extent, as the read model derives them.
pub fn local_frame(h: &Handle) -> Result<(geom::Affine, f64, f64)> {
    let tr = transform_read(h, 0);
    if let Some(err) = tr.stored_err.or(tr.place_err) {
        return Err(err);
    }
    let s = tr.stored.float();
    Ok((tr.placed.m, s.w, s.h))
}

/// sites returns the connection sites of the handle's object in slide
/// space, as the read model derives them, and its box there.
pub fn sites(h: &Handle) -> Result<(Vec<pptx_derive::Site>, geom::GeomBox)> {
    let val = read_geom(h, 0);
    let Some(g) = val.get() else {
        gostd::bail!("{}", val.reason());
    };
    let tr = transform_read(h, 0);
    if let Some(err) = tr.stored_err.or(tr.place_err) {
        return Err(err);
    }
    let (s, m) = (tr.stored.float(), tr.placed.m);
    let sites = if g.custom {
        let sp_pr = pptx_derive::child(h.elem(0), pptx_derive::PML, "spPr");
        let geom = pptx_derive::child(sp_pr, pptx_derive::DML, "custGeom");
        pptx_derive::custom_sites(&pptx_derive::read_custom_geom(geom), s.w, s.h, m)?
    } else {
        pptx_derive::preset_sites(&g.preset, &g.adj, s.w, s.h, m)
            .map_err(|e| gostd::errorf!(wrap e; "{}: {e}", pptx_show::geom(false, &g.preset)))?
    };
    Ok((sites, tr.placed.box_))
}

/// writeEnds stores the wanted connector endpoints by inverting the connector geometry.
pub(crate) fn write_ends(h: &Handle, want: &Ends) -> Result<()> {
    let g = match read_geom(h, 0).get() {
        Some(g) if !g.custom && pptx_derive::is_connector_preset(&g.preset) => g,
        _ => {
            let e = err_no_property();
            gostd::bail!(wrap e; "{e}: endpoints need a connector preset geometry");
        }
    };
    let first = if g.preset.starts_with("bentConnector") {
        want.first.as_str()
    } else {
        ""
    };
    let mut stored = Vec::new();
    for i in 0..h.branches() {
        let pm = h.parent_map(i)?;
        let tr = transform_read(h, i);
        let cur = if tr.stored_err.is_none() {
            Some(tr.stored.float())
        } else {
            None
        };
        stored.push(round(pptx_derive::connector_xfrm(
            want.from,
            want.to,
            first,
            cur.as_ref(),
            pm,
        )?));
    }
    write_stored_(h, &stored)
}
