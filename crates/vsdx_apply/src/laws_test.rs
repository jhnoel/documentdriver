//! What the vsdx law suites share: the readable pages of a drawing,
//! operations as the harness carries them, and who owns which unit; and
//! the run of every suite on every fixture.
use crate::laws_duplicate_test::duplicate_suite;
use crate::laws_layers_test::*;
use crate::laws_object_test::*;
use crate::laws_page_test::*;
use crate::laws_text_test::*;
use crate::testdrawing::{Drawing, fixture, members_of, write};
use crate::*;
use gostd::rand::Rand;
use gostd::{Error, Result};
use laws::{Report, Suite, Target};
use ooxml_tree::{Kind, Node};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use vsdx_model::{Object, Page};
use vsdx_ops::{ObjectAddSpec, ObjectSetSpec, Plan, Spec};

/// FIXTURES are the fixtures the write laws run on.
pub(crate) const FIXTURES: [&str; 18] = [
    "v1-minimal",
    "v2-master",
    "v3-styles",
    "v4-groups",
    "v5-glue",
    "v6-data",
    "v7-text",
    "v8-pages",
    "v9-rotation",
    "v10-defects",
    "v11-ns2011",
    "v12-stencil",
    "v12-vsdm",
    "v13-scale",
    "v15-foreign",
    "v17-orientation",
    "v19-theme",
    "v20-refs",
];

/// LawOp is one operation a law applies.
pub(crate) type LawOp = Rc<dyn Spec>;
/// LawSuite is a suite of vsdx.
pub(crate) type LawSuite<V> = Suite<'static, V, LawOp>;

/// LawPage is one readable page of a drawing: its read model, the part
/// that holds it, the pages.xml part and whether the page is scaled.
pub(crate) struct LawPage {
    pub page: Rc<Page>,
    pub part: String,
    pub pages_part: String,
    pub scaled: bool,
}

/// law_pages returns every readable page of the drawing at path with full
/// detail (so origins and sites are present), in pages.xml order. A page
/// that cannot be read is skipped: it has no targets.
pub(crate) fn law_pages(path: &str) -> Result<Vec<LawPage>> {
    let data = std::fs::read(path).map_err(|e| gostd::errorf!("{e}"))?;
    let sum = vsdx_read::document(&data[..], "BASE")?;
    let pkg = opc::open(path)?;
    let d = vsdx_doc::open(&pkg)?;
    let rels = pkg.rels(&d.part.borrow())?;
    let pages_rel = rels
        .all()
        .into_iter()
        .find(|r| !r.external() && ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_PAGES));
    let pages_part = match pages_rel {
        Some(r) => rels.target_part(&r)?,
        None => "/visio/pages/pages.xml".into(),
    };
    let detail = vsdx_read::Options {
        detail: "full".into(),
        ..Default::default()
    };
    let mut out = Vec::new();
    for (i, entry) in sum.pages.iter().enumerate() {
        let Ok(page) = vsdx_read::page_model(&data, &entry.id, &detail) else {
            continue;
        };
        let part = d
            .pages
            .borrow()
            .get(i)
            .map(|e| e.part.clone())
            .unwrap_or_default();
        let scaled = page
            .notes
            .borrow()
            .iter()
            .any(|n| n.reason.starts_with("drawing scale"));
        out.push(LawPage {
            page,
            part,
            pages_part: pages_part.clone(),
            scaled,
        });
    }
    Ok(out)
}

impl LawPage {
    /// objects are the page's objects.
    pub fn objects(&self) -> Vec<Rc<Object>> {
        self.page.objects.borrow().clone()
    }

    /// id is the page's address.
    pub fn id(&self) -> String {
        self.page.id.borrow().clone()
    }

    /// target is object o as a law's target.
    pub fn target(&self, o: &Object) -> Target {
        self.at(&o.id)
    }

    /// at is addr on this page as a law's target.
    pub fn at(&self, addr: &str) -> Target {
        Target {
            part: self.part.clone(),
            addr: addr.into(),
        }
    }

