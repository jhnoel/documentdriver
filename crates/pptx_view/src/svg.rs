use crate::*;
use gostd::unicode::utf8::lossy;
use pptx_model::Object;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// svgw accumulates SVG output.
#[derive(Clone, Default)]
pub(crate) struct Svgw {
    /// err is the first failure to read what an object shows.
    err: Option<gostd::Error>,
    pub(crate) b: String,
    pub(crate) o: Options,
    pub(crate) arrows: std::collections::BTreeMap<String, Rc<pptx_derive::Arrow>>,
}

/// esc escapes s for an attribute value, writing tab, newline and carriage
/// return as character references so that attribute-value normalisation
/// keeps them.
pub(crate) fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '\t' => out += "&#9;",
            '\n' => out += "&#10;",
            '\r' => out += "&#13;",
            c => out.push(c),
        }
    }
    out
}

/// escText escapes s for character data, keeping carriage returns, which
/// XML parsers otherwise fold into newlines.
pub(crate) fn esc_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '\r' => out += "&#13;",
            c => out.push(c),
        }
    }
    out
}

impl Svgw {
    /// attr writes name="value" with the value escaped.
    pub(crate) fn attr(&mut self, name: &str, value: &str) {
        self.b += " ";
        self.b += name;
        self.b += "=\"";
        self.b += &esc(value);
        self.b += "\"";
    }

    /// num_attr writes a length in the selected units.
    pub(crate) fn num_attr(&mut self, name: &str, emu: f64) {
        let v = self.o.num(emu);
        self.attr(name, &v);
    }

    /// pt_str shows a point as two lengths joined by sep.
    fn pt_str(&self, p: geom::Pt, sep: &str) -> String {
        format!("{}{sep}{}", self.o.num(p.x), self.o.num(p.y))
    }

    /// box_str shows a box as "x y w h".
    fn box_str(&self, b: &geom::GeomBox) -> String {
        self.nums(&[b.x, b.y, b.w, b.h])
    }

    /// flip_attr writes the flips of a box, if any.
    fn flip_attr(&mut self, b: &geom::GeomBox) {
        let f = flip_name(b);
        if !f.is_empty() {
            self.attr("data-flip", f);
        }
    }

    /// box_attrs writes a box, its rotation and its flips as data attributes.
    fn box_attrs(&mut self, b: &geom::GeomBox) {
        self.attr("data-box", &self.box_str(b));
        if b.rot != 0.0 {
            self.attr("data-rot", &rot(b.rot));
        }
        self.flip_attr(b);
    }

    /// jsonAttr writes a data attribute holding JSON.
    pub(crate) fn json_attr(&mut self, name: &str, v: Val) {
        let b = marshal(&v).unwrap_or_default();
        self.attr(name, &lossy(&b));
    }
}

/// emit writes the shown children of the object parent ("" for the top
/// level), each with its own children.
fn emit(w: &mut Svgw, children: &HashMap<&str, Vec<&Rc<Object>>>, parent: &str) {
    for ob in children.get(parent).into_iter().flatten() {
        w.object(ob, parent, &mut |w| emit(w, children, &ob.id));
    }
}

