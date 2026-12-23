use crate::*;
use gostd::fmt::{q, v_f64};
use gostd::json::{self, RawMessage, Value};
use gostd::{Result, bail, errorf, strconv, strings};
use pptx_derive::{Adjust, Arrow, Autofit, Color, Fill, ShownColor};
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;
use pptx_ops_prop as prop;
use pptx_ops_prop::Units;
use pptx_ops_text as text;
use pptx_show as show;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Set is object.set: every field the plan writes is set through its
/// property codec, and every other property keeps the value shown. A field
/// written as shown is a no-op that touches no XML.
#[derive(Clone, Default)]
pub struct Set {
    pub slide: String,
    pub units: Units,
    pub spec: SetSpec,
    /// Kept holds, by field, the schema fault of a value the plan sends
    /// that a file may already store (read shows it as stored): the
    /// field is written only where the object already holds it, a no-op,
    /// and refused where it would write (checkFields, keptField).
    pub kept: BTreeMap<String, gostd::Error>,
}

impl Op for Set {
    fn name(&self) -> String {
        "object.set".into()
    }

    /// apply writes every field the plan set through its property codec.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let h = t.target(&self.slide, &self.spec.target)?;
        let s = &self.spec;
        let mut f = s.fields();
        f.kept = self.kept.clone();
        let who = h.ref_().string();
        f.write(t, &h, &self.slide, &self.units, &who)?;
        if s.html.set {
            holds_text(&h).map_err(|e| refuse_at("html", "", e))?;
            let write = || text::set_with(&*h, &s.html.v, Some(Rc::new(h.rels())));
            let follow = || text_timing::follow_animations(&h, write);
            t.note_stale_picture(&h, &who, follow)
                .map_err(|e| refuse_at("html", &who, e))?;
            if !t.is_made(&h.ref_()) {
                // html may send the equations and fields back in another
                // order (data-ref equation:n): later deletions follow them.
                t.follow_held(&who, &s.html.v, &[String::new()], &[])
                    .map_err(|e| refuse_at("html", &who, e))?;
            }
        }
        if s.text.set {
            f.kept_field(
                &h,
                &mut || write_body(&h, &self.units, &s.text.v),
                &["text"],
            )
            .map_err(|e| refuse_at("text", &who, e))?;
        }
        Ok(())
    }
}

impl Fields {
    /// keptField runs write, the write of the fields named. When none of
    /// them holds a value kept (a schema fault checkFields recorded), that
    /// is all; when one does, the write must leave the object's XML as it
    /// was, the value already held there (identity is a no-op through the
    /// codecs), else it is refused with a *text.RangeError naming the field:
    /// invalid_operation at that field, as the plan's checks refuse it for
    /// a new object.
    pub(crate) fn kept_field(
        &self,
        h: &Handle,
        write: &mut dyn FnMut() -> Result<()>,
        names: &[&str],
    ) -> Result<()> {
        let Some((field, fault)) = names
            .iter()
            .find_map(|n| self.kept.get(*n).map(|e| (*n, e)))
        else {
            return write();
        };
        let before = branch_bytes(h);
        if write().is_err() || before != branch_bytes(h) {
            return Err(gostd::Error::of(text::RangeError {
                field: field.into(),
                msg: format!(
                    "{fault}: a value outside what its type allows is kept only where the object already holds it"
                ),
                ..Default::default()
            }));
        }
        Ok(())
    }
}

/// branchBytes returns the XML of the handle's object in every branch,
/// one after another.
pub(crate) fn branch_bytes(h: &Handle) -> Vec<u8> {
    (0..h.branches()).flat_map(|i| h.elem(i).bytes()).collect()
}

/// writeBody sets a shape's text body properties, after its html (a
/// shape without a text body gets one only from html); properties not
/// given keep the value shown. A change of autofit mode drops the scales
/// of the old a:normAutofit; a new a:normAutofit holds only the scales the
/// plan gives (see "Text writes (M3)": PowerPoint applies the stored
/// scale and does not recompute it on open, so none is invented).
pub(crate) fn write_body(h: &Handle, u: &Units, b: &BodySpec) -> Result<()> {
    let c = prop::body(u);
    let cur = (c.read)(h, 0);
    let Some(shown) = cur.get() else {
        let e = prop::err_no_text_body();
        bail!(wrap e; "{e}: {}; give html to create one", cur.reason());
    };
    let vals = b.attrs(u)?;
    let mut want = shown.clone();
    for a in pptx_derive::BODY_ATTRS {
        if let Some(v) = vals.get(*a) {
            want.attrs.insert(a.to_string(), v.clone().into());
        }
    }
    if b.autofit.set && b.autofit.v != shown.autofit.mode {
        want.autofit = Autofit {
            mode: b.autofit.v.clone(),
            ..Default::default()
        };
    }
    if let Some(v) = vals.get("fontScale") {
        want.autofit.font_scale = v.clone();
    }
    if let Some(v) = vals.get("lnSpcReduction") {
        want.autofit.ln_spc_reduction = v.clone();
    }
    prop::set(h, &c, &want)
}

