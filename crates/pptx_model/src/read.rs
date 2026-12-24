use crate::*;
use gostd::errors;
use gostd::fmt::q;
use ooxml_tree::{Document, Node};
use pptx_derive::{DML, Link, MC, PML, Parent, Placeholders, REL, attr_ns, child, path};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// reader builds the model of one slide.
pub(crate) struct Reader<'a> {
    pub(crate) d: &'a Deck,
    pub(crate) s: Slide,
    pub(crate) sld: Document,
    pub(crate) rels: Rc<opc::Rels>,
    /// the layout's placeholders
    pub(crate) lay: Placeholders,
    /// the master's placeholders
    pub(crate) mst: Placeholders,
    /// master root (p:sldMaster)
    pub(crate) mroot: Option<Node>,
    /// colour map, scheme and format scheme
    pub(crate) cc: pptx_derive::ColorCtx,
    pub(crate) seen: HashMap<String, i64>,
    pub(crate) by_raw: HashMap<String, Vec<Rc<Object>>>,
    pub(crate) z: i64,
}

impl Deck {
    /// ReadSlide builds the read model of the slide with the given part name.
    /// It only reads; nothing in the package is modified.
    pub fn read_slide(&self, part: &str) -> gostd::Result<Rc<Slide>> {
        let doc = self.pkg.part(part)?.tree()?;
        let mut r = Reader {
            d: self,
            s: Slide {
                part: part.to_string(),
                name: short_name(part),
                w: self.w,
                h: self.h,
                omitted: RefCell::new(self.omitted.clone()),
                ..Default::default()
            },
            sld: doc,
            rels: self.pkg.rels(part)?,
            lay: Placeholders::default(),
            mst: Placeholders::default(),
            mroot: None,
            cc: Default::default(),
            seen: HashMap::new(),
            by_raw: HashMap::new(),
            z: 0,
        };
        r.load_context(part);
        let Some(tree) = path(root_of(doc), PML, &["cSld", "spTree"]) else {
            r.omit("spTree", "slide has no p:cSld/p:spTree");
            return Ok(Rc::new(r.s));
        };
        r.walk(tree, "", pptx_derive::root(), None, None, None);
        r.resolve_glue();
        r.hazards();
        Ok(Rc::new(r.s))
    }
}