/// SVG renders the slide as the SVG view: the same objects, ids and values
/// as the JSON view. Coordinates are in the selected units; scheme colours
/// are CSS variables on :root.
pub fn svg(s: &pptx_model::Slide, o: &Options) -> gostd::Result<Vec<u8>> {
    let o = &Options {
        slide: s.name.clone(),
        ..o.clone()
    };
    let sel = selected(s, o);
    let in_sel: HashSet<&str> = sel.iter().map(|ob| ob.id.as_str()).collect();
    let objects = get(&s.objects);
    let by_id: HashMap<&str, &Rc<Object>> = objects.iter().map(|ob| (ob.id.as_str(), ob)).collect();
    // shown_parent is the nearest selected ancestor.
    let shown_parent = |ob: &Object| {
        let mut p = by_id.get(ob.parent.as_str());
        while let Some(ob) = p {
            if in_sel.contains(ob.id.as_str()) {
                return ob.id.as_str();
            }
            if ob.parent.is_empty() {
                break;
            }
            p = by_id.get(ob.parent.as_str());
        }
        ""
    };
    // The children of each shown object, the top level's under "".
    let mut children: HashMap<&str, Vec<&Rc<Object>>> = HashMap::new();
    for ob in &sel {
        children.entry(shown_parent(ob)).or_default().push(ob);
    }
    let mut body = Svgw {
        o: o.clone(),
        ..Default::default()
    };
    emit(&mut body, &children, "");
    if let Some(err) = body.err.take() {
        return Err(err);
    }

    let mut w = Svgw {
        o: o.clone(),
        ..Default::default()
    };
    w.b += "<svg xmlns=\"http://www.w3.org/2000/svg\"";
    if !o.base.is_empty() {
        w.attr("data-base", &o.base);
    }
    w.attr("data-slide", &s.name);
    w.attr("data-units", o.unit_name());
    if !slide_omits(s, "size") {
        w.attr("viewBox", &format!("0 0 {} {}", o.num(s.w), o.num(s.h)));
    }
    w.json_attr("data-hazards", hazards(s, o).into());
    w.json_attr("data-notes", notes(s).into());
    w.b += ">\n";
    let mut css = Vec::new();
    for (k, v) in &get(&s.colors) {
        css.push(format!("--{k}: {v}"));
    }
    for (k, v) in &get(&s.fonts) {
        css.push(format!(
            "--{}: {}",
            k.strip_prefix('+').unwrap_or(k),
            htmlx::quote_name(v)
        ));
    }
    w.b += &format!(
        "  <style>:root {{ {} }}</style>\n",
        esc_text(&css.join("; "))
    );
    if !body.arrows.is_empty() {
        w.b += "  <defs>\n";
        for (k, a) in &body.arrows {
            w.marker(k, a);
        }
        w.b += "  </defs>\n";
    }
    w.b += &body.b;
    w.b += "</svg>\n";
    Ok(w.b.into_bytes())
}

impl Svgw {
    /// marker writes an arrowhead marker definition. The shapes are
    /// approximate; the marker id carries the arrow as written.
    pub(crate) fn marker(&mut self, id: &str, a: &pptx_derive::Arrow) {
        self.b += "    <marker";
        self.attr("id", id);
        self.b += " viewBox=\"0 0 10 10\" refX=\"5\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto-start-reverse\">";
        self.b += match a.type_.as_str() {
            "oval" => "<circle cx=\"5\" cy=\"5\" r=\"4\"/>",
            "diamond" => "<path d=\"M 5 0 L 10 5 L 5 10 L 0 5 Z\"/>",
            "arrow" => "<path d=\"M 0 0 L 10 5 L 0 10\" fill=\"none\" stroke=\"black\"/>",
            "stealth" => "<path d=\"M 0 0 L 10 5 L 0 10 L 3 5 Z\"/>",
            _ => "<path d=\"M 0 0 L 10 5 L 0 10 Z\"/>",
        };
        self.b += "</marker>\n";
    }
}

/// markerID names a marker for an arrow: the type, plus -w-len when
/// written ("triangle", "triangle-sm-lg"; a missing part is "x").
pub(crate) fn marker_id(a: &pptx_derive::Arrow) -> String {
    if a.w.is_empty() && a.len.is_empty() {
        return a.type_.clone();
    }
    let or_x = |s: &str| {
        if s.is_empty() {
            "x".to_string()
        } else {
            s.to_string()
        }
    };
    format!("{}-{}-{}", a.type_, or_x(&a.w), or_x(&a.len))
}

/// paint returns the SVG paint for a colour and, when the CSS value does
/// not carry the colour as written, the data attribute value that does.
pub(crate) fn paint(c: &pptx_derive::ShownColor) -> (String, String) {
    let col = &c.color;
    if col.mods.is_empty() {
        let shown = match col.kind.as_str() {
            "scheme" => htmlx::var_ref(&col.val),
            "srgb" => Some(format!("#{}", col.val)),
            _ => None,
        };
        if let Some(v) = shown {
            return (v, String::new());
        }
    }
    let v = if c.hex.is_empty() { "none" } else { &c.hex };
    (v.to_string(), pptx_model::color_string(Some(c)))
}