/// fields are the properties object.add and object.set write, each
/// written only when set.
#[derive(Clone, Default)]
pub(crate) struct Fields {
    pub name: Opt<String>,
    pub transform: Transform,
    pub geom: Opt<String>,
    pub adj: Opt<BTreeMap<String, Value>>,
    pub fill: Opt<FillSpec>,
    pub line: Opt<LineSpec>,
    pub start: Opt<String>,
    pub end: Opt<String>,
    pub from: Opt<[f64; 2]>,
    pub to: Opt<[f64; 2]>,
    pub first: Opt<String>,
    pub elbows: Opt<Vec<[f64; 2]>>,
    /// Path and Custom are the custom geometry, written after the
    /// transform, to which paths are relative.
    pub path: Opt<PathSpec>,
    pub custom: Opt<CustomSpec>,
    pub pic: PictureFields,
    /// Body (the plan's text) is checked with the rest at compile, but
    /// written after html by the operation, since only html creates a
    /// text body.
    pub body: Opt<BodySpec>,
    pub non_visual: NonVisual,
    /// kept is object.set's record of fields whose value only an object
    /// that already holds it may take (Set.Kept).
    pub(crate) kept: BTreeMap<String, gostd::Error>,
}

/// Leaves the name of the slide out of the glue of a connector on it:
/// slide1/s4:2 is s4:2 on slide1. Another slide's name stays, and is refused.
pub(crate) fn own_glue(slide: &str, glue: &mut Opt<String>) {
    if let Some((of, own)) = glue.v.split_once('/')
        && of == slide
    {
        glue.v = own.to_string();
    }
}

impl SetSpec {
    /// fields returns the properties object.set writes, each only when set.
    pub(crate) fn fields(&self) -> Fields {
        Fields {
            name: self.name.clone(),
            transform: self.transform,
            geom: self.geom.clone(),
            adj: self.adj.clone(),
            fill: self.fill.clone(),
            line: self.line.clone(),
            start: self.start.clone(),
            end: self.end.clone(),
            from: self.from,
            to: self.to,
            first: self.first.clone(),
            elbows: self.elbows.clone(),
            path: self.path.clone(),
            custom: self.custom.clone(),
            pic: self.picture_fields.clone(),
            body: self.text.clone(),
            non_visual: self.non_visual.clone(),
            kept: BTreeMap::new(),
        }
    }
}

impl AddSpec {
    /// fields returns the properties object.add writes, each only when set.
    pub(crate) fn fields(&self) -> Fields {
        Fields {
            name: self.name.clone(),
            transform: self.transform,
            geom: self.geom.clone(),
            adj: self.adj.clone(),
            fill: self.fill.clone(),
            line: self.line.clone(),
            start: self.start.clone(),
            end: self.end.clone(),
            from: self.from,
            to: self.to,
            first: self.first.clone(),
            path: self.path.clone(),
            custom: self.custom.clone(),
            pic: self.picture_fields.clone(),
            body: self.text.clone(),
            non_visual: self.non_visual.clone(),
            ..Default::default()
        }
    }
}

impl NonVisual {
    /// writeNonVisual sets the non-visual properties given: descr, title,
    /// hidden, txBox.
    pub(crate) fn write(&self, h: &Handle) -> Result<()> {
        for (attr, v) in [("descr", &self.descr), ("title", &self.title)] {
            if v.set {
                prop::set(h, &prop::c_nv_pr_text(attr), &v.v)?;
            }
        }
        if self.hidden.set {
            prop::set(h, &prop::hidden(), &self.hidden.v)?;
        }
        if self.tx_box.set {
            prop::set(h, &prop::tx_box(), &self.tx_box.v)?;
        }
        Ok(())
    }
}

