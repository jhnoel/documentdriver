//! What the pptx law suites share, and the transform, name and hidden
//! suites. An operation is the JSON text of one entry of a plan, its
//! addresses in full (slide1/s17), so that every law goes through the plan
//! decoder. Each suite file has a function deck, its laws on one deck, which
//! the fixture tests and the corpus run (corpus_test.rs) share.
use crate::deck_test::*;
use crate::*;
use gostd::Result;
use gostd::json::{RawMessage, Value};
use gostd::rand::Rand;
use laws::{Report, Suite, Target};
use ooxml_tree::Node;
use pptx_derive::Xfrm;
use pptx_model::{Object, Slide};
use pptx_ops_edit as edit;
use pptx_ops_prop as prop;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Counts are what the laws exercised, by name. A name with nothing counted
/// is absent.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Counts(pub(crate) BTreeMap<String, usize>);

impl Counts {
    /// add counts n more of name.
    pub(crate) fn add(&mut self, name: impl Into<String>, n: usize) {
        if n > 0 {
            *self.0.entry(name.into()).or_default() += n;
        }
    }

    /// merge adds what other counted.
    pub(crate) fn merge(&mut self, other: Counts) {
        other.0.into_iter().for_each(|(name, n)| self.add(name, n));
    }

    /// report adds a harness report under the suite's name.
    pub(crate) fn report(&mut self, suite: &str, r: Report) {
        for (what, n) in [
            ("unreadable", r.unreadable),
            ("targets", r.targets),
            ("identity_plans", r.identity_plans),
            ("inverse_ok", r.inverse_ok),
            ("inverse_refused", r.inverse_refused),
            ("atomic_plans", r.atomic_plans),
            ("atomic_stages", r.atomic_stages),
            ("undo_plans", r.undo_plans),
            ("undo_sticky", r.undo_sticky),
            ("undo_refused", r.undo_refused),
            ("sequence_pairs", r.sequence_pairs),
        ] {
            self.add(format!("{suite} {what}"), n);
        }
    }

    /// want fails when any of the names was never exercised.
    pub(crate) fn want(&self, names: &[&str]) {
        let missing: Vec<_> = names.iter().filter(|n| !self.0.contains_key(**n)).collect();
        assert!(
            missing.is_empty(),
            "never exercised: {missing:?} in {self:?}"
        );
    }
}

/// q is s as a JSON string.
pub(crate) fn q(s: &str) -> String {
    gostd::json::to_string(s).unwrap()
}

/// op is the operation name on at with the other fields, as JSON text.
pub(crate) fn op(name: &str, at: &str, fields: &[(&str, Value)]) -> String {
    let own = [("op", Value::from(name)), ("at", Value::from(at))];
    let all = own
        .into_iter()
        .chain(fields.iter().cloned())
        .map(|(k, v)| (k.to_string(), v));
    gostd::json::to_string(&Value::Object(all.collect())).unwrap()
}

/// raw is JSON text as a field's value.
pub(crate) fn raw(text: impl Into<String>) -> Value {
    Value::Raw(RawMessage::from(text.into()))
}