impl Svgw {
    /// fillAttrs writes fill attributes for an object's geometry element.
    pub(crate) fn fill_attrs(&mut self, f: Option<&pptx_derive::Fill>) {
        let Some(f) = f else {
            self.attr("fill", "none");
            self.attr("data-fill", "?");
            return;
        };
        match (f.type_.as_str(), &f.color) {
            ("none", _) => self.attr("fill", "none"),
            ("solid", Some(c)) => {
                let (v, d) = paint(c);
                self.attr("fill", &v);
                if !d.is_empty() {
                    self.attr("data-fill", &d);
                }
                if c.alpha < 1.0 {
                    self.attr("fill-opacity", &pptx_derive::format_num(c.alpha));
                }
            }
            _ => {
                self.attr("fill", "none");
                self.attr("data-fill", &cli::snake(&f.type_));
                if self.o.full() && !f.xml.is_empty() {
                    self.attr("data-fill-xml", &f.xml);
                }
            }
        }
    }

    /// strokeAttrs writes outline attributes.
    pub(crate) fn stroke_attrs(&mut self, l: Option<&pptx_derive::Line>) {
        let Some(l) = l else {
            self.attr("stroke", "none");
            self.attr("data-stroke", "?");
            return;
        };
        if l.none {
            self.attr("stroke", "none");
            return;
        }
        if let Some(c) = &l.color {
            let (v, d) = paint(c);
            self.attr("stroke", &v);
            if !d.is_empty() {
                self.attr("data-stroke", &d);
            }
        } else if !l.fill_xml.is_empty() {
            self.attr("stroke", "none");
            self.attr(
                "data-stroke",
                &cli::snake(&pptx_show::fill_type(&l.fill_xml)),
            );
            if self.o.full() {
                self.attr("data-stroke-xml", &l.fill_xml);
            }
        } else {
            self.attr("stroke", "none");
            self.attr("data-stroke", "?");
        }
        if let Some(w) = l.w {
            self.num_attr("stroke-width", w);
        }
        if !l.dash.is_empty() {
            self.attr("data-dash", &pptx_show::token(pptx_show::DASH, &l.dash));
            if l.dash != "solid" {
                self.attr("stroke-dasharray", "4 2");
            }
        }
        if !l.cap.is_empty() {
            let linecap = match l.cap.as_str() {
                "rnd" => "round",
                "sq" => "square",
                "flat" => "butt",
                _ => "",
            };
            self.attr("stroke-linecap", linecap);
            self.attr("data-cap", &pptx_show::token(pptx_show::CAP, &l.cap));
        }
        for (a, marker, data) in [
            (&l.head, "marker-start", "data-begin"),
            (&l.tail, "marker-end", "data-end"),
        ] {
            let Some(a) = a else {
                continue;
            };
            let id = marker_id(a);
            self.arrows.insert(id.clone(), a.clone());
            if a.type_ != "none" {
                self.attr(marker, &format!("url(#{id})"));
            }
            self.attr(data, &data_value(&pptx_show::arrow(a)));
        }
    }