impl Fields {
    /// write sets the fields in a fixed order: name and the other non-visual
    /// properties, geometry, transform or endpoints (which depend on the
    /// geometry), glue, fill, line.
    pub(crate) fn write(
        &self,
        t: &Rc<Tx>,
        h: &Handle,
        slide: &str,
        u: &Units,
        who: &str,
    ) -> Result<()> {
        let at = |field: &str, e: gostd::Error| refuse_at(field, who, e);
        if self.name.set {
            prop::set(h, &prop::name(), &self.name.v).map_err(|e| at("name", e))?;
        }
        self.kept_field(h, &mut || self.non_visual.write(h), &["descr", "title"])
            .map_err(|e| at(self.non_visual.field(), e))?;
        let custom = self.path.set || self.custom.set;
        if self.geom.set || self.adj.set || custom {
            self.kept_field(
                h,
                &mut || write_geom(h, &self.geom, &self.adj, custom),
                &["geom", "adj"],
            )
            .map_err(|e| at(self.geom_field(), e))?;
        }
        let ends = self.from.set || self.to.set || self.first.set;
        if ends && self.transform.any() {
            // read shows a connector's box beside its from and to: sent
            // back as shown, the box is a no-op; changed, it is refused.
            if !transform_held(h, u, self.transform) {
                return Err(at(
                    self.transform.field(),
                    errorf!("give a connector's from and to, or its box, not both"),
                ));
            }
        } else {
            self.kept_field(h, &mut || set_transform(h, u, self.transform), &["box"])
                .map_err(|e| at(self.transform.field(), e))?;
        }
        if ends {
            self.kept_field(
                h,
                &mut || write_ends(h, u, self.from, self.to, &self.first),
                &["from", "to"],
            )
            .map_err(|e| at(self.ends_field(), e))?;
        }
        if self.elbows.set {
            check_elbows(h, u, &self.elbows.v).map_err(|e| at("elbows", e))?;
        }
        // Paths are relative to the box, so they follow the transform.
        if self.path.set {
            self.path
                .v
                .value(u)
                .and_then(|want| prop::set(h, &prop::path(u), &want))
                .map_err(|e| at("path", e))?;
        }
        if self.custom.set {
            let c = prop::custom(u);
            let base = (c.read)(h, 0).get().unwrap_or_default();
            self.custom
                .v
                .value(u, &base)
                .and_then(|want| prop::set(h, &c, &want))
                .map_err(|e| at("custom", e))?;
        }
        for (el, field, spec) in [
            ("stCxn", "from_glue", &self.start),
            ("endCxn", "to_glue", &self.end),
        ] {
            if spec.set {
                self.kept_field(
                    h,
                    &mut || prop::set(h, &prop::glue(el), &t.glue_end(field, slide, &spec.v)?),
                    &[field],
                )
                .map_err(|e| at(field, e))?;
            }
        }
        if self.fill.set {
            self.kept_field(
                h,
                &mut || prop::set(h, &prop::fill(), &fill_value(h, &self.fill.v)?),
                &["fill"],
            )
            .map_err(|e| at("fill", e))?;
        }
        if self.line.set {
            let c = prop::line(u);
            self.kept_field(
                h,
                &mut || prop::set(h, &c, &line_value(h, &c, u, &self.line.v)?),
                &["line"],
            )
            .map_err(|e| at("line", e))?;
        }
        if self.pic.any() {
            self.kept_field(
                h,
                &mut || t.write_picture(h, &self.pic),
                &["crop", "fill_rect"],
            )
            .map_err(|e| at(self.pic.field(), e))?;
        }
        Ok(())
    }
}

/// writeGeom sets the preset and adjust values. Without geom, adj updates
/// the current preset's values by name (others are kept); a new preset
/// starts from the adjust values given, since the old preset's mean
/// nothing to it.
pub(crate) fn write_geom(
    h: &Handle,
    geom: &Opt<String>,
    adj: &Opt<BTreeMap<String, Value>>,
    custom: bool,
) -> Result<()> {
    const ADJ_IS_FOR_PRESETS: &str = "adj is for presets; a custom geometry's adjust values and guides are in custom (av, gd), read-only";
    match h.kind().as_str() {
        "grpSp" => bail!("geom, path: a group has no geometry"),
        "cxnSp" if custom || geom.v == "custom" => {
            bail!(
                "path: a connector is drawn by its preset; draw an open path as a shape (kind shape, path, fill none)"
            )
        }
        _ => {}
    }
    let c = prop::geometry();
    let cur = (c.read)(h, 0).get();
    let holds_custom = cur.as_ref().is_some_and(|g| g.custom);
    if geom.v == "custom" || (custom && !geom.set) {
        // Custom geometry is written by path and custom, after the
        // transform; here only what they cannot say is checked.
        if adj.set {
            bail!("{ADJ_IS_FOR_PRESETS}");
        }
        if custom || holds_custom {
            return Ok(()); // written back as shown
        }
        let e = err_missing();
        bail!(wrap e; "geom custom: {e}: path (the custom geometry's path)");
    }
    if custom {
        bail!(
            "path, custom: geom {} is a preset; give geom custom (or leave geom out) with a path",
            geom.v
        );
    }
    if holds_custom && !geom.set {
        bail!("{ADJ_IS_FOR_PRESETS}");
    }
    let mut want = match cur {
        // A preset over a custom geometry replaces it: the explicit
        // switch from custGeom to prstGeom.
        cur if geom.set => prop::GeomVal {
            preset: geom.v.clone(),
            adj: cur
                .filter(|g| g.preset == geom.v)
                .map(|g| g.adj)
                .unwrap_or_default(),
            ..Default::default()
        },
        Some(cur) => cur,
        None => {
            let e = err_missing();
            bail!(wrap e; "adj: {e}: geom (the object has no geometry to adjust)");
        }
    };
    if adj.set {
        for (name, v) in &adj.v {
            let fmla = adj_formula(name, v)?;
            match want.adj.iter_mut().find(|a| a.name == *name) {
                Some(a) => a.fmla = fmla,
                None => want.adj.push(Adjust {
                    name: name.clone(),
                    fmla,
                }),
            }
        }
    }
    prop::set(h, &c, &want)
}

