use crate::*;
use gostd::json::RawMessage;
use gostd::unicode::utf8::lossy;
use pptx_model::Object;

/// obj is a JSON object that keeps its keys in insertion order.
#[derive(Default)]
pub(crate) struct Obj(Vec<(String, Val)>);

/// Val is a value of an obj.
pub(crate) enum Val {
    Bool(bool),
    Int(i64),
    Str(String),
    Raw(RawMessage),
    /// A number already formatted.
    Num(String),
    /// A list of numbers already formatted.
    Nums(Vec<String>),
    /// A list of points, each two formatted numbers.
    Points(Vec<Vec<String>>),
    Obj(Obj),
    List(Vec<Obj>),
    Rows(Vec<Vec<Obj>>),
}

/// from implements the conversions into a value.
macro_rules! from {
    ($($t:ty => |$x:ident| $v:expr;)*) => {$(
        impl From<$t> for Val {
            fn from($x: $t) -> Val {
                $v
            }
        }
    )*};
}

from! {
    bool => |x| Val::Bool(x);
    i64 => |x| Val::Int(x);
    &str => |x| Val::Str(x.to_string());
    String => |x| Val::Str(x);
    RawMessage => |x| Val::Raw(x);
    Obj => |x| Val::Obj(x);
    Vec<Obj> => |x| Val::List(x);
}

impl Obj {
    /// set appends one key and value to the object.
    pub(crate) fn set(&mut self, k: &str, v: impl Into<Val>) {
        self.0.push((k.to_string(), v.into()));
    }

    /// with appends one key and value to the object and returns it.
    pub(crate) fn with(mut self, k: &str, v: impl Into<Val>) -> Obj {
        self.set(k, v);
        self
    }

    /// MarshalJSON writes the keys in insertion order.
    fn marshal_json(&self, b: &mut Vec<u8>) -> gostd::Result<()> {
        b.push(b'{');
        for (i, (k, v)) in self.0.iter().enumerate() {
            if i > 0 {
                b.push(b',');
            }
            b.extend(gostd::json::marshal(k.as_str())?);
            b.push(b':');
            v.write(b)?;
        }
        b.push(b'}');
        Ok(())
    }
}

/// marshaler_error is the encoder's error for a MarshalJSON of type name
/// that failed or wrote invalid JSON.
fn marshaler_error(name: &str, err: gostd::Error) -> gostd::Error {
    gostd::errorf!(wrap err; "json: error calling MarshalJSON for type *view.{name}: {err}")
}

/// number writes a formatted number, checked as the encoder does.
fn number(s: &str, b: &mut Vec<u8>) -> gostd::Result<()> {
    b.extend(gostd::json::compact(s.as_bytes()).map_err(|err| marshaler_error("n", err))?);
    Ok(())
}

/// list writes a JSON array, each item written by item.
fn list<T>(
    items: &[T],
    b: &mut Vec<u8>,
    item: impl Fn(&T, &mut Vec<u8>) -> gostd::Result<()>,
) -> gostd::Result<()> {
    b.push(b'[');
    for (i, x) in items.iter().enumerate() {
        if i > 0 {
            b.push(b',');
        }
        item(x, b)?;
    }
    b.push(b']');
    Ok(())
}

impl Val {
    /// write appends the value as JSON without HTML escaping.
    fn write(&self, b: &mut Vec<u8>) -> gostd::Result<()> {
        let object =
            |o: &Obj, b: &mut Vec<u8>| o.marshal_json(b).map_err(|err| marshaler_error("obj", err));
        let numbers = |v: &Vec<String>, b: &mut Vec<u8>| list(v, b, |s, b| number(s, b));
        match self {
            Val::Bool(v) => b.extend(v.to_string().into_bytes()),
            Val::Int(v) => b.extend(v.to_string().into_bytes()),
            Val::Str(s) => b.extend(gostd::json::marshal_with(s.as_str(), false)?),
            Val::Raw(r) => b.extend(gostd::json::marshal_with(r, false)?),
            Val::Num(s) => number(s, b)?,
            Val::Nums(v) => numbers(v, b)?,
            Val::Points(v) => list(v, b, numbers)?,
            Val::Obj(o) => object(o, b)?,
            Val::List(v) => list(v, b, object)?,
            Val::Rows(v) => list(v, b, |row, b| list(row, b, object))?,
        }
        Ok(())
    }
}

/// marshal encodes a value as JSON without HTML escaping.
pub(crate) fn marshal(v: &Val) -> gostd::Result<Vec<u8>> {
    let mut b = Vec::new();
    v.write(&mut b)?;
    Ok(b)
}

impl Options {
    /// pt returns a point as two formatted numbers.
    pub(crate) fn pt(&self, p: geom::Pt) -> Vec<String> {
        vec![self.num(p.x), self.num(p.y)]
    }