    /// common writes the data attributes every object element carries.
    pub(crate) fn common(&mut self, ob: &Object, nest_parent: &str) {
        self.attr("id", &self.o.addr(&ob.id));
        self.attr("data-kind", &ob.kind);
        for (name, v) in [
            ("data-type", &cli::snake(&ob.type_)),
            ("data-name", &ob.name),
            ("data-descr", &ob.descr),
            ("data-title", &ob.title),
        ] {
            if !v.is_empty() {
                self.attr(name, v);
            }
        }
        if ob.parent != nest_parent {
            self.attr("data-parent", &self.o.addr(&ob.parent));
        }
        if ob.hidden {
            self.attr("data-hidden", "1");
            self.attr("visibility", "hidden");
        }
        if ob.tx_box {
            self.attr("data-tx-box", "1");
        }
        if let Some(ph) = &ob.ph {
            self.attr("data-ph", &format!("{}:{}", cli::snake(&ph.type_), ph.idx));
        }
        if let Some(g) = get(&ob.geom).as_deref() {
            self.attr("data-geom", &geom_name(g));
            if !g.adj.is_empty() {
                let parts: Vec<String> = g
                    .adj
                    .iter()
                    .map(|a| format!("{}={}", a.name, adj_value(&a.fmla)))
                    .collect();
                self.attr("data-adj", &parts.join(";"));
            }
        }
        if let Some(c) = get(&ob.conn).as_deref() {
            if let Some(g) = &c.start {
                self.attr("data-from-glue", &glue_string(g));
            }
            if let Some(g) = &c.end {
                self.attr("data-to-glue", &glue_string(g));
            }
            for (name, g) in [("data-from-side", &c.start), ("data-to-side", &c.end)] {
                if let Some(side) = glue_side(g.as_deref()) {
                    self.attr(name, side);
                }
            }
            let first = get(&c.first);
            if !first.is_empty() && first != "?" {
                self.attr("data-first", &first);
            }
        }
        let image = get(&ob.image);
        if !image.is_empty() {
            self.attr("data-image", &image);
        }
        if let Some(p) = get(&ob.pic).as_deref()
            && let Err(err) = self.picture_attrs(p)
        {
            self.err.get_or_insert(err);
        }
        if let Some(t) = get(&ob.table).as_deref() {
            if let Some(cols) = &t.cols {
                self.attr("data-cols", &self.nums(cols));
            }
            if let Some(rows) = &t.rows {
                self.attr("data-rows", &self.nums(rows));
            }
        }
        if self.o.full() {
            self.attr("data-z", &ob.z.to_string());
            if let Some(org) = origins(ob) {
                self.json_attr("data-origins", org.into());
            }
            if let Some(p) = props(ob) {
                self.json_attr("data-props", p.into());
            }
            let omitted = omissions(&get(&ob.omitted));
            if !omitted.is_empty() {
                self.json_attr("data-omitted", omitted.into());
            }
        }
    }

    /// pictureAttrs writes a picture's facts beyond its image part as data
    /// attributes, in the JSON view's values: data-svg, data-media and
    /// data-svg-media (JSON), data-crop and data-fill-rect (JSON, in
    /// percent), data-fit and data-locks (JSON).
    pub(crate) fn picture_attrs(&mut self, p: &pptx_model::PicProps) -> gostd::Result<()> {
        if !p.svg.is_empty() {
            self.attr("data-svg", &p.svg);
        }
        for (name, m) in [("data-media", &p.media), ("data-svg-media", &p.svg_media)] {
            if let Some(m) = m {
                self.attr(
                    name,
                    &lossy(&pptx_show::media(&m.type_, &m.sha256()?, &m.media)),
                );
            }
        }
        let rect = |r: &[i64; 4]| lossy(&pptx_show::rect(*r));
        if let Some(f) = &p.fill {
            if let Some(r) = &f.crop {
                self.attr("data-crop", &rect(r));
            }
            if !f.fit.is_empty() {
                self.attr("data-fit", &f.fit);
            }
            if let Some(r) = &f.fill_rect {
                self.attr("data-fill-rect", &rect(r));
            }
        }
        let l = pptx_show::locks(&p.locks);
        if !l.is_empty() {
            self.attr("data-locks", &lossy(&l));
        }
        Ok(())
    }