/// compile turns operations into the ones a transaction runs, as one plan.
pub(crate) fn compile(ops: &[String]) -> Result<Vec<Box<dyn pptx_ops::Op>>> {
    pptx_ops::parse_plan(format!(r#"{{"ops":[{}]}}"#, ops.join(",")).as_bytes())?.compile()
}

/// apply_plan applies operations as one plan to the deck at src, writing dst
/// (in place when dst is src).
pub(crate) fn apply_plan(src: &str, dst: &str, ops: &[String]) -> Result<()> {
    let ops = compile(ops)?;
    if src == dst {
        pptx_ops::apply(src, ops)
    } else {
        pptx_ops::apply_to(src, dst, ops)
    }
}

/// inexpressible reports whether e refuses a value the deck cannot store so
/// that it reads back.
pub(crate) fn inexpressible(e: &gostd::Error) -> bool {
    e.is(&prop::err_inexpressible())
}

/// failing is an operation that fails when applied: a move of an object no
/// deck has.
pub(crate) fn failing() -> String {
    op("object.move", "slide1/s4294967295", &[("dx", 1.into())])
}

/// slide_of is the slide of an object's address.
pub(crate) fn slide_of(addr: &str) -> &str {
    addr.split_once('/').map_or(addr, |(slide, _)| slide)
}

/// id_of is the object id (s17) of an object's address.
pub(crate) fn id_of(addr: &str) -> &str {
    addr.split_once('/').map_or("", |(_, id)| id)
}

/// owns reports whether unit e is the target's object (any branch). For an
/// id several objects share (s40~2) it owns all of them: the units of a part
/// are not numbered as the views number objects.
pub(crate) fn owns(t: &Target, e: Node) -> bool {
    let id = id_of(&t.addr)
        .split('~')
        .next()
        .unwrap_or_default()
        .trim_start_matches('s')
        .to_string();
    let nv = e
        .elements()
        .into_iter()
        .find(|c| c.local().starts_with("nv"));
    let props = nv.and_then(|nv| nv.elements().into_iter().find(|c| c.local() == "cNvPr"));
    props.is_some_and(|p| p.attr("id").is_some_and(|v| *v == *id))
}

/// read_complete reads a slide for the laws, which hold over a complete
/// derivation context: a slide whose layout, master or theme cannot be read
/// is refused here, as what a write shows back depends on what is missing.
pub(crate) fn read_complete(d: &Rc<pptx_model::Deck>, part: &str) -> Result<Rc<Slide>> {
    let s = d.read_slide(part)?;
    let missing = s
        .omitted
        .borrow()
        .iter()
        .find(|o| o.reason.starts_with("unreadable: "))
        .cloned();
    match missing {
        Some(o) => Err(gostd::errorf!("{part}: {} {}", o.prop, o.reason)),
        None => Ok(s),
    }
}

/// open_read opens the deck file at path through the read model.
pub(crate) fn open_read(path: &str) -> Result<(Opened, Rc<pptx_model::Deck>)> {
    let p = Opened(opc::open(path)?);
    let d = pptx_model::open_deck(&p.0)?;
    Ok((p, d))
}

/// RawObj is an object of the JSON view, its values as written there.
pub(crate) type RawObj = BTreeMap<String, RawMessage>;

/// text is the string under key, "" when it is absent or no string.
pub(crate) fn text(o: &RawObj, key: &str) -> String {
    o.get(key)
        .and_then(|v| gostd::json::parse_string(v).ok())
        .unwrap_or_default()
}

/// addr is an object's address.
pub(crate) fn addr(o: &RawObj) -> String {
    text(o, "id")
}

/// RawSlide is a slide as the JSON view shows it.
pub(crate) struct RawSlide {
    pub(crate) name: String,
    pub(crate) part: String,
    pub(crate) objects: Vec<RawObj>,
    /// model holds the read model's objects by address.
    pub(crate) model: BTreeMap<String, Rc<Object>>,
}

/// view_objects are the objects of a slide's JSON view at a level of detail.
pub(crate) fn view_objects(s: &Slide, detail: &str) -> Result<Vec<RawObj>> {
    let b = pptx_view::json(
        s,
        &pptx_view::Options {
            detail: detail.into(),
            ..Default::default()
        },
    )?;
    let view = gostd::json::raw_object(&b)?;
    let Some(objects) = view.get("objects") else {
        return Ok(Vec::new());
    };
    gostd::json::raw_array(objects)?
        .iter()
        .map(|o| gostd::json::raw_object(o))
        .collect()
}

/// read_raw reads every slide of the deck at path as the default JSON view
/// shows it, with the text body properties and custom geometry only the full
/// view has.
pub(crate) fn read_raw(path: &str) -> Result<Vec<RawSlide>> {
    read_raw_only(path, "")
}

/// read_raw_only is read_raw limited to one slide (all when only is "").
pub(crate) fn read_raw_only(path: &str, only: &str) -> Result<Vec<RawSlide>> {
    let (_open, d) = open_read(path)?;
    let mut out = Vec::new();
    for part in d
        .slides
        .iter()
        .filter(|part| only.is_empty() || short_name_of(part) == only)
    {
        let s = read_complete(&d, part)?;
        let mut objects = view_objects(&s, "")?;
        for (o, full) in objects.iter_mut().zip(view_objects(&s, pptx_view::FULL)?) {
            for key in ["text_block", "custom"] {
                if let Some(v) = full.get(key).filter(|_| o.get("id") == full.get("id")) {
                    o.insert(key.into(), v.clone());
                }
            }
        }
        let model = s
            .objects
            .borrow()
            .iter()
            .map(|o| (format!("{}/{}", s.name, o.id), o.clone()))
            .collect();
        out.push(RawSlide {
            name: s.name.clone(),
            part: part.to_string(),
            objects,
            model,
        });
    }
    Ok(out)
}

/// short_name_of is a slide part's name in addresses (slide1).
pub(crate) fn short_name_of(part: &str) -> String {
    pptx_model::short_name(part).to_string()
}

/// resolve is the handle of the object at an address (slide1/s17).
pub(crate) fn resolve(w: &Rc<edit::Workspace>, addr: &str) -> Result<Rc<edit::Handle>> {
    w.target(&w.resolve(&addr.replacen('/', "#", 1))?)
}

/// targetable are the addresses of the objects a write can target: every mc
/// branch has a counterpart.
pub(crate) fn targetable(path: &str, slides: &[RawSlide]) -> Result<Vec<String>> {
    let p = Opened(opc::open(path)?);
    let w = edit::new(&p.0);
    let mut out = Vec::new();
    for at in slides.iter().flat_map(|s| s.objects.iter().map(addr)) {
        let r = w
            .resolve(&at.replacen('/', "#", 1))
            .map_err(|e| gostd::errorf!("{at}: resolve: {e}"))?;
        if w.target(&r).is_ok() {
            out.push(at);
        }
    }
    Ok(out)
}

/// Placed is an object's transform as shown, and whether its box comes from
/// a layout or master placeholder.
#[derive(Clone)]
struct Placed {
    /// box_ holds the shown numbers x, y, w and h.
    box_: Vec<String>,
    rot: String,
    flip_h: bool,
    flip_v: bool,
    inherits: bool,
}

impl Placed {
    /// of is o's transform, None for an object without a box.
    fn of(o: &RawObj, model: Option<&Rc<Object>>) -> Option<Placed> {
        let box_: Vec<String> = gostd::json::raw_array(o.get("box")?)
            .ok()?
            .iter()
            .map(|n| n.as_str().to_string())
            .collect();
        let flag = |key: &str| o.get(key).is_some_and(|v| v.as_str() == "true");
        let inherits = model.is_some_and(|m| {
            m.origin
                .borrow()
                .get("box")
                .is_none_or(|from| *from != *pptx_model::FROM_SLIDE)
        });
        let rot = o.get("rot").map_or("0", |r| r.as_str()).to_string();
        (box_.len() == 4).then(|| Placed {
            box_,
            rot,
            flip_h: flag("flip_h"),
            flip_v: flag("flip_v"),
            inherits,
        })
    }

    /// show is the transform codec's form.
    fn show(&self) -> String {
        format!(
            "box=[{}] rot={} flipH={} flipV={}",
            self.box_.join(" "),
            self.rot,
            self.flip_h,
            self.flip_v
        )
    }

    /// set is the operation that gives the object at an address the
    /// transform.
    fn set(&self, at: &str) -> String {
        let box_ = raw(format!("[{}]", self.box_.join(",")));
        op(
            "object.set",
            at,
            &[
                ("box", box_),
                ("rot", raw(&*self.rot)),
                ("flip_h", self.flip_h.into()),
                ("flip_v", self.flip_v.into()),
            ],
        )
    }
}

/// jitter is the shown number v moved by up to 50.
fn jitter(rng: &mut Rand, v: &str) -> String {
    pptx_derive::format_num(v.parse::<f64>().unwrap() + (rng.int_n(10000) - 5000) as f64 / 100.0)
}

/// written are the objects of the deck at path that a write can change, with
/// their slides. Graphic frames and ink are read-only.
fn written(path: &str) -> Result<Vec<(Rc<RawSlide>, RawObj)>> {
    let slides = read_raw(path)?;
    let ok = targetable(path, &slides)?;
    let slides = slides.into_iter().map(Rc::new);
    let objects = slides.flat_map(|s| s.objects.clone().into_iter().map(move |o| (s.clone(), o)));
    Ok(objects
        .filter(|(_, o)| text(o, "kind") != "other" && ok.contains(&addr(o)))
        .collect())
}

/// transform_suite is the transform law suite: box, rotation and flips set
/// through object.set, undone through object.move.
fn transform_suite(budget: usize) -> Suite<'static, Placed, String> {
    Suite {
        name: "transform".into(),
        read: Box::new(|path| {
            let placed = |(s, o): (Rc<RawSlide>, RawObj)| {
                let at = addr(&o);
                Placed::of(&o, s.model.get(&at)).map(|v| {
                    (
                        Target {
                            part: s.part.clone(),
                            addr: at,
                        },
                        v,
                    )
                })
            };
            Ok(written(path)?.into_iter().filter_map(placed).collect())
        }),
        show: Box::new(Placed::show),
        set: Box::new(|t, v| v.set(&t.addr)),
        vary: Box::new(|rng, _, cur| {
            let mut want = cur.clone();
            want.box_[0] = jitter(rng, &cur.box_[0]);
            want.box_[1] = jitter(rng, &cur.box_[1]);
            if rng.int_n(2) == 0 {
                want.rot = pptx_derive::format_num(rng.int_n(36000) as f64 / 100.0);
            }
            want
        }),
        apply: Box::new(apply_plan),
        refused: Box::new(inexpressible),
        units: edit::units(),
        owns: Box::new(owns),
        fail: Box::new(failing),
        undo: Some(Box::new(|rng, t| {
            let mut by = || (rng.int_n(2000) - 1000) as f64 / 100.0;
            let (dx, dy) = (by(), by());
            let mv = |x: f64, y: f64| {
                op(
                    "object.move",
                    &t.addr,
                    &[("dx", x.into()), ("dy", y.into())],
                )
            };
            (mv(dx, dy), mv(-dx, -dy))
        })),
        // A placeholder that inherits its box gets a transform of its own on
        // the first move; moving back keeps it, storing the inherited values.
        sticky: Some(Box::new(|_, v| v.inherits)),
        budget,
    }
}

/// raw_suite is a suite over one field of the default JSON view, held as its
/// JSON text and written back through object.set in the same form.
pub(crate) fn raw_suite<'a>(
    name: &'static str,
    budget: usize,
    get: impl Fn(&RawObj) -> Option<String> + 'a,
    vary: impl Fn(&mut Rand, &String) -> String + 'a,
) -> Suite<'a, String, String> {
    Suite {
        name: name.into(),
        read: Box::new(move |path| {
            let value = |(s, o): (Rc<RawSlide>, RawObj)| {
                get(&o).map(|v| {
                    (
                        Target {
                            part: s.part.clone(),
                            addr: addr(&o),
                        },
                        v,
                    )
                })
            };
            Ok(written(path)?.into_iter().filter_map(value).collect())
        }),
        show: Box::new(String::clone),
        set: Box::new(move |t, v| op("object.set", &t.addr, &[(name, raw(&**v))])),
        vary: Box::new(move |rng, _, cur| vary(rng, cur)),
        apply: Box::new(apply_plan),
        refused: Box::new(inexpressible),
        units: edit::units(),
        owns: Box::new(owns),
        fail: Box::new(failing),
        undo: None,
        sticky: None,
        budget,
    }
}