    /// box returns a transform's x, y, width, and height as formatted numbers.
    pub(crate) fn box_(&self, x: &geom::GeomBox) -> Vec<String> {
        vec![self.num(x.x), self.num(x.y), self.num(x.w), self.num(x.h)]
    }
}

/// JSON renders the slide as the JSON view.
pub fn json(s: &pptx_model::Slide, o: &Options) -> gostd::Result<Vec<u8>> {
    let o = &Options {
        slide: s.name.clone(),
        ..o.clone()
    };
    let mut root = Obj::default();
    if !o.base.is_empty() {
        root.set("base", o.base.as_str());
    }
    root.set("slide", s.name.as_str());
    root.set("units", o.unit_name());
    if !slide_omits(s, "size") {
        root.set("size", Val::Nums(vec![o.num(s.w), o.num(s.h)]));
    }
    let mut colors = Obj::default();
    for (k, v) in &get(&s.colors) {
        colors.set(&cli::snake(k), v.as_str());
    }
    root.set("colors", colors);
    let mut fonts = Obj::default();
    for (k, v) in &get(&s.fonts) {
        fonts.set(k, v.as_str());
    }
    if !fonts.0.is_empty() {
        root.set("fonts", fonts);
    }
    root.set(
        "objects",
        selected(s, o)
            .iter()
            .map(|ob| json_object(ob, o))
            .collect::<gostd::Result<Vec<_>>>()?,
    );
    root.set("hazards", hazards(s, o));
    root.set("notes", notes(s));
    layout(&root)
}

/// ObjectJSON renders one object exactly as it appears in the JSON view's
/// objects array; o.Slide is the object's slide.
pub fn object_json(ob: &Object, o: &Options) -> gostd::Result<Vec<u8>> {
    marshal(&json_object(ob, o)?.into())
}

/// layout writes the root object with one key per line and each element
/// of the objects, hazards, notes, slides and layouts arrays on its own line,
/// everything else compact.
pub(crate) fn layout(root: &Obj) -> gostd::Result<Vec<u8>> {
    let mut out = b"{".to_vec();
    for (i, (k, v)) in root.0.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend(b"\n ");
        out.extend(gostd::json::marshal(k.as_str())?);
        out.extend(b": ");
        if let Val::List(arr) = v
            && ["objects", "hazards", "notes", "slides", "layouts"].contains(&k.as_str())
            && !arr.is_empty()
        {
            out.push(b'[');
            for (j, x) in arr.iter().enumerate() {
                if j > 0 {
                    out.push(b',');
                }
                out.extend(b"\n  ");
                x.marshal_json(&mut out)
                    .map_err(|err| marshaler_error("obj", err))?;
            }
            out.extend(b"\n ]");
            continue;
        }
        v.write(&mut out)?;
    }
    out.extend(b"\n}\n");
    Ok(out)
}

/// hazards shows the slide's hazards.
pub(crate) fn hazards(s: &pptx_model::Slide, o: &Options) -> Vec<Obj> {
    let hazards = get(&s.hazards);
    hazards
        .iter()
        .map(|h| {
            let mut out = Obj::default()
                .with("kind", h.kind.as_str())
                .with("at", o.addr(&h.at));
            if !h.reason.is_empty() {
                out.set("reason", h.reason.as_str());
            }
            out.with("detail", h.detail.as_str())
        })
        .collect()
}

/// notes lists what the view left out or could not read, as {at, reason}:
/// the slide's own omissions (a layout, master or theme that is missing
/// or unreadable, the slide size), at the slide. An empty list means the
/// slide was read in full. A property of one object that is not derived
/// is left out of that object, with its reason in the object's "omitted"
/// under --detail full.
pub(crate) fn notes(s: &pptx_model::Slide) -> Vec<Obj> {
    let omitted = get(&s.omitted);
    omitted
        .iter()
        .map(|x| {
            Obj::default()
                .with("at", s.name.as_str())
                .with("reason", format!("{}: {}", x.prop, x.reason))
        })
        .collect()
}

/// omissions converts omissions into JSON objects with prop and reason.
pub(crate) fn omissions(om: &[pptx_model::Omission]) -> Vec<Obj> {
    om.iter()
        .map(|x| {
            Obj::default()
                .with("prop", x.prop.as_str())
                .with("reason", &*x.reason)
        })
        .collect()
}

/// origins shows where an object's inherited values came from, None when
/// nothing is recorded.
pub(crate) fn origins(ob: &Object) -> Option<Obj> {
    let mut org = Obj::default();
    for (k, v) in &get(&ob.origin) {
        org.set(&cli::snake(k), v.as_str());
    }
    Some(org).filter(|o| !o.0.is_empty())
}