    /// pictureImage draws a picture's image: a nested svg whose viewport is
    /// the box (inset by the stretch's fill rectangle) and whose viewBox is
    /// the cropped part of the image in fractions of the image, holding the
    /// image stretched over the unit square, so the crop clips it. Rotation
    /// and flips go on an enclosing g. A tiled fill is drawn stretched;
    /// data-fit is authoritative.
    pub(crate) fn picture_image(&mut self, ob: &Object, b: &geom::GeomBox) {
        let (mut x, mut y, mut bw, mut bh) = (b.x, b.y, b.w, b.h);
        let (mut vx, mut vy, mut vw, mut vh) = (0.0, 0.0, 1.0, 1.0);
        let sum = |r: &[i64; 4], i: usize| r[i].wrapping_add(r[i + 2]) as f64;
        if let Some(f) = get(&ob.pic).as_ref().and_then(|p| p.fill.clone()) {
            if let Some(r) = &f.fill_rect {
                x += bw * r[0] as f64 / 100000.0;
                y += bh * r[1] as f64 / 100000.0;
                bw *= 1.0 - sum(r, 0) / 100000.0;
                bh *= 1.0 - sum(r, 1) / 100000.0;
            }
            if let Some(c) = &f.crop
                && sum(c, 0) < 100000.0
                && sum(c, 1) < 100000.0
            {
                (vx, vy) = (c[0] as f64 / 100000.0, c[1] as f64 / 100000.0);
                (vw, vh) = (1.0 - sum(c, 0) / 100000.0, 1.0 - sum(c, 1) / 100000.0);
            }
        }
        let frac = |f: f64| gostd::strconv::format_float(f, 'g', 6, 64);
        self.b += "    <g";
        self.transform(b, true);
        self.b += "><svg";
        self.num_attr("x", x);
        self.num_attr("y", y);
        self.num_attr("width", gostd::math::greatest(bw, 0.0));
        self.num_attr("height", gostd::math::greatest(bh, 0.0));
        self.attr("viewBox", &[vx, vy, vw, vh].map(frac).join(" "));
        self.attr("preserveAspectRatio", "none");
        self.b += "><image width=\"1\" height=\"1\" preserveAspectRatio=\"none\"";
        let image = get(&ob.image);
        if !image.is_empty() {
            self.attr("href", &image);
        }
        self.b += "/></svg></g>\n";
    }

    /// rotation returns the rotate() transform about the box centre, or "".
    pub(crate) fn rotation(&self, b: &geom::GeomBox) -> String {
        if b.rot == 0.0 {
            return String::new();
        }
        let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
        format!(
            "rotate({} {} {})",
            rot(b.rot),
            self.o.num(cx),
            self.o.num(cy)
        )
    }

    /// flip returns the reflection about the box centre, or "".
    pub(crate) fn flip(&self, b: &geom::GeomBox) -> String {
        self.reflection(b, 2.0 * b.x + b.w, 2.0 * b.y + b.h)
    }

    /// reflection returns the matrix of a box's flips, "" without one; e and
    /// f are what a horizontal and a vertical flip translate by.
    fn reflection(&self, b: &geom::GeomBox, e: f64, f: f64) -> String {
        if !b.flip_h && !b.flip_v {
            return String::new();
        }
        let axis = |flip: bool, by: f64| {
            if flip {
                ("-1", self.o.num(by))
            } else {
                ("1", "0".to_string())
            }
        };
        let ((a, e), (d, f)) = (axis(b.flip_h, e), axis(b.flip_v, f));
        format!("matrix({a} 0 0 {d} {e} {f})")
    }

    /// transform writes the rotation and then the flip of a geometry element;
    /// the flip is omitted for text, which flips do not mirror.
    pub(crate) fn transform(&mut self, b: &geom::GeomBox, with_flip: bool) {
        let mut t = self.rotation(b);
        if with_flip {
            let f = self.flip(b);
            if !t.is_empty() && !f.is_empty() {
                t += " ";
            }
            t += &f;
        }
        if !t.is_empty() {
            self.attr("transform", &t);
        }
    }

    /// rectAttrs writes the x, y, width, and height attributes of a box.
    pub(crate) fn rect_attrs(&mut self, b: &geom::GeomBox) {
        self.num_attr("x", b.x);
        self.num_attr("y", b.y);
        self.num_attr("width", b.w);
        self.num_attr("height", b.h);
    }

    /// connElem opens the element that draws a connector path: path for
    /// curved connectors (endpoints in data-from/data-to), polyline when there
    /// are elbows, else line.
    pub(crate) fn conn_elem(&mut self, c: &pptx_model::Conn, indent: &str) {
        self.b += indent;
        if let Some(p) = c.curve.first() {
            self.b += "<path";
            let mut d = format!("M {}", self.pt_str(*p, " "));
            for seg in c.curve[1..].as_chunks::<3>().0 {
                d += " C";
                for p in seg {
                    d += " ";
                    d += &self.pt_str(*p, " ");
                }
            }
            self.attr("d", &d);
            self.attr("data-from", &self.pt_str(c.from, " "));
            self.attr("data-to", &self.pt_str(c.to, " "));
        } else if !c.elbows.is_empty() {
            self.b += "<polyline";
            let pts: Vec<String> = [c.from]
                .iter()
                .chain(&c.elbows)
                .chain([&c.to])
                .map(|p| self.pt_str(*p, ","))
                .collect();
            self.attr("points", &pts.join(" "));
        } else {
            self.b += "<line";
            self.num_attr("x1", c.from.x);
            self.num_attr("y1", c.from.y);
            self.num_attr("x2", c.to.x);
            self.num_attr("y2", c.to.y);
        }
    }