/// name_suite is the object name (cNvPr name).
fn name_suite(budget: usize) -> Suite<'static, String, String> {
    let vary = |rng: &mut Rand, cur: &String| {
        q(&format!(
            "{} law {}",
            gostd::json::parse_string(cur.as_bytes()).unwrap(),
            rng.int_n(1000)
        ))
    };
    raw_suite("name", budget, |o| Some(q(&text(o, "name"))), vary)
}

/// hidden_suite is the hidden flag (cNvPr hidden).
fn hidden_suite(budget: usize) -> Suite<'static, String, String> {
    let get = |o: &RawObj| Some(o.get("hidden").map_or("false", |v| v.as_str()).to_string());
    raw_suite("hidden", budget, get, |_, cur| (cur != "true").to_string())
}

/// random_xfrm is a slide-space transform near cur: moved, resized, rotated
/// and flipped at random, on the 0.01 pt grid the views show.
fn random_xfrm(rng: &mut Rand, cur: &Xfrm) -> Xfrm {
    let grid = |emu: f64| (emu / 127.0).trunc() * 127.0;
    Xfrm {
        x: grid(cur.x + (rng.int_n(100_000) - 50_000) as f64 * 127.0),
        y: grid(cur.y + (rng.int_n(100_000) - 50_000) as f64 * 127.0),
        w: grid(cur.w * (0.5 + rng.float64())),
        h: grid(cur.h * (0.5 + rng.float64())),
        rot: rng.int_n(36000) as f64 / 100.0,
        flip_h: rng.int_n(2) == 0,
        flip_v: rng.int_n(2) == 0,
    }
}