impl Reader<'_> {
    /// omit records a slide-level omission.
    fn omit(&mut self, prop: &str, reason: &str) {
        self.s.omitted.get_mut().push(Omission {
            prop: prop.to_string(),
            reason: reason.into(),
        });
    }

    /// unreadable records a layout, master or theme that cannot be read.
    fn unreadable(&mut self, what: &str, err: &gostd::Error) {
        self.omit(what, &format!("unreadable: {}", cli::explain(err)));
    }

    /// loadContext loads the layout, master and theme and resolves the colour
    /// map and theme fonts.
    pub(crate) fn load_context(&mut self, part: &str) {
        // A layout, master or theme that cannot be read is a defect the
        // slide did not make: what it would supply is left out with a note,
        // and the slide's own objects are still read (docs/contract.md,
        // section 10).
        let mut lay_name = String::new();
        let mut lay = None;
        let mut lay_noted = false;
        match self.d.related(part, ooxml_ctypes::REL_SLIDE_LAYOUT) {
            Ok(l) => (lay_name, lay) = l,
            Err(err) => {
                self.unreadable("layout", &err);
                lay_noted = true;
            }
        }
        let mut mst = None;
        let mut mst_noted = false;
        if lay.is_some() {
            self.lay = Placeholders::of(path(root_of(lay), PML, &["cSld", "spTree"]));
            match self.d.related(&lay_name, ooxml_ctypes::REL_SLIDE_MASTER) {
                Ok((_, m)) => mst = m,
                Err(err) => {
                    self.unreadable("master", &err);
                    mst_noted = true;
                }
            }
        } else if !lay_noted {
            self.omit("layout", "slide has no layout relationship");
        }
        let mut theme = None;
        if mst.is_some() {
            self.mroot = root_of(mst);
            self.mst = Placeholders::of(path(self.mroot, PML, &["cSld", "spTree"]));
            let m_name = self.master_name(&lay_name);
            if !m_name.is_empty() {
                match self.d.related(&m_name, ooxml_ctypes::REL_THEME) {
                    Ok((_, t)) => theme = t,
                    Err(err) => self.unreadable("theme", &err),
                }
            }
        } else if lay.is_some() && !mst_noted {
            self.omit("master", "layout has no master relationship");
        }
        // The colour map with the slide's or layout's override, the scheme
        // and the format scheme: the same context the property codecs use.
        self.cc = pptx_derive::slide_color_ctx(
            root_of(self.sld),
            root_of(lay),
            root_of(mst),
            root_of(theme),
        );
        if theme.is_none() {
            self.omit("theme", "no theme reachable from the slide's master");
            return;
        }
        let te = child(root_of(theme), DML, "themeElements");
        let mut fonts = BTreeMap::new();
        if let Some(fs) = child(te, DML, "fontScheme") {
            for (el, font) in [("majorFont", "mj"), ("minorFont", "mn")] {
                let fe = child(fs, DML, el);
                for (el, script) in [("latin", "lt"), ("ea", "ea"), ("cs", "cs")] {
                    if let Some(tf) = child(fe, DML, el).and_then(|n| n.attr("typeface"))
                        && !tf.is_empty()
                    {
                        fonts.insert(format!("+{font}-{script}"), tf.into_owned());
                    }
                }
            }
        }
        *self.s.fonts.get_mut() = fonts;
        let names = [
            "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5",
            "accent6", "hlink", "folHlink",
        ];
        let mut colors = BTreeMap::new();
        for n in names
            .into_iter()
            .chain(self.cc.map.0.keys().map(String::as_str))
        {
            let c = pptx_derive::Color {
                kind: "scheme".to_string(),
                val: n.to_string(),
                ..Default::default()
            };
            if let Some(Ok(res)) = self
                .cc
                .scheme
                .as_ref()
                .map(|s| s.resolve(&c, &self.cc.map, None))
            {
                colors.insert(n.to_string(), format!("#{}", res.hex));
            }
        }
        *self.s.colors.get_mut() = colors;
    }
}

/// rootOf returns the document root, or nil for a nil document.
pub(crate) fn root_of(d: impl Into<Option<Document>>) -> Option<Node> {
    d.into().and_then(Document::root)
}

impl Reader<'_> {
    /// masterName returns the name of the slide master related to the layout.
    pub(crate) fn master_name(&self, lay_name: &str) -> String {
        self.d
            .related(lay_name, ooxml_ctypes::REL_SLIDE_MASTER)
            .map(|(name, _)| name)
            .unwrap_or_default()
    }
}

/// objectKinds maps object element names to kinds.
fn object_kind(local: &str) -> Option<&'static str> {
    Some(match local {
        "sp" => SHAPE,
        "cxnSp" => CONNECTOR,
        "grpSp" => GROUP,
        "pic" => PICTURE,
        "graphicFrame" | "contentPart" => OTHER,
        _ => return None,
    })
}

