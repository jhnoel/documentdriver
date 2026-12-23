use crate::*;
use gostd::fmt::q;
use gostd::strings::trim_space;
use gostd::{errorf, math, strconv};
use ooxml_tree::Node;

/// Handle is one adjust handle of a custom geometry (a:ahXY or a:ahPolar)
/// as written: its kind, its attributes in written order and its position
/// as guide references.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle {
    /// ahXY or ahPolar
    pub kind: String,
    pub attrs: Vec<[String; 2]>,
    pub pos: [String; 2],
}

/// ReadCustomGeom reads an a:custGeom as written: its adjust values,
/// guides, handles, connection sites, text rectangle and paths. Has*
/// report which of the optional lists are present (an empty list and an
/// absent one are different bytes, though neither has a value).
pub fn read_custom_geom(cg: impl Into<Option<Node>>) -> CustomGeom {
    let mut c = CustomGeom::default();
    let Some(cg) = cg.into() else { return c };
    if let Some(av) = child(cg, DML, "avLst") {
        c.has_av = true;
        c.av = read_adj(av);
    }
    if let Some(gd) = child(cg, DML, "gdLst") {
        c.has_gd = true;
        c.gd = read_adj(gd);
    }
    if let Some(ah) = child(cg, DML, "ahLst") {
        c.has_ah = true;
        for h in ah.elements_seq() {
            let mut x = Handle {
                kind: h.local().to_string(),
                ..Default::default()
            };
            x.attrs = h
                .attrs()
                .into_iter()
                .map(|a| [a.name.to_string(), a.value.into_owned()])
                .collect();
            if let Some(pos) = child(h, DML, "pos") {
                x.pos = ["x", "y"].map(|a| attr_or_empty(pos, a));
            }
            c.ah.push(x);
        }
    }
    if let Some(cl) = child(cg, DML, "cxnLst") {
        c.has_cxn = true;
        for cx in cl.elements_seq() {
            let Some(pos) = child(cx, DML, "pos") else {
                continue;
            };
            c.cxn.push([
                attr_or_empty(cx, "ang"),
                attr_or_empty(pos, "x"),
                attr_or_empty(pos, "y"),
            ]);
        }
    }
    if let Some(r) = child(cg, DML, "rect") {
        c.rect = Some(["l", "t", "r", "b"].map(|a| attr_or_empty(r, a)));
    }
    if let Some(pl) = child(cg, DML, "pathLst") {
        c.has_path_lst = true;
        for p in pl.elements_seq() {
            let mut cp = CustomPath {
                w: attr_or_empty(p, "w"),
                h: attr_or_empty(p, "h"),
                fill: attr_or_empty(p, "fill"),
                stroke: attr_or_empty(p, "stroke"),
                cmds: Vec::new(),
            };
            for cmd in p.elements_seq() {
                let mut cc = CustomCmd {
                    op: cmd.local().to_string(),
                    ..Default::default()
                };
                if cc.op == "arcTo" {
                    cc.arc = ["wR", "hR", "stAng", "swAng"].map(|a| attr_or_empty(cmd, a));
                }
                cc.pts = cmd
                    .elements_seq()
                    .map(|pt| ["x", "y"].map(|a| attr_or_empty(pt, a)))
                    .collect();
                cp.cmds.push(cc);
            }
            c.paths.push(cp);
        }
    }
    c
}

/// ShownPath is one a:path as the views show it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShownPath {
    /// D is the path in the SVG subset (M L C Q Z), absolute, numbers
    /// formatted by the caller's num: the views give EMU relative to the
    /// slide-space box's top-left, before rotation and flips.
    pub d: String,
    /// Fill is the path's fill mode (ST_PathFillMode) when it is not norm,
    /// the default; "" for norm, written or not.
    pub fill: String,
    /// NoStroke is set when the path is not stroked (stroke="0").
    pub no_stroke: bool,
}

impl ShownPath {
    /// Default reports whether the path has the default fill and stroke, so
    /// that the views can show it as a bare string.
    pub fn default(&self) -> bool {
        self.fill.is_empty() && !self.no_stroke
    }
}