/// transform_extras are the transform laws beside the harness: the codec
/// shows exactly what the view shows, object by object; and the inverse in
/// memory on every object of the deck, children before their groups, after
/// which the verifier accepts the result.
fn transform_extras(src: &str, c: &mut Counts) {
    let Ok(objects) = written(src) else { return };
    let mut rng = Rand::new_pcg(std::fs::metadata(src).unwrap().len(), 7);
    let p = Opened(opc::open(src).unwrap());
    let w = edit::new(&p.0);
    let codec = prop::transform(&prop::Units(prop::PT.into()));
    let placed: Vec<_> = objects
        .iter()
        .filter_map(|(_, o)| Placed::of(o, None).map(|v| (addr(o), v)))
        .collect();
    c.add("transform no box", objects.len() - placed.len());
    for (at, v) in &placed {
        let h = resolve(&w, at).unwrap();
        let got = (codec.read)(&h, 0).get().map(|x| (codec.show)(&x));
        assert_eq!(got, Some(v.show()), "{src} {at}: the codec and the view");
    }
    for (at, _) in placed.iter().rev() {
        let h = resolve(&w, at).unwrap();
        let want = random_xfrm(&mut rng, &(codec.read)(&h, 0).get().unwrap());
        match prop::set(&h, &codec, &want) {
            Ok(()) => {
                let got = (codec.read)(&h, 0).get().unwrap();
                assert_eq!((codec.show)(&got), (codec.show)(&want), "{src} {at}");
                c.add("transform in memory", 1);
            }
            Err(e) if inexpressible(&e) => c.add("transform in memory inexpressible", 1),
            Err(e) => panic!("{src} {at}: set: {e}"),
        }
    }
    w.verify()
        .unwrap_or_else(|e| panic!("{src}: verify after inverse sets: {e}"));
}

/// deck runs the transform, name and hidden laws on the deck at path.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let (mut c, seed) = (Counts::default(), std::fs::metadata(path).unwrap().len());
    c.report("transform", transform_suite(budget).check(path, seed));
    c.report("name", name_suite(budget).check(path, seed));
    c.report("hidden", hidden_suite(budget).check(path, seed));
    transform_extras(path, &mut c);
    c
}

/// The transform, name and hidden laws on every committed fixture deck.
#[test]
fn transform_name_hidden_laws() {
    let mut c = Counts::default();
    for (_, path) in all() {
        c.merge(deck(&path, 1000));
    }
    let suites = ["transform", "name", "hidden"].map(|s| {
        [
            "identity_plans",
            "inverse_ok",
            "atomic_stages",
            "sequence_pairs",
        ]
        .map(|w| format!("{s} {w}"))
    });
    let mut want: Vec<&str> = suites.iter().flatten().map(String::as_str).collect();
    want.extend([
        "transform undo_plans",
        "transform undo_sticky",
        "transform in memory",
    ]);
    c.want(&want);
}
