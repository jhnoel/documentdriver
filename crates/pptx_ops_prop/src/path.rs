use std::rc::Rc;
use std::sync::LazyLock;

use gostd::Result;
use gostd::math::to_int;
use gostd::strconv;
use gostd::strings::{Replacer, trim_space};
use ooxml_tree::Node;
use pptx_derive::{PathCmd, Pt, Val};
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;
use pptx_show as show;

use crate::*;

/// PathItem is one a:path as the views show it: absolute commands in EMU
/// relative to the slide-space box's top-left (before rotation and flips),
/// the fill mode ("" for norm) and whether the path is unstroked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathItem {
    pub cmds: Vec<PathCmd>,
    pub fill: String,
    pub no_stroke: bool,
}

/// PathVal is a custom geometry's paths, one item per a:path.
pub type PathVal = Vec<PathItem>;

pub(crate) static PATH_CUST: LazyLock<edit::Path> =
    LazyLock::new(|| ooxml_edit::Path(vec![edit::p("spPr"), edit::a("custGeom")]));
pub(crate) static PATH_PATH_LST: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_CUST, edit::a("pathLst")));
pub(crate) static PATH_CXN_LST: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_CUST, edit::a("cxnLst")));
pub(crate) static PATH_RECT: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_CUST, edit::a("rect")));

/// custLists are a new custom geometry's lists, in schema order, before
/// a:pathLst: written empty, as PowerPoint writes them.
pub(crate) const CUST_LISTS: [&str; 4] = ["avLst", "gdLst", "ahLst", "cxnLst"];

/// newRect is the text rectangle of a new custom geometry: the whole box,
/// by the builtin guides, as PowerPoint writes it for freeforms whose
/// sites it derives (every corpus freeform with connsite guides).
pub(crate) const NEW_RECT: [&str; 4] = ["l", "t", "r", "b"];

/// Path returns the codec of a custom geometry's paths, shown in units u
/// as the views show "path": derive.CustomPaths over the object's
/// inheritance chain, scaled by its groups. A write makes the object's
/// own geometry a custom geometry (replacing a preset; a new a:custGeom
/// gets empty avLst, gdLst, ahLst and cxnLst and the rect l t r b, as
/// PowerPoint writes freeforms) and its a:pathLst hold exactly the paths
/// given; adjust values, guides, handles, sites and the text rectangle of
/// an existing custom geometry are kept. Each path keeps its coordinate
/// space (w, h) when the new points are expressible in it, else takes the
/// shape's stored extent, so coordinates are whole EMU of the shape's own
/// space. Commands whose points are unchanged keep their bytes.
pub fn path(u: &Units) -> Codec<PathVal> {
    let (wu, su) = (u.clone(), u.clone());
    Codec {
        name: "path".into(),
        read: Rc::new(read_path),
        write: Rc::new(move |h: &Handle, v: &PathVal| write_path(h, v, &wu)),
        show: Rc::new(move |v: &PathVal| show_path(v, &su)),
    }
}

/// ShowPath shows paths as the views' "path" value in units u.
pub fn show_path(v: &[PathItem], u: &Units) -> String {
    show::paths(&shown_paths(v), &mut |emu| u.length(emu))
        .as_str()
        .to_string()
}

/// shownPaths converts path items into the shown form used by the views.
pub(crate) fn shown_paths(v: &[PathItem]) -> Vec<pptx_derive::ShownPath> {
    v.iter()
        .map(|p| pptx_derive::ShownPath {
            d: reformat(&p.cmds),
            fill: p.fill.clone(),
            no_stroke: p.no_stroke,
        })
        .collect()
}

/// custFrame is what reading a custom geometry of branch i needs: the
/// geometry as written, the stored extent and the display scale (the
/// read model's: the axis scales of the placed map, or 1 without a box).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CustFrame {
    pub(crate) cg: pptx_derive::CustomGeom,
    pub(crate) w: f64,
    pub(crate) h: f64,
    pub(crate) kx: f64,
    pub(crate) ky: f64,
}