    /// own is the page itself as a law's target.
    pub fn own(&self) -> Target {
        Target {
            part: self.pages_part.clone(),
            addr: self.id(),
        }
    }

    /// placeable are the objects whose geometry a suite may write: none on
    /// a scaled page, and not a glue target or an object whose ID occurs
    /// twice. Moving a glue target leaves its connectors stale, so the
    /// write adds the recalculation part, which is the documented policy
    /// and not an untargeted touch; a duplicate ID is ambiguous in the
    /// stored Connect rows.
    pub fn placeable(&self) -> Vec<Rc<Object>> {
        if self.scaled {
            return Vec::new();
        }
        let (glued, twice) = (self.glue_targets(), self.duplicate_ids());
        let ok = |o: &Rc<Object>| {
            !glued.contains(&shape_id_of(&o.id)) && !twice.contains(&shape_id_of(&o.id))
        };
        self.objects().into_iter().filter(ok).collect()
    }

    /// glue_targets are the stored IDs of the shapes a connector on the
    /// page is glued to.
    fn glue_targets(&self) -> HashSet<u32> {
        let mut out = HashSet::new();
        for c in self.page.connections.borrow().iter() {
            out.extend(
                [&c.from, &c.to]
                    .map(|a| shape_id_of(a))
                    .into_iter()
                    .filter(|&id| id != 0),
            );
        }
        for o in self.objects() {
            for g in [&o.from_glue, &o.to_glue] {
                let g = g.borrow();
                let head = g.split(':').next().unwrap_or_default();
                out.extend(head.strip_prefix('s').and_then(|n| n.parse::<u32>().ok()));
            }
        }
        out
    }

    /// duplicate_ids are the stored IDs that occur more than once.
    pub fn duplicate_ids(&self) -> HashSet<u32> {
        let mut seen: HashMap<u32, usize> = HashMap::new();
        for o in self.objects() {
            *seen.entry(shape_id_of(&o.id)).or_default() += 1;
        }
        seen.into_iter()
            .filter(|(_, n)| *n > 1)
            .map(|(id, _)| id)
            .collect()
    }

    /// size_named reports whether a cell formula on the page names the
    /// page's width or height: changing the size leaves it stale, which
    /// adds the recalculation part.
    pub fn size_named(&self) -> bool {
        let names = |f: &str| f.contains("ThePage!PageWidth") || f.contains("ThePage!PageHeight");
        self.objects()
            .iter()
            .any(|o| o.cells.iter().any(|c| names(&c.f)))
    }
}

/// shape_id_of returns the stored ID of a shape address, or 0.
pub(crate) fn shape_id_of(addr: &str) -> u32 {
    vsdx_vsd::parse(addr).map(|a| a.shape).unwrap_or_default()
}

/// shape_addr returns the shape address a law target names: the part
/// before any "#" suffix and any "/prop:" suffix.
pub(crate) fn shape_addr(addr: &str) -> String {
    let addr = addr.split('#').next().unwrap_or_default();
    match vsdx_vsd::parse(addr) {
        Ok(a) if a.kind == vsdx_vsd::KIND_SHAPE || a.kind == vsdx_vsd::KIND_PROP => {
            vsdx_vsd::shape_id(&vsdx_vsd::page_id(a.container, a.page_dup), a.shape, a.dup)
        }
        _ => addr.into(),
    }
}

/// law_run applies ops as one plan, in units, to src, writing dst (in
/// place when dst is src).
pub(crate) fn law_run(
    src: &str,
    dst: &str,
    ops: &[LawOp],
    units: &str,
) -> Result<plan::PlanResult> {
    let out = if dst == src {
        String::new()
    } else {
        dst.into()
    };
    run(
        src,
        Some(&Plan {
            units: units.into(),
            ops: ops.to_vec(),
            ..Default::default()
        }),
        &Options {
            out,
            ..Default::default()
        },
    )
}

/// law_apply is law_run in points for a suite, which reads the file
/// instead of the result.
pub(crate) fn law_apply(src: &str, dst: &str, ops: &[LawOp]) -> Result<()> {
    law_run(src, dst, ops, "").map(drop)
}

