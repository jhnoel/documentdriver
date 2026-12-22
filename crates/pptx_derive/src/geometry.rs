use crate::*;
use gostd::fmt::q;
use gostd::{errorf, math};
use std::f64::consts::PI;

/// Site is a connection site in slide space.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Site {
    pub index: i64,
    pub pt: geom::Pt,
    /// Ang is the site's outward direction in degrees, in slide space.
    pub ang: f64,
}

gostd::sentinel! {
    /// ErrNoSiteTable is returned for presets outside the connection-site table.
    pub fn err_no_site_table = "preset not in the connection-site table"
}

/// PresetSites returns the connection sites of preset prst with adjust
/// values adj, for an object whose local box is w x h and whose local
/// coordinates map to slide space through m. Site indices follow the order
/// of the preset's cxnLst in ECMA-376 presetShapeDefinitions.xml.
pub fn preset_sites(
    prst: &str,
    adj: &[Adjust],
    w: f64,
    h: f64,
    m: geom::Affine,
) -> std::result::Result<Vec<Site>, gostd::Error> {
    let Some(d) = preset(prst).filter(|d| !d.cxn.is_empty()) else {
        return Err(err_no_site_table());
    };
    sites(&new_guides(w, h, d.av, adj, d.gd)?, d.cxn, m)
}

/// CustomGeom is an a:custGeom as written (ReadCustomGeom): adjust and
/// guide formulas, adjust handles, connection sites, the text rectangle
/// and paths.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomGeom {
    pub av: Vec<Adjust>,
    pub gd: Vec<Adjust>,
    pub ah: Vec<Handle>,
    /// ang, x, y
    pub cxn: Vec<[String; 3]>,
    /// l, t, r, b; nil when absent
    pub rect: Option<[String; 4]>,
    pub paths: Vec<CustomPath>,
    /// Which optional lists are written (present, even if empty).
    pub has_av: bool,
    pub has_gd: bool,
    pub has_ah: bool,
    pub has_cxn: bool,
    pub has_path_lst: bool,
}

/// CustomPath is one a:path of a custGeom.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomPath {
    /// path coordinate space; "" means the shape's extent
    pub w: String,
    pub h: String,
    /// fill attribute as written, "" if absent
    pub fill: String,
    /// stroke attribute as written, "" if absent
    pub stroke: String,
    pub cmds: Vec<CustomCmd>,
}

/// CustomCmd is one path command: its local name and attribute or point
/// references. For arcTo, Pts is empty and Arc holds wR, hR, stAng, swAng.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomCmd {
    pub op: String,
    pub pts: Vec<[String; 2]>,
    pub arc: [String; 4],
}

impl CustomGeom {
    /// guides builds evaluated guides from the custom geometry's adjusts.
    pub(crate) fn guides(&self, w: f64, h: f64) -> std::result::Result<Guides<'_>, gostd::Error> {
        let av: Vec<Guide> = self
            .av
            .iter()
            .map(|a| Guide {
                name: &a.name,
                fmla: &a.fmla,
            })
            .collect();
        let gd: Vec<Guide> = self
            .gd
            .iter()
            .map(|a| Guide {
                name: &a.name,
                fmla: &a.fmla,
            })
            .collect();
        new_guides(w, h, &av, &[], &gd)
    }
}

/// CustomSites returns the connection sites of a custom geometry. Sites are
/// positioned in the shape's own coordinates, so path coordinate spaces do
/// not apply.
pub fn custom_sites(
    c: &CustomGeom,
    w: f64,
    h: f64,
    m: geom::Affine,
) -> std::result::Result<Vec<Site>, gostd::Error> {
    let g = c.guides(w, h)?;
    let defs: Vec<CxnDef> = c
        .cxn
        .iter()
        .map(|[ang, x, y]| CxnDef { ang, x, y })
        .collect();
    sites(&g, &defs, m)
}

