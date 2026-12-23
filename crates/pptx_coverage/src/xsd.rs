use crate::decode::from_json;
use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::Node;
use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// SchemaZipSHA256 is the SHA-256 of OfficeOpenXML-XMLSchema-Transitional.zip
/// in Apache POI at commit 1243387d (the commit pinned by
/// eval/corpus/fetch.sh), the same file internal/ooxml/schema's tables are
/// generated from (schema.ZipSHA256).
pub const SCHEMA_ZIP_SHA256: &str = ooxml_schema::ZIP_SHA256;

/// SchemaURL is where the pinned schema zip is fetched from (schema.ZipURL).
pub const SCHEMA_URL: &str = ooxml_schema::ZIP_URL;

const XSD_NS: &str = "http://www.w3.org/2001/XMLSchema";

/// Canonical prefixes of the namespaces the universe spans.
pub(crate) const NS_PREFIX: &[(&str, &str)] = &[
    (
        "http://schemas.openxmlformats.org/drawingml/2006/chart",
        "c",
    ),
    (
        "http://schemas.openxmlformats.org/drawingml/2006/chartDrawing",
        "cdr",
    ),
    (
        "http://schemas.openxmlformats.org/drawingml/2006/diagram",
        "dgm",
    ),
    (
        "http://schemas.openxmlformats.org/drawingml/2006/lockedCanvas",
        "lc",
    ),
    ("http://schemas.openxmlformats.org/drawingml/2006/main", "a"),
    (
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
        "pic",
    ),
    (
        "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing",
        "xdr",
    ),
    (
        "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
        "wp",
    ),
    (
        "http://schemas.openxmlformats.org/officeDocument/2006/math",
        "m",
    ),
    (
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        "r",
    ),
    (
        "http://schemas.openxmlformats.org/officeDocument/2006/sharedTypes",
        "s",
    ),
    (
        "http://schemas.openxmlformats.org/presentationml/2006/main",
        "p",
    ),
];

/// schemaFiles are the schemas loaded: PresentationML, DrawingML main and
/// the shared types they import. Graphic frame content (charts, SmartArt,
/// tables' outer frame aside) is xsd:any in a:graphicData and is not
/// followed.
const SCHEMA_FILES: &[&str] = &[
    "pml.xsd",
    "dml-main.xsd",
    "shared-commonSimpleTypes.xsd",
    "shared-relationshipReference.xsd",
];

/// Root is one starting point of the universe: an element and its complex
/// type, with the subtrees not followed below it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Root {
    /// Path is the element path of the root, such as "p:sp" or
    /// "p:presentation/p:sldSz".
    #[tag(json = "path")]
    pub path: String,
    /// qualified complex type, such as "p:CT_Shape"
    #[tag(json = "type")]
    pub type_: String,
    /// Kind is the object kind for object roots (shape, connector, group,
    /// picture, other), "slide" for slide-level context, "factored" for
    /// the pseudo-root of a factored type.
    #[tag(json = "kind")]
    pub kind: String,
}

from_json!(Root, "coverage.Root", { "path" => path, "type" => type_, "kind" => kind });