/// law_fail is an operation that fails when applied: it names a shape the
/// drawing does not have.
pub(crate) fn law_fail() -> LawOp {
    set_op("page0/s999999", |s| {
        s.box_ = Some(vec![0.0, 0.0, 72.0, 36.0])
    })
}

/// law_refused reports whether err is a refusal the contract documents
/// for an operation (operation_failed). Any other code is a broken law.
pub(crate) fn law_refused(err: &Error) -> bool {
    err.with_as::<cli::Error, _>(|e| e.code == cli::CODE_OPERATION_FAILED)
        .unwrap_or(false)
}

/// attr is attribute name of e, "" when it has none.
pub(crate) fn attr(e: Node, name: &str) -> String {
    e.attr(name).map(|v| v.to_string()).unwrap_or_default()
}

/// owns_shape reports whether unit e is the Shape a target names.
pub(crate) fn owns_shape(t: &Target, e: Node) -> bool {
    let is_shape = e.kind() == Kind::ElementNode && e.local() == vsdx_vsd::ELEM_SHAPE;
    is_shape
        && vsdx_vsd::parse(&shape_addr(&t.addr))
            .is_ok_and(|a| a.kind == vsdx_vsd::KIND_SHAPE && attr(e, "ID") == a.shape.to_string())
}

/// owns_glue is owns_shape, and the Connects container holding the
/// connector's rows.
pub(crate) fn owns_glue(t: &Target, e: Node) -> bool {
    e.kind() == Kind::ElementNode && (e.local() == vsdx_vsd::ELEM_CONNECTS || owns_shape(t, e))
}

/// GlueUnits divides a page part into Shape units and the Shapes and
/// Connects containers: a glue write adds or removes a Connect row, so a
/// row cannot be a unit (the harness requires the unit count to stay the
/// same), while its container can be owned by the connector.
pub(crate) struct GlueUnits;

impl plan::Units for GlueUnits {
    fn describe(&self, e: Node) -> String {
        match e.attr("ID") {
            Some(id) if e.local() == vsdx_vsd::ELEM_SHAPE => format!("shape s{id}"),
            _ => e.name().to_string(),
        }
    }

    fn has_units(&self, doc: ooxml_tree::Document) -> bool {
        doc.root().is_some_and(|r| {
            r.local() == vsdx_vsd::ELEM_PAGE_CONTENTS || r.local() == vsdx_vsd::ELEM_MASTER_CONTENTS
        })
    }

    fn is_unit(&self, e: Node) -> bool {
        let names = [
            vsdx_vsd::ELEM_SHAPE,
            vsdx_vsd::ELEM_SHAPES,
            vsdx_vsd::ELEM_CONNECTS,
        ];
        e.kind() == Kind::ElementNode && vsdx_vsd::is_main(e.space()) && names.contains(&e.local())
    }
}

/// suite is a suite on Shape units, three plans a document, with the four
/// functions a property gives; read gives a page's targets.
pub(crate) fn suite<V: 'static>(
    name: &str,
    read: impl Fn(&LawPage) -> Vec<(Target, V)> + 'static,
    show: impl Fn(&V) -> String + 'static,
    set: impl Fn(&Target, &V) -> LawOp + 'static,
    vary: impl Fn(&mut Rand, &Target, &V) -> V + 'static,
) -> LawSuite<V> {
    Suite {
        name: name.into(),
        read: Box::new(move |path| Ok(law_pages(path)?.iter().flat_map(&read).collect())),
        show: Box::new(show),
        set: Box::new(set),
        vary: Box::new(vary),
        apply: Box::new(law_apply),
        refused: Box::new(law_refused),
        units: vsdx_edit::units(),
        owns: Box::new(owns_shape),
        fail: Box::new(law_fail),
        undo: None,
        sticky: None,
        budget: 3,
    }
}

/// writable reports whether object.set writes the kind's style and
/// transform: shapes, groups and connectors.
pub(crate) fn writable(o: &Object) -> bool {
    [vsdx_model::SHAPE, vsdx_model::GROUP, vsdx_model::CONNECTOR].contains(&&*o.kind)
}

