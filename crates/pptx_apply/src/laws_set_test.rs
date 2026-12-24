//! The laws of the property codecs (geometry, fill, line, glue, endpoints,
//! name, text body and the rest) and of the operations object.add, set,
//! delete, duplicate and reorder. Each codec shows what the view shows;
//! every property written back as shown changes nothing; new values read
//! back as set; an operation leaves alone what it does not target. The
//! inverse law here sets several properties of every object of a deck at
//! once, whose shown form holds more than was set (a scheme colour's hex),
//! so it stands beside the harness.
use crate::laws_test::*;
use crate::*;
use gostd::Result;
use gostd::json::Value;
use gostd::rand::Rand;
use laws::{TempDir, private, snapshot};
use pptx_model::Object;
use pptx_ops_edit as edit;
use pptx_ops_prop as prop;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// WRITABLE are the view's keys that object.set takes back in the same form.
const WRITABLE: [&str; 18] = [
    "name",
    "descr",
    "title",
    "hidden",
    "tx_box",
    "geom",
    "adj",
    "path",
    "custom",
    "fill",
    "line",
    "from_glue",
    "to_glue",
    "from",
    "to",
    "first",
    "elbows",
    "text_block",
];

/// json is o's value under key as compact JSON text, "" when it has none.
pub(crate) fn json(o: &RawObj, key: &str) -> String {
    o.get(key).map_or(String::new(), |v| {
        String::from_utf8(gostd::json::compact(v).unwrap()).unwrap()
    })
}

/// refusal names the documented refusals of a write: a value that would not
/// read back, a change some mc branch cannot take.
pub(crate) fn refusal(e: &gostd::Error) -> Option<&'static str> {
    let kinds = [
        ("inexpressible", prop::err_inexpressible()),
        ("branch", edit::err_branch()),
        ("read-only", pptx_ops::err_read_only_object()),
        ("not derived", prop::err_not_derived()),
    ];
    kinds
        .into_iter()
        .find(|(_, kind)| e.is(kind))
        .map(|(name, _)| name)
}

/// shows adds what codec shows for the object to out, under key.
fn shows<T: Clone + 'static>(
    out: &mut BTreeMap<String, String>,
    h: &edit::Handle,
    key: &str,
    codec: prop::Codec<T>,
) {
    if let Some(v) = (codec.read)(h, 0).get() {
        out.insert(key.into(), (codec.show)(&v));
    }
}

/// codec_shows is what each codec shows for the object, by view key; a
/// property its codec does not read is absent.
fn codec_shows(h: &edit::Handle) -> BTreeMap<String, String> {
    let (pt, mut out) = (prop::Units(prop::PT.into()), BTreeMap::new());
    shows(&mut out, h, "geom", prop::geometry());
    shows(&mut out, h, "path", prop::path(&pt));
    shows(&mut out, h, "custom", prop::custom(&pt));
    shows(&mut out, h, "fill", prop::fill());
    shows(&mut out, h, "line", prop::line(&pt));
    shows(&mut out, h, "endpoints", prop::endpoints(&pt));
    shows(&mut out, h, "text_block", prop::body(&pt));
    shows(&mut out, h, "hidden", prop::hidden());
    shows(&mut out, h, "tx_box", prop::tx_box());
    for end in ["stCxn", "endCxn"] {
        let codec = prop::glue(end);
        if let Some(v @ Some(_)) = (codec.read)(h, 0).get() {
            out.insert(codec.name.clone(), (codec.show)(&v));
        }
    }
    for (key, codec) in [
        ("name", prop::name()),
        ("descr", prop::c_nv_pr_text("descr")),
        ("title", prop::c_nv_pr_text("title")),
    ] {
        if let Some(v) = (codec.read)(h, 0).get() {
            out.insert(key.into(), v);
        }
    }
    out
}