/// Roots are the object kinds of the design's primitive model and the
/// slide-level context the read model reads.
pub fn roots() -> Vec<Root> {
    [
        ("p:sp", "p:CT_Shape", "shape"),
        ("p:cxnSp", "p:CT_Connector", "connector"),
        ("p:grpSp", "p:CT_GroupShape", "group"),
        ("p:pic", "p:CT_Picture", "picture"),
        ("p:graphicFrame", "p:CT_GraphicalObjectFrame", "other"),
        ("p:contentPart", "p:CT_Rel", "other"),
        ("p:sld", "p:CT_Slide", "slide"),
        (
            "p:sldLayout/p:clrMapOvr",
            "a:CT_ColorMappingOverride",
            "slide",
        ),
        ("p:sldMaster/p:clrMap", "a:CT_ColorMapping", "slide"),
        (
            "p:sldMaster/p:txStyles",
            "p:CT_SlideMasterTextStyles",
            "slide",
        ),
        ("p:presentation/p:sldSz", "p:CT_SlideSize", "slide"),
        (
            "p:presentation/p:defaultTextStyle",
            "a:CT_TextListStyle",
            "slide",
        ),
        (
            "a:theme/a:themeElements/a:clrScheme",
            "a:CT_ColorScheme",
            "slide",
        ),
        (
            "a:theme/a:themeElements/a:fontScheme",
            "a:CT_FontScheme",
            "slide",
        ),
        (
            "a:theme/a:themeElements/a:fmtScheme",
            "a:CT_StyleMatrix",
            "slide",
        ),
    ]
    .into_iter()
    .map(|(path, type_, kind)| Root {
        path: path.into(),
        type_: type_.into(),
        kind: kind.into(),
    })
    .collect()
}

/// objectElems are the elements that are objects of their own: below a
/// group or shape tree they are recorded but not expanded, since each is
/// a root.
pub(crate) const OBJECT_ELEMS: &[&str] = &[
    "p:sp",
    "p:cxnSp",
    "p:grpSp",
    "p:pic",
    "p:graphicFrame",
    "p:contentPart",
];

/// stopElems are slide-level subtrees recorded as one item and not
/// expanded: animations and transitions are non-goals, and the slide
/// background is not read.
const STOP_ELEMS: &[(&str, &str)] = &[
    (
        "p:sld/p:cSld/p:bg",
        "the slide background is not part of the diagram model",
    ),
    ("p:sld/p:timing", "animations are a non-goal"),
    ("p:sld/p:transition", "transitions are a non-goal"),
];

/// The declarations of one schema, by name.
#[derive(Default)]
struct Xschema {
    prefix: &'static str,
    /// complexType by name
    types: BTreeMap<String, Node>,
    /// simpleType by name
    simple: BTreeMap<String, Node>,
    groups: BTreeMap<String, Node>,
    agroup: BTreeMap<String, Node>,
    /// top-level attributes
    attrs: BTreeMap<String, Node>,
    /// top-level elements
    elems: BTreeMap<String, Node>,
}

/// The loaded schemas by target namespace.
#[derive(Default)]
struct XsdSet {
    by_uri: BTreeMap<String, Xschema>,
}

/// The decoded value of an attribute, "" when n has none.
fn attr_or_empty(n: Node, name: &str) -> String {
    n.attr(name).unwrap_or_default().into_owned()
}