/// boxed reports whether o is a shape or group.
pub(crate) fn boxed(o: &Object) -> bool {
    o.kind == vsdx_model::SHAPE || o.kind == vsdx_model::GROUP
}

/// set_op is the object.set that change makes of an empty one at addr.
#[allow(clippy::field_reassign_with_default)] // it has a private field
pub(crate) fn set_op(addr: &str, change: impl FnOnce(&mut ObjectSetSpec)) -> LawOp {
    let mut spec = ObjectSetSpec::default();
    spec.at = addr.into();
    change(&mut spec);
    Rc::new(spec)
}

/// add_op is the object.add that change makes of an empty one on page0.
#[allow(clippy::field_reassign_with_default)] // it has a private field
pub(crate) fn add_op(change: impl FnOnce(&mut ObjectAddSpec)) -> LawOp {
    let mut spec = ObjectAddSpec::default();
    spec.at = "page0".into();
    change(&mut spec);
    Rc::new(spec)
}

/// add_shape is an object.add of geometry at rect, as name.
pub(crate) fn add_shape(name: &str, geometry: &str, rect: [f64; 4]) -> LawOp {
    add_op(|s| (s.geom, s.box_, s.as_) = (geometry.into(), Some(rect.to_vec()), name.into()))
}

/// on_fixtures runs the suite make gives on every fixture, and requires
/// targets over them as a whole.
fn on_fixtures<V: Clone + 'static>(seed: u64, make: impl Fn(&str) -> LawSuite<V>) {
    let mut targets = 0;
    for name in FIXTURES {
        let mut d = fixture(name);
        let suite = make(&d.path);
        if suite.name == "page-name" {
            d = without_page_refs(name);
        }
        let (report, errs) = suite.run(&d.path, seed);
        assert!(errs.is_empty(), "{name}:\n{}", errs.join("\n"));
        targets += report.targets;
    }
    assert!(targets > 0, "no targets on the fixtures");
}

/// without_page_refs returns the fixture name with formulas and hyperlinks
/// that name no page it has: page.rename rewrites the ones that do, in
/// other parts than the page's own, so the untargeted law holds only
/// without them. renamed_page_is_followed compares every part of a drawing
/// with them.
fn without_page_refs(name: &str) -> Drawing {
    let mut members = members_of(name);
    for body in members.values_mut() {
        if let Ok(text) = std::str::from_utf8(body) {
            *body = text
                .replace("Pages[Page", "Pages[Gone")
                .replace("GOTOPAGE(\"Page", "GOTOPAGE(\"Gone")
                .replace("V='Page", "V='Gone")
                .into_bytes();
        }
    }
    write(&members)
}

/// Makes a test of each suite, with its seed.
macro_rules! suites {
    ($($name:ident $seed:literal $make:expr;)*) => {
        $(#[test]
        fn $name() {
            on_fixtures($seed, $make);
        })*
    };
}

suites! {
    boxes 11 |_| box_suite();
    fills 12 |_| fill_suite();
    lines 13 |_| line_suite();
    names 14 |_| name_suite();
    rotations 15 |_| rot_suite();
    flips 16 |_| flips_suite();
    ends 17 |_| ends_suite();
    glue 18 |_| glue_suite();
    texts 19 |_| text_suite();
    props 20 |_| prop_suite();
    page_names 21 |_| page_name_suite();
    page_sizes 22 |_| page_size_suite("pt");
    page_sizes_in_inches 34 |_| page_size_suite("in");
    page_orientations 23 |_| page_orientation_suite();
    text_blocks 24 |_| text_block_suite();
    duplicates 25 duplicate_suite;
    hyperlinks 26 |_| hyperlinks_suite();
    page_layers 27 |_| page_layers_suite();
    object_layers 28 |_| object_layers_suite();
    page_layer_colors 33 |_| page_layer_color_suite();
    line_ends 31 |_| line_ends_suite();
}