/// CustomPaths evaluates a custom geometry's paths for display, one
/// ShownPath per a:path. Coordinates are the shape's local coordinates
/// (each path's own space w, h scaled onto the shape's extent w x h),
/// multiplied by kx and ky (the ratio of the slide-space box to the stored
/// extent). It fails with ErrArc for arcTo, for unknown commands, for
/// points that are not finite and for unreadable stroke values.
pub fn custom_paths(
    c: &CustomGeom,
    w: f64,
    h: f64,
    kx: f64,
    ky: f64,
    num: &mut dyn FnMut(f64) -> String,
) -> std::result::Result<Vec<ShownPath>, gostd::Error> {
    let g = c.guides(w, h)?;
    let mut out = Vec::with_capacity(c.paths.len());
    for (pi, p) in c.paths.iter().enumerate() {
        let (sx, sy) = path_scale(&g, p, w, h)?;
        let mut b = String::new();
        for cmd in &p.cmds {
            let op = match cmd.op.as_str() {
                "moveTo" => "M",
                "lnTo" => "L",
                "cubicBezTo" => "C",
                "quadBezTo" => "Q",
                "close" => "Z",
                "arcTo" => return Err(err_arc()),
                _ => return Err(errorf!("path {pi}: unknown command {}", q(&cmd.op))),
            };
            if !b.is_empty() {
                b.push(' ');
            }
            b.push_str(op);
            for ref_ in &cmd.pts {
                let pt = g.point(ref_)?;
                let xy = [pt.x * sx * kx, pt.y * sy * ky];
                if !finite(&xy) {
                    return Err(errorf!("path {pi}: point is not finite"));
                }
                for v in xy {
                    b.push(' ');
                    b.push_str(&num(v));
                }
            }
        }
        let mut sp = ShownPath {
            d: b,
            ..Default::default()
        };
        if p.fill != "norm" {
            sp.fill = p.fill.clone();
        }
        sp.no_stroke = match p.stroke.as_str() {
            "" | "1" | "true" => false,
            "0" | "false" => true,
            _ => {
                return Err(errorf!(
                    "path {pi}: stroke {} is not a boolean",
                    q(&p.stroke)
                ));
            }
        };
        out.push(sp);
    }
    Ok(out)
}

/// pathScale returns the scale from a path's own coordinate space (its w
/// and h, the shape's extent when absent or zero) to the shape's extent.
pub(crate) fn path_scale(
    g: &Guides<'_>,
    p: &CustomPath,
    w: f64,
    h: f64,
) -> std::result::Result<(f64, f64), gostd::Error> {
    let (mut sx, mut sy) = (1.0, 1.0);
    if !p.w.is_empty() {
        let pw = g.value(&p.w)?;
        if pw != 0.0 {
            sx = w / pw;
        }
    }
    if !p.h.is_empty() {
        let ph = g.value(&p.h)?;
        if ph != 0.0 {
            sy = h / ph;
        }
    }
    Ok((sx, sy))
}

impl CustomGeom {
    /// PathUsesGuides reports whether any point of the custom geometry's paths,
    /// or a path's extent, refers to a guide by name rather than a literal.
    pub fn path_uses_guides(&self) -> bool {
        let lit = |s: &String| s.is_empty() || strconv::parse_int(trim_space(s), 10, 64).is_ok();
        self.paths.iter().any(|p| {
            !lit(&p.w)
                || !lit(&p.h)
                || p.cmds
                    .iter()
                    .flat_map(|c| c.pts.iter().flatten())
                    .any(|v| !lit(v))
        })
    }
}

/// ShownRef is a coordinate or angle of a custom geometry as the views
/// show it: a guide name as written, or a literal (EMU relative to the
/// box, scaled like the path; or degrees for an angle).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShownRef {
    pub name: String,
    pub v: f64,
}

/// ShownCustom is the non-path part of a custom geometry as the views show
/// it (--detail full): adjust values and guides as written, handles as
/// written, connection sites and the text rectangle with literal
/// coordinates scaled like the path. Has* report which lists are present.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShownCustom {
    pub av: Vec<Adjust>,
    pub gd: Vec<Adjust>,
    pub has_av: bool,
    pub has_gd: bool,
    pub has_ah: bool,
    pub has_cxn: bool,
    pub ah: Vec<Handle>,
    /// ang, x, y
    pub cxn: Vec<[ShownRef; 3]>,
    pub rect: Option<[ShownRef; 4]>,
}

