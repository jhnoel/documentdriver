use crate::*;
use geom::Pt;
use gostd::image::{Rgba, color::RGBA, rect};
use gostd::math::{hypot, max, min, sincos, to_int};
use gostd::{Result, errorf};
use render_ttf::{Font, Point};
use std::collections::HashMap;
use std::rc::Rc;

/// MaxRasterPixels bounds the pixels Rasterise allocates (about 160 MB
/// of RGBA, and at most as much again for one fill's coverage); a
/// larger page at the scale asked is refused. A letter page fits at
/// scale 9.
pub const MAX_RASTER_PIXELS: i64 = 40000000;

/// maxImagePixels bounds the pixels of one embedded image Rasterise
/// decodes; a larger image is drawn as its outline, with a note.
const MAX_IMAGE_PIXELS: i64 = 50000000;

/// Rasterise draws the scene at scale pixels per point into a new image,
/// the counterpart in code of WriteSVG: the same items, anti-aliased
/// with non-zero fills, butt-capped round-joined strokes, images
/// resampled from their decoded pixels (PNG, JPEG and GIF), and text
/// filled from the outlines of the embedded fonts (package fonts: the
/// metric-compatible open faces of Calibri, Arial and Times, and DejaVu
/// Sans for what they lack), unhinted. Notes say what it could not
/// draw.
pub fn rasterise(s: &Scene, scale: f64) -> Result<(Rgba, Vec<String>)> {
    if !(scale > 0.0) || scale.is_infinite() {
        return Err(errorf!(
            "render: scale {} is not positive",
            gostd::fmt::v_f64(scale)
        ));
    }
    let (pw, ph) = ((s.w * scale - 1e-9).ceil(), (s.h * scale - 1e-9).ceil());
    if !(pw >= 1.0) || !(ph >= 1.0) || pw * ph > MAX_RASTER_PIXELS as f64 {
        return Err(errorf!(
            "render: a {} by {} pixel picture is out of bounds (at most {MAX_RASTER_PIXELS} pixels)",
            gostd::fmt::F(pw, 0),
            gostd::fmt::F(ph, 0)
        ));
    }
    let mut img = Rgba::new(rect(0, 0, to_int(pw), to_int(ph)));
    if !s.background.is_empty() {
        let bg = parse_hex(&s.background);
        for p in img.pix.as_chunks_mut::<4>().0 {
            p.copy_from_slice(&[bg.r, bg.g, bg.b, 255]);
        }
    }
    let mut c = Canvas {
        img,
        scale,
        acc: Vec::new(),
        glyphs: HashMap::new(),
        pic: None,
        pic_src: Err(String::new()),
    };
    let mut notes = Vec::new();
    for g in &s.groups {
        for it in &g.items {
            let n = c.item(it);
            if !n.is_empty() {
                notes.push(format!("{}: {n}", g.id));
            }
        }
    }
    Ok((c.img, notes))
}

/// canvas is an image being drawn at scale pixels per point.
struct Canvas {
    img: Rgba,
    scale: f64,
    acc: Vec<f32>,
    glyphs: HashMap<GlyphKey, GlyphShape>,
    /// The last picture read, and its pixels or the note saying why it has
    /// none.
    pic: Option<Rc<Image>>,
    pic_src: std::result::Result<gostd::image::Image, String>,
}

/// parseHex parses "#RRGGBB", black when it does not parse.
fn parse_hex(s: &str) -> RGBA {
    let digits = |hi: u8, lo: u8| Some(hex_digit(hi)? << 4 | hex_digit(lo)?);
    let parse = || match *s.as_bytes() {
        [b'#', a, b, c, d, e, f] => Some(RGBA {
            r: digits(a, b)?,
            g: digits(c, d)?,
            b: digits(e, f)?,
            a: 255,
        }),
        _ => None,
    };
    parse().unwrap_or(RGBA {
        a: 255,
        ..Default::default()
    })
}

/// hexDigit returns the value of a hexadecimal digit.
fn hex_digit(b: u8) -> Option<u8> {
    (b as char).to_digit(16).map(|d| d as u8)
}