/// GenerateUniverse reads the pinned schema zip and enumerates every
/// element and attribute path reachable from Roots.
///
/// Recursion rule: a complex type is not expanded below an element whose
/// path already contains an element of the same type (the item is
/// recorded with Recursive set). This cuts true recursion
/// (a:effectDag/a:cont/a:cont..., a:grpSp inside a:grpSp...) after one
/// level and keeps every distinct schema position once. Object elements
/// below a group or shape tree, and the slide-level subtrees in
/// stopElems, are recorded without expansion. xsd:any (extension bodies,
/// graphic data) is recorded as an item named "*".
pub fn generate_universe(zip_bytes: &[u8]) -> Result<Universe> {
    let sum = gostd::hex::encode_to_string(&gostd::hash::sha256(zip_bytes));
    if sum != SCHEMA_ZIP_SHA256 {
        return Err(errorf!(
            "schema zip SHA-256 {sum}, want {SCHEMA_ZIP_SHA256}"
        ));
    }
    let zr = gostd::zip::Reader::new(Rc::new(zip_bytes.to_vec()))?;
    let mut xs = XsdSet::default();
    for &name in SCHEMA_FILES {
        let f = zr
            .file
            .iter()
            .find(|f| f.header.name == name.as_bytes())
            .ok_or_else(|| errorf!("open {name}: file does not exist"))?;
        let doc = ooxml_tree::parse(&f.read_all()?).map_err(|e| errorf!(wrap e; "{name}: {e}"))?;
        let root = doc
            .root()
            .ok_or_else(|| errorf!("{name}: no document element"))?;
        let tns = attr_or_empty(root, "targetNamespace");
        let mut s = Xschema {
            prefix: NS_PREFIX
                .iter()
                .find(|(ns, _)| *ns == tns)
                .map_or("", |(_, p)| *p),
            ..Xschema::default()
        };
        for e in root.elements_seq() {
            let decls = match e.local() {
                "complexType" => &mut s.types,
                "simpleType" => &mut s.simple,
                "group" => &mut s.groups,
                "attributeGroup" => &mut s.agroup,
                "attribute" => &mut s.attrs,
                "element" => &mut s.elems,
                _ => continue,
            };
            decls.insert(attr_or_empty(e, "name"), e);
        }
        xs.by_uri.insert(tns, s);
    }
    let mut g = Gen {
        xs: &xs,
        u: Universe {
            schema: SCHEMA_URL.into(),
            sha256: SCHEMA_ZIP_SHA256.into(),
            rule: RECURSION_RULE.into(),
            ..Universe::default()
        },
        seen: HashSet::new(),
        queued: HashSet::new(),
        pending: Vec::new(),
    };
    let mut roots = roots();
    let mut i = 0;
    while let Some(r) = roots.get(i).cloned() {
        i += 1;
        g.u.roots.push(r.clone());
        let (s, local) = xs.resolve_loaded(None, &r.type_)?;
        let &ct = s
            .types
            .get(&local)
            .ok_or_else(|| errorf!("no complex type {}", r.type_))?;
        let mut it = Item {
            path: r.path.clone(),
            node: "element".into(),
            type_: r.type_.clone(),
            min: 1,
            max: "1".into(),
            root: r.path.clone(),
            ..Item::default()
        };
        if r.kind != "factored" && FACTORED.contains(&r.type_.as_str()) {
            // A root of a factored type (the presentation's default text
            // style) is an item whose content is the pseudo-root's.
            it.factored = pseudo_root(&r.type_);
            let path = it.factored.clone();
            g.add(it);
            if g.queued.insert(r.type_.clone()) {
                roots.push(Root {
                    path,
                    type_: r.type_,
                    kind: "factored".into(),
                });
            }
            continue;
        }
        g.add(it);
        g.complex(&r.path, &r.path, s, ct, &[r.type_])?;
        // Factored types reached so far are expanded once each, as roots
        // of their own, after the roots that reach them.
        roots.append(&mut g.pending);
    }
    Ok(g.u)
}

impl XsdSet {
    /// resolve splits a QName written in schema node n's scope (or a canonical
    /// "p:CT_x" when n is nil) into its schema and local name.
    ///
    /// A name of XML Schema itself has no schema, and its local name is
    /// "xsd:" and the name.
    fn resolve(&self, n: Option<Node>, qname: &str) -> Result<(Option<&Xschema>, String)> {
        let (prefix, local) = qname.split_once(':').unwrap_or(("", qname));
        let uri = match n {
            None => NS_PREFIX
                .iter()
                .find(|(_, p)| *p == prefix)
                .map_or("", |(ns, _)| *ns),
            Some(n) => n
                .lookup_prefix(prefix)
                .ok_or_else(|| errorf!("prefix {} not declared", gostd::fmt::q(prefix)))?,
        };
        if uri == XSD_NS {
            return Ok((None, format!("xsd:{local}")));
        }
        match self.by_uri.get(uri) {
            Some(s) => Ok((Some(s), local.to_string())),
            None => Err(errorf!("namespace {uri} not loaded (for {qname})")),
        }
    }

    /// resolve for a name that must be one of a loaded schema.
    fn resolve_loaded(&self, n: Option<Node>, qname: &str) -> Result<(&Xschema, String)> {
        match self.resolve(n, qname)? {
            (Some(s), local) => Ok((s, local)),
            (None, _) => Err(errorf!("namespace {XSD_NS} not loaded (for {qname})")),
        }
    }
}