impl Reader<'_> {
    /// walk visits the children of a shape tree or group. pobj is the id of
    /// the enclosing group object ("" at the top level), pp its
    /// child-to-slide map (ppErr set when it could not be derived), gfill
    /// the group's fill for a:grpFill, source the enclosing
    /// mc:AlternateContent if any.
    pub(crate) fn walk(
        &mut self,
        container: Node,
        pobj: &str,
        pp: Parent,
        pp_err: Option<&gostd::Error>,
        gfill: Option<&Rc<Fill>>,
        source: Option<Node>,
    ) {
        for e in container.elements_seq() {
            if pptx_derive::is(e, MC, "AlternateContent") {
                let b = pptx_derive::select_branch(e);
                let Some(node) = b.node else {
                    self.omit(
                        "mc:AlternateContent",
                        "no supported Choice and no Fallback; skipped",
                    );
                    continue;
                };
                let before = self.s.objects.get_mut().len();
                self.walk(node, pobj, pp, pp_err, gfill, source.or(Some(e)));
                let branch = if b.fallback {
                    "Fallback".to_string()
                } else {
                    format!("Choice Requires={}", b.requires)
                };
                for o in &self.s.objects.get_mut()[before..] {
                    o.prop("mc.branch", branch.clone(), FROM_SLIDE);
                }
                continue;
            }
            let Some(kind) = object_kind(e.local()) else {
                continue;
            };
            if !(pptx_derive::in_(e, PML) || e.local() == "contentPart") {
                continue;
            }
            if let Some(raw) = stored_id(e)
                && !addressable(&raw)
            {
                // No address names it, so read leaves it (and a group's
                // members) out with a note rather than show an address
                // every operation refuses. An object with no cNvPr at all
                // (a p:contentPart may have none) is still shown, its raw
                // XML kept, with id in its omitted list.
                self.omit(
                    e.name(),
                    &format!("cNvPr id {}, which no address can name; left out", q(&raw)),
                );
                continue;
            }
            let o = self.object(e, kind, pobj, pp, pp_err, gfill, source);
            if kind == GROUP {
                let placed = match pp_err {
                    Some(err) => Err(err.clone()),
                    None => self.group_parent(&o, e, pp),
                };
                match placed {
                    Ok(cp) => self.walk(e, &o.id, cp, None, o.fill.as_ref(), source),
                    Err(err) => self.walk(
                        e,
                        &o.id,
                        Parent::default(),
                        Some(&err),
                        o.fill.as_ref(),
                        source,
                    ),
                }
            }
        }
    }

    /// groupParent records the stored transform of group o, whose element is
    /// e, and returns the map from its child space to the slide.
    fn group_parent(&self, o: &Object, e: Node, pp: Parent) -> gostd::Result<Parent> {
        if o.stored.is_none() {
            return Err(errors::new("group has no transform"));
        }
        let gx = pptx_derive::read_group_xfrm(pptx_derive::xfrm_elem(e))?.float();
        *o.group.borrow_mut() = Some(Rc::new(gx));
        pp.child(gx)
    }
}

/// nvOf returns the non-visual properties element (p:nvSpPr and so on).
pub(crate) fn nv_of(e: Node) -> Option<Node> {
    e.elements_seq().find(|c| c.local().starts_with("nv"))
}

/// childLocal returns the first child with the given local name, or nil.
pub(crate) fn child_local(n: Option<Node>, local: &str) -> Option<Node> {
    n?.elements_seq().find(|c| c.local() == local)
}

/// attr returns an attribute's value, "" when absent.
fn attr(n: Node, name: &str) -> String {
    n.attr(name).unwrap_or_default().into_owned()
}

/// bool_attr reads an xsd:boolean attribute whose schema default is false.
fn bool_attr(n: Node, name: &str) -> gostd::Result<bool> {
    match pptx_derive::attr_bool(n, name) {
        Err(err) if pptx_derive::absent(&err) => Ok(false),
        r => r,
    }
}

impl Object {
    /// omit records an omitted property on the object.
    pub(crate) fn omit(&self, prop: &str, reason: impl Into<Rc<str>>) {
        self.omitted.borrow_mut().push(Omission {
            prop: prop.to_string(),
            reason: reason.into(),
        });
    }

    /// setOrigin records the origin of a property.
    pub(crate) fn set_origin(&self, prop: &str, origin: &str) {
        self.origin
            .borrow_mut()
            .insert(prop.to_string(), origin.to_string());
    }

    /// prop records an additional modelled value.
    pub(crate) fn prop(&self, key: &str, value: impl Into<Cow<'static, str>>, origin: &str) {
        self.props.borrow_mut().push(Prop {
            key: key.to_string(),
            value: value.into(),
            origin: origin.to_string(),
        });
    }
}

