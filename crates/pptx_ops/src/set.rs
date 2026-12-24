use crate::*;
use gostd::fmt::{q, v_f64};
use gostd::json::Value;
use gostd::{Result, bail, errorf, strings};
use pptx_derive::{Adjust, Autofit};
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;
use pptx_ops_prop as prop;
use pptx_ops_prop::Units;
use pptx_ops_text as text;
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
        let s = &self.spec;
        let r = t.placed(&self.slide, &s.target)?;
        if t.is_table(&r) {
            return t.set_table(&r, &self.units, s);
        }
        let h = t.target(&self.slide, &s.target)?;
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
        if s.text_block.set {
            f.kept_field(
                &h,
                &mut || write_body(&h, &self.units, &s.text_block.v),
                &["text_block"],
            )
            .map_err(|e| refuse_at("text_block", &who, e))?;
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
            let msg = fault.to_string();
            let at = lead_path(&msg, &|name| name == field);
            return Err(gostd::Error::of(text::RangeError {
                field: if at.is_empty() { field } else { at }.into(),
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
    /// Body (the plan's text_block) is checked with the rest at compile, but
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

impl Fields {
    /// first_set returns the name of the first field given, None when none
    /// is.
    pub(crate) fn first_set(&self) -> Option<&'static str> {
        let more = &self.non_visual;
        [
            (self.name.set, "name"),
            (self.transform.any(), self.transform.field()),
            (self.geom.set, "geom"),
            (self.adj.set, "adj"),
            (self.path.set, "path"),
            (self.custom.set, "custom"),
            (self.fill.set, "fill"),
            (self.line.set, "line"),
            (self.start.set, "from_glue"),
            (self.end.set, "to_glue"),
            (self.from.set, "from"),
            (self.to.set, "to"),
            (self.first.set, "first"),
            (self.elbows.set, "elbows"),
            (self.pic.any(), self.pic.field()),
            (self.body.set, "text_block"),
            (more.descr.set, "descr"),
            (more.title.set, "title"),
            (more.hidden.set, "hidden"),
            (more.tx_box.set, "tx_box"),
        ]
        .into_iter()
        .find_map(|(set, name)| set.then_some(name))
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
            body: self.text_block.clone(),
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
            body: self.text_block.clone(),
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
                    &mut || {
                        let c = prop::glue(el);
                        let held = (c.read)(h, 0).get().flatten();
                        let want = t.glue_end(field, slide, &spec.v, held.as_ref())?;
                        prop::set(h, &c, &want.map(|g| g.end))
                    },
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
        return Err(missing_field("path", "the custom geometry's path"));
    }
    if custom {
        bail!(
            "path: geom {} is a preset; give geom custom (or leave geom out) with a path",
            pptx_show::geom(false, &geom.v)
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
            return Err(missing_field(
                "geom",
                "the object has no geometry to adjust",
            ));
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
        let name = if from.set { "to" } else { "from" };
        let why = format!("the endpoints are not derived: {}", cur.reason());
        return Err(missing_field(name, &why));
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
        let mut fields = s.fields();
        if !fields.name.set {
            fields.name = some(s.new_name(&r));
        }
        for (field, name, spec, end) in [
            ("from_glue", "from", &s.start, &mut fields.from),
            ("to_glue", "to", &s.end, &mut fields.to),
        ] {
            if spec.set && !end.set {
                *end = t.glued_point(&self.slide, &self.units, (field, name), &spec.v)?;
            }
        }
        if s.kind == "connector" && !s.line.set {
            // A connector is nothing but its line.
            let color = Some(crate::paint::text_color());
            fields.line = some(LineSpec {
                color,
                ..Default::default()
            });
        }
        fields.write(t, &h, &self.slide, &self.units, &who)?;
        // The template has no text body: text.Set gives the shape a p:txBody
        // with an empty a:bodyPr through Ensure, then its paragraphs.
        if s.html.set {
            text::set_with(&*h, &s.html.v, Some(Rc::new(h.rels())))
                .map_err(|e| refuse_at("html", &who, e))?;
        }
        if s.text_block.set {
            write_body(&h, &self.units, &s.text_block.v)
                .map_err(|e| refuse_at("text_block", &who, e))?;
        }
        Ok(())
    }
}

impl Tx {
    /// glued_point returns the point, in the plan's units, of an end of a new
    /// connector that is glued with s and given no point: its site's. fields
    /// are the plan's fields for the glue and for the point.
    fn glued_point(
        &self,
        slide: &str,
        u: &Units,
        fields: (&str, &str),
        s: &str,
    ) -> Result<Opt<[f64; 2]>> {
        let (glue, name) = fields;
        let end = self.glue_end(glue, slide, s, None);
        let Some(end) = end.map_err(|e| refuse_at(glue, "", e))? else {
            return Ok(Opt::default());
        };
        match end.site {
            Ok(site) => Ok(some([u.of_emu(site.pt.x), u.of_emu(site.pt.y)])),
            Err(err) => Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                glue,
                "give {name}, the end's point: {err}"
            )
            .into()),
        }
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