/// readCustFrame reads branch i's custom geometry with its extent and display scale.
pub(crate) fn read_cust_frame(h: &Handle, i: i64) -> Result<CustFrame> {
    let chain = h.chain(i)?;
    let g = match pptx_derive::read_geom(&chain) {
        Some((g, _)) if g.custom => g,
        _ => gostd::bail!("not a custom geometry"),
    };
    let tr = transform_read(h, i);
    if let Some(err) = tr.stored_err {
        gostd::bail!("no transform: path extent unknown ({err})");
    }
    let s = tr.stored.float();
    let (kx, ky) = if tr.place_err.is_none() {
        pptx_derive::axis_scales(tr.placed.m)
    } else {
        (1.0, 1.0)
    };
    Ok(CustFrame {
        cg: pptx_derive::read_custom_geom(g.elem),
        w: s.w,
        h: s.h,
        kx,
        ky,
    })
}

/// readPath reads branch i's custom geometry paths as shown.
pub(crate) fn read_path(h: &Handle, i: i64) -> Val<PathVal> {
    let paths = match read_cust_frame(h, i).and_then(|f| {
        pptx_derive::custom_paths(&f.cg, f.w, f.h, f.kx, f.ky, &mut pptx_derive::format_num)
    }) {
        Ok(paths) => paths,
        Err(err) => return pptx_derive::missing(&err.to_string()),
    };
    if paths.iter().all(|p| p.d.is_empty()) {
        return pptx_derive::missing("custom geometry has no path commands");
    }
    let mut out = PathVal::new();
    for p in paths {
        let cmds = if p.d.is_empty() {
            Vec::new()
        } else {
            match pptx_derive::parse_path(&p.d) {
                Ok(cmds) => cmds,
                Err(err) => return pptx_derive::missing(&err.to_string()),
            }
        };
        out.push(PathItem {
            cmds,
            fill: p.fill,
            no_stroke: p.no_stroke,
        });
    }
    pptx_derive::got(&out, pptx_derive::FROM_SLIDE)
}

/// EnsureCustom makes every branch's own geometry a custom geometry: a
/// preset (or no geometry of its own) is replaced by a new a:custGeom
/// holding empty avLst, gdLst, ahLst and cxnLst, the rect l t r b and an
/// empty pathLst; an existing a:custGeom is kept as it is.
pub fn ensure_custom(h: &Handle) -> Result<()> {
    let mut fresh = Vec::new();
    for i in 0..h.branches() {
        if h.find_in(i, &PATH_SP_PR).is_none() {
            gostd::bail!("{} has no shape properties", h.elem(i).name());
        }
        fresh.push(!own_geom(h, i).1);
    }
    if !fresh.contains(&true) {
        return Ok(());
    }
    let each = |p: &edit::Path| -> Vec<Option<edit::Path>> {
        fresh.iter().map(|f| f.then(|| p.clone())).collect()
    };
    h.ensure_each(&each(&PATH_SP_PR), &edit::a("custGeom"))?;
    let custs = each(&PATH_CUST);
    for l in CUST_LISTS.into_iter().chain(["rect", "pathLst"]) {
        h.ensure_each(&custs, &edit::a(l))?;
    }
    let edits: Vec<Vec<edit::AttrEdit>> = fresh
        .iter()
        .map(|f| {
            if !f {
                return Vec::new();
            }
            ["l", "t", "r", "b"]
                .into_iter()
                .zip(NEW_RECT)
                .map(|(a, v)| attr_edit(&PATH_RECT, a, v.to_string()))
                .collect()
        })
        .collect();
    h.apply_each(&edits)
}

gostd::sentinel! {
    /// ErrNoPath is returned when a custom geometry is written without paths.
    pub fn err_no_path = "a custom geometry needs at least one path"
}