impl Reader<'_> {
    /// object builds a read-model object from its element.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn object(
        &mut self,
        e: Node,
        kind: &str,
        pobj: &str,
        pp: Parent,
        pp_err: Option<&gostd::Error>,
        gfill: Option<&Rc<Fill>>,
        source: Option<Node>,
    ) -> Rc<Object> {
        let mut o = Object {
            kind: kind.to_string(),
            node: Some(e),
            source: source.or(Some(e)),
            z: self.z,
            parent: pobj.to_string(),
            ..Default::default()
        };
        self.z += 1;
        let nv = nv_of(e);
        if let Some(c) = child_local(nv, "cNvPr") {
            o.raw_id = attr(c, "id");
            o.name = attr(c, "name");
            match bool_attr(c, "hidden") {
                Ok(h) => o.hidden = h,
                Err(err) => o.omit("hidden", err.to_string()),
            }
            o.descr = attr(c, "descr");
            o.title = attr(c, "title");
        } else {
            o.omit("id", "no cNvPr");
        }
        if kind == SHAPE
            && let Some(c) = child_local(nv, "cNvSpPr")
        {
            match bool_attr(c, "txBox") {
                Ok(tb) => o.tx_box = tb,
                Err(err) => o.omit("txBox", err.to_string()),
            }
        }
        let n = self.seen.entry(o.raw_id.clone()).or_default();
        *n += 1;
        o.id = format!("s{}", o.raw_id);
        if *n > 1 {
            o.id += &format!("~{n}");
        }

        if kind == OTHER {
            o.type_ = other_type(e).to_string();
        }

        // Placeholder chain.
        let (chain, last, is_ph) = pptx_derive::placeholder_chain(e, &self.lay, &self.mst);
        let mut ph_type = String::new();
        if is_ph {
            let ph = pptx_derive::read_ph(e).unwrap_or_default();
            o.ph = Some(Rc::new(Placeholder {
                type_: ph.type_,
                idx: ph.idx,
            }));
            ph_type = last.eff_type();
            if chain.get(1).is_none_or(|l| l.origin != FROM_LAYOUT) {
                o.omit("ph.layout", "no matching placeholder on the layout");
            }
        }

        // Transform: the same read half as the transform property codec.
        let tr = pptx_derive::read_transform(&chain, pp, pp_err);
        if let Some(err) = &tr.stored_err {
            o.omit("box", err.to_string());
        } else {
            o.stored = Some(Rc::new(tr.stored.float()));
            o.set_origin("box", &tr.origin);
            o.m = tr.placed.m;
            if let Some(err) = &tr.place_err {
                o.omit("box", err.to_string());
            } else {
                let pl = tr.placed;
                o.box_ = Some(Rc::new(pl.box_));
                if pl.skew > 0.0 {
                    let skew = gostd::strconv::format_float(pl.skew, 'g', 3, 64);
                    o.prop(
                        "box.skew",
                        skew + " degrees, within tolerance; the box keeps the mapped x axis",
                        FROM_SLIDE,
                    );
                }
            }
        }

        let sp_pr = child(e, PML, "spPr");
        let style = child(e, PML, "style").or_else(|| {
            chain
                .iter()
                .skip(1)
                .find_map(|l| child(l.elem, PML, "style"))
        });
        let own = |elem| {
            [Link {
                elem,
                origin: FROM_SLIDE.to_string(),
            }]
        };

        match kind {
            GROUP => o.fill = self.fill(&o, &own(child(e, PML, "grpSpPr")), None, gfill, true),
            SHAPE | CONNECTOR | PICTURE => {
                self.geometry(&o, &chain);
                if kind == SHAPE {
                    o.fill = self.fill(&o, &sp_chain(&chain), style, gfill, false);
                } else if kind == CONNECTOR && pptx_derive::fill_elem(sp_pr).is_some() {
                    // A connector's own fill only: connector paths are never
                    // filled, so its style's fill reference has nothing to show.
                    o.fill = self.fill(&o, &own(sp_pr), None, None, false);
                }
                o.line = self.line(&o, &sp_chain(&chain), style);
                if kind == PICTURE {
                    self.picture(&o, e);
                }
                if kind != CONNECTOR {
                    self.text(&o, e, &chain, style, &ph_type);
                }
                let geom = get(&o.geom);
                if kind == CONNECTOR
                    || geom.is_some_and(|g| pptx_derive::is_connector_preset(&g.preset))
                {
                    self.connector(&o, nv);
                }
                if kind != CONNECTOR {
                    self.sites(&o);
                }
            }
            _ => {
                if sp_pr.is_some() {
                    o.line = self.line(&o, &sp_chain(&chain), style);
                }
                if o.type_ == "table" {
                    self.table(&o, e);
                }
                if o.type_ == "smartart" {
                    o.omit(
                        "children",
                        "SmartArt's stored drawing (dsp) shapes are not projected as children yet",
                    );
                }
            }
        }
        let o = Rc::new(o);
        self.by_raw
            .entry(o.raw_id.clone())
            .or_default()
            .push(o.clone());
        self.s.objects.get_mut().push(o.clone());
        o
    }
}