/// adjFormula turns an adjust value as the views show it (a number for
/// "val N", else the formula) into its formula.
pub(crate) fn adj_formula(name: &str, v: &Value) -> Result<String> {
    match v {
        Value::Float(x) => {
            if *x != x.trunc() || x.abs() > i32::MAX as f64 {
                bail!("adj {name}: {} is not a whole number", v_f64(*x));
            }
            Ok(format!("val {}", *x as i64))
        }
        Value::String(x) if strings::trim_space(x).is_empty() => bail!("adj {name}: empty formula"),
        Value::String(x) => Ok(x.clone()),
        _ => bail!("adj {name}: want a number or a formula"),
    }
}

/// writeEnds sets a connector's endpoints; fields not given keep the
/// value shown (an elbow connector keeps its first-segment direction).
pub(crate) fn write_ends(
    h: &Handle,
    u: &Units,
    from: Opt<[f64; 2]>,
    to: Opt<[f64; 2]>,
    first: &Opt<String>,
) -> Result<()> {
    let c = prop::endpoints(u);
    let cur = (c.read)(h, 0);
    if !cur.ok() && (!from.set || !to.set) {
        let e = err_missing();
        bail!(wrap e; "{e}: from and to (the endpoints are not derived: {})", cur.reason());
    }
    let mut want = cur.get().unwrap_or_default();
    let pt = |v: [f64; 2]| geom::Pt {
        x: u.to_emu(v[0]),
        y: u.to_emu(v[1]),
    };
    if from.set {
        want.from = pt(from.v);
    }
    if to.set {
        want.to = pt(to.v);
    }
    if first.set {
        if first.v != "h" && first.v != "v" {
            bail!("first {}: want h or v", q(&first.v));
        }
        want.first = first.v.clone();
    }
    if let Some(g) = shown_geom(h).filter(|g| !g.preset.starts_with("bentConnector")) {
        if first.set {
            bail!(
                "first is for elbow connectors (bentConnector2-5), not {}",
                g.preset
            );
        }
        want.first = String::new();
    }
    prop::set(h, &c, &want)
}

/// shown_geom returns the geometry the views show, if there is one.
fn shown_geom(h: &Handle) -> Option<prop::GeomVal> {
    (prop::geometry().read)(h, 0).get()
}

/// checkElbows accepts elbows written back as shown; moving them is done
/// through adj (the elbow positions as fractions of the box).
pub(crate) fn check_elbows(h: &Handle, u: &Units, want: &[[f64; 2]]) -> Result<()> {
    if !shown_geom(h).is_some_and(|g| g.preset.starts_with("bentConnector")) {
        bail!("elbows are for elbow connectors (bentConnector2-5)");
    }
    let cur = elbows(h)?;
    let same = |(p, w): (&geom::Pt, &[f64; 2])| {
        u.length(p.x) == pptx_derive::format_num(w[0])
            && u.length(p.y) == pptx_derive::format_num(w[1])
    };
    if cur.len() == want.len() && cur.iter().zip(want).all(same) {
        return Ok(());
    }
    let e = err_not_implemented();
    bail!(wrap e; "elbows: {e}; move elbows through adj (adj1..adj3, in 100000ths of the connector's box)")
}

/// elbows reads the elbow points the views show.
pub(crate) fn elbows(h: &Handle) -> Result<Vec<geom::Pt>> {
    let Some(g) = shown_geom(h) else {
        bail!("no geometry");
    };
    let (m, w, ht) = prop::local_frame(h)?;
    Ok(pptx_derive::connector_geom(&g.preset, &g.adj, w, ht, m)?.elbows)
}