/// view_shows is the same properties as the view shows them, in the codecs'
/// form.
fn view_shows(o: &RawObj) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = ["name", "descr", "title"]
        .map(|key| (key.into(), text(o, key)))
        .into();
    for key in ["path", "custom", "fill", "line", "text_block"]
        .into_iter()
        .filter(|key| o.contains_key(*key))
    {
        out.insert(key.into(), json(o, key));
    }
    for key in ["from_glue", "to_glue"]
        .into_iter()
        .filter(|key| o.contains_key(*key))
    {
        out.insert(key.into(), text(o, key));
    }
    if o.contains_key("geom") {
        let adj = if o.contains_key("adj") {
            format!(" adj={}", json(o, "adj"))
        } else {
            String::new()
        };
        out.insert("geom".into(), format!("geom={}{adj}", text(o, "geom")));
    }
    if o.contains_key("from") {
        let first = if o.contains_key("first") {
            format!(" first={}", text(o, "first"))
        } else {
            String::new()
        };
        let point = |key: &str| json(o, key).replace(',', " ");
        out.insert(
            "endpoints".into(),
            format!("from={} to={}{first}", point("from"), point("to")),
        );
    }
    let flag = |key: &str| (json(o, key) == "true").to_string();
    out.insert("hidden".into(), flag("hidden"));
    if text(o, "kind") == "shape" {
        out.insert("tx_box".into(), flag("tx_box"));
    }
    out
}

/// pairing checks that each codec shows what the view shows, and returns the
/// objects a write can target. Graphic frames and ink are read-only.
fn pairing(path: &str, slides: &[RawSlide], c: &mut Counts) -> Vec<RawObj> {
    let p = Opened(opc::open(path).unwrap());
    let w = edit::new(&p.0);
    let mut out = Vec::new();
    for o in slides
        .iter()
        .flat_map(|s| &s.objects)
        .filter(|o| text(o, "kind") != "other")
    {
        let at = addr(o);
        let Ok(h) = resolve(&w, &at) else {
            c.add("set not targetable", 1);
            continue;
        };
        let (codec, view) = (codec_shows(&h), view_shows(o));
        for (key, v) in &view {
            assert_eq!(
                codec.get(key).map_or("", String::as_str),
                v,
                "{path} {at} {key}: the codec and the view"
            );
            c.add(format!("paired {key}"), 1);
        }
        let more: Vec<_> = codec
            .iter()
            .filter(|(key, _)| !view.contains_key(*key))
            .collect();
        assert!(
            more.is_empty(),
            "{path} {at}: the view does not show {more:?}"
        );
        out.push(o.clone());
    }
    out
}

/// identity writes every writable property of the objects back as the view
/// shows it, in one plan: the file keeps its bytes and mtime.
fn identity(path: &str, objects: &[RawObj], c: &mut Counts) {
    let set = |o: &RawObj| {
        let fields: Vec<(&str, Value)> = WRITABLE
            .iter()
            .filter_map(|key| Some((*key, o.get(*key)?.clone().into())))
            .collect();
        (op("object.set", &addr(o), &fields), fields.len())
    };
    let (ops, fields): (Vec<_>, Vec<_>) = objects.iter().map(set).unzip();
    if ops.is_empty() {
        return;
    }
    let before = snapshot(path);
    apply_plan(path, path, &ops).unwrap_or_else(|e| panic!("{path}: identity plan: {e}"));
    before
        .same(path)
        .unwrap_or_else(|e| panic!("{path}: identity plan: {e}"));
    c.add("set identity fields", fields.iter().sum());
}