/// props shows an object's additional modelled values, None when it has
/// none.
pub(crate) fn props(ob: &Object) -> Option<Obj> {
    let mut p = Obj::default();
    for x in &get(&ob.props) {
        p.set(
            &cli::snake(&x.key),
            Obj::default()
                .with("value", &*x.value)
                .with("origin", x.origin.as_str()),
        );
    }
    Some(p).filter(|p| !p.0.is_empty())
}

/// placeholder shows a placeholder reference with the attributes it has.
pub(crate) fn placeholder(type_: &str, idx: &str) -> Obj {
    let mut ph = Obj::default();
    if !type_.is_empty() {
        ph.set("type", cli::snake(type_));
    }
    if !idx.is_empty() {
        ph.set("idx", idx);
    }
    ph
}

/// jsonObject converts an object into its JSON representation.
pub(crate) fn json_object(ob: &Object, o: &Options) -> gostd::Result<Obj> {
    let num = &mut |v: f64| o.num(v);
    let mut j = Obj::default();
    j.set("id", o.addr(&ob.id));
    j.set("kind", ob.kind.as_str());
    for (k, v) in [
        ("type", &cli::snake(&ob.type_)),
        ("name", &ob.name),
        ("descr", &ob.descr),
        ("title", &ob.title),
    ] {
        if !v.is_empty() {
            j.set(k, v.as_str());
        }
    }
    if !ob.parent.is_empty() {
        j.set("parent", o.addr(&ob.parent));
    }
    if ob.hidden {
        j.set("hidden", true);
    }
    if ob.tx_box {
        j.set("tx_box", true);
    }
    if let Some(ph) = &ob.ph {
        j.set("ph", placeholder(&ph.type_, &ph.idx));
    }
    if let Some(g) = get(&ob.geom).as_deref() {
        j.set("geom", geom_name(g));
        if !g.adj.is_empty() {
            j.set("adj", pptx_show::adj(&g.adj));
        }
        if !g.paths.is_empty() {
            j.set("path", pptx_show::paths(&g.paths, num));
        }
        if let Some(parts) = &g.parts
            && o.full()
        {
            j.set("custom", pptx_show::custom(parts, num));
        }
    }
    if let Some(b) = &ob.box_
        && (!is_connector_shape(ob) || o.full())
    {
        j.set("box", Val::Nums(o.box_(b)));
        if b.rot != 0.0 {
            j.set("rot", Val::Num(rot(b.rot)));
        }
        if b.flip_h {
            j.set("flip_h", true);
        }
        if b.flip_v {
            j.set("flip_v", true);
        }
    }
    if let Some(c) = get(&ob.conn).as_deref() {
        let first = get(&c.first);
        if first != "?" {
            j.set("from", Val::Nums(o.pt(c.from)));
            j.set("to", Val::Nums(o.pt(c.to)));
            if !first.is_empty() {
                j.set("first", first);
            }
            if !c.elbows.is_empty() {
                j.set(
                    "elbows",
                    Val::Points(c.elbows.iter().map(|p| o.pt(*p)).collect()),
                );
            }
        }
        if let Some(g) = &c.start {
            j.set("from_glue", glue_string(g));
        }
        if let Some(g) = &c.end {
            j.set("to_glue", glue_string(g));
        }
        for (key, g) in [("from_side", &c.start), ("to_side", &c.end)] {
            if let Some(side) = glue_side(g.as_deref()) {
                j.set(key, side);
            }
        }
    }
    if let Some(f) = &ob.fill {
        j.set("fill", pptx_show::fill(f, o.full()));
    }
    if let Some(l) = &ob.line {
        j.set("line", pptx_show::line(l, num, o.full()));
    }
    let image = get(&ob.image);
    if !image.is_empty() {
        j.set("image", image);
    }
    if let Some(p) = get(&ob.pic).as_deref() {
        json_picture(&mut j, p)?;
    }
    let text = get(&ob.text);
    if let Some(t) = &text {
        j.set("html", t.html.as_str());
        if !t.plain.is_empty() {
            j.set("text", t.plain.as_str());
        }
    }
    if let Some(t) = get(&ob.table).as_deref() {
        json_table(&mut j, t, o);
    }
    if o.sites() && !ob.sites.borrow().is_empty() {
        j.set(
            "sites",
            get(&ob.sites)
                .iter()
                .map(|s| json_site(ob, s, o))
                .collect::<Vec<Obj>>(),
        );
    }
    if o.full() {
        j.set("z", ob.z);
        if let Some(t) = &text {
            j.set("text_block", body_json(t, o));
        }
        if let Some(org) = origins(ob) {
            j.set("origins", org);
        }
        if let Some(p) = props(ob) {
            j.set("props", p);
        }
        let omitted = omissions(&get(&ob.omitted));
        if !omitted.is_empty() {
            j.set("omitted", omitted);
        }
        if ob.kind == pptx_model::OTHER {
            let xml = ob.xml();
            if !xml.is_empty() {
                j.set("xml", lossy(&xml));
            }
        }
    }
    Ok(j)
}