/// sites positions connection sites from guide definitions.
pub(crate) fn sites(
    g: &Guides<'_>,
    defs: &[CxnDef<'_>],
    m: geom::Affine,
) -> std::result::Result<Vec<Site>, gostd::Error> {
    let site = |i: usize, d: &CxnDef| -> gostd::Result<Site> {
        let p = g.point(&[d.x, d.y])?;
        let ang = g.value(d.ang)?;
        let (s, c) = geom::sin_cos_deg(ang / ANGLE_UNIT_F);
        let v = m.vec(Pt { x: c, y: s });
        let st = Site {
            index: i as i64,
            pt: m.apply(p),
            ang: geom::norm_deg(math::atan2(v.y, v.x) * 180.0 / PI),
        };
        if !finite(&[st.pt.x, st.pt.y, st.ang]) {
            return Err(errorf!("point is not finite"));
        }
        Ok(st)
    };
    defs.iter()
        .enumerate()
        .map(|(i, d)| site(i, d).map_err(|err| errorf!(wrap err; "site {i}: {err}")))
        .collect()
}

gostd::sentinel! {
    /// ErrArc is returned when a path uses arcTo, which the SVG path subset
    /// (M L H V C Q Z) cannot express one-to-one.
    pub fn err_arc = "path uses arcTo, which the M L H V C Q Z subset cannot express"
}

/// CustomPathSVG renders a custom geometry's paths as one SVG path string.
/// Coordinates are the shape's local coordinates (each path's own space
/// w, h scaled onto the shape's extent w x h), multiplied by kx and ky; a
/// caller passes the ratio of the slide-space box to the stored extent to
/// get coordinates relative to the box. It fails with ErrArc for arcTo and
/// for unknown commands.
pub fn custom_path_svg(
    c: &CustomGeom,
    w: f64,
    h: f64,
    kx: f64,
    ky: f64,
    num: &mut dyn FnMut(f64) -> String,
) -> std::result::Result<String, gostd::Error> {
    let paths = custom_paths(c, w, h, kx, ky, num)?;
    Ok(paths
        .into_iter()
        .map(|p| p.d)
        .filter(|d| !d.is_empty())
        .collect::<Vec<_>>()
        .join(" "))
}

/// Connector is a connector's geometry in slide space.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Connector {
    pub from: geom::Pt,
    pub to: geom::Pt,
    /// First is the direction of the first segment, "h" or "v", for elbow
    /// connectors (bentConnector2-5); "" otherwise.
    pub first: String,
    /// Elbows are the interior vertices of an elbow connector's path.
    pub elbows: Vec<geom::Pt>,
    /// Curve is the path of a curved connector as cubic segments: start,
    /// then three points per segment. Nil otherwise.
    pub curve: Vec<geom::Pt>,
}

gostd::sentinel! {
    /// ErrNotConnector is returned for geometries outside the connector table.
    pub fn err_not_connector = "geometry is not a tabulated connector preset"
}

/// ConnectorGeom evaluates a connector preset (line, straightConnector1,
/// bentConnector2-5, curvedConnector2-5) for a local w x h box mapped to
/// slide space by m. Endpoints are the path's first and last points.
pub fn connector_geom(
    prst: &str,
    adj: &[Adjust],
    w: f64,
    h: f64,
    m: geom::Affine,
) -> std::result::Result<Connector, gostd::Error> {
    let Some(d) = preset(prst).filter(|d| !d.paths.is_empty()) else {
        return Err(err_not_connector());
    };
    let g = new_guides(w, h, d.av, adj, d.gd)?;
    let mut pts = Vec::new();
    let mut curve = Vec::new();
    for cmd in d.paths.iter().copied().flatten() {
        for (i, ref_) in cmd.iter().enumerate() {
            let sp = m.apply(g.point(ref_)?);
            if !finite(&[sp.x, sp.y]) {
                return Err(errorf!("{prst}: point is not finite"));
            }
            curve.push(sp);
            if i == cmd.len() - 1 {
                pts.push(sp); // on-path point
            }
        }
    }
    if pts.len() < 2 {
        return Err(errorf!("{prst}: path has fewer than two points"));
    }
    let mut out = Connector {
        from: pts[0],
        to: pts[pts.len() - 1],
        ..Default::default()
    };
    if prst.starts_with("bentConnector") {
        // The first segment runs along the local x axis in every
        // bentConnector path; its slide direction is what rotation
        // encodes.
        let v = m.vec(Pt { x: 1.0, y: 0.0 });
        out.first = if v.y.abs() > v.x.abs() { "v" } else { "h" }.to_string();
        out.elbows = pts[1..pts.len() - 1].to_vec();
    } else if prst.starts_with("curvedConnector") {
        out.curve = curve;
    }
    Ok(out)
}