impl Canvas {
    /// item draws one item, returning a note when it could not.
    fn item(&mut self, it: &Item) -> String {
        let mut op = it.opacity;
        if !(op > 0.0) || op > 1.0 {
            op = 1.0;
        }
        match it.kind {
            FILL_ITEM => {
                let polys = flatten(&self.to_px(&it.path), 0.2);
                self.fill(&polys, parse_hex(&it.color), op);
            }
            STROKE_ITEM => {
                let w = it.width * self.scale;
                if w > 0.0 {
                    let polys = stroke_polys(&flatten(&self.to_px(&it.path), 0.2), w);
                    self.fill(&polys, parse_hex(&it.color), op);
                }
            }
            TEXT_ITEM => return self.text(it.text.as_deref()),
            IMAGE_ITEM => return self.image(it.image.as_ref()),
            _ => {}
        }
        String::new()
    }

    /// toPx maps a path from points to pixels.
    fn to_px(&self, p: &Path) -> Path {
        let px = |pt: Pt| Pt {
            x: pt.x * self.scale,
            y: pt.y * self.scale,
        };
        Path(
            p.0.iter()
                .map(|s| Seg {
                    op: s.op,
                    p: s.p.map(px),
                })
                .collect(),
        )
    }
}

/// strokePolys returns the outline of a stroke of width w (pixels)
/// along the polylines: one quadrilateral per segment (butt caps) and a
/// disc at every inner vertex (round joins), all wound the same way so
/// that their overlaps add up rather than cancel.
fn stroke_polys(polys: &[Poly], w: f64) -> Vec<Poly> {
    let mut out = Vec::new();
    let h = w / 2.0;
    let n = to_int((w * 1.5).ceil()).clamp(8, 64);
    for pl in polys {
        let mut pts = pl.pts.clone();
        if pl.closed && !pts.is_empty() {
            pts.push(pts[0]);
        }
        for i in 1..pts.len() {
            let (a, b) = (pts[i - 1], pts[i]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l = hypot(dx, dy);
            if !(l > 1e-9) {
                continue;
            }
            let (nx, ny) = (-dy / l * h, dx / l * h);
            out.push(oriented(vec![
                Pt {
                    x: a.x + nx,
                    y: a.y + ny,
                },
                Pt {
                    x: b.x + nx,
                    y: b.y + ny,
                },
                Pt {
                    x: b.x - nx,
                    y: b.y - ny,
                },
                Pt {
                    x: a.x - nx,
                    y: a.y - ny,
                },
            ]));
            if i < pts.len() - 1 || pl.closed {
                let disc = (0..n)
                    .map(|k| {
                        let (s, c) = sincos(2.0 * std::f64::consts::PI * k as f64 / n as f64);
                        Pt {
                            x: b.x + h * c,
                            y: b.y + h * s,
                        }
                    })
                    .collect();
                out.push(oriented(disc));
            }
        }
    }
    out
}

/// oriented returns the closed polyline of pts, wound with positive
/// signed area.
fn oriented(mut pts: Vec<Pt>) -> Poly {
    let mut a = 0.0;
    for i in 0..pts.len() {
        let (q, r) = (pts[i], pts[(i + 1) % pts.len()]);
        a += q.x * r.y - r.x * q.y;
    }
    if a < 0.0 {
        pts.reverse();
    }
    Poly { pts, closed: true }
}

impl Canvas {
    /// fill paints the area of polys (pixels, every one closed; non-zero
    /// winding, coverage clamped to one) in col at opacity op, with
    /// anti-aliased edges from signed-area accumulation.
    fn fill(&mut self, polys: &[Poly], col: RGBA, op: f64) {
        let b = self.img.bounds();
        let (mut x0, mut y0, mut x1, mut y1) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in polys.iter().flat_map(|pl| &pl.pts) {
            if p.x.is_nan() || p.y.is_nan() {
                return;
            }
            (x0, y0) = (min(x0, p.x), min(y0, p.y));
            (x1, y1) = (max(x1, p.x), max(y1, p.y));
        }
        let bx0 = to_int(max(x0.floor(), 0.0));
        let by0 = to_int(max(y0.floor(), 0.0));
        let bx1 = to_int(min(x1.ceil(), b.dx() as f64));
        let by1 = to_int(min(y1.ceil(), b.dy() as f64));
        if bx1 <= bx0 || by1 <= by0 || bx0 < 0 || by0 < 0 {
            return;
        }
        let (w, h) = ((bx1 - bx0 + 2) as usize, (by1 - by0) as usize);
        self.acc.clear();
        self.acc.resize(w * h, 0.0);
        let (ox, oy) = (bx0 as f64, by0 as f64);
        for pl in polys {
            let m = pl.pts.len();
            for i in 0..m {
                let (a, e) = (pl.pts[i], pl.pts[(i + 1) % m]);
                acc_line(&mut self.acc, w, h, a.x - ox, a.y - oy, e.x - ox, e.y - oy);
            }
        }
        let stride = self.img.stride as usize;
        let rows = self.img.pix.chunks_exact_mut(stride).skip(by0 as usize);
        for (row, pix) in self.acc.chunks_exact(w).zip(rows) {
            let mut sum = 0f32;
            for (v, p) in row[..w - 2]
                .iter()
                .zip(pix.as_chunks_mut::<4>().0.iter_mut().skip(bx0 as usize))
            {
                sum += v;
                let mut cov = sum as f64;
                if cov < 0.0 {
                    cov = -cov;
                }
                if cov > 1.0 {
                    cov = 1.0;
                }
                if cov < 1.0 / 512.0 {
                    continue;
                }
                blend(p, col, cov * op);
            }
        }
    }
}

/// blend composites col at alpha a over the pixel p (RGBA bytes).
fn blend(p: &mut [u8], col: RGBA, a: f64) {
    let ia = 1.0 - a;
    for (p, c) in p.iter_mut().zip([col.r, col.g, col.b, 255]) {
        *p = (c as f64 * a + *p as f64 * ia + 0.5) as u8;
    }
}

/// accLine accumulates the signed area one edge from (x0, y0) to
/// (x1, y1) adds to each cell of a w by h grid (the font-rs method: a
/// prefix sum along each row gives the winding coverage). x is clamped
/// to the grid, which keeps the winding of the rows it crosses; rows
/// outside the grid are skipped.
fn acc_line(
    acc: &mut [f32],
    w: usize,
    h: usize,
    mut x0: f64,
    mut y0: f64,
    mut x1: f64,
    mut y1: f64,
) {
    if y0 == y1 {
        return;
    }
    let mut dir = 1.0;
    if y0 > y1 {
        dir = -1.0;
        (x0, y0, x1, y1) = (x1, y1, x0, y0);
    }
    let clamp_x = |x: f64| min(max(x, 0.0), (w - 2) as f64);
    let dxdy = (x1 - x0) / (y1 - y0);
    let ys = max(y0, 0.0);
    let ye = min(y1, h as f64);
    if ys >= ye {
        return;
    }
    let mut x = x0 + dxdy * (ys - y0);
    for (yi, line) in acc
        .chunks_exact_mut(w)
        .enumerate()
        .skip(ys.floor() as usize)
    {
        if yi as f64 >= ye {
            break;
        }
        let top = max(yi as f64, ys);
        let bot = min((yi + 1) as f64, ye);
        let dy = bot - top;
        if dy <= 0.0 {
            continue;
        }
        let xn = x + dxdy * dy;
        let d = (dy * dir) as f32;
        let (mut xa, mut xb) = (clamp_x(x), clamp_x(xn));
        if xa.is_nan() || xb.is_nan() {
            return;
        }
        if xa > xb {
            (xa, xb) = (xb, xa);
        }
        let x0f = xa.floor();
        let x0i = x0f as usize;
        let x1i = xb.ceil() as usize;
        if x1i <= x0i + 1 {
            let xm = (0.5 * (xa + xb) - x0f) as f32;
            line[x0i] += d - d * xm;
            line[x0i + 1] += d * xm;
        } else {
            let s = 1.0 / (xb - xa);
            let fa = xa - x0f;
            let a0 = 0.5 * s * (1.0 - fa) * (1.0 - fa);
            let fb = xb - x1i as f64 + 1.0;
            let am = 0.5 * s * fb * fb;
            line[x0i] += d * a0 as f32;
            if x1i == x0i + 2 {
                line[x0i + 1] += d * (1.0 - a0 - am) as f32;
            } else {
                let a1 = s * (1.5 - fa);
                line[x0i + 1] += d * (a1 - a0) as f32;
                for v in &mut line[x0i + 2..x1i - 1] {
                    *v += d * s as f32;
                }
                let a2 = a1 + (x1i - x0i - 3) as f64 * s;
                line[x1i - 1] += d * (1.0 - a2 - am) as f32;
            }
            line[x1i] += d * am as f32;
        }
        x = xn;
    }
}

/// glyphKey names one glyph of one embedded font.
#[derive(PartialEq, Eq, Hash)]
struct GlyphKey {
    font: *const Font<'static>,
    glyph: i64,
}

/// glyphShape is a glyph's outline in design units and the box of its
/// points, control points included.
struct GlyphShape {
    path: Path,
    lo: Pt,
    hi: Pt,
}

/// newGlyphShape returns p with the box of its points.
fn new_glyph_shape(path: Path) -> GlyphShape {
    let mut lo = Pt {
        x: f64::INFINITY,
        y: f64::INFINITY,
    };
    let mut hi = Pt {
        x: f64::NEG_INFINITY,
        y: f64::NEG_INFINITY,
    };
    for s in &path.0 {
        let n = match s.op {
            b'C' => 3,
            b'Z' => 0,
            _ => 1,
        };
        for q in &s.p[..n] {
            (lo.x, lo.y) = (min(lo.x, q.x), min(lo.y, q.y));
            (hi.x, hi.y) = (max(hi.x, q.x), max(hi.y, q.y));
        }
    }
    GlyphShape { path, lo, hi }
}

impl GlyphShape {
    /// farOff reports whether the glyph placed by m (design units to pixels)
    /// lies wholly beyond a picture of w by h pixels by more than the
    /// picture's own width or height, where nothing of it can show. A glyph
    /// nearer than that is kept, so that text crossing an edge is summed
    /// exactly as a whole; so is one at a place that is not finite.
    fn far_off(&self, m: geom::Affine, w: f64, h: f64) -> bool {
        let (mut x0, mut y0, mut x1, mut y1) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        let (lo, hi) = (self.lo, self.hi);
        for (x, y) in [(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)] {
            let p = m.apply(Pt { x, y });
            (x0, y0) = (min(x0, p.x), min(y0, p.y));
            (x1, y1) = (max(x1, p.x), max(y1, p.y));
        }
        if !(x1 - x0 < f64::INFINITY) || !(y1 - y0 < f64::INFINITY) {
            return false;
        }
        x1 < -w || x0 > 2.0 * w || y1 < -h || y0 > 2.0 * h
    }
}

impl Canvas {
    /// text fills a text line's glyph outlines (glyphFor: each run's face,
    /// weight and slant, falling back by coverage), each at its advance,
    /// and returns a note naming the characters no embedded font has,
    /// which are left out.
    fn text(&mut self, t: Option<&TextLine>) -> String {
        let Some(t) = t else { return String::new() };
        let starts = span_starts(t);
        let to_px = t.frame.then(geom::scale(self.scale, self.scale));
        let mut missing: Vec<char> = Vec::new();
        for (sp, &start) in t.spans.iter().zip(&starts) {
            let mut x = start;
            let col = parse_hex(&sp.color);
            let class = face_class(&sp.family);
            let mut polys = Vec::new();
            for r in sp.text.chars() {
                if r == '\t' {
                    x += rune_width(&sp.family, sp.bold, sp.italic, r) * sp.size;
                    continue;
                }
                let Some((f, g)) = glyph_for(class, sp.bold, sp.italic, r) else {
                    if !gostd::unicode::is_space(r) && !missing.contains(&r) && missing.len() < 16 {
                        missing.push(r);
                    }
                    continue;
                };
                let k = 1.0 / f.units_per_em() as f64 * sp.size;
                let m = geom::Affine {
                    a: k,
                    d: -k,
                    e: x,
                    f: t.y,
                    ..Default::default()
                }
                .then(to_px);
                polys.extend(self.glyph(f, g, m));
                x += f.advance(g) as f64 * k;
            }
            self.fill(&polys, col, 1.0);
        }
        if missing.is_empty() {
            return String::new();
        }
        let mut b = String::from("text: no embedded font has");
        for r in missing {
            b += &format!(" {}", gostd::fmt::U(r));
        }
        b + " (left out)"
    }

    /// glyph returns the outline of glyph g of f placed by m (design units to
    /// pixels) as flattened polygons, decoding each glyph once per canvas;
    /// none for a glyph farOff the picture.
    fn glyph(&mut self, f: &'static Font<'static>, g: i64, m: geom::Affine) -> Vec<Poly> {
        let b = self.img.bounds();
        let shape = self
            .glyphs
            .entry(GlyphKey { font: f, glyph: g })
            .or_insert_with(|| {
                new_glyph_shape(f.outline(g).map(|cs| contour_path(&cs)).unwrap_or_default())
            });
        if shape.path.0.is_empty() || shape.far_off(m, b.dx() as f64, b.dy() as f64) {
            return Vec::new();
        }
        let placed = Path(
            shape
                .path
                .0
                .iter()
                .map(|s| Seg {
                    op: s.op,
                    p: s.p.map(|p| m.apply(p)),
                })
                .collect(),
        );
        flatten(&placed, 0.1)
    }
}

/// decodePicture decodes im, or returns a note saying why it cannot.
fn decode_picture(im: &Image) -> std::result::Result<gostd::image::Image, String> {
    let Ok((cfg, _)) = gostd::image::decode_config(&im.data) else {
        return Err(format!(
            "picture of type {} not drawn (not PNG, JPEG or GIF)",
            im.type_
        ));
    };
    if cfg.width <= 0 || cfg.height <= 0 || cfg.width.saturating_mul(cfg.height) > MAX_IMAGE_PIXELS
    {
        return Err("picture too large to draw".to_string());
    }
    if crate::jpegscans::too_many_scans(&im.data) {
        return Err("picture not drawn: too many JPEG scans".to_string());
    }
    match gostd::image::decode(&im.data) {
        Ok((src, _)) => Ok(src),
        Err(err) => Err(format!("picture not drawn: {err}")),
    }
}

/// contourPath converts TrueType contours (quadratic, with implied
/// on-curve points between two control points) to a closed path in
/// design units, each quadratic as the equal cubic.
fn contour_path(cs: &[render_ttf::Contour]) -> Path {
    let mut p = Path::default();
    let pt = |q: Point| Pt { x: q.x, y: q.y };
    let mid = |a: Point, b: Point| Point {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
        on: true,
    };
    for c in cs {
        let n = c.len();
        if n == 0 {
            continue;
        }
        // Start at an on-curve point (or the midpoint of the first two
        // control points).
        let (first, start) = match c.iter().position(|q| q.on) {
            Some(i) => (i, c[i]),
            None => (0, mid(c[0], c[1 % n])),
        };
        p = p.move_to(pt(start));
        let mut cur = start;
        let mut ctrl: Option<Point> = None;
        for i in 1..=n {
            let q = c[(first + i) % n];
            match ctrl {
                None if q.on => {
                    p = p.line_to(pt(q));
                    cur = q;
                }
                Some(k) if q.on => {
                    p = quad_to(p, cur, k, q);
                    (cur, ctrl) = (q, None);
                }
                None => ctrl = Some(q),
                Some(k) => {
                    let m = mid(k, q);
                    p = quad_to(p, cur, k, m);
                    (cur, ctrl) = (m, Some(q));
                }
            }
        }
        if let Some(k) = ctrl {
            p = quad_to(p, cur, k, start);
        }
        p = p.close();
    }
    p
}

/// quadTo appends the quadratic from a through control q to b, as the
/// equal cubic.
fn quad_to(p: Path, a: Point, q: Point, b: Point) -> Path {
    let c1 = Pt {
        x: a.x + 2.0 * (q.x - a.x) / 3.0,
        y: a.y + 2.0 * (q.y - a.y) / 3.0,
    };
    let c2 = Pt {
        x: b.x + 2.0 * (q.x - b.x) / 3.0,
        y: b.y + 2.0 * (q.y - b.y) / 3.0,
    };
    p.cubic_to(c1, c2, Pt { x: b.x, y: b.y })
}

impl Canvas {
    /// picture reads im's pixels into pic_src, or a note saying why it has
    /// none. It keeps the last picture, so one that many shapes show is
    /// decoded once.
    fn picture(&mut self, im: &Rc<Image>) {
        let same = |p: &Rc<Image>| p.type_ == im.type_ && p.data == im.data;
        if !self.pic.as_ref().is_some_and(same) {
            self.pic_src = Err(String::new()); // free the last one before decoding
            self.pic = Some(im.clone());
            self.pic_src = decode_picture(im);
        }
    }

    /// image draws an image item by sampling the decoded pixels at each
    /// covered pixel's centre (nearest neighbour), returning a note when
    /// it cannot decode it.
    fn image(&mut self, im: Option<&Rc<Image>>) -> String {
        let Some(im) = im else { return String::new() };
        self.picture(im);
        let src = match &self.pic_src {
            Ok(src) => src,
            Err(note) => return note.clone(),
        };
        let to_px = im.frame.then(geom::scale(self.scale, self.scale));
        let Some(inv) = to_px.invert() else {
            return String::new();
        };
        let crop = im.shown();
        let sb = src.bounds();
        let b = self.img.bounds();
        let (mut x0, mut y0, mut x1, mut y1) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let p = to_px.apply(Pt { x, y });
            (x0, y0) = (min(x0, p.x), min(y0, p.y));
            (x1, y1) = (max(x1, p.x), max(y1, p.y));
        }
        for py in to_int(y0.floor()).max(b.min.y)..to_int(y1.ceil()).min(b.max.y) {
            for px in to_int(x0.floor()).max(b.min.x)..to_int(x1.ceil()).min(b.max.x) {
                let u = inv.apply(Pt {
                    x: px as f64 + 0.5,
                    y: py as f64 + 0.5,
                });
                if u.x < 0.0 || u.x >= 1.0 || u.y < 0.0 || u.y >= 1.0 {
                    continue;
                }
                let sx = sb
                    .min
                    .x
                    .wrapping_add(to_int(((crop[0] + u.x * crop[2]) * sb.dx() as f64).floor()));
                let sy = sb
                    .min
                    .y
                    .wrapping_add(to_int(((crop[1] + u.y * crop[3]) * sb.dy() as f64).floor()));
                if sx < sb.min.x || sx >= sb.max.x || sy < sb.min.y || sy >= sb.max.y {
                    continue;
                }
                let n = src.at(sx, sy).to_nrgba();
                if n.a == 0 {
                    continue;
                }
                let at = (py * self.img.stride + px * 4) as usize;
                let col = RGBA {
                    r: n.r,
                    g: n.g,
                    b: n.b,
                    a: 255,
                };
                blend(&mut self.img.pix[at..at + 4], col, n.a as f64 / 255.0);
            }
        }
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The canvas a test draws on, w by h pixels at scale 1.
    fn canvas(w: i64, h: i64) -> Canvas {
        Canvas {
            img: Rgba::new(rect(0, 0, w, h)),
            scale: 1.0,
            acc: Vec::new(),
            glyphs: HashMap::new(),
            pic: None,
            pic_src: Err(String::new()),
        }
    }

    /// A crop that starts before the image leaves room there: one pixel of
    /// image in the middle of a frame twice its size.
    #[test]
    fn crop_beside_the_image() {
        let mut one = Rgba::new(rect(0, 0, 1, 1));
        one.pix.copy_from_slice(&[0, 128, 0, 255]);
        let picture = Rc::new(Image {
            frame: geom::scale(8.0, 8.0),
            type_: "image/png".into(),
            data: Rc::new(gostd::image::png::encode(&one).unwrap()),
            crop: [-0.5, -0.5, 2.0, 2.0],
        });
        let mut c = canvas(8, 8);
        assert_eq!(c.image(Some(&picture)), "");
        let drawn = |x: i64, y: i64| c.img.pix[(y * c.img.stride + x * 4) as usize + 3] != 0;
        let columns: Vec<i64> = (0..8).filter(|&x| drawn(x, 4)).collect();
        let rows: Vec<i64> = (0..8).filter(|&y| drawn(4, y)).collect();
        assert_eq!((columns, rows), (vec![2, 3, 4, 5], vec![2, 3, 4, 5]));
    }

    /// Text far off the page on any side changes no pixel and its glyphs
    /// give no outline, while a glyph just past an edge still does.
    #[test]
    fn far_text() {
        let line = |x, y| Item {
            kind: TEXT_ITEM,
            text: Some(Rc::new(TextLine {
                frame: geom::identity(),
                x,
                y,
                anchor: "start".into(),
                spans: vec![Span {
                    text: "Vag".into(),
                    family: "Arial".into(),
                    size: 20.0,
                    color: "#000000".into(),
                    ..Default::default()
                }],
            })),
            ..Default::default()
        };
        let draw = |items: &[Item]| {
            let mut c = canvas(40, 30);
            for it in items {
                assert_eq!(c.item(it), "");
            }
            c.img.pix
        };
        let want = draw(&[line(-5.0, 20.0)]);
        assert!(want != draw(&[]));
        let got = draw(&[
            line(1e6, 20.0),
            line(-1e6, 20.0),
            line(-5.0, 20.0),
            line(4.0, 1e6),
            line(4.0, -1e6),
        ]);
        assert!(got == want);
        let mut c = canvas(40, 30);
        let (f, g) = glyph_for(face_class("Arial"), false, false, 'V').unwrap();
        for (x, y, kept) in [
            (4.0, 20.0, true),
            (45.0, 20.0, true),
            (-25.0, 20.0, true),
            (90.0, 20.0, false),
            (-70.0, 20.0, false),
            (4.0, 90.0, false),
            (4.0, -40.0, false),
        ] {
            let m = geom::Affine {
                a: 0.01,
                d: -0.01,
                e: x,
                f: y,
                ..Default::default()
            };
            assert_eq!(!c.glyph(f, g, m).is_empty(), kept, "{x} {y}");
        }
    }

    /// Pictures drawn in turn each show their own pixels, and the last one,
    /// or the note it gave, is reused for the same bytes and dropped for
    /// others.
    #[test]
    fn picture_kept() {
        let dot = |v: u8| {
            let mut m = Rgba::new(rect(0, 0, 1, 1));
            m.pix.copy_from_slice(&[v, v, v, 255]);
            gostd::image::png::encode(&m).unwrap()
        };
        let mut c = canvas(4, 1);
        for (i, (data, note, want, kept)) in [
            (dot(50), "", 50, false),
            (dot(50), "", 50, true),
            (dot(90), "", 90, false),
            (
                Vec::new(),
                "picture of type image/png not drawn (not PNG, JPEG or GIF)",
                0,
                false,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let last = c.pic.clone();
            let im = Rc::new(Image {
                frame: geom::Affine {
                    a: 1.0,
                    d: 1.0,
                    e: i as f64,
                    ..Default::default()
                },
                type_: "image/png".into(),
                data: data.into(),
                ..Default::default()
            });
            assert_eq!(c.image(Some(&im)), note);
            assert_eq!(c.img.at(i as i64, 0).r, want, "{i}");
            let same = last.is_some_and(|l| Rc::ptr_eq(&l, c.pic.as_ref().unwrap()));
            assert_eq!(same, kept, "{i}");
        }
    }
}