    /// object writes one SVG object, calling children to write any nested objects.
    pub(crate) fn object(
        &mut self,
        ob: &Object,
        nest_parent: &str,
        children: &mut dyn FnMut(&mut Svgw),
    ) {
        let b = ob.box_.as_deref();
        let full = self.o.full();
        let group = ob.kind == pptx_model::GROUP;
        let connector = ob.kind == pptx_model::CONNECTOR;
        let picture = ob.kind == pptx_model::PICTURE;
        let conn = get(&ob.conn).filter(|c| get(&c.first) != "?");
        // Connectors with derived endpoints are a single element.
        if let Some(c) = &conn
            && connector
        {
            self.conn_elem(c, "  ");
            self.common(ob, nest_parent);
            if let Some(b) = b
                && full
            {
                self.box_attrs(b);
            }
            if ob.fill.is_some() {
                self.fill_attrs(ob.fill.as_deref());
            } else {
                self.attr("fill", "none");
            }
            self.stroke_attrs(ob.line.as_deref());
            self.b += "/>\n";
            return;
        }

        self.b += "  <g";
        self.common(ob, nest_parent);
        if let Some(b) = b
            && (group || (connector && full))
        {
            if b.rot != 0.0 {
                self.attr("data-rot", &rot(b.rot));
            }
            self.attr("data-box", &self.box_str(b));
            self.flip_attr(b);
        }
        if group && ob.fill.is_some() {
            self.fill_attrs(ob.fill.as_deref());
        }
        if connector {
            self.stroke_attrs(ob.line.as_deref());
        }
        self.b += ">\n";
        if !group && !connector {
            if let Some(b) = b {
                self.shape(ob, b, conn.as_deref());
            } else {
                // No box: the paint still has to be carried.
                self.b += "    <rect";
                self.attr("data-nobox", "1");
                if !picture {
                    self.fill_attrs(ob.fill.as_deref());
                }
                self.stroke_attrs(ob.line.as_deref());
                self.b += "/>\n";
            }
        }
        if self.o.sites() {
            for s in &get(&ob.sites) {
                self.b += "    <circle";
                self.attr("data-site", &s.index.to_string());
                let side = ob.side(s.pt);
                if !side.is_empty() {
                    self.attr("data-side", side);
                }
                self.num_attr("cx", s.pt.x);
                self.num_attr("cy", s.pt.y);
                self.b += " r=\"1.5\" fill=\"red\"/>\n";
            }
        }
        if let Some(t) = get(&ob.text).as_deref() {
            self.text(t, b);
        }
        self.table_cells(ob, b);
        if full && ob.kind == pptx_model::OTHER {
            let xml = ob.xml();
            if !xml.is_empty() {
                self.b += &format!("    <desc>{}</desc>\n", esc_text(&lossy(&xml)));
            }
        }
        children(self);
        self.b += "  </g>\n";
    }