/// origin_of is the origin read shows for prop of target t in the drawing
/// at path, "" when it has none.
fn origin_of(path: &str, t: &Target, prop: &str) -> String {
    for lp in law_pages(path).unwrap() {
        for o in lp.objects() {
            if prop == "prop" {
                if let Some(p) = o.props.borrow().iter().find(|p| p.id == t.addr) {
                    return p.origin.to_string();
                }
            } else if o.id == shape_addr(&t.addr) {
                let prop = t.addr.split_once('#').map_or(prop, |(_, end)| end);
                return o
                    .origins
                    .borrow()
                    .get(prop)
                    .map(|v| v.to_string())
                    .unwrap_or_default();
            }
        }
    }
    String::new()
}

/// stores_cell reports whether the object of t stores the cell key itself.
fn stores_cell(path: &str, t: &Target, key: &str) -> bool {
    let pages = law_pages(path).unwrap();
    pages
        .iter()
        .flat_map(LawPage::objects)
        .any(|o| o.id == shape_addr(&t.addr) && o.cells.iter().any(|c| c.key == key))
}

/// origin_local sets a varied value on the first three targets of s on
/// each fixture and checks that it reads back with origin local. A box is
/// composite: a master's Width keeps its origin master even when the
/// varied cell is written on the shape itself, so there cell must be.
fn origin_local<V: Clone>(s: LawSuite<V>, prop: &str, cell: Option<&str>) {
    let mut checked = 0;
    for name in FIXTURES {
        let d = fixture(name);
        let mut rng = Rand::new_pcg(99, 7);
        for (i, (t, v)) in (s.read)(&d.path).unwrap().iter().take(3).enumerate() {
            let want = (s.vary)(&mut rng, t, v);
            let dst = d.dir.file(&format!("out{i}.vsdx"));
            if let Err(e) = (s.apply)(&d.path, &dst, &[(s.set)(t, &want)]) {
                assert!((s.refused)(&e), "{name}: {}: {e}", t.addr);
                continue;
            }
            let origin = origin_of(&dst, t, prop);
            let ok = origin.is_empty()
                || origin == vsdx_inherit::LOCAL
                || cell.is_some_and(|c| stores_cell(&dst, t, c));
            assert!(
                ok,
                "{name}: {}: {prop} reads back with origin {origin}",
                t.addr
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "{prop}: nothing checked");
}

#[test]
fn a_varied_value_is_local() {
    origin_local(box_suite(), "box", Some("PinX"));
    origin_local(rot_suite(), "box", Some("Angle"));
    origin_local(flips_suite(), "box", Some("FlipX"));
    origin_local(fill_suite(), "fill", None);
    origin_local(line_suite(), "line", None);
    origin_local(ends_suite(), "to", None);
    origin_local(text_suite(), "html", None);
    origin_local(prop_suite(), "prop", None);
}

#[test]
fn the_untargeted_law_catches_a_neighbours_change() {
    let d = fixture("v1-minimal");
    let two = d.dir.file("two.vsdx");
    law_apply(
        &d.path,
        &two,
        &[add_shape("", "rect", [216.0, 126.0, 72.0, 36.0])],
    )
    .unwrap();
    let t = Target {
        part: "/visio/pages/page1.xml".into(),
        addr: "page0/s1".into(),
    };
    let after = |id: &str, x: f64| {
        let dst = d.dir.file(&format!("{id}.vsdx"));
        law_apply(
            &two,
            &dst,
            &[set_op(&format!("page0/{id}"), |s| {
                s.box_ = Some(vec![x, 126.0, 72.0, 36.0])
            })],
        )
        .unwrap();
        laws::untargeted(&two, &dst, &t.part, &*vsdx_edit::units(), &|e| {
            owns_shape(&t, e)
        })
    };
    assert!(
        after("s2", 217.0).is_err(),
        "the neighbour's box changed unnoticed"
    );
    after("s1", 109.0).unwrap();
}

/// exercised fails when r shows too little: no targets, or no varied
/// value read back.
pub(crate) fn exercised(r: Report) -> Report {
    assert!(
        r.targets > 0 && r.inverse_ok > 0,
        "exercised too little: {r:?}"
    );
    r
}