/// Change is new values for an object: the operation that sets them, and by
/// view key the text the view must then show.
struct Change {
    at: String,
    op: String,
    expect: Vec<(&'static str, String)>,
}

/// change is random new values for every property of o that takes one.
fn change(o: &RawObj, rng: &mut Rand) -> Change {
    let (at, kind) = (addr(o), text(o, "kind"));
    let mut set: Vec<(&str, String)> = Vec::new();
    let mut expect = Vec::new();
    // same is a value the view shows as it was set.
    let mut same = |key: &'static str, v: String| {
        set.push((key, v.clone()));
        expect.push((key, v));
    };
    same("descr", q(&format!("law alt text {at}")));
    if kind == "shape" && json(o, "tx_box") != "true" {
        same("tx_box", "true".into());
    }
    if kind == "connector" {
        same("fill", q("none"));
        if o.contains_key("from") {
            let to: Vec<f64> = gostd::json::raw_array(&o["to"])
                .unwrap()
                .iter()
                .map(|v| gostd::json::parse_f64(v).unwrap())
                .collect();
            same(
                "to",
                format!(
                    "[{},{}]",
                    pptx_derive::format_num(to[0] + 3.0),
                    pptx_derive::format_num(to[1] - 2.0)
                ),
            );
        }
    }
    let preset = text(o, "geom");
    if kind == "shape"
        && !["", "custom"].contains(&&*preset)
        && !pptx_derive::is_connector_preset(&preset)
    {
        same("geom", q("round_rect"));
        same("adj", r#"{"adj":12345}"#.into());
    }
    // The view may show more in these than was set.
    let mut starts = |key: &'static str, v: String| {
        expect.push((key, v.clone()));
        set.push((key, format!("{v}}}")));
    };
    if ["shape", "group"].contains(&&*kind) && o.contains_key("fill") {
        starts(
            "fill",
            format!(r#"{{"scheme":"accent{}""#, rng.int_n(6) + 1),
        );
    }
    if kind == "shape" && o.contains_key("text_block") {
        let cur = gostd::json::raw_object(&o["text_block"]).unwrap();
        let other =
            |key: &str, a: &'static str, b: &'static str| if text(&cur, key) == a { b } else { a };
        let (valign, wrap) = (
            other("valign", "bottom", "middle"),
            other("wrap", "none", "square"),
        );
        let (autofit, vert) = (
            other("autofit", "shape", "none"),
            other("vert", "vert", "horz"),
        );
        let insets = format!(
            r#"{{"left":{},"top":1.5,"right":2.25,"bottom":{}}}"#,
            rng.int_n(20),
            rng.int_n(10)
        );
        starts(
            "text_block",
            format!(
                r#"{{"valign":"{valign}","wrap":"{wrap}","insets":{insets},"autofit":"{autofit}","vert":"{vert}""#
            ),
        );
    }
    if ["shape", "connector", "picture"].contains(&&*kind) {
        let w = pptx_derive::format_num((rng.int_n(800) + 25) as f64 / 100.0);
        let dash = ["dash", "sys_dot", "lg_dash_dot", "solid"][rng.int_n(4) as usize];
        let line = format!(r##"{{"width":{w},"color":"#12AB34","dash":"{dash}""##);
        set.push(("line", format!(r#"{line},"end":{{"arrow":"triangle","size":{{"width":"small","length":"large"}}}}}}"#)));
        expect.push(("line", line));
    }
    let fields: Vec<_> = set.into_iter().map(|(key, v)| (key, raw(v))).collect();
    Change {
        op: op("object.set", &at, &fields),
        at,
        expect,
    }
}

/// dry_run applies operations to a working copy and discards it.
fn dry_run(path: &str, ops: &[String]) -> Result<()> {
    let mut ops = compile(ops)?;
    let tx = pptx_ops::begin(path, &[])?;
    let run = ops.iter_mut().try_for_each(|op| tx.run(op.as_mut()));
    tx.rollback();
    run
}

/// inverse sets new values on every object, alone first to leave out the
/// refused ones, then all in one plan, after which the view shows each value
/// as set.
fn inverse(path: &str, objects: &[RawObj], rng: &mut Rand, c: &mut Counts) {
    let mut changes: Vec<Change> = objects.iter().map(|o| change(o, rng)).collect();
    changes.retain(|ch| match dry_run(path, std::slice::from_ref(&ch.op)) {
        Ok(()) => true,
        Err(e) => {
            let why = refusal(&e).filter(|why| ["inexpressible", "branch"].contains(why));
            c.add(
                format!(
                    "set inverse {}",
                    why.unwrap_or_else(|| panic!("{path}: {}: {e}", ch.op))
                ),
                1,
            );
            false
        }
    });
    if changes.is_empty() {
        return;
    }
    let dir = TempDir::new();
    let dst = dir.file("inverse.pptx");
    let ops: Vec<String> = changes.iter().map(|ch| ch.op.clone()).collect();
    apply_plan(path, &dst, &ops).unwrap_or_else(|e| panic!("{path}: inverse plan: {e}"));
    let after = objects_of(&read_raw(&dst).unwrap());
    for ch in &changes {
        for (key, want) in &ch.expect {
            let got = json(&after[&ch.at], key);
            assert!(
                got.contains(want),
                "{path} {}: {key} shows {got} after {}",
                ch.at,
                ch.op
            );
            c.add(format!("inverse {key}"), 1);
        }
    }
}

/// objects_of are the objects of slides by address.
pub(crate) fn objects_of(slides: &[RawSlide]) -> BTreeMap<String, RawObj> {
    slides
        .iter()
        .flat_map(|s| &s.objects)
        .map(|o| (addr(o), o.clone()))
        .collect()
}

/// parts_of are the parts of the deck at path by the key of their name, in
/// which case does not count.
pub(crate) fn parts_of(path: &str) -> Result<BTreeMap<String, Vec<u8>>> {
    Ok(laws::parts(path)?
        .into_iter()
        .map(|(name, b)| (opc::part_key(&name), b))
        .collect())
}

/// Source is a deck before a plan: its parts (parts_of) and slides.
pub(crate) struct Source {
    pub(crate) path: String,
    pub(crate) parts: BTreeMap<String, Vec<u8>>,
    pub(crate) slides: Vec<RawSlide>,
}

impl Source {
    /// of reads the deck at path.
    pub(crate) fn of(path: &str) -> Result<Source> {
        Ok(Source {
            path: path.into(),
            slides: read_raw(path)?,
            parts: parts_of(path)?,
        })
    }

    /// slide is the slide of that name.
    pub(crate) fn slide(&self, name: &str) -> &RawSlide {
        self.slides.iter().find(|s| s.name == name).unwrap()
    }

    /// untargeted fails unless dst differs from the source only in slide's
    /// part, and there every object that is not in allowed keeps its own
    /// XML. An object goes only with a group in allowed that held it. Media
    /// a removed picture used is released: the slide's relationships may
    /// lose entries, and a media part nothing targets any more may go.
    pub(crate) fn untargeted(&self, dst: &str, slide: &str, allowed: &[&str]) {
        let (at, before, after) = (
            format!("{} {slide}, target {allowed:?}", self.path),
            self.slide(slide),
            parts_of(dst).unwrap(),
        );
        let (part, rels) = (
            opc::part_key(&before.part),
            opc::part_key(&opc::rels_name(&before.part)),
        );
        let released = self.parts.get(&rels) != after.get(&rels);
        if released {
            let of = |path: &str| -> BTreeSet<opc::Relationship> {
                Opened(opc::open(path).unwrap())
                    .0
                    .rels(&before.part)
                    .unwrap()
                    .all()
                    .into_iter()
                    .collect()
            };
            let new: Vec<_> = of(dst).difference(&of(&self.path)).cloned().collect();
            assert!(
                new.is_empty(),
                "{at}: relationships new or changed: {new:?}"
            );
        }
        for (name, b) in self
            .parts
            .iter()
            .filter(|(name, _)| **name != part && !(released && **name == rels))
        {
            match after.get(name) {
                Some(a) => assert!(a == b, "{at}: part {name} changed"),
                None => assert!(
                    released && name.starts_with("/ppt/media/") && !any_targets(dst, name),
                    "{at}: part {name} removed"
                ),
            }
        }
        let new: Vec<_> = after
            .keys()
            .filter(|name| !self.parts.contains_key(*name))
            .collect();
        assert!(new.is_empty(), "{at}: new parts {new:?}");

        let model = &before.model;
        // Objects sharing a target's id are addressed by order (s40~2):
        // removing or adding one renames the others.
        let ids: Vec<&str> = allowed
            .iter()
            .filter_map(|a| model.get(*a))
            .map(|o| &*o.raw_id)
            .collect();
        let now = read_raw_only(dst, slide).unwrap().remove(0).model;
        for (id, o) in model
            .iter()
            .filter(|(id, o)| !allowed.contains(&id.as_str()) && !ids.contains(&&*o.raw_id))
        {
            let mut up = std::iter::successors(parent(model, id), |p| parent(model, p));
            if up.any(|p| ids.contains(&&*model[&p].raw_id)) {
                continue;
            }
            let Some(a) = now.get(id) else {
                panic!("{at}: untargeted {id} removed")
            };
            assert!(
                own(model, o) == own(&now, a),
                "{at}: untargeted {id} changed"
            );
        }
    }
}

/// parent is the address of the group that holds the object at an address.
pub(crate) fn parent(model: &BTreeMap<String, Rc<Object>>, at: &str) -> Option<String> {
    let p = &model.get(at)?.parent;
    (!p.is_empty()).then(|| format!("{}/{p}", slide_of(at)))
}

/// own is an object's element with its child objects cut out: a group's own
/// content, which a child added, removed or reordered does not change.
fn own(model: &BTreeMap<String, Rc<Object>>, o: &Object) -> String {
    let children = model.values().filter(|c| c.parent == o.id);
    children.fold(xml(o.element_xml()), |b, c| {
        b.replacen(&xml(c.element_xml()), "", 1)
    })
}

/// xml is a piece of markup as text.
fn xml(b: Vec<u8>) -> String {
    String::from_utf8(b).unwrap()
}

/// any_targets reports whether a relationship of any part targets part.
fn any_targets(path: &str, part: &str) -> bool {
    let p = Opened(opc::open(path).unwrap());
    let names = p.0.names();
    let sources = names
        .iter()
        .filter(|name| name.contains("/_rels/"))
        .filter_map(|name| name.strip_suffix(".rels"));
    sources
        .filter_map(|name| p.0.rels(&name.replacen("/_rels/", "/", 1)).ok())
        .any(|rels| {
            let internal = rels.all().into_iter().filter(|r| !r.external());
            internal
                .filter_map(|r| rels.target_part(&r).ok())
                .any(|target| opc::part_key(&target) == opc::part_key(part))
        })
}

/// single_ops runs single-operation plans on one object: each leaves
/// everything it does not target alone. A duplicate whose original goes is
/// the original under new ids, and an object added and deleted leaves no
/// trace.
fn single_ops(src: &Source, o: &RawObj, c: &mut Counts) {
    let (at, kind, dir) = (addr(o), text(o, "kind"), TempDir::new());
    let slide = slide_of(&at);
    let mut run = |name: &str, op: String, allowed: &[&str]| {
        let dst = dir.file(&format!("{name}.pptx"));
        match apply_plan(&src.path, &dst, &[op]) {
            Ok(()) => {
                src.untargeted(&dst, slide, allowed);
                c.add(format!("plan {name}"), 1);
            }
            Err(e) if ["inexpressible", "branch"].map(Some).contains(&refusal(&e)) => {
                c.add("plan refused", 1)
            }
            Err(e) => panic!("{} {at} {name}: {e}", src.path),
        }
    };
    if kind == "shape" {
        run(
            "set-fill",
            op("object.set", &at, &[("fill", raw(r##""#ABCDEF""##))]),
            &[&at],
        );
        if o.contains_key("text_block") {
            run(
                "set-text-body",
                op(
                    "object.set",
                    &at,
                    &[("text_block", raw(r#"{"insets":3,"valign":"justify"}"#))],
                ),
                &[&at],
            );
        }
    }
    if ["shape", "connector", "picture"].contains(&&*kind) {
        run(
            "set-line",
            op(
                "object.set",
                &at,
                &[("line", raw(r#"{"width":1.5,"color":{"scheme":"accent2"}}"#))],
            ),
            &[&at],
        );
    }
    let copy = op("object.duplicate", &at, &[("as", "c".into())]);
    let delete = op("object.delete", &at, &[]);
    run("delete", delete.clone(), &[&at]);
    run("duplicate", copy.clone(), &[&at]);
    run(
        "reorder-back",
        op("object.reorder", &at, &[("to", "back".into())]),
        &[&at],
    );
    let add = |fields: &str| format!(r#"{{"op":"object.add","at":"{slide}",{fields}}}"#);
    run(
        "add",
        add(
            r#""kind":"shape","name":"law","geom":"rect","box":[10,10,20,20],"fill":{"scheme":"accent1"}"#,
        ),
        &[],
    );
    let line = r##""line":{"width":1,"color":"#000000"}"##;
    run(
        "add-connector",
        add(&format!(
            r#""kind":"connector","name":"law","geom":"bent_connector3","first":"v","from":[10,10],"to":[40,80],{line}"#
        )),
        &[],
    );

    let dst = dir.file("rename.pptx");
    match apply_plan(&src.path, &dst, &[copy, delete]) {
        Ok(()) => {
            renamed_only(src, &dst, &at);
            c.add("duplicate and delete", 1);
        }
        Err(e) if e.is(&edit::err_branch()) => c.add("duplicate and delete refused", 1),
        Err(e) => panic!("{} {at}: duplicate and delete: {e}", src.path),
    }
    let before = snapshot(&src.path);
    let ops = [
        add(r#""as":"tmp","kind":"shape","name":"x","geom":"rect","box":[1,1,2,2]"#),
        op("object.delete", "$tmp", &[]),
    ];
    apply_plan(&src.path, &src.path, &ops)
        .unwrap_or_else(|e| panic!("{} {slide}: add and delete: {e}", src.path));
    before
        .same(&src.path)
        .unwrap_or_else(|e| panic!("{} {slide}: add and delete: {e}", src.path));
    c.add("add and delete", 1);
}

/// ids are the ids of the local elements in s, in order.
fn ids(s: &str, local: &str) -> Vec<String> {
    s.split(&format!("{local} id=\""))
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap().to_string())
        .collect()
}

/// creation_ids are the GUIDs of the creationId elements in s, in order.
fn creation_ids(s: &str) -> Vec<&str> {
    let tags = s
        .split("creationId ")
        .skip(1)
        .map(|rest| rest.split('>').next().unwrap());
    tags.filter_map(|tag| tag.rsplit_once("id=\"{")?.1.split('"').next())
        .collect()
}

/// renamed_only fails unless the slide of dst is the source's with the
/// object at an address replaced by a copy that differs only in object ids
/// (with the glue to them) and creation ids.
fn renamed_only(src: &Source, dst: &str, at: &str) {
    let slide = src.slide(slide_of(at));
    let part = opc::part_key(&slide.part);
    let (a, b) = (
        xml(src.parts[&part].clone()),
        xml(parts_of(dst).unwrap().remove(&part).unwrap()),
    );
    let orig = xml(slide.model[at].xml());
    let (head, tail) = a.split_once(&*orig).expect("the object in its slide");
    let copy = b.strip_prefix(head).and_then(|b| b.strip_suffix(tail));
    let mut copy = copy
        .unwrap_or_else(|| panic!("{} {at}: bytes outside the object changed", src.path))
        .to_string();
    let (new, old) = (ids(&copy, "cNvPr"), ids(&orig, "cNvPr"));
    let guids: Vec<String> = creation_ids(&copy).into_iter().map(String::from).collect();
    assert_eq!(
        (new.len(), guids.len()),
        (old.len(), creation_ids(&orig).len()),
        "{} {at}: ids of the copy",
        src.path
    );
    for (new, old) in guids.iter().zip(creation_ids(&orig)) {
        copy = copy.replace(new, old);
    }
    let back: BTreeMap<_, _> = new.iter().zip(&old).collect();
    for local in ["cNvPr", "stCxn", "endCxn"] {
        let mark = format!("{local} id=\"");
        let mut pieces = copy.split(&mark);
        let mut out = pieces.next().unwrap().to_string();
        for piece in pieces {
            let (id, rest) = piece.split_once('"').unwrap();
            out += &format!(
                "{mark}{}\"{rest}",
                back.get(&id.to_string()).map_or(id, |old| old)
            );
        }
        copy = out;
    }
    assert_eq!(
        copy, orig,
        "{} {at}: the copy differs beyond its ids",
        src.path
    );
}

/// deck runs the laws on the deck at path; budget bounds the objects that
/// single-operation plans run on.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let (mut c, doc) = (Counts::default(), private(path));
    let Ok(src) = Source::of(&doc.path) else {
        c.add("set unreadable", 1);
        return c;
    };
    let mut rng = Rand::new_pcg(path.len() as u64, 11);
    let mut objects = pairing(&src.path, &src.slides, &mut c);
    identity(&src.path, &objects, &mut c);
    inverse(&src.path, &objects, &mut rng, &mut c);
    rng.shuffle(objects.len(), |i, j| objects.swap(i, j));
    objects
        .iter()
        .take(budget)
        .for_each(|o| single_ops(&src, o, &mut c));
    c
}

/// The laws on every committed fixture deck.
#[test]
fn set_laws() {
    let mut c = Counts::default();
    for (_, path) in crate::deck_test::all() {
        c.merge(deck(&path, 1000));
    }
    let paired = [
        "name",
        "descr",
        "title",
        "hidden",
        "tx_box",
        "geom",
        "path",
        "custom",
        "fill",
        "line",
        "from_glue",
        "to_glue",
        "endpoints",
        "text_block",
    ];
    let inverse = [
        "descr",
        "tx_box",
        "fill",
        "to",
        "geom",
        "adj",
        "text_block",
        "line",
    ];
    let plans = [
        "set-fill",
        "set-text-body",
        "set-line",
        "delete",
        "duplicate",
        "reorder-back",
        "add",
        "add-connector",
    ];
    let names = [
        ("paired", &paired[..]),
        ("inverse", &inverse),
        ("plan", &plans),
    ];
    let names: Vec<String> = names
        .iter()
        .flat_map(|(kind, of)| of.iter().map(move |name| format!("{kind} {name}")))
        .collect();
    let mut want: Vec<&str> = names.iter().map(String::as_str).collect();
    want.extend([
        "set identity fields",
        "duplicate and delete",
        "add and delete",
    ]);
    c.want(&want);
}
