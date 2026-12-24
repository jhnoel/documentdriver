use crate::*;
use gostd::json::RawMessage;
use gostd::strconv;

/// obj writes a compact JSON object with keys in insertion order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Obj {
    pub(crate) b: Vec<u8>,
    pub(crate) keys: i64,
}

impl Obj {
    /// raw appends one key and raw JSON value to the object and returns it.
    pub(crate) fn raw(&mut self, k: &str, v: &[u8]) -> &mut Obj {
        self.b.push(if self.keys == 0 { b'{' } else { b',' });
        self.keys += 1;
        self.b.extend(str(k));
        self.b.push(b':');
        self.b.extend_from_slice(v);
        self
    }

    /// str appends one string key and value to the object and returns it.
    pub(crate) fn str(&mut self, k: &str, v: &str) -> &mut Obj {
        self.raw(k, &str(v))
    }

    /// done returns the object as JSON, or an empty object when nothing was written.
    pub(crate) fn done(&mut self) -> RawMessage {
        if self.keys == 0 {
            return "{}".into();
        }
        let mut b = std::mem::take(&mut self.b);
        b.push(b'}');
        b.into()
    }
}

/// list encodes items as a JSON array, each written by item.
fn list<T>(items: &[T], mut item: impl FnMut(&T) -> Vec<u8>) -> Vec<u8> {
    let mut b = vec![b'['];
    for (i, x) in items.iter().enumerate() {
        if i > 0 {
            b.push(b',');
        }
        b.extend(item(x));
    }
    b.push(b']');
    b
}

/// str encodes a JSON string without HTML escaping, as the views do.
pub(crate) fn str(s: &str) -> Vec<u8> {
    let mut e = gostd::json::Encoder::new(false);
    e.string(s);
    e.finish().unwrap_or_default()
}

/// sides_of shows a value for each side, in the order left, top, right,
/// bottom.
pub(crate) fn sides_of(v: [RawMessage; 4]) -> RawMessage {
    let mut j = Obj::default();
    for (name, v) in cli::SIDES.iter().zip(&v) {
        j.raw(name, v);
    }
    j.done()
}

/// Num keeps an integer modifier value as a JSON number, quoting anything
/// else (such as the "50%" transitional form).
pub fn num(s: &str) -> Vec<u8> {
    for (i, r) in s.bytes().enumerate() {
        if !(r.is_ascii_digit() || r == b'-' && i == 0) {
            return str(s);
        }
    }
    if s.is_empty() || s == "-" {
        return b"\"\"".to_vec();
    }
    if !is_number(s) {
        return str(s);
    }
    s.as_bytes().to_vec()
}

/// Color shows a colour: "#FF0000" for a plain sRGB one, {"hex":
/// "#FF0000", "mods": [...]} for one with modifiers, and any other by its
/// reference, {"scheme": "accent1", "mods": [...], "hex": "#4472C4"}, where
/// hex is the colour displayed. A nil colour is JSON null.
pub fn color(c: Option<&pptx_derive::ShownColor>) -> RawMessage {
    let Some(shown) = c else {
        return "null".into();
    };
    let c = &shown.color;
    let mut j = Obj::default();
    let srgb = c.kind == "srgb";
    match c.kind.as_str() {
        "srgb" => {
            let hex = cli::hex_color(&c.val).unwrap_or_else(|| format!("#{}", c.val));
            if c.mods.is_empty() {
                return str(&hex).into();
            }
            j.str("hex", &hex);
        }
        "scheme" => {
            j.str("scheme", &token(SCHEME_COLOR, &c.val));
        }
        "sys" => {
            j.str("sys", &token(SYSTEM_COLOR, &c.val));
        }
        "prst" => {
            j.str("preset", &token(PRESET_COLOR, &c.val));
        }
        "hsl" | "scrgb" => {
            j.raw(
                &c.kind,
                format!("[{},{},{}]", c.comp[0], c.comp[1], c.comp[2]).as_bytes(),
            );
        }
        _ => {}
    }
    if !c.mods.is_empty() {
        let m = list(&c.mods, |x| {
            let name = mod_name(&x.name);
            if x.val.is_empty() {
                str(&name)
            } else {
                Obj::default().raw(&name, &num(&x.val)).done().0
            }
        });
        j.raw("mods", &m);
    }
    if !srgb && !shown.hex.is_empty() {
        j.str("hex", &shown.hex);
    }
    j.done()
}