/// ConnectorXfrm inverts ConnectorGeom's endpoints: it returns the stored
/// transform, in the parent's child space and before rounding, whose
/// connector path runs from `from` to `to` in slide space under parent p.
/// Every tabulated connector path starts at its local box's top-left and
/// ends at its bottom-right, so the box, rotation and flips are all that
/// place the endpoints.
///
/// first is the wanted direction of an elbow connector's first segment in
/// slide space, "h" or "v" ("" for straight and curved connectors, which
/// do not care). cur is the existing stored transform, nil for a new
/// connector. When cur's rotation and flips still express the endpoints
/// (and first), they are kept and only the box changes. Otherwise the
/// rotation is 0, or 90 degrees when first is "v", with the flips the
/// endpoints need. Under a rotated group the rotation is chosen so that
/// first holds in slide space. It fails with ErrInexpressible when the
/// parent map is singular or when no such rotation gives first.
pub fn connector_xfrm(
    from: geom::Pt,
    to: geom::Pt,
    first: &str,
    cur: Option<&geom::GeomBox>,
    p: Parent,
) -> std::result::Result<geom::GeomBox, gostd::Error> {
    let Some(inv) = p.m.invert() else {
        return Err(err_inexpressible());
    };
    let (f, t) = (inv.apply(from), inv.apply(to));
    let d = Pt {
        x: t.x - f.x,
        y: t.y - f.y,
    };
    let build = |rot: f64, mut fh: bool, mut fv: bool| {
        let (s, c) = geom::sin_cos_deg(-rot);
        let v = Pt {
            x: c * d.x - s * d.y,
            y: s * d.x + c * d.y,
        }; // R(-rot) d = (fx w, fy h)
        let (w, h) = (v.x.abs(), v.y.abs());
        if v.x != 0.0 {
            fh = v.x < 0.0;
        }
        if v.y != 0.0 {
            fv = v.y < 0.0;
        }
        let (cx, cy) = ((f.x + t.x) / 2.0, (f.y + t.y) / 2.0);
        Xfrm {
            x: cx - w / 2.0,
            y: cy - h / 2.0,
            w,
            h,
            rot,
            flip_h: fh,
            flip_v: fv,
        }
    };
    let first_of = |rot: f64| {
        let (s, c) = geom::sin_cos_deg(rot);
        let v = p.m.vec(Pt { x: c, y: s });
        if v.y.abs() > v.x.abs() { "v" } else { "h" }
    };
    if let Some(cur) = cur {
        let x = build(cur.rot, cur.flip_h, cur.flip_v);
        if x.flip_h == cur.flip_h
            && x.flip_v == cur.flip_v
            && (first.is_empty() || first_of(cur.rot) == first)
        {
            return Ok(x);
        }
    }
    match first {
        "" => return Ok(build(0.0, false, false)),
        "h" | "v" => {}
        _ => return Err(errorf!("first segment {}: want h or v", q(first))),
    }
    for rot in [0.0, 90.0] {
        if first_of(rot) == first {
            return Ok(build(rot, false, false));
        }
    }
    let e = err_inexpressible();
    Err(errorf!(wrap e; "{e}: no rotation gives a first segment {} under the group", q(first)))
}

/// IsConnectorPreset reports whether prst is a tabulated connector preset.
pub fn is_connector_preset(prst: &str) -> bool {
    preset(prst).is_some_and(|d| !d.paths.is_empty())
}