    /// shape draws the geometry of an object with a box that is neither a
    /// group nor a connector; conn is its connector path when derived.
    fn shape(&mut self, ob: &Object, b: &geom::GeomBox, conn: Option<&pptx_model::Conn>) {
        let picture = ob.kind == pptx_model::PICTURE;
        let geometry = get(&ob.geom);
        let geom = geometry.as_deref();
        let mut custom = false;
        if picture {
            self.picture_image(ob, b);
            self.b += "    <rect";
            self.rect_attrs(b);
            self.transform(b, true);
            if let Some(g) = geom
                && !g.path.is_empty()
            {
                self.attr("data-path", &path_units(&g.path, &self.o));
                self.custom_attrs(g);
            }
            self.attr("fill", "none");
        } else if let Some(g) = geom
            && g.custom
            && !g.path.is_empty()
        {
            custom = true;
            self.b += "    <g";
            self.transform(b, false);
            self.b += "><svg";
            self.rect_attrs(b);
            self.attr(
                "viewBox",
                &format!("0 0 {} {}", self.o.num(b.w), self.o.num(b.h)),
            );
            self.attr("preserveAspectRatio", "none");
            self.attr("overflow", "visible");
            self.b += "><path";
            self.attr("d", &path_units(&g.path, &self.o));
            self.custom_attrs(g);
            self.flip_local(b);
        } else if geom.is_some_and(|g| g.preset == "ellipse") {
            self.b += "    <ellipse";
            self.num_attr("cx", b.x + b.w / 2.0);
            self.num_attr("cy", b.y + b.h / 2.0);
            self.num_attr("rx", b.w / 2.0);
            self.num_attr("ry", b.h / 2.0);
            // The box as stored; cx/cy/rx/ry are rounded separately.
            self.attr("data-box", &self.box_str(b));
            self.transform(b, true);
        } else if let Some(c) = conn {
            // A shape with a connector preset: drawn by its path.
            self.conn_elem(c, "    ");
            self.box_attrs(b);
        } else {
            self.b += "    <rect";
            self.rect_attrs(b);
            self.transform(b, true);
            if let Some(g) = geom
                && g.custom
            {
                // A custom geometry whose path is empty or not shown.
                if !g.paths.is_empty() {
                    self.attr("data-path", &path_units(&g.path, &self.o));
                }
                self.custom_attrs(g);
            }
        }
        if !picture {
            self.fill_attrs(ob.fill.as_deref());
        }
        self.stroke_attrs(ob.line.as_deref());
        self.b += "/>";
        if custom {
            self.b += "</svg></g>";
        }
        self.b += "\n";
    }

    /// text writes an object's text body as a foreignObject over its box b.
    fn text(&mut self, t: &pptx_model::Text, b: Option<&geom::GeomBox>) {
        self.b += "    <foreignObject";
        if let Some(b) = b {
            self.rect_attrs(b);
            self.transform(b, false);
        }
        if self.o.full() {
            self.attr("data-text-block", &lossy(&body_json(t, &self.o)));
        }
        self.b += ">";
        self.b += &t.html;
        self.b += "</foreignObject>\n";
    }

    /// customAttrs writes what the path element's d does not carry of a
    /// custom geometry: the paths one by one with their fill and stroke modes
    /// (data-paths, the JSON view's "path" array) when they are not a single
    /// default path, and in full detail the other lists (data-custom, the JSON
    /// view's "custom").
    pub(crate) fn custom_attrs(&mut self, g: &pptx_model::Geometry) {
        if !g.paths.is_empty() && (g.paths.len() != 1 || !g.paths[0].default()) {
            let paths = pptx_show::paths(&g.paths, &mut |v| self.o.num(v));
            self.attr("data-paths", &lossy(&paths));
        }
        if let Some(parts) = &g.parts
            && self.o.full()
        {
            let custom = pptx_show::custom(parts, &mut |v| self.o.num(v));
            self.attr("data-custom", &lossy(&custom));
        }
    }

    /// flipLocal writes a flip in a path's local coordinates.
    pub(crate) fn flip_local(&mut self, x: &geom::GeomBox) {
        let f = self.reflection(x, x.w, x.h);
        if !f.is_empty() {
            self.attr("transform", &f);
        }
    }
}

/// pathUnits returns the path, which the model holds in EMU, in the
/// selected units.
pub(crate) fn path_units(p: &str, o: &Options) -> String {
    if o.emu() {
        return p.to_string();
    }
    pptx_show::path_units(p, &mut |v| o.num(v))
}