impl Tx {
    /// glueEnd parses a glue reference as the views show it ("s12:3",
    /// "$cache:1") or "none", resolving the object on the slide; an object
    /// the slide lacks is not_found at field (from_glue or to_glue).
    pub(crate) fn glue_end(
        &self,
        field: &str,
        slide: &str,
        s: &str,
    ) -> Result<Option<prop::GlueEnd>> {
        if s == "none" {
            return Ok(None);
        }
        let Some((obj, site)) = s.rsplit_once(':') else {
            bail!(
                "glue {}: want object:site, such as s12:3 or $cache:1, or none",
                q(s)
            );
        };
        // A negative site is a schema fault checkFields records: kept where
        // the connector holds it.
        let Ok(site) = strconv::atoi(site) else {
            bail!("glue {}: site {} is not a site index", q(s), q(site));
        };
        if let Some(raw) = obj.strip_prefix('#') {
            // A glue id as the views show it when it names no single object
            // (dangling or shared): written as is.
            if raw.is_empty() {
                bail!("glue {}: empty id", q(s));
            }
            return Ok(Some(prop::GlueEnd {
                raw_id: raw.into(),
                site,
                ..Default::default()
            }));
        }
        let r = self
            .resolve_at(field, slide, obj)
            .map_err(|e| errorf!(wrap e; "glue {}: {e}", q(s)))?;
        let raw_id = self.ws.glue_id(&r)?;
        Ok(Some(prop::GlueEnd {
            raw_id,
            site,
            short: r.short(),
        }))
    }
}

/// bare_hex returns a hex value without its #, in upper case.
fn bare_hex(s: &str) -> String {
    strings::to_upper(s.strip_prefix('#').unwrap_or(s))
}

/// colorValue turns a plan colour into the value the views would show,
/// with the displayed hex derived on the handle's slide. A hex given next
/// to a reference must match the derived one. A system colour's displayed
/// value is the lastClr PowerPoint caches beside it: the one prev (the
/// colour shown now) carries when it is the same system colour, else the
/// hex given when there are no modifiers (as text.set writes it), else
/// none.
pub(crate) fn color_value(
    h: &Handle,
    cs: &ColorSpec,
    prev: Option<&ShownColor>,
) -> Result<ShownColor> {
    let mut c = Color::default();
    let mut kinds = 0;
    for (set, kind, val, comp) in [
        (cs.scheme.set, "scheme", cs.scheme.v.clone(), [0; 3]),
        (cs.rgb.set, "srgb", bare_hex(&cs.rgb.v), [0; 3]),
        (cs.sys.set, "sys", cs.sys.v.clone(), [0; 3]),
        (cs.preset.set, "prst", cs.preset.v.clone(), [0; 3]),
        (cs.hsl.set, "hsl", String::new(), cs.hsl.v),
        (cs.sc_rgb.set, "scrgb", String::new(), cs.sc_rgb.v),
    ] {
        if set {
            kinds += 1;
            c = Color {
                kind: kind.into(),
                val,
                comp,
                ..Default::default()
            };
        }
    }
    if kinds > 1 {
        bail!("colour: give one of scheme, rgb, sys, preset, hsl, scrgb or hex");
    }
    let hex_only = kinds == 0;
    if hex_only {
        if !cs.hex.set {
            bail!("colour: give scheme or hex");
        }
        if cs.mods.set {
            bail!("colour: modifiers go with scheme or rgb, not hex (hex is the displayed value)");
        }
        c = Color {
            kind: "srgb".into(),
            val: bare_hex(&cs.hex.v),
            ..Default::default()
        };
        // An rgb value of other than six hex digits is a schema fault
        // checkFields records: kept where the object holds it.
        if !valid_hex(&c.val) {
            bail!("colour: {} is not six hex digits", q(&c.val));
        }
    }
    if cs.mods.set {
        c.mods = cs.mods.v.iter().map(parse_mod).collect::<Result<_>>()?;
    }
    if c.kind == "sys" {
        match prev.map(|p| &p.color) {
            Some(p) if p.kind == "sys" && p.val == c.val && !p.last_clr.is_empty() => {
                c.last_clr = p.last_clr.clone()
            }
            _ if cs.hex.set && c.mods.is_empty() => {
                c.last_clr = bare_hex(&cs.hex.v);
                if !valid_hex(&c.last_clr) {
                    bail!("colour: hex {} is not #RRGGBB", q(&cs.hex.v));
                }
            }
            _ => {}
        }
    }
    let shown = prop::show_color(h, &c)?;
    if cs.hex.set && !hex_only && !strings::equal_fold(&cs.hex.v, &shown.hex) {
        bail!(
            "colour: hex {} does not match {}, which shows as {}; give the reference or the hex",
            cs.hex.v,
            show::color(Some(&shown)).as_str(),
            or_unknown(&shown.hex)
        );
    }
    Ok(shown)
}