/// writePath writes the wanted paths as the object's custom geometry.
pub(crate) fn write_path(h: &Handle, want: &[PathItem], u: &Units) -> Result<()> {
    if want.is_empty() {
        return Err(err_no_path());
    }
    for (k, p) in want.iter().enumerate() {
        if !p.fill.is_empty() {
            edit::check_attr("a:CT_Path2D", "fill", &p.fill)
                .map_err(|err| gostd::errorf!(wrap err; "path {k} fill: {err}"))?;
        }
    }
    ensure_custom(h)?;
    h.ensure(&PATH_CUST, &edit::a("pathLst"))?;
    let frags = (0..h.branches())
        .map(|i| build_path_list(h, i, want, u))
        .collect::<Result<Vec<_>>>()?;
    h.replace_children(&PATH_PATH_LST, &frags)
}

/// buildPathList returns the new content of branch i's a:pathLst for
/// want, or nil when it already holds exactly that.
pub(crate) fn build_path_list(
    h: &Handle,
    i: i64,
    want: &[PathItem],
    u: &Units,
) -> Result<Option<Vec<u8>>> {
    let pl = h
        .find_in(i, &PATH_PATH_LST)
        .expect("the path list was ensured");
    let tr = transform_read(h, i);
    if let Some(err) = tr.stored_err {
        let e = err_not_derived();
        gostd::bail!(wrap e; "{e}: the path is relative to the shape's box, which is not derived: {err}");
    }
    let e = err_inexpressible();
    if let Some(err) = tr.place_err {
        gostd::bail!(wrap e; "{e}: {err}");
    }
    let s = tr.stored.float();
    let (kx, ky) = pptx_derive::axis_scales(tr.placed.m);
    if kx == 0.0 || ky == 0.0 {
        gostd::bail!(wrap e; "{e}: the shape's groups collapse an axis");
    }
    let old = pl.elements();
    let mut b = Vec::new();
    for (k, p) in want.iter().enumerate() {
        let prev = old
            .get(k)
            .copied()
            .filter(|&n| pptx_derive::is(n, pptx_derive::DML, "path"));
        let x = build_path(prev, pl.prefix(), p, s.w, s.h, kx, ky, u)
            .map_err(|err| gostd::errorf!(wrap err; "path {k}: {err}"))?;
        b.extend(x);
    }
    let cur: Vec<u8> = pl.children().into_iter().flat_map(|c| c.bytes()).collect();
    Ok((cur != b).then_some(b))
}