/// geom_name shows an object's geometry: a preset's name, or custom.
pub(crate) fn geom_name(g: &pptx_model::Geometry) -> String {
    pptx_show::geom(g.preset.is_empty(), &g.preset)
}

/// bodyJSON shows the text body properties (show.BodyJSON, shared with the
/// body codec).
pub(crate) fn body_json(t: &pptx_model::Text, o: &Options) -> RawMessage {
    let b = pptx_show::Body {
        attrs: t.attrs.clone(),
        autofit: t.autofit.clone(),
    };
    pptx_show::body_json(&b, &mut |v| o.num(v))
}

/// jsonPicture adds a picture's SVG part, media facts, crop, fill mode,
/// fill rectangle and locks, each only where the file says it (show
/// formats them, as the picture codecs do).
pub(crate) fn json_picture(j: &mut Obj, p: &pptx_model::PicProps) -> gostd::Result<()> {
    if !p.svg.is_empty() {
        j.set("svg", p.svg.as_str());
    }
    if let Some(m) = &p.media {
        j.set("media", pptx_show::media(&m.type_, &m.sha256()?, &m.media));
    }
    if let Some(m) = &p.svg_media {
        j.set(
            "svg_media",
            pptx_show::media(&m.type_, &m.sha256()?, &m.media),
        );
    }
    if let Some(f) = &p.fill {
        if let Some(r) = f.crop {
            j.set("crop", pptx_show::rect(r));
        }
        if !f.fit.is_empty() {
            j.set("fit", f.fit.as_str());
        }
        if let Some(r) = f.fill_rect {
            j.set("fill_rect", pptx_show::rect(r));
        }
    }
    let l = pptx_show::locks(&p.locks);
    if !l.is_empty() {
        j.set("locks", l);
    }
    Ok(())
}

/// jsonTable adds a table's grid: cols (widths) and rows (heights) in
/// the selected units, and cells, a list of rows each a list of one
/// object per grid column: {html} (no html for a cell without a text
/// body) with column_span and row_span when above 1, or {merged: true}
/// for a cell another cell's span covers. Each is left out when it
/// cannot be read (the reason is in omitted).
pub(crate) fn json_table(j: &mut Obj, t: &pptx_model::Table, o: &Options) {
    let nums = |v: &[f64]| Val::Nums(v.iter().map(|x| o.num(*x)).collect());
    if let Some(cols) = &t.cols {
        j.set("cols", nums(cols));
    }
    if let Some(rows) = &t.rows {
        j.set("rows", nums(rows));
    }
    let Some(cells) = &t.cells else {
        return;
    };
    let cell = |c: &pptx_model::ModelCell| {
        let mut cell = Obj::default();
        if c.merged {
            cell.set("merged", true);
            return cell;
        }
        if c.has_text {
            cell.set("html", c.html.as_str());
        }
        if c.col_span > 1 {
            cell.set("column_span", c.col_span);
        }
        if c.row_span > 1 {
            cell.set("row_span", c.row_span);
        }
        cell
    };
    j.set(
        "cells",
        Val::Rows(
            cells
                .iter()
                .map(|row| row.iter().map(cell).collect())
                .collect(),
        ),
    );
}

/// json_site is one connection site of an object: its number, its point and
/// the side of the object's box it is on.
fn json_site(ob: &pptx_model::Object, s: &pptx_derive::Site, o: &Options) -> Obj {
    let mut j = Obj::default();
    j.set("n", s.index);
    j.set("at", Val::Nums(o.pt(s.pt)));
    let side = ob.side(s.pt);
    if !side.is_empty() {
        j.set("side", side);
    }
    j
}

/// glue_side is the side of its object that a glued end is on, None when
/// the end is not glued or its site is on no side.
pub(crate) fn glue_side(g: Option<&pptx_model::Glue>) -> Option<&'static str> {
    g.map(|g| g.side.get()).filter(|side| !side.is_empty())
}

/// glueString is "s12:3", or "#17:3" when id 17 does not name exactly one
/// object on the slide (dangling, or shared by several objects).
pub(crate) fn glue_string(g: &pptx_model::Glue) -> String {
    let id = get(&g.id);
    if id.is_empty() {
        return format!("#{}:{}", g.raw_id, g.site);
    }
    format!("{id}:{}", g.site)
}