/// orUnknown returns s, or "unresolved" when s is empty.
pub(crate) fn or_unknown(s: &str) -> &str {
    if s.is_empty() { "unresolved" } else { s }
}

/// validHex reports whether s is exactly six uppercase hexadecimal digits.
pub(crate) fn valid_hex(s: &str) -> bool {
    s.len() == 6 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F'))
}

/// parseMod reads one modifier as the views show it: "inv", or
/// {"lumMod": 75000}.
pub(crate) fn parse_mod(raw: &RawMessage) -> Result<pptx_derive::Mod> {
    if let Ok(name) = json::parse_string(raw) {
        return Ok(pptx_derive::Mod {
            name,
            ..Default::default()
        });
    }
    let mut members = json::raw_object(raw).unwrap_or_default().into_iter();
    let (Some((name, v)), None) = (members.next(), members.next()) else {
        bail!(
            "colour modifier {}: want \"name\" or {{\"name\": value}}",
            raw.as_str()
        );
    };
    let s = json::parse_string(&v);
    // The text of a number, written as one or in a string.
    let number = match &s {
        Err(_) if is_number(v.as_str()) => Some(v.as_str()),
        Ok(_) if v.first() == Some(&b'n') => Some(""),
        Ok(s) if is_number(s) => Some(s.as_str()),
        _ => None,
    };
    if let Some(n) = number {
        if strconv::parse_int(n, 10, 64).is_err() {
            bail!("colour modifier {name}: {n} is not a whole number");
        }
        return Ok(pptx_derive::Mod {
            name,
            val: n.into(),
        });
    }
    let Ok(val) = s else {
        bail!("colour modifier {name}: want a number");
    };
    Ok(pptx_derive::Mod { name, val })
}

/// is_number reports whether s is a JSON number and nothing else.
fn is_number(s: &str) -> bool {
    let b = s.as_bytes();
    b.first().is_some_and(|c| *c == b'-' || c.is_ascii_digit())
        && b.last().is_some_and(u8::is_ascii_digit)
        && json::valid(b)
}

/// fillValue turns a plan fill into the value the views would show.
pub(crate) fn fill_value(h: &Handle, f: &FillSpec) -> Result<Fill> {
    if f.none {
        return Ok(Fill {
            type_: "none".into(),
            ..Default::default()
        });
    }
    let color = f.color.clone().unwrap_or_default();
    let cur = (prop::fill().read)(h, 0).get();
    if color.type_.set {
        // A fill shown by type only ({"type": "gradFill"}, or "solid"
        // without a readable colour): writable back unchanged only. With
        // the xml read --detail full shows, it must be the fill held.
        if color.xml.set
            && !cur.is_some_and(|cur| cur.type_ == color.type_.v && cur.xml == color.xml.v)
        {
            let e = prop::err_read_only();
            bail!(wrap e; "fill: {e}: a {} fill is writable back unchanged only, and xml is not the fill the object holds", color.type_.v);
        }
        return Ok(Fill {
            type_: color.type_.v,
            ..Default::default()
        });
    }
    let prev = cur.and_then(|cur| cur.color);
    let c = color_value(h, &color, prev.as_deref()).map_err(|e| errorf!(wrap e; "fill: {e}"))?;
    Ok(Fill {
        type_: "solid".into(),
        color: Some(Rc::new(c)),
        ..Default::default()
    })
}