/// ShowCustom evaluates what the views show of a custom geometry besides
/// its paths, for a shape whose box is the stored extent scaled by kx, ky.
/// Literal coordinates of sites and the text rectangle are in the shape's
/// own coordinates (not a path's), so they scale by kx, ky alone; literal
/// site angles are shown in degrees.
pub fn show_custom(
    c: &CustomGeom,
    kx: f64,
    ky: f64,
) -> std::result::Result<ShownCustom, gostd::Error> {
    let mut s = ShownCustom {
        av: c.av.clone(),
        gd: c.gd.clone(),
        has_av: c.has_av,
        has_gd: c.has_gd,
        has_ah: c.has_ah,
        has_cxn: c.has_cxn,
        ah: c.ah.clone(),
        ..Default::default()
    };
    let coord = |v: &str, k: f64| -> gostd::Result<ShownRef> {
        let v = trim_space(v);
        if v.is_empty() {
            return Err(errorf!("empty coordinate"));
        }
        if let Ok(n) = strconv::parse_int(v, 10, 64) {
            if !finite(&[n as f64 * k]) {
                return Err(errorf!("coordinate {} is not finite", q(v)));
            }
            return Ok(ShownRef {
                name: String::new(),
                v: n as f64 * k,
            });
        }
        if strconv::parse_float(v, 64).is_ok() {
            return Err(errorf!("coordinate {} is not a whole number", q(v)));
        }
        Ok(ShownRef {
            name: v.to_string(),
            v: 0.0,
        })
    };
    let angle = |v: &str| -> gostd::Result<ShownRef> {
        let v = trim_space(v);
        if let Ok(n) = strconv::parse_int(v, 10, 64) {
            return Ok(ShownRef {
                name: String::new(),
                v: n as f64 / ANGLE_UNIT_F,
            });
        }
        if v.is_empty() {
            return Err(errorf!("empty angle"));
        }
        Ok(ShownRef {
            name: v.to_string(),
            v: 0.0,
        })
    };
    for (i, [ang, x, y]) in c.cxn.iter().enumerate() {
        let site =
            || -> gostd::Result<[ShownRef; 3]> { Ok([angle(ang)?, coord(x, kx)?, coord(y, ky)?]) };
        s.cxn
            .push(site().map_err(|err| errorf!(wrap err; "site {i}: {err}"))?);
    }
    if let Some([l, t, r, b]) = &c.rect {
        let rect = || -> gostd::Result<[ShownRef; 4]> {
            Ok([coord(l, kx)?, coord(t, ky)?, coord(r, kx)?, coord(b, ky)?])
        };
        s.rect = Some(rect().map_err(|err| errorf!(wrap err; "text rectangle: {err}"))?);
    }
    Ok(s)
}

/// PathCmd is one command of a parsed path in the SVG subset, absolute:
/// M (moveTo), L (lnTo), C (cubicBezTo), Q (quadBezTo) or Z (close),
/// with its points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathCmd {
    pub op: u8,
    pub pts: Vec<geom::Pt>,
}

gostd::sentinel! {
    /// ErrPathSyntax is wrapped by ParsePath for paths outside the subset.
    pub fn err_path_syntax = "path is not in the SVG path subset (M L H V C Q Z)"
}

/// ParsePath parses a path in the SVG subset M L H V C Q Z, absolute
/// (upper case) and relative (lower case), with numbers separated by
/// spaces or commas and implicit repeats (extra pairs after M are lines,
/// as in SVG). H and V become lines from the current point. Each command
/// maps to one DrawingML path command; arcs (A) are refused because
/// DrawingML's arcTo has different semantics, and so are the smooth
/// curves S and T, which have no DrawingML counterpart.
pub fn parse_path(s: &str) -> std::result::Result<Vec<PathCmd>, gostd::Error> {
    let e = err_path_syntax();
    let mut p = PathParser { s, i: 0 };
    let mut out: Vec<PathCmd> = Vec::new();
    let (mut cur, mut start) = (Pt::default(), Pt::default());
    let mut op = 0u8;
    let mut started = false;
    loop {
        p.skip();
        let Some(c) = p.at(p.i) else { break };
        if is_path_letter(c) {
            p.i += 1;
            op = c;
        } else if op == 0 {
            return Err(errorf!(wrap e; "{e}: {}: a path starts with M", q(s)));
        } else if op == b'Z' || op == b'z' {
            return Err(errorf!(wrap e; "{e}: number after Z at {}", p.i));
        }
        // op holds for repeated argument groups; a number here repeats it.
        match op {
            b'A' | b'a' => {
                return Err(
                    errorf!(wrap e; "{e}: arcs (A) are not in the subset, because DrawingML's arcTo has different semantics; approximate each arc with cubic curves (C)"),
                );
            }
            b'S' | b's' | b'T' | b't' => {
                return Err(
                    errorf!(wrap e; "{e}: smooth curves ({}) are not in the subset; give the control points with C or Q", op as char),
                );
            }
            _ => {}
        }
        if !started && op != b'M' && op != b'm' {
            return Err(errorf!(wrap e; "{e}: {}: a path starts with M", q(s)));
        }
        let rel = op >= b'a';
        let up = op & !0x20;
        let base = if rel { cur } else { Pt::default() };
        match up {
            b'Z' => {
                out.push(PathCmd {
                    op: b'Z',
                    pts: Vec::new(),
                });
                cur = start;
            }
            b'M' | b'L' => {
                let pt = p.pair()?;
                let pt = Pt {
                    x: base.x + pt.x,
                    y: base.y + pt.y,
                };
                out.push(PathCmd {
                    op: up,
                    pts: vec![pt],
                });
                if up == b'M' {
                    start = pt;
                    started = true;
                    // Further pairs are lines (SVG's implicit lineto).
                    op = if rel { b'l' } else { b'L' };
                }
                cur = pt;
            }
            b'H' | b'V' => {
                let v = p.num()?;
                match (up, rel) {
                    (b'H', true) => cur.x += v,
                    (b'H', false) => cur.x = v,
                    (_, true) => cur.y += v,
                    (_, false) => cur.y = v,
                }
                out.push(PathCmd {
                    op: b'L',
                    pts: vec![cur],
                });
            }
            b'C' | b'Q' => {
                let n = if up == b'Q' { 2 } else { 3 };
                let mut pts = Vec::with_capacity(n);
                for _ in 0..n {
                    let pt = p.pair()?;
                    cur = Pt {
                        x: base.x + pt.x,
                        y: base.y + pt.y,
                    };
                    pts.push(cur);
                }
                out.push(PathCmd { op: up, pts });
            }
            _ => {
                return Err(
                    errorf!(wrap e; "{e}: unknown command {}", q(&(op as char).to_string())),
                );
            }
        }
    }
    if out.is_empty() {
        return Err(errorf!(wrap e; "{e}: empty path"));
    }
    // Relative commands add up; a sum can overflow to infinity.
    if out
        .iter()
        .flat_map(|c| &c.pts)
        .any(|pt| pt.x.is_infinite() || pt.y.is_infinite())
    {
        return Err(errorf!(wrap e; "{e}: coordinates overflow"));
    }
    Ok(out)
}