/// Fill shows a fill: "none", a colour, {"type": "solid"} for a solid fill
/// without a colour, or {"type": "grad_fill"} (with "xml" when full)
/// for fills shown as raw XML.
pub fn fill(f: &pptx_derive::Fill, full: bool) -> RawMessage {
    match f.type_.as_str() {
        "none" => return "\"none\"".into(),
        "solid" => {
            return match &f.color {
                None => Obj::default().str("type", "solid").done(),
                c => color(c.as_deref()),
            };
        }
        _ => {}
    }
    let mut j = Obj::default();
    j.str("type", &cli::snake(&f.type_));
    if full {
        j.str("xml", &f.xml);
    }
    j.done()
}

/// Line shows an outline: "none", or {"width", "color", "dash", "cap",
/// "begin", "end"} with the fields that were derived. num formats a length in EMU
/// in the view's units.
pub fn line(l: &pptx_derive::Line, num: &mut dyn FnMut(f64) -> String, full: bool) -> RawMessage {
    if l.none {
        return "\"none\"".into();
    }
    let mut j = Obj::default();
    if let Some(w) = l.w {
        j.raw("width", num(w).as_bytes());
    }
    if l.color.is_some() {
        j.raw("color", &color(l.color.as_deref()));
    } else if !l.fill_xml.is_empty() {
        let mut c = Obj::default();
        c.str("type", &cli::snake(&fill_type(&l.fill_xml)));
        if full {
            c.str("xml", &l.fill_xml);
        }
        j.raw("color", &c.done());
    }
    if !l.dash.is_empty() {
        j.str("dash", &token(DASH, &l.dash));
    }
    if !l.cap.is_empty() {
        j.str("cap", &token(CAP, &l.cap));
    }
    if let Some(h) = &l.head {
        j.raw("begin", &arrow(h));
    }
    if let Some(t) = &l.tail {
        j.raw("end", &arrow(t));
    }
    j.done()
}

/// The names of a line end's sizes and the values the file stores.
pub const ARROW_SIZES: [(&str, &str); 3] = [("small", "sm"), ("medium", "med"), ("large", "lg")];

/// Arrow shows a line end: "none", or {"arrow": "triangle", "size":
/// "large"}. size is there when the file states one, and {"width",
/// "length"} when it states only one of the two or two that differ.
pub fn arrow(a: &pptx_derive::Arrow) -> RawMessage {
    if a.type_ == "none" {
        return str("none").into();
    }
    let size = |v: &str| {
        let named = ARROW_SIZES.iter().find(|(_, stored)| *stored == v);
        named.map_or_else(|| v.to_string(), |(name, _)| name.to_string())
    };
    let mut j = Obj::default();
    j.str("arrow", &token(ARROW, &a.type_));
    if a.w == a.len {
        if !a.w.is_empty() {
            j.str("size", &size(&a.w));
        }
        return j.done();
    }
    let mut sizes = Obj::default();
    for (k, v) in [("width", &a.w), ("length", &a.len)] {
        if !v.is_empty() {
            sizes.str(k, &size(v));
        }
    }
    j.raw("size", &sizes.done());
    j.done()
}

/// FillType extracts the local element name of a raw fill.
pub fn fill_type(xml: &str) -> String {
    let s = xml.split_once('<').map_or(xml, |(_, rest)| rest);
    let s = s
        .split([' ', '>', '/', '\t', '\n', '\r'])
        .next()
        .unwrap_or("");
    s.split_once(':').map_or(s, |(_, local)| local).to_string()
}

/// AdjValue shows an adjust formula: the number for "val N", else the
/// formula as written.
pub fn adj_value(f: &str) -> String {
    if let Some(v) = f.strip_prefix("val ")
        && strconv::parse_float(v, 64).is_ok()
        && is_number(v)
    {
        return v.to_string();
    }
    f.to_string()
}