/// lineValue applies a plan line to the line shown.
pub(crate) fn line_value(
    h: &Handle,
    c: &prop::Codec<pptx_derive::Line>,
    u: &Units,
    l: &LineSpec,
) -> Result<pptx_derive::Line> {
    if l.none {
        return Ok(pptx_derive::Line {
            none: true,
            ..Default::default()
        });
    }
    let cur = (c.read)(h, 0).get().unwrap_or_default();
    let mut want = cur.clone();
    if let Some(color) = &l.color {
        want.none = false;
        want.color = None;
        want.fill_xml = String::new();
        if color.type_.set {
            if cur.fill_xml.is_empty()
                || show::fill_type(&cur.fill_xml) != color.type_.v
                || color.xml.set && color.xml.v != cur.fill_xml
            {
                let e = prop::err_read_only();
                bail!(wrap e; "line color: {e}: {} line fills are not editable; give a colour", color.type_.v);
            }
            want.fill_xml = cur.fill_xml;
        } else {
            let col = color_value(h, color, cur.color.as_deref())
                .map_err(|e| errorf!(wrap e; "line color: {e}"))?;
            want.color = Some(Rc::new(col));
        }
    }
    if want.none && (l.w.set || l.dash.set || l.cap.set || l.head.set || l.tail.set) {
        bail!("line: the line is none; give line.color to draw it");
    }
    if l.w.set {
        if l.w.v < 0.0 {
            bail!("line w: negative");
        }
        want.w = Some(u.to_emu(l.w.v));
    }
    if l.dash.set {
        want.dash = l.dash.v.clone();
    }
    if l.cap.set {
        want.cap = l.cap.v.clone();
    }
    if l.head.set {
        want.head = Some(parse_arrow(&l.head.v)?);
    }
    if l.tail.set {
        want.tail = Some(parse_arrow(&l.tail.v)?);
    }
    Ok(want)
}

/// parseArrow reads a line end as the views show it: "triangle" or
/// "triangle w=sm len=lg".
pub(crate) fn parse_arrow(s: &str) -> Result<Rc<Arrow>> {
    let f = strings::fields(s);
    let Some((typ, rest)) = f.split_first() else {
        bail!("arrow: empty");
    };
    let mut a = Arrow {
        type_: typ.to_string(),
        ..Default::default()
    };
    for x in rest {
        match x.split_once('=') {
            Some(("w", v)) => a.w = v.into(),
            Some(("len", v)) => a.len = v.into(),
            _ => bail!("arrow {}: want type [w=sm|med|lg] [len=sm|med|lg]", q(s)),
        }
    }
    Ok(Rc::new(a))
}

/// Templates for new objects, trimmed from a PowerPoint-authored deck: the
/// LibreOffice test file sd/qa/unit/data/pptx/connectors.pptx (MPL-2.0;
/// written by Microsoft Office PowerPoint 16.0000, listed powerpoint_native
/// in $PPTX_CORPUS/manifest.jsonl, sha256 in the cn-lc1-square-circle task),
/// slide1: the p:sp "Rectangle 1" (id 2) and the p:cxnSp "Connector: Elbow
/// 5" (id 6). Kept: the elements CT_Shape and CT_Connector require (the
/// non-visual properties with cNvPr, cNvSpPr or cNvCxnSpPr and nvPr, and an
/// empty spPr). Removed: the a16:creationId extension, the transform,
/// geometry, line, p:style, text body and glue, which the plan supplies
/// through the property codecs; the id and name are set by object.add.
pub(crate) const SP_TEMPLATE: &[u8] = include_bytes!("../fragments/sp.xml");
/// The connector's template; see SP_TEMPLATE.
pub(crate) const CXN_SP_TEMPLATE: &[u8] = include_bytes!("../fragments/cxnSp.xml");

/// The picture template, trimmed the same way from a PowerPoint 16 deck:
/// ShapeCrawler's ShapeCrawler.Tests/Assets/059_crop-images.pptx (MIT;
/// written by Microsoft Office PowerPoint 16.0000, listed powerpoint_native
/// in $PPTX_CORPUS/manifest.jsonl, sha256 0fcc2722...c11e7), slide1, the
/// p:pic "None" (id 7). Kept: what CT_Picture requires (p:nvPicPr with
/// p:cNvPr, p:cNvPicPr and p:nvPr; p:blipFill; p:spPr) and the a:blip that
/// holds the image. Removed: the a16:creationId extension, a:picLocks, the
/// blip's r:embed and SVG extension, a:stretch with a:fillRect, the
/// transform and the geometry, which the plan supplies through the
/// picture codecs (locks, image, svg, fit, fillRect, box, geom).
pub(crate) const PIC_TEMPLATE: &[u8] = include_bytes!("../fragments/pic.xml");

/// templateNS are the prefixes the templates use.
pub(crate) fn template_ns() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("p".to_string(), pptx_derive::PML[0].to_string()),
        ("a".to_string(), pptx_derive::DML[0].to_string()),
    ])
}

/// Add is object.add: a new shape or connector, in front of every other
/// object on the slide, holding the PowerPoint template above plus what
/// the plan specifies, written through the property codecs.
#[derive(Clone, Default)]
pub struct Add {
    pub slide: String,
    pub units: Units,
    pub spec: AddSpec,
}

impl Op for Add {
    fn name(&self) -> String {
        "object.add".into()
    }