/// SlideList renders the deck summary as JSON: the deck's base hash
/// (when given), the units, the slides in presentation order, the slide layouts
/// (model.Deck.Layouts), the core properties (model.Deck.Properties: an
/// object of the keys present, in sorted order, {} when none) and, as
/// notes, each slide whose notes slide's text cannot be shown and what
/// else could not be read (omitted: masters, layouts, core properties). Its
/// hazards are what is known without reading the slides: none; a slide's come
/// with the read of it.
pub fn slide_list(
    list: &[pptx_model::SlideInfo],
    layouts: &[pptx_model::LayoutInfo],
    props: &std::collections::BTreeMap<String, String>,
    omitted: &[pptx_model::Omission],
    base: &str,
) -> gostd::Result<Vec<u8>> {
    let mut root = Obj::default();
    if !base.is_empty() {
        root.set("base", base);
    }
    root.set("units", Options::default().unit_name());
    let note = |at: &str, reason: &str| Obj::default().with("at", at).with("reason", reason);
    let mut out = Vec::new();
    let mut notes = Vec::new();
    for s in list {
        out.push(slide_entry(s.index, s));
        if !s.notes.part.is_empty() && !s.notes.shown {
            notes.push(note(&s.name, &format!("notes: {}", s.notes.reason)));
        }
    }
    root.set("slides", out);
    root.set(
        "layouts",
        layouts.iter().map(layout_entry).collect::<Vec<_>>(),
    );
    let mut pj = Obj::default();
    for (k, v) in props {
        pj.set(k, v.as_str());
    }
    root.set("properties", pj);
    root.set("hazards", Vec::<Obj>::new());
    notes.extend(omitted.iter().map(|x| note(&x.prop, &x.reason)));
    root.set("notes", notes);
    layout(&root)
}

/// layoutEntry is one layout of the deck summary: its address (the
/// short part name, as slide.add takes it), part, name and type when the
/// layout has them, its master's part, and the placeholders a slide made
/// from it gets, each as read shows an object's ph.
pub(crate) fn layout_entry(l: &pptx_model::LayoutInfo) -> Obj {
    let mut e = Obj::default()
        .with("id", pptx_model::short_name(&l.part))
        .with("part", l.part.as_str());
    if l.has_name {
        e.set("name", l.name.as_str());
    }
    if l.has_type {
        e.set("type", cli::snake(&l.type_));
    }
    e.set("master", l.master.as_str());
    e.with(
        "placeholders",
        l.placeholders
            .iter()
            .map(|p| placeholder(&p.type_, &p.idx))
            .collect::<Vec<_>>(),
    )
}

/// slideEntry is one slide of the slide list: its address, 1-based index in
/// presentation order, part, title and object count, and its
/// speaker notes as HTML when it has a notes slide whose text can be
/// shown. A slide that cannot be read shows only address, index and
/// part.
pub(crate) fn slide_entry(index: i64, s: &pptx_model::SlideInfo) -> Obj {
    let mut e = Obj::default()
        .with("id", s.name.as_str())
        .with("index", index)
        .with("part", s.part.as_str());
    if s.unreadable {
        return e;
    }
    e.set("title", s.title.as_str());
    e.set("objects", s.objects);
    if s.notes.shown {
        e.set("speaker_notes", s.notes.html.as_str());
    }
    e
}

/// SlideEntryJSON renders one slide as the slide list shows it, at its
/// 1-based index: the form of a moved slide in an edit result's changed.
pub fn slide_entry_json(index: i64, s: &pptx_model::SlideInfo) -> gostd::Result<Vec<u8>> {
    marshal(&slide_entry(index, s).into())
}

/// document_entry_json renders the deck's own entry in an edit result's
/// changed: the core properties the plan changed, as the summary shows them.
pub fn document_entry_json(
    props: &std::collections::BTreeMap<String, String>,
) -> gostd::Result<Vec<u8>> {
    let mut changed = Obj::default();
    for (k, v) in props {
        changed.set(k, v.as_str());
    }
    let mut e = Obj::default().with("id", "document");
    e.set("properties", changed);
    marshal(&e.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scheme colour is a CSS variable when a variable can have its
    /// name, else the displayed colour with the name as data.
    #[test]
    fn scheme_paint() {
        let paint_of = |val: &str| {
            let mut c = pptx_derive::ShownColor::default();
            (c.color.kind, c.color.val) = ("scheme".into(), val.into());
            paint(&c)
        };
        let want = |v: &str, d: &str| (v.to_string(), d.to_string());
        assert_eq!(paint_of("accent1"), want("var(--accent1)", ""));
        assert_eq!(paint_of("a);x:y("), want("none", "a);x:y( #?"));
    }
}