/// isPathLetter reports whether c is an alphabetic path command letter.
pub(crate) fn is_path_letter(c: u8) -> bool {
    c.is_ascii_alphabetic() && c != b'e' && c != b'E'
}

pub(crate) struct PathParser<'a> {
    pub(crate) s: &'a str,
    pub(crate) i: usize,
}

impl PathParser<'_> {
    /// at returns the byte at j, None past the end.
    fn at(&self, j: usize) -> Option<u8> {
        self.s.as_bytes().get(j).copied()
    }

    /// skip advances past separators in the path string.
    pub(crate) fn skip(&mut self) {
        while matches!(self.at(self.i), Some(b' ' | b',' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    /// num parses the next number from the path string.
    pub(crate) fn num(&mut self) -> std::result::Result<f64, gostd::Error> {
        self.skip();
        let e = err_path_syntax();
        let digits = |j: &mut usize| {
            let from = *j;
            while matches!(self.at(*j), Some(b'0'..=b'9')) {
                *j += 1;
            }
            *j - from
        };
        let mut j = self.i;
        if matches!(self.at(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let mut n = digits(&mut j);
        if self.at(j) == Some(b'.') {
            j += 1;
            n += digits(&mut j);
        }
        if n == 0 {
            return Err(match self.at(self.i) {
                None => errorf!(wrap e; "{e}: path ends where a number is expected"),
                Some(c) => {
                    errorf!(wrap e; "{e}: expected a number at {}, found {}", self.i, q(&(c as char).to_string()))
                }
            });
        }
        if matches!(self.at(j), Some(b'e' | b'E')) {
            let mut k = j + 1;
            if matches!(self.at(k), Some(b'+' | b'-')) {
                k += 1;
            }
            if digits(&mut k) > 0 {
                j = k;
            }
        }
        let text = &self.s[self.i..j];
        match strconv::parse_float(text, 64) {
            Ok(v) if v.is_finite() => {
                self.i = j;
                Ok(v + 0.0) // -0 reads as 0, as absolute M, L, C and Q (0 + -0) already did
            }
            _ => Err(errorf!(wrap e; "{e}: bad number {}", q(text))),
        }
    }

    /// pair parses the next x,y point pair.
    pub(crate) fn pair(&mut self) -> std::result::Result<geom::Pt, gostd::Error> {
        Ok(Pt {
            x: self.num()?,
            y: self.num()?,
        })
    }
}

/// FormatPath writes parsed commands in the form the views show: absolute
/// commands separated by spaces, numbers formatted by num.
pub fn format_path(cmds: &[PathCmd], num: &mut dyn FnMut(f64) -> String) -> String {
    let mut b = String::new();
    for c in cmds {
        if !b.is_empty() {
            b.push(' ');
        }
        b.push(c.op as char);
        for v in c.pts.iter().flat_map(|p| [p.x, p.y]) {
            b.push(' ');
            b.push_str(&num(v));
        }
    }
    b
}

/// AxisScales returns how much m stretches the local x and y axes: the
/// ratio of a placed object's slide-space box to its stored extent, also
/// when an extent is zero. Custom paths, sites and text rectangles are
/// shown scaled by them.
pub fn axis_scales(m: geom::Affine) -> (f64, f64) {
    (math::hypot(m.a, m.b), math::hypot(m.c, m.d))
}