/// spChain maps a chain to its spPr elements.
pub(crate) fn sp_chain(chain: &[Link]) -> Vec<Link> {
    chain
        .iter()
        .map(|l| Link {
            elem: child(l.elem, PML, "spPr"),
            origin: l.origin.clone(),
        })
        .collect()
}

/// otherType classifies a graphic frame or content part.
pub(crate) fn other_type(e: Node) -> &'static str {
    if e.local() == "contentPart" {
        return "ink";
    }
    let Some(gd) = path(e, DML, &["graphic", "graphicData"]) else {
        return "graphicFrame";
    };
    let uri = attr(gd, "uri");
    if uri.ends_with("/table") {
        "table"
    } else if uri.ends_with("/chart") || uri.contains("chartex") {
        "chart"
    } else if uri.ends_with("/diagram") {
        "smartart"
    } else if uri.ends_with("/ole") {
        "ole"
    } else {
        "graphicFrame"
    }
}

impl Reader<'_> {
    /// geometry resolves the object's geometry and path.
    pub(crate) fn geometry(&self, o: &Object, chain: &[Link]) {
        // The same read half as the geometry codec.
        let Some((dg, origin)) = pptx_derive::read_geom(chain) else {
            if o.kind != GROUP {
                o.omit(
                    "geom",
                    "no prstGeom or custGeom on the object or its placeholders",
                );
            }
            return;
        };
        o.set_origin("geom", &origin);
        if !dg.custom {
            *o.geom.borrow_mut() = Some(Rc::new(Geometry {
                preset: dg.preset,
                adj: dg.adj,
                ..Default::default()
            }));
            return;
        }
        let mut g = Geometry {
            custom: true,
            ..Default::default()
        };
        if let Some(stored) = &o.stored {
            let cgm = pptx_derive::read_custom_geom(dg.elem);
            let (kx, ky) = if o.box_.is_some() {
                pptx_derive::axis_scales(o.m)
            } else {
                (1.0, 1.0)
            };
            match pptx_derive::custom_paths(
                &cgm,
                stored.w,
                stored.h,
                kx,
                ky,
                &mut pptx_derive::format_num,
            ) {
                Err(err) => o.omit("geom.path", err.to_string()),
                Ok(paths) => {
                    let parts: Vec<&str> = paths
                        .iter()
                        .map(|p| p.d.as_str())
                        .filter(|d| !d.is_empty())
                        .collect();
                    g.path = parts.join(" ");
                    if g.path.is_empty() {
                        // No commands at all: nothing to show or to write back.
                        o.omit("geom.path", "custom geometry has no path commands");
                    } else {
                        g.paths = paths;
                    }
                }
            }
            match pptx_derive::show_custom(&cgm, kx, ky) {
                Err(err) => o.omit("geom.custom", err.to_string()),
                Ok(sc) => g.parts = Some(Rc::new(sc)),
            }
        } else {
            o.omit("geom.path", "no transform: path extent unknown");
        }
        *o.geom.borrow_mut() = Some(Rc::new(g));
    }

    /// sites resolves the object's connection sites.
    pub(crate) fn sites(&self, o: &Object) {
        let geom = get(&o.geom);
        let (Some(geom), Some(_), Some(stored)) = (geom, &o.box_, &o.stored) else {
            return;
        };
        let sites = if geom.custom {
            let sp_pr = child(o.node, PML, "spPr");
            let cgm = pptx_derive::read_custom_geom(child(sp_pr, DML, "custGeom"));
            if cgm.cxn.is_empty() {
                return;
            }
            pptx_derive::custom_sites(&cgm, stored.w, stored.h, o.m)
        } else if pptx_derive::has_site_table(&geom.preset) {
            pptx_derive::preset_sites(&geom.preset, &geom.adj, stored.w, stored.h, o.m)
        } else {
            o.omit(
                "sites",
                format!("preset {} is not in the connection-site table", geom.preset),
            );
            return;
        };
        match sites {
            Ok(s) => *o.sites.borrow_mut() = s,
            Err(err) => o.omit("sites", err.to_string()),
        }
    }

    /// picture reads a p:pic's image and SVG parts with their media facts,
    /// its blip fill (crop, fit, fill rectangle) and its locks, through the
    /// same derive calls as the picture codecs.
    pub(crate) fn picture(&self, o: &Object, e: Node) {
        let mut pic = PicProps::default();
        let bf = child(e, PML, "blipFill");
        if bf.is_none() {
            o.omit("crop", "no p:blipFill");
        } else {
            match pptx_derive::read_pic_fill(bf) {
                Err(err) => o.omit("crop", err.to_string()),
                Ok(f) => pic.fill = Some(Rc::new(f)),
            }
        }
        match pptx_derive::read_pic_locks(path(e, PML, &["nvPicPr", "cNvPicPr"])) {
            Err(err) => o.omit("locks", err.to_string()),
            Ok(locks) => pic.locks = pptx_derive::true_locks(&locks),
        }
        if let Some(blip) = child(bf, DML, "blip") {
            self.blip(o, blip, &mut pic);
        } else {
            o.omit("image", "no a:blip");
        }
        *o.pic.borrow_mut() = Some(Rc::new(pic));
    }

    /// blip reads the image and SVG parts of a picture's a:blip.
    fn blip(&self, o: &Object, blip: Node, pic: &mut PicProps) {
        if let Some(rid) = attr_ns(blip, REL, "embed") {
            let (image, media) = self.media(o, "image", &rid);
            *o.image.borrow_mut() = image;
            pic.media = media;
        } else if attr_ns(blip, REL, "link").is_some() {
            o.omit("image", "linked image (r:link), not embedded");
        }
        if let Some(sb) = pptx_derive::svg_blip(blip) {
            if let Some(rid) = attr_ns(sb, REL, "embed") {
                (pic.svg, pic.svg_media) = self.media(o, "svg", &rid);
            } else {
                o.omit("svg", "asvg:svgBlip without r:embed");
            }
        }
    }

    /// media resolves an embedding relationship id to its target and, for a
    /// part in the package, the part's media facts.
    pub(crate) fn media(
        &self,
        o: &Object,
        prop: &str,
        rid: &str,
    ) -> (String, Option<Rc<MediaFacts>>) {
        let Some(rel) = self.rels.get(rid) else {
            o.omit(prop, format!("relationship {rid} not found"));
            return (String::new(), None);
        };
        if rel.external() {
            return (rel.target, None);
        }
        let t = match self.rels.target_part(&rel) {
            Ok(t) => t,
            Err(err) => {
                o.omit(prop, err.to_string());
                return (String::new(), None);
            }
        };
        match self.d.media_facts(&t) {
            Err(err) => {
                o.omit(&format!("{prop}.media"), err.to_string());
                (t, None)
            }
            Ok(m) => {
                if prop == "image" && !m.media.has_px {
                    o.omit("media.px", m.media.px_reason.clone());
                }
                (t, Some(m))
            }
        }
    }

    /// connector resolves the connector's glue and endpoints.
    pub(crate) fn connector(&self, o: &Object, nv: Option<Node>) {
        let mut c = Conn::default();
        if let Some(cn) = child_local(nv, "cNvCxnSpPr") {
            for (el, dst) in [("stCxn", &mut c.start), ("endCxn", &mut c.end)] {
                let Some(n) = child(cn, DML, el) else {
                    continue;
                };
                let idx = attr(n, "idx");
                match gostd::strconv::atoi(&idx) {
                    Ok(site) => {
                        *dst = Some(Rc::new(Glue {
                            raw_id: attr(n, "id"),
                            site,
                            ..Default::default()
                        }))
                    }
                    Err(_) => o.omit(el, format!("glue site index {} is not an integer", q(&idx))),
                }
            }
        }
        match self.endpoints(o) {
            Ok(g) => {
                (c.from, c.to, c.elbows, c.curve) = (g.from, g.to, g.elbows, g.curve);
                c.first = RefCell::new(g.first);
            }
            // Endpoints not derived: keep only glue.
            Err(reason) => {
                o.omit("from", reason);
                c.first = RefCell::new("?".to_string());
            }
        }
        *o.conn.borrow_mut() = Some(Rc::new(c));
    }

    /// endpoints derives a connector's endpoints and path, or says why it
    /// cannot.
    fn endpoints(&self, o: &Object) -> Result<pptx_derive::Connector, String> {
        let geom = get(&o.geom).ok_or("no geometry")?;
        if geom.custom {
            return Err("custom geometry connector: endpoints not derived".to_string());
        }
        if !pptx_derive::is_connector_preset(&geom.preset) {
            return Err(format!("preset {} is not a connector preset", geom.preset));
        }
        let (Some(_), Some(stored)) = (&o.box_, &o.stored) else {
            return Err("no slide-space transform".to_string());
        };
        pptx_derive::connector_geom(&geom.preset, &geom.adj, stored.w, stored.h, o.m)
            .map_err(|err| err.to_string())
    }

    /// resolveGlue maps glue ids to object ids. An id shared by several
    /// objects is ambiguous and resolves to none of them.
    pub(crate) fn resolve_glue(&mut self) {
        let mut shared: HashMap<&str, SharedGlue> = HashMap::new();
        for o in self.s.objects.get_mut().iter() {
            let Some(conn) = get(&o.conn) else {
                continue;
            };
            for (g, which) in [(&conn.start, "start"), (&conn.end, "end")] {
                let Some(g) = g else {
                    continue;
                };
                let Some((raw, objs)) = self.by_raw.get_key_value(&g.raw_id) else {
                    continue;
                };
                match objs.as_slice() {
                    [] => {}
                    [one] => *g.id.borrow_mut() = one.id.clone(),
                    objs => {
                        let a = shared
                            .entry(raw)
                            .or_insert_with(|| SharedGlue::new(raw, objs));
                        *g.candidates.borrow_mut() = a.ids.clone();
                        o.omit(which, a.reason.clone());
                    }
                }
            }
        }
    }

    /// hazards detects stale, dangling, group_frame and off_page hazards.
    pub(crate) fn hazards(&mut self) {
        let objects = self.s.objects.get_mut();
        let by_id: HashMap<&str, &Rc<Object>> =
            objects.iter().map(|o| (o.id.as_str(), o)).collect();
        let mut found = Vec::new();
        for o in objects.iter() {
            let mut hazard = |kind: &str, reason: &str, detail: String| {
                found.push(Hazard {
                    kind: kind.to_string(),
                    at: o.id.clone(),
                    reason: reason.to_string(),
                    detail,
                })
            };
            if let Some(c) = get(&o.conn)
                && o.kind == CONNECTOR
            {
                for (g, end, which) in [(&c.start, c.from, "start"), (&c.end, c.to, "end")] {
                    let Some(g) = g else {
                        continue;
                    };
                    let stale = format!("{which}.stale");
                    if !g.candidates.borrow().is_empty() {
                        o.omit(&stale, "glue target ambiguous; staleness unknown");
                        continue;
                    }
                    let id = get(&g.id);
                    let Some(t) = by_id.get(id.as_str()).filter(|_| !id.is_empty()) else {
                        hazard(
                            "dangling_glue",
                            "",
                            format!(
                                "{which} glued to id {}, which is not on the slide",
                                g.raw_id
                            ),
                        );
                        continue;
                    };
                    let site = usize::try_from(g.site)
                        .ok()
                        .and_then(|i| t.sites.borrow().get(i).copied());
                    if let Some(site) = site {
                        g.side.set(t.side(site.pt));
                    }
                    if *c.first.borrow() == "?" {
                        o.omit(&stale, "endpoint not derived; staleness unknown");
                        continue;
                    }
                    let count = t.sites.borrow().len();
                    if count == 0 {
                        o.omit(
                            &stale,
                            format!("target {} has no derived sites; staleness unknown", t.id),
                        );
                        continue;
                    }
                    let Some(site) = site else {
                        hazard(
                            "stale_connector",
                            "site_not_derived",
                            format!(
                                "{which} glued to {} site {}, which has only {} sites",
                                t.id, g.site, count
                            ),
                        );
                        continue;
                    };
                    if let Some(d) = pptx_derive::stale_glue(end, site.pt) {
                        hazard(
                            "stale_connector",
                            "off_site",
                            format!("{which} is {} pt from {}:{}", points(d), t.id, g.site),
                        );
                    }
                }
            }
            if let Some((reason, detail)) = o.off_page(self.s.w, self.s.h)
                && reason == "outside"
            {
                hazard("off_page", reason, detail);
            }
            if let Some(stored) = &o.stored
                && !o.parent.is_empty()
                && let Some(g) = by_id.get(o.parent.as_str())
                && g.box_.is_some()
                && let Some(group) = get(&g.group)
            {
                let d = pptx_derive::outside_frame(**stored, *group);
                if d > pptx_derive::GROUP_FRAME_TOLERANCE {
                    hazard(
                        "group_frame",
                        "",
                        format!(
                            "extends {} pt outside the frame of group {}",
                            points(d),
                            g.id
                        ),
                    );
                }
            }
        }
        *self.s.hazards.get_mut() = found;
    }
}