/// Adj shows adjust values as the view's "adj" object: numbers for "val N",
/// formulas as strings.
pub fn adj(adj: &[pptx_derive::Adjust]) -> RawMessage {
    let mut j = Obj::default();
    for a in adj {
        let v = adj_value(&a.fmla);
        if v == a.fmla {
            j.str(&a.name, &v);
        } else {
            j.raw(&a.name, v.as_bytes());
        }
    }
    j.done()
}

/// Geom shows a geometry as the view's "geom" value: the preset's name
/// (round_rect), or "custom".
pub fn geom(custom: bool, preset: &str) -> String {
    if custom {
        return "custom".to_string();
    }
    token(SHAPE, preset)
}

/// PathUnits converts a path whose numbers are EMU (as the read model and
/// derive.CustomPaths give them) into the units num formats.
pub fn path_units(p: &str, num: &mut dyn FnMut(f64) -> String) -> String {
    let f: Vec<String> = gostd::strings::fields(p)
        .into_iter()
        .map(|s| match strconv::parse_float(s, 64) {
            Ok(v) => num(v),
            Err(_) => s.to_string(),
        })
        .collect();
    f.join(" ")
}

/// Paths shows a custom geometry's paths as the view's "path" value: one
/// string when there is a single path with the default fill and stroke,
/// else an array of {"d", "fill", "stroke"} objects with the modes that
/// differ from the defaults (fill norm, stroke true). Numbers are EMU,
/// converted by num.
pub fn paths(paths: &[pptx_derive::ShownPath], num: &mut dyn FnMut(f64) -> String) -> RawMessage {
    if let [p] = paths
        && p.default()
    {
        return str(&path_units(&p.d, num)).into();
    }
    list(paths, |p| {
        let mut j = Obj::default();
        j.str("d", &path_units(&p.d, num));
        if !p.fill.is_empty() {
            j.str("fill", &token(PATH_FILL, &p.fill));
        }
        if p.no_stroke {
            j.raw("stroke", b"false");
        }
        j.done().0
    })
    .into()
}

/// Ref shows a custom geometry coordinate: a guide name as a string, or a
/// literal (EMU) as a number in num's units.
pub fn ref_(r: &pptx_derive::ShownRef, num: &mut dyn FnMut(f64) -> String) -> RawMessage {
    if !r.name.is_empty() {
        return str(&r.name).into();
    }
    num(r.v).into()
}

/// Custom shows the non-path part of a custom geometry as the view's
/// "custom" object (--detail full): "av" and "gd" as [name, formula]
/// pairs, "ah" as handles ({"ahXY": {attributes}, "pos": [x, y]}, all as
/// written), "cxn" as [angle, x, y] sites and "rect" as {"left", "top",
/// "right", "bottom"}, with literal coordinates in num's units relative to the box and literal
/// angles in degrees. A list's key is present exactly when the list is
/// written, even empty.
pub fn custom(c: &pptx_derive::ShownCustom, num: &mut dyn FnMut(f64) -> String) -> RawMessage {
    let mut j = Obj::default();
    let pairs = |gs: &[pptx_derive::Adjust]| list(gs, |g| list(&[&g.name, &g.fmla], |s| str(s)));
    if c.has_av {
        j.raw("av", &pairs(&c.av));
    }
    if c.has_gd {
        j.raw("gd", &pairs(&c.gd));
    }
    if c.has_ah {
        let ah = list(&c.ah, |h| {
            let mut attrs = Obj::default();
            for a in &h.attrs {
                attrs.str(&a[0], &a[1]);
            }
            let pos = list(&h.pos, |p| str(p));
            Obj::default()
                .raw(&h.kind, &attrs.done())
                .raw("pos", &pos)
                .done()
                .0
        });
        j.raw("ah", &ah);
    }
    if c.has_cxn {
        let cxn = list(&c.cxn, |s| {
            let ang = ref_(&s[0], &mut pptx_derive::format_num);
            list(&[ang, ref_(&s[1], num), ref_(&s[2], num)], |r| r.0.clone())
        });
        j.raw("cxn", &cxn);
    }
    if let Some(r) = &c.rect {
        let sides = r.each_ref().map(|x| ref_(x, num));
        j.raw("rect", &sides_of(sides));
    }
    j.done()
}