    /// apply inserts a new object from a template and writes the specified fields.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let s = &self.spec;
        let part = t.slide_at("at", &self.slide)?;
        let tmpl = match s.kind.as_str() {
            "connector" => CXN_SP_TEMPLATE,
            "picture" => PIC_TEMPLATE,
            _ => SP_TEMPLATE,
        };
        let mut at = edit::front();
        if s.parent.set {
            let g = t.writable(&self.slide, &s.parent.v)?;
            if t.ws.kind(&g).unwrap_or_default() != "grpSp" {
                return Err(refuse_at(
                    "at",
                    "",
                    errorf!("{g} is not a group; add to the slide or a group"),
                ));
            }
            at = edit::in_front(&g);
        }
        let r =
            t.ws.insert_object(&part, tmpl, &template_ns(), &at)
                .map_err(|e| refuse_at("at", "", e))?;
        t.mark_made(&r, true);
        let h = t.ws.target(&r).map_err(|e| refuse_at("at", "", e))?;
        t.bind(&s.alias, &r).map_err(|e| refuse_at("as", "", e))?;
        let who = format!("the new {}", s.kind);
        s.fields().write(t, &h, &self.slide, &self.units, &who)?;
        // The template has no text body: text.Set gives the shape a p:txBody
        // with an empty a:bodyPr through Ensure, then its paragraphs.
        if s.html.set {
            text::set_with(&*h, &s.html.v, Some(Rc::new(h.rels())))
                .map_err(|e| refuse_at("html", &who, e))?;
        }
        if s.text.set {
            write_body(&h, &self.units, &s.text.v).map_err(|e| refuse_at("text", &who, e))?;
        }
        Ok(())
    }
}

impl NonVisual {
    /// field returns the first non-visual field set (descr, title, hidden,
    /// tx_box), the field a failure to write them is reported at.
    pub(crate) fn field(&self) -> &'static str {
        if self.descr.set {
            "descr"
        } else if self.title.set {
            "title"
        } else if self.hidden.set {
            "hidden"
        } else {
            "tx_box"
        }
    }
}

impl Fields {
    /// geomField returns the first geometry field set (geom, adj, path,
    /// custom), the field a failure to write the geometry is reported at.
    pub(crate) fn geom_field(&self) -> &'static str {
        if self.geom.set {
            "geom"
        } else if self.adj.set {
            "adj"
        } else if self.path.set {
            "path"
        } else {
            "custom"
        }
    }

    /// endsField returns the first endpoint field set (from, to, first), the
    /// field a failure to write a connector's endpoints is reported at.
    pub(crate) fn ends_field(&self) -> &'static str {
        if self.from.set {
            "from"
        } else if self.to.set {
            "to"
        } else {
            "first"
        }
    }
}

impl PictureFields {
    /// field returns the first picture field set (image, svg, crop, fit,
    /// fill_rect, locks), the field a failure to write them is reported at.
    pub(crate) fn field(&self) -> &'static str {
        if self.image.set {
            "image"
        } else if self.svg.set {
            "svg"
        } else if self.crop.set {
            "crop"
        } else if self.fit.set {
            "fit"
        } else if self.fill_rect.set {
            "fill_rect"
        } else {
            "locks"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// modifier reads raw as parse_mod does: "name=value", or the error.
    fn modifier(raw: &str) -> String {
        match parse_mod(&RawMessage::from(raw)) {
            Ok(m) => format!("{}={}", m.name, m.val),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn reads_colour_modifiers() {
        assert_eq!(modifier("\"inv\""), "inv=");
        assert_eq!(modifier("{\"lumMod\": 75000}"), "lumMod=75000");
        assert_eq!(modifier("{\"lumMod\": \"-5\"}"), "lumMod=-5");
        assert_eq!(modifier("{\"lumMod\": \"5 \"}"), "lumMod=5 ");
        assert_eq!(
            modifier("{\"lumMod\": \"1e3\"}"),
            "colour modifier lumMod: 1e3 is not a whole number"
        );
        assert_eq!(
            modifier("{\"lumMod\": [1]}"),
            "colour modifier lumMod: want a number"
        );
        assert_eq!(
            modifier("{}"),
            "colour modifier {}: want \"name\" or {\"name\": value}"
        );
    }

    #[test]
    fn reads_line_ends_and_hex() {
        let a = parse_arrow(" triangle  w=sm len=lg ").expect("an arrow");
        assert_eq!(
            (a.type_.as_str(), a.w.as_str(), a.len.as_str()),
            ("triangle", "sm", "lg")
        );
        assert!(
            valid_hex("09AF00")
                && !valid_hex("09af00")
                && !valid_hex("09AF0")
                && !valid_hex("é9AF0")
        );
    }
}