/// BuildPath writes one a:path for p, an object whose stored extent is
/// w x h and whose display scale is kx, ky, with the DrawingML prefix
/// pfx. prev, the a:path it replaces (nil for a new one), lends its
/// attributes and its coordinate space when the points are expressible in
/// it (they read back as shown), and the bytes of each command whose
/// points are unchanged. Otherwise the path's space is the stored extent,
/// in which points are whole EMU of the shape's own coordinates.
#[allow(clippy::too_many_arguments)]
pub fn build_path(
    prev: Option<Node>,
    pfx: &str,
    p: &PathItem,
    w: f64,
    h: f64,
    kx: f64,
    ky: f64,
    u: &Units,
) -> Result<Vec<u8>> {
    let want_shown = show::path_units(&reformat(&p.cmds), &mut |emu| u.length(emu));
    // Candidate coordinate spaces: the previous path's own (its w and h
    // stay as written), then the extent.
    let mut spaces = Vec::new();
    let whole = |ext: f64| to_int(ext.round());
    if let Some(prev) = prev {
        // An absent w or h is the extent itself (derive's scale 1).
        let lit = |name: &str, ext: f64| {
            if prev.attr(name).is_none() {
                Some(whole(ext))
            } else {
                literal_attr(prev, name)
            }
        };
        if let (Some(pw), Some(ph)) = (lit("w", w), lit("h", h)) {
            spaces.push((pw, ph, true));
        }
    }
    spaces.push((whole(w), whole(h), false));
    let found = spaces.into_iter().find_map(|(pw, ph, keep)| {
        let (got, shown) = place_points(&p.cmds, pw, ph, w, h, kx, ky);
        (show::path_units(&shown, &mut |emu| u.length(emu)) == want_shown)
            .then_some((got, pw, ph, keep))
    });
    let e = err_inexpressible();
    let Some((pts, pw, ph, keep)) = found else {
        gostd::bail!(wrap e; "{e}: the points do not round to whole EMU of the shape's coordinates as given");
    };
    for v in pts.iter().flatten() {
        edit::check_attr("a:CT_AdjPoint2D", "x", &v.to_string())
            .map_err(|err| gostd::errorf!(wrap e, err; "{e}: {err}"))?;
    }
    // Start tag: the previous path's attributes in their order, with w,
    // h, fill and stroke set as wanted; new attributes in schema order.
    let olda: Vec<(String, String)> = prev
        .map(|n| {
            n.attrs()
                .into_iter()
                .map(|a| (a.name.to_string(), a.value.into_owned()))
                .collect()
        })
        .unwrap_or_default();
    let mut attrs = olda.clone();
    if !keep {
        set_pair(&mut attrs, "w", &pw.to_string());
        set_pair(&mut attrs, "h", &ph.to_string());
    }
    let get =
        |attrs: &[(String, String)], k: &str| attrs.iter().find(|a| a.0 == k).map(|a| a.1.clone());
    match get(&attrs, "fill") {
        Some(cur) if p.fill.is_empty() && cur != "norm" => unset_pair(&mut attrs, "fill"),
        cur if !p.fill.is_empty() && cur.as_deref() != Some(p.fill.as_str()) => {
            set_pair(&mut attrs, "fill", &p.fill)
        }
        _ => {}
    }
    let stroked = get(&attrs, "stroke").is_none_or(|cur| cur == "1" || cur == "true");
    if p.no_stroke && stroked {
        set_pair(&mut attrs, "stroke", "0");
    } else if !p.no_stroke && !stroked {
        unset_pair(&mut attrs, "stroke");
    }
    let olds = prev.map(Node::elements).unwrap_or_default();
    let mut body = Vec::new();
    for (k, c) in p.cmds.iter().enumerate() {
        if let Some(&old) = olds.get(k)
            && same_cmd(old, c.op, &pts[k])
        {
            body.extend(old.bytes());
            continue;
        }
        let op = prefixed(pfx, cmd_elem(c.op));
        if c.op == b'Z' {
            body.extend(format!("<{op}/>").into_bytes());
            continue;
        }
        body.extend(format!("<{op}>").into_bytes());
        for xy in pts[k].as_chunks::<2>().0 {
            body.extend(
                format!(r#"<{} x="{}" y="{}"/>"#, prefixed(pfx, "pt"), xy[0], xy[1]).into_bytes(),
            );
        }
        body.extend(format!("</{op}>").into_bytes());
    }
    // An unchanged start tag keeps its bytes (and its end tag), unless it
    // closes itself and the path now has commands.
    if let Some(prev) = prev
        && attrs == olda
    {
        let mut b = prev.start_tag().into_owned();
        let closed = b.ends_with(b"/>");
        if closed && body.is_empty() {
            return Ok(b);
        }
        if !closed {
            b.extend(body);
            b.extend_from_slice(&prev.end_tag());
            return Ok(b);
        }
    }
    let name = prefixed(pfx, "path");
    let mut b = format!("<{name}").into_bytes();
    for (k, v) in &attrs {
        b.extend(format!(r#" {k}="{}""#, esc_attr(v)).into_bytes());
    }
    if body.is_empty() {
        b.extend(b"/>");
        return Ok(b);
    }
    b.push(b'>');
    b.extend(body);
    b.extend(format!("</{name}>").into_bytes());
    Ok(b)
}

/// set_pair sets attribute k to v where it stands, or appends it.
fn set_pair(attrs: &mut Vec<(String, String)>, k: &str, v: &str) {
    match attrs.iter_mut().find(|a| a.0 == k) {
        Some(a) => a.1 = v.to_string(),
        None => attrs.push((k.to_string(), v.to_string())),
    }
}

/// unset_pair removes attribute k.
fn unset_pair(attrs: &mut Vec<(String, String)>, k: &str) {
    if let Some(i) = attrs.iter().position(|a| a.0 == k) {
        attrs.remove(i);
    }
}

/// cmd_elem returns the element name of a path command.
fn cmd_elem(op: u8) -> &'static str {
    match op {
        b'M' => "moveTo",
        b'L' => "lnTo",
        b'C' => "cubicBezTo",
        b'Q' => "quadBezTo",
        b'Z' => "close",
        _ => "",
    }
}

static ATTR_ESC: LazyLock<Replacer> =
    LazyLock::new(|| Replacer::new(&[("&", "&amp;"), ("<", "&lt;"), ("\"", "&quot;")]));

/// escAttr escapes s for use inside a double-quoted attribute value.
pub(crate) fn esc_attr(s: &str) -> String {
    ATTR_ESC.replace(s)
}

/// literalAttr reads an attribute that holds a whole number.
pub(crate) fn literal_attr(n: Node, name: &str) -> Option<i64> {
    strconv::parse_int(trim_space(&n.attr(name)?), 10, 64).ok()
}

/// placePoints maps commands (EMU relative to the box) into a path space
/// pw x ph over a stored extent w x h shown at scale kx, ky, rounding to
/// whole units, and returns the points (x, y pairs per command) and the
/// path they show, computed as derive.CustomPaths computes it.
pub(crate) fn place_points(
    cmds: &[PathCmd],
    pw: i64,
    ph: i64,
    w: f64,
    h: f64,
    kx: f64,
    ky: f64,
) -> (Vec<Vec<i64>>, String) {
    // derive.pathScale: the path's space onto the extent (1 for a zero
    // path extent).
    let sx = if pw != 0 { w / pw as f64 } else { 1.0 };
    let sy = if ph != 0 { h / ph as f64 } else { 1.0 };
    let mut out = Vec::with_capacity(cmds.len());
    let mut back = Vec::with_capacity(cmds.len());
    for c in cmds {
        let (mut xs, mut pts) = (Vec::new(), Vec::new());
        for p in &c.pts {
            let (x, y) = (stored(p.x / kx / sx), stored(p.y / ky / sy));
            xs.extend([x, y]);
            pts.push(Pt {
                x: x as f64 * sx * kx,
                y: y as f64 * sy * ky,
            });
        }
        out.push(xs);
        back.push(PathCmd { op: c.op, pts });
    }
    // derive formats each number once, in EMU.
    (out, reformat(&back))
}

/// stored returns the whole number written for a coordinate v. On a shape
/// of no width (or height) every coordinate that way is 0/0 on a path that
/// has one, shown as 0 whatever is stored: it is written as 0.
fn stored(v: f64) -> i64 {
    if v.is_nan() { 0 } else { to_int(v.round()) }
}

/// reformat formats commands as derive.CustomPaths does, then reads them
/// back, so that a comparison sees the same rounding as the view.
pub(crate) fn reformat(cmds: &[PathCmd]) -> String {
    pptx_derive::format_path(cmds, &mut pptx_derive::format_num)
}

/// sameCmd reports whether an existing command element has op and exactly
/// the literal points pts.
pub(crate) fn same_cmd(n: Node, op: u8, pts: &[i64]) -> bool {
    if !pptx_derive::is(n, pptx_derive::DML, cmd_elem(op)) {
        return false;
    }
    let ps = n.elements();
    ps.len() * 2 == pts.len()
        && ps.iter().zip(pts.as_chunks::<2>().0).all(|(&pt, xy)| {
            literal_attr(pt, "x") == Some(xy[0]) && literal_attr(pt, "y") == Some(xy[1])
        })
}