/// The state of a universe being generated.
struct Gen<'a> {
    xs: &'a XsdSet,
    u: Universe,
    seen: HashSet<String>,
    queued: HashSet<String>,
    pending: Vec<Root>,
}

/// Factored are value types whose content is enumerated once, under a
/// pseudo-root named "(type)", instead of at every position: at each
/// position only the element itself is an item (with Factored naming the
/// pseudo-root). Each is read by one function wherever it is read, or not
/// read anywhere, so its content means the same at every position:
/// colours (derive.ParseColor; the modifiers apply in order everywhere),
/// gradient and pattern fill bodies (shown as raw XML wherever shown),
/// effect containers and 3D (non-goals, preserved), list-style levels
/// (one resolver, levelProps, for every list style) and blips. Without
/// this the universe has three million paths, almost all repeats.
pub const FACTORED: &[&str] = &[
    "a:CT_Blip",
    "a:CT_EffectContainer",
    "a:CT_EffectList",
    "a:CT_GradientFillProperties",
    "a:CT_HslColor",
    "a:CT_PatternFillProperties",
    "a:CT_PresetColor",
    "a:CT_SRgbColor",
    "a:CT_ScRgbColor",
    "a:CT_Scene3D",
    "a:CT_SchemeColor",
    "a:CT_Shape3D",
    "a:CT_SystemColor",
    "a:CT_TextListStyle",
];

/// PseudoRoot names the root a factored type is enumerated under.
pub fn pseudo_root(typ: &str) -> String {
    format!("({typ})")
}

/// particleCtx carries what an enclosing model group says about a
/// particle: the choice it belongs to and whether the group makes it
/// optional or repeating.
#[derive(Clone, Default)]
struct ParticleCtx {
    choice: String,
    optional: bool,
    repeated: bool,
    /// unnamed choices seen in the current complex type
    ordinal: Rc<Cell<i64>>,
}

impl ParticleCtx {
    /// Goes into a model group that occurs min to max times.
    fn within(&mut self, min: i64, max: &str) {
        self.optional |= min == 0;
        self.repeated |= max != "1";
    }
}

impl<'a> Gen<'a> {
    /// add appends an item to the universe unless already seen.
    fn add(&mut self, it: Item) {
        // The same path reached twice (a name in two choice branches):
        // keep the first.
        if self.seen.insert(it.path.clone()) {
            self.u.items.push(it);
        }
    }

    /// complex enumerates attributes and content of a complex type.
    fn complex(
        &mut self,
        path: &str,
        root: &str,
        s: &'a Xschema,
        ct: Node,
        types: &[String],
    ) -> Result<()> {
        // Attributes first (they are listed under the element), then the
        // content model in schema order.
        self.attributes(path, root, ct)?;
        for c in ct.elements_seq() {
            match c.local() {
                "sequence" | "choice" | "group" | "all" => {
                    self.particle(path, root, s, c, &ParticleCtx::default(), types)?
                }
                "attribute" | "attributeGroup" | "anyAttribute" | "annotation" => {}
                l @ ("complexContent" | "simpleContent") => {
                    return Err(errorf!("{path}: {l} not supported"));
                }
                l => return Err(errorf!("{path}: unsupported {l}")),
            }
        }
        Ok(())
    }