/// sharedGlue is what every glue to one ambiguous id shows: the ids of the
/// objects sharing it, and why the glue resolves to none of them.
struct SharedGlue {
    ids: Rc<[String]>,
    reason: Rc<str>,
}

impl SharedGlue {
    /// newSharedGlue returns the sharedGlue of raw, an id that objs share.
    fn new(raw: &str, objs: &[Rc<Object>]) -> SharedGlue {
        let ids: Rc<[String]> = objs.iter().map(|t| t.id.clone()).collect();
        let reason = format!(
            "glue id {raw} is shared by {} objects ({}); the target is ambiguous",
            objs.len(),
            ids.join(", ")
        );
        SharedGlue {
            ids,
            reason: reason.into(),
        }
    }
}

/// points formats an EMU length in points.
fn points(d: f64) -> String {
    pptx_derive::format_num(d / EMU_PER_POINT as f64)
}

/// get returns a copy of a cell's value, so that no borrow is held.
pub(crate) fn get<T: Clone>(c: &std::cell::RefCell<T>) -> T {
    c.borrow().clone()
}

/// storedID returns the cNvPr id of object element e as stored, and
/// whether e has a cNvPr (an absent id attribute reads as "").
pub(crate) fn stored_id(e: Node) -> Option<String> {
    child_local(nv_of(e), "cNvPr").map(|c| attr(c, "id"))
}

/// Addressable reports whether an object with cNvPr id raw can be named
/// by an address (contract section 6: s, the id as stored, then ~n for
/// the nth object sharing it): raw is not empty and holds none of the
/// characters the address grammar uses ("/", "#", ":", "~").
pub fn addressable(raw: &str) -> bool {
    !raw.is_empty() && !raw.contains(['/', '#', ':', '~'])
}