    /// attributes enumerates the attributes of a complex type node.
    fn attributes(&mut self, path: &str, root: &str, n: Node) -> Result<()> {
        for a in n.elements_seq() {
            match a.local() {
                "attribute" => {
                    let mut it = Item {
                        node: "attribute".into(),
                        root: root.into(),
                        max: "1".into(),
                        ..Item::default()
                    };
                    if let Some(r) = a.attr("ref") {
                        let (rs, local) = self.xs.resolve_loaded(Some(a), &r)?;
                        let &decl = rs
                            .attrs
                            .get(&local)
                            .ok_or_else(|| errorf!("{path}: no attribute {r}"))?;
                        it.path = format!("{path}/@{}:{local}", rs.prefix);
                        (it.type_, it.enum_) = self.simple_type(decl);
                        it.default = decl.attr("default").map(|d| d.into_owned());
                    } else {
                        it.path = format!("{path}/@{}", attr_or_empty(a, "name"));
                        (it.type_, it.enum_) = self.simple_type(a);
                    }
                    if let Some(d) = a.attr("default") {
                        it.default = Some(d.into_owned());
                    }
                    if a.attr("use").as_deref() == Some("required") {
                        it.min = 1;
                    }
                    self.add(it);
                }
                "attributeGroup" => {
                    let r = attr_or_empty(a, "ref");
                    let (rs, local) = self.xs.resolve_loaded(Some(a), &r)?;
                    let &ag = rs
                        .agroup
                        .get(&local)
                        .ok_or_else(|| errorf!("{path}: no attribute group {r}"))?;
                    self.attributes(path, root, ag)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// simpleType returns the qualified type name of an attribute or element
    /// declaration and, when it is an enumeration, the enumeration's name
    /// (its values are recorded in the universe's Enums).
    fn simple_type(&mut self, decl: Node) -> (String, String) {
        let Some(t) = decl.attr("type") else {
            // An anonymous simple type.
            let anonymous = decl.elements_seq().any(|c| c.local() == "simpleType");
            return (
                if anonymous {
                    "(anonymous)"
                } else {
                    "xsd:anySimpleType"
                }
                .into(),
                String::new(),
            );
        };
        let (ts, local) = match self.xs.resolve(Some(decl), &t) {
            Err(_) => return (t.into_owned(), String::new()),
            Ok((None, local)) => return (local, String::new()), // xsd:...
            Ok((Some(ts), local)) => (ts, local),
        };
        let q = format!("{}:{local}", ts.prefix);
        let vals = self.enum_values(ts, &local, 0);
        if !vals.is_empty() {
            self.u.enums.entry(q.clone()).or_insert(vals);
            return (q.clone(), q);
        }
        if !self.u.simple.contains_key(&q) {
            let st = self.simple_info(ts, &local, 0);
            self.u.simple.insert(q.clone(), st);
        }
        (q, String::new())
    }

    /// simpleInfo resolves a simple type to its built-in base and its
    /// inclusive bounds, following restriction bases; a union takes its first
    /// member.
    fn simple_info(&self, s: &Xschema, local: &str, depth: i64) -> SimpleType {
        let base = |b: &str| SimpleType {
            base: b.into(),
            ..SimpleType::default()
        };
        let Some(st) = s.simple.get(local).filter(|_| depth <= 8) else {
            return base("xsd:string");
        };
        for c in st.elements_seq() {
            match c.local() {
                "restriction" => {
                    let mut out = match self.xs.resolve(Some(c), &attr_or_empty(c, "base")) {
                        Err(_) => base("xsd:string"),
                        Ok((None, bl)) => base(&bl),
                        Ok((Some(bs), bl)) => self.simple_info(bs, &bl, depth + 1),
                    };
                    for f in c.elements_seq() {
                        let v = attr_or_empty(f, "value");
                        match f.local() {
                            "minInclusive" | "minExclusive" => out.min = v,
                            "maxInclusive" | "maxExclusive" => out.max = v,
                            "pattern" => out.pattern = v,
                            _ => {}
                        }
                    }
                    return out;
                }
                "union" => {
                    let mt = attr_or_empty(c, "memberTypes");
                    let Some(first) = gostd::strings::fields_seq(&mt).next() else {
                        return base("xsd:string");
                    };
                    return match self.xs.resolve(Some(c), first) {
                        Err(_) => base("xsd:string"),
                        Ok((None, ml)) => base(&ml),
                        Ok((Some(ms), ml)) => self.simple_info(ms, &ml, depth + 1),
                    };
                }
                "list" => return base("list"),
                _ => {}
            }
        }
        base("xsd:string")
    }

    /// enumValues returns the enumeration values of a simple type, following
    /// restriction bases and unions whose members are all enumerations.
    fn enum_values(&self, s: &Xschema, local: &str, depth: i64) -> Vec<String> {
        let Some(st) = s.simple.get(local).filter(|_| depth <= 8) else {
            return Vec::new();
        };
        for c in st.elements_seq() {
            match c.local() {
                "restriction" => {
                    let vals: Vec<String> = c
                        .elements_seq()
                        .filter(|e| e.local() == "enumeration")
                        .map(|e| attr_or_empty(e, "value"))
                        .collect();
                    if !vals.is_empty() {
                        return vals;
                    }
                    if let Some(base) = c.attr("base")
                        && let Ok((Some(bs), bl)) = self.xs.resolve(Some(c), &base)
                    {
                        return self.enum_values(bs, &bl, depth + 1);
                    }
                    return Vec::new();
                }
                "union" => {
                    let mut vals = Vec::new();
                    for m in gostd::strings::fields_seq(&attr_or_empty(c, "memberTypes")) {
                        let Ok((Some(ms), ml)) = self.xs.resolve(Some(c), m) else {
                            return Vec::new();
                        };
                        let v = self.enum_values(ms, &ml, depth + 1);
                        if v.is_empty() {
                            return Vec::new();
                        }
                        vals.extend(v);
                    }
                    return vals;
                }
                _ => {}
            }
        }
        Vec::new()
    }

    /// particle enumerates one content-model particle under path.
    fn particle(
        &mut self,
        path: &str,
        root: &str,
        s: &'a Xschema,
        p: Node,
        ctx: &ParticleCtx,
        types: &[String],
    ) -> Result<()> {
        let (min, max) = occurs(p);
        let mut inner = ctx.clone();
        inner.within(min, &max);
        match p.local() {
            "sequence" | "all" => {
                for c in p.elements_seq() {
                    self.particle(path, root, s, c, &inner, types)?;
                }
            }
            "choice" => {
                // An unnamed choice is named by its type and its ordinal among
                // the type's unnamed choices.
                ctx.ordinal.set(ctx.ordinal.get() + 1);
                inner.choice = format!(
                    "{}#choice{}",
                    types.last().map_or("", |t| t),
                    ctx.ordinal.get()
                );
                for c in p.elements_seq() {
                    self.particle(path, root, s, c, &inner, types)?;
                }
            }
            "group" => {
                let (gs, local, grp) = self.group(path, p)?;
                for c in grp.elements_seq() {
                    if c.local() == "choice" {
                        // A named choice group (EG_FillProperties...) names the
                        // choice.
                        let mut cctx = inner.clone();
                        cctx.choice = format!("{}:{local}", gs.prefix);
                        let (min, max) = occurs(c);
                        cctx.within(min, &max);
                        for a in c.elements_seq() {
                            self.particle_named(path, root, gs, a, &cctx, types)?;
                        }
                        continue;
                    }
                    self.particle(path, root, gs, c, &inner, types)?;
                }
            }
            "element" => return self.element(path, root, s, p, ctx, types),
            "any" => self.add(Item {
                path: format!("{path}/*"),
                node: "any".into(),
                root: root.into(),
                max,
                choice: ctx.choice.clone(),
                ..Item::default()
            }),
            "annotation" => {}
            l => return Err(errorf!("{path}: unsupported particle {l}")),
        }
        Ok(())
    }

    /// The model group the group reference p names, with its schema and
    /// name.
    fn group(&self, path: &str, p: Node) -> Result<(&'a Xschema, String, Node)> {
        let r = attr_or_empty(p, "ref");
        let (gs, local) = self.xs.resolve_loaded(Some(p), &r)?;
        let &grp = gs
            .groups
            .get(&local)
            .ok_or_else(|| errorf!("{path}: no group {r}"))?;
        Ok((gs, local, grp))
    }

    /// particleNamed handles the alternatives of a named choice group, where
    /// a nested choice or group keeps the outer group's name.
    fn particle_named(
        &mut self,
        path: &str,
        root: &str,
        s: &'a Xschema,
        p: Node,
        ctx: &ParticleCtx,
        types: &[String],
    ) -> Result<()> {
        match p.local() {
            "choice" => {
                for c in p.elements_seq() {
                    self.particle_named(path, root, s, c, ctx, types)?;
                }
                Ok(())
            }
            "group" => {
                let (gs, _, grp) = self.group(path, p)?;
                for c in grp.elements_seq() {
                    self.particle_named(path, root, gs, c, ctx, types)?;
                }
                Ok(())
            }
            _ => self.particle(path, root, s, p, ctx, types),
        }
    }

    /// element enumerates one element declaration under path, recursing into complex types.
    fn element(
        &mut self,
        path: &str,
        root: &str,
        s: &'a Xschema,
        e: Node,
        ctx: &ParticleCtx,
        types: &[String],
    ) -> Result<()> {
        let (min, mut max) = occurs(e);
        let (s, e, name) = match e.attr("name") {
            Some(name) => (s, e, name.into_owned()),
            None => {
                // A reference to a top-level element (a:graphic): its
                // declaration gives the name and type, the reference the bounds.
                let r = e
                    .attr("ref")
                    .ok_or_else(|| errorf!("{path}: element without name or ref"))?;
                let (rs, local) = self.xs.resolve_loaded(Some(e), &r)?;
                let &decl = rs
                    .elems
                    .get(&local)
                    .ok_or_else(|| errorf!("{path}: no element {r}"))?;
                (rs, decl, local)
            }
        };
        let qn = format!("{}:{name}", s.prefix);
        let child = format!("{path}/{qn}");
        if ctx.repeated && max == "1" {
            max = "unbounded".into();
        }
        let mut it = Item {
            path: child.clone(),
            node: "element".into(),
            root: root.into(),
            min: if ctx.optional || !ctx.choice.is_empty() {
                0
            } else {
                min
            },
            max,
            choice: ctx.choice.clone(),
            ..Item::default()
        };
        let Some(t) = e.attr("type") else {
            it.type_ = "(anonymous)".into();
            self.add(it);
            return Ok(());
        };
        let (ts, local) = self.xs.resolve(Some(e), &t)?;
        let Some(ts) = ts else {
            it.type_ = local;
            self.add(it);
            return Ok(());
        };
        let Some(&ct) = ts.types.get(&local) else {
            // A simple-typed element (a:t and the like).
            (it.type_, it.enum_) = self.simple_type(e);
            self.add(it);
            return Ok(());
        };
        let typ = format!("{}:{local}", ts.prefix);
        it.type_ = typ.clone();
        if OBJECT_ELEMS.contains(&qn.as_str()) && !path.is_empty() {
            it.object = true;
        } else if let Some((_, why)) = STOP_ELEMS.iter().find(|(p, _)| *p == child) {
            it.stop = why.to_string();
        } else if FACTORED.contains(&typ.as_str()) {
            it.factored = pseudo_root(&typ);
            if self.queued.insert(typ.clone()) {
                self.pending.push(Root {
                    path: it.factored.clone(),
                    type_: typ,
                    kind: "factored".into(),
                });
            }
        } else if types.contains(&typ) {
            it.recursive = true;
        } else {
            self.add(it);
            let mut types = types.to_vec();
            types.push(typ);
            return self.complex(&child, root, ts, ct, &types);
        }
        self.add(it);
        Ok(())
    }
}

/// occurs returns the min and max occurrence of element n.
fn occurs(n: Node) -> (i64, String) {
    let min = n
        .attr("minOccurs")
        .map_or(1, |v| gostd::strconv::atoi_value(&v).0);
    let max = n.attr("maxOccurs").map_or("1".into(), |v| v.into_owned());
    (min, max)
}
