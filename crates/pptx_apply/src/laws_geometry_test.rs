//! The laws of custom geometry paths (each path built again from the values
//! shown, new points read back as set, a preset made custom and back,
//! untargeted bytes, atomicity) and of the group operations: create then
//! ungroup restores the slide; ungroup and fit leave every object where it
//! was, or refuse.
use crate::laws_set_test::*;
use crate::laws_test::*;
use crate::*;
use gostd::json::Value;
use gostd::rand::Rand;
use laws::{TempDir, private, snapshot};
use pptx_ops_edit as edit;
use pptx_ops_prop as prop;

/// PLACE are the view's keys that place an object on its slide.
const PLACE: [&str; 8] = [
    "box", "rot", "flip_h", "flip_v", "from", "to", "elbows", "path",
];

/// place is what the view shows of an object's place.
fn place(o: &RawObj) -> Vec<String> {
    PLACE
        .iter()
        .map(|key| format!("{key} {}", json(o, key)))
        .collect()
}

/// numbers are the numbers in JSON text.
fn numbers(s: &str) -> Vec<f64> {
    s.split(|ch: char| !ch.is_ascii_digit() && !".-e".contains(ch))
        .filter_map(|n| n.parse().ok())
        .collect()
}

/// moved is how far in points b is from a as the view shows them, None when
/// it shows the same: infinite when the shape changed, 0 when only rotation
/// or flips did.
fn moved(a: &RawObj, b: &RawObj) -> Option<f64> {
    let differ = PLACE
        .into_iter()
        .map(|key| (key, json(a, key), json(b, key)))
        .filter(|(_, x, y)| x != y);
    let far = |(key, x, y): (&str, String, String)| {
        // A rotation of 0 is not shown, and angles are no lengths.
        if key == "rot" {
            return 0.0;
        }
        let (x, y) = (numbers(&x), numbers(&y));
        if x.len() != y.len() {
            f64::INFINITY
        } else {
            x.iter()
                .zip(&y)
                .map(|(x, y)| (x - y).abs())
                .fold(0.0, f64::max)
        }
    };
    differ.map(far).reduce(f64::max)
}

/// stays checks that the objects at ids are in dst where src shows them, to
/// the last digit shown, and counts when all show exactly the same.
fn stays<'a>(
    what: &str,
    src: &Source,
    dst: &str,
    ids: impl Iterator<Item = &'a str>,
    slide: &str,
    c: &mut Counts,
) {
    let (before, after) = (
        objects_of(&src.slides),
        objects_of(&read_raw_only(dst, slide).unwrap()),
    );
    let mut exact = true;
    for id in ids {
        let b = after
            .get(id)
            .unwrap_or_else(|| panic!("{} {what}: {id} is gone", src.path));
        if let Some(d) = moved(&before[id], b) {
            assert!(
                d <= 0.011,
                "{} {what}: {id} moved by {d}: {:?} -> {:?}",
                src.path,
                place(&before[id]),
                place(b)
            );
            exact = false;
        }
    }
    c.add(format!("{what} shown the same"), exact.into());
}

/// rebuild builds every literal path of the object's own custom geometry
/// again from the EMU values shown, over the original and as new, and counts
/// how the results compare with the original bytes; a formula, an arc and an
/// inherited geometry have no such form.
fn rebuild(h: &edit::Handle, c: &mut Counts) {
    let props = pptx_derive::child(h.find(&edit::Path::default()), pptx_derive::PML, "spPr");
    let Some(own) = pptx_derive::child(props, pptx_derive::DML, "custGeom") else {
        return c.add("rebuild skipped: inherited", 1);
    };
    let cg = pptx_derive::read_custom_geom(own);
    if cg
        .paths
        .iter()
        .flat_map(|p| &p.cmds)
        .any(|cmd| cmd.op == "arcTo")
    {
        return c.add("rebuild skipped: arc", 1);
    }
    if cg.path_uses_guides() {
        return c.add("rebuild skipped: guides", 1);
    }
    let emu = prop::Units(prop::EMU.into());
    let Some(paths) = (prop::path(&emu).read)(h, 0).get() else {
        return c.add("rebuild skipped: not shown", 1);
    };
    let Ok((m, w, height)) = prop::local_frame(h) else {
        return c.add("rebuild skipped: no box", 1);
    };
    let (kx, ky) = pptx_derive::axis_scales(m);
    let list = own
        .elements()
        .into_iter()
        .find(|n| n.local() == "pathLst")
        .unwrap();
    for (old, item) in list.elements().into_iter().zip(&paths) {
        let build = |prev| prop::build_path(prev, list.prefix(), item, w, height, kx, ky, &emu);
        let strip = |b: Vec<u8>| -> Vec<u8> {
            b.into_iter()
                .filter(|ch| !ch.is_ascii_whitespace())
                .collect()
        };
        let after_tag = |b: &[u8]| b.iter().position(|&ch| ch == b'>').map(|i| b[i..].to_vec());
        let orig = old.bytes();
        let how = match build(Some(old)) {
            Err(_) => "refused",
            Ok(b) if b == orig => "identical",
            Ok(b) if strip(b.clone()) == strip(orig.clone()) => "whitespace differs",
            Ok(b) if after_tag(&b) == after_tag(&orig) => "start tag differs",
            Ok(_) => "points differ",
        };
        c.add(format!("rebuild {how}"), 1);
        c.add(
            "rebuild as new identical",
            build(None).is_ok_and(|b| b == orig).into(),
        );
    }
}

/// jitter is a shown path value with every coordinate moved by up to 5 pt,
/// its commands and modes kept.
fn jitter(v: Value, rng: &mut Rand) -> Value {
    match v {
        Value::String(d) => {
            let mut word = |s: &str| match s.parse::<f64>() {
                Ok(x) => pptx_derive::format_num(x + (rng.int_n(1001) - 500) as f64 / 100.0),
                Err(_) => s.to_string(),
            };
            d.split_whitespace()
                .map(&mut word)
                .collect::<Vec<_>>()
                .join(" ")
                .into()
        }
        Value::Array(items) => items
            .into_iter()
            .map(|item| jitter(item, rng))
            .collect::<Vec<_>>()
            .into(),
        Value::Object(mut item) => {
            let d = item.remove("d").expect("a path's d");
            item.insert("d".into(), jitter(d, rng));
            item.into()
        }
        v => v,
    }
}

/// some shuffles list and keeps budget of it.
fn some(mut list: Vec<RawObj>, budget: usize, rng: &mut Rand) -> Vec<RawObj> {
    rng.shuffle(list.len(), |i, j| list.swap(i, j));
    list.truncate(budget);
    list
}

/// path_laws runs the laws of custom geometry paths.
fn path_laws(src: &Source, budget: usize, rng: &mut Rand, c: &mut Counts) {
    let objects = || src.slides.iter().flat_map(|s| &s.objects);
    let p = Opened(opc::open(&src.path).unwrap());
    let w = edit::new(&p.0);
    for o in objects().filter(|o| text(o, "geom") == "custom") {
        c.add("custom geometries", 1);
        match w
            .resolve(&addr(o).replacen('/', "#", 1))
            .and_then(|r| w.peek(&r))
        {
            Ok(h) => rebuild(&h, c),
            Err(_) => c.add("rebuild skipped: not targetable", 1),
        }
    }
    drop(p);

    let dir = TempDir::new();
    let shown = |dst: &str, at: &str| {
        objects_of(&read_raw_only(dst, slide_of(at)).unwrap())
            .remove(at)
            .unwrap()
    };
    let custom = objects().filter(|o| {
        text(o, "geom") == "custom" && o.contains_key("path") && text(o, "kind") != "connector"
    });
    let custom = some(custom.cloned().collect(), budget, rng);
    for o in &custom {
        let (at, dst) = (addr(o), dir.file("path.pptx"));
        let want = jitter(gostd::json::parse(&o["path"]).unwrap(), rng);
        let set = op("object.set", &at, &[("path", want.clone())]);
        if let Err(e) = apply_plan(&src.path, &dst, std::slice::from_ref(&set)) {
            c.add(
                format!(
                    "path {}",
                    refusal(&e).unwrap_or_else(|| panic!("{}: {set}: {e}", src.path))
                ),
                1,
            );
            continue;
        }
        assert_eq!(
            gostd::json::parse(&shown(&dst, &at)["path"]).unwrap(),
            want,
            "{}: shown after {set}",
            src.path
        );
        src.untargeted(&dst, slide_of(&at), &[&at]);
        c.add("path read back", 1);
    }

    let preset = |o: &&RawObj| {
        let geom = text(o, "geom");
        text(o, "kind") == "shape"
            && !["", "custom"].contains(&&*geom)
            && !pptx_derive::is_connector_preset(&geom)
            && o.contains_key("box")
    };
    for o in some(objects().filter(preset).cloned().collect(), budget, rng) {
        let (at, mid, back) = (addr(&o), dir.file("switch.pptx"), dir.file("back.pptx"));
        let size = numbers(&json(&o, "box"));
        let num = pptx_derive::format_num;
        let d = format!(
            "M 0 0 L {} 0 L {} {} Z",
            num(size[2]),
            num(size[2] / 2.0),
            num(size[3])
        );
        if let Err(e) = apply_plan(
            &src.path,
            &mid,
            &[op("object.set", &at, &[("path", d.as_str().into())])],
        ) {
            c.add(format!("switch {}", refusal(&e).unwrap_or("refused")), 1);
            continue;
        }
        let o1 = shown(&mid, &at);
        assert_eq!(
            (text(&o1, "geom"), text(&o1, "path")),
            ("custom".into(), d),
            "{} {at}: after the switch",
            src.path
        );
        let geom = text(&o, "geom");
        apply_plan(
            &mid,
            &back,
            &[op("object.set", &at, &[("geom", geom.as_str().into())])],
        )
        .unwrap_or_else(|e| panic!("{} {at}: switch back: {e}", src.path));
        assert_eq!(
            text(&shown(&back, &at), "geom"),
            geom,
            "{} {at}: switched back",
            src.path
        );
        c.add("switch to custom and back", 1);
    }

    if let Some(o) = custom.first() {
        let before = snapshot(&src.path);
        let failed = apply_plan(
            &src.path,
            &src.path,
            &[
                op("object.set", &addr(o), &[("path", "M 0 0 L 10 10".into())]),
                failing(),
            ],
        );
        assert!(failed.is_err(), "{}: the plan did not fail", src.path);
        before
            .same(&src.path)
            .unwrap_or_else(|e| panic!("{}: a failed path plan: {e}", src.path));
        c.add("path atomic", 1);
    }
}

/// create_ungroup groups the objects at a and b and ungroups them again:
/// every object stays, and the slide keeps its content but for the order of
/// objects and the space between them.
fn create_ungroup(src: &Source, slide: &RawSlide, a: &str, b: &str, c: &mut Counts) {
    let (what, dir) = ("create and ungroup", TempDir::new());
    let dst = dir.file("pair.pptx");
    let create = op(
        "object.group",
        "",
        &[
            ("at", vec![a, b].into()),
            ("name", "G".into()),
            ("as", "g".into()),
        ],
    );
    if let Err(e) = apply_plan(&src.path, &dst, &[create, op("object.ungroup", "$g", &[])]) {
        return c.add(
            format!(
                "{what} {}",
                refusal(&e).unwrap_or_else(|| panic!("{} {a} {b}: {what}: {e}", src.path))
            ),
            1,
        );
    }
    let ids: Vec<String> = slide.objects.iter().map(addr).collect();
    stays(
        what,
        src,
        &dst,
        ids.iter().map(String::as_str),
        &slide.name,
        c,
    );
    let part = opc::part_key(&slide.part);
    let (x, y) = (&src.parts[&part], &parts_of(&dst).unwrap()[&part]);
    let black = |b: &[u8]| -> Vec<u8> {
        b.iter()
            .copied()
            .filter(|ch| !ch.is_ascii_whitespace())
            .collect()
    };
    let how = match () {
        () if x == y => "identical",
        () if black(x) == black(y) => "whitespace differs",
        () if x.len() == y.len() => "order differs",
        () => panic!("{} {a} {b}: {what} changed the content", src.path),
    };
    c.add(format!("{what} {how}"), 1);
    c.add(what, 1);
}

/// regroup runs a group operation (object.ungroup or object.fit) on the group
/// at an address: its descendants stay, or the operation refuses; while
/// budget lasts, everything but the objects in changed keeps its own XML.
fn regroup(
    name: &str,
    src: &Source,
    slide: &RawSlide,
    at: &str,
    changed: &[&str],
    budget: &mut usize,
    c: &mut Counts,
) {
    let dir = TempDir::new();
    let dst = dir.file("group.pptx");
    if let Err(e) = apply_plan(&src.path, &dst, &[op(name, at, &[])]) {
        let why = refusal(&e);
        assert!(
            why.is_some() || name == "object.ungroup",
            "{} {at}: {name}: {e}",
            src.path
        );
        return c.add(format!("{name} {}", why.unwrap_or("refused")), 1);
    }
    let inside = |id: &&str| {
        std::iter::successors(parent(&slide.model, id), |p| parent(&slide.model, p))
            .any(|p| p == at)
    };
    stays(
        name,
        src,
        &dst,
        slide.model.keys().map(String::as_str).filter(inside),
        &slide.name,
        c,
    );
    c.add(name, 1);
    let part = opc::part_key(&slide.part);
    c.add(
        format!("{name} changed the slide"),
        (src.parts[&part] != parts_of(&dst).unwrap()[&part]).into(),
    );
    if *budget > 0 {
        *budget -= 1;
        src.untargeted(&dst, &slide.name, changed);
        c.add(format!("{name} untargeted"), 1);
    }
}

/// group_laws runs the group laws: on neighbours in one container, and on
/// every group.
fn group_laws(src: &Source, budget: usize, c: &mut Counts) {
    let neighbours = src.slides.iter().flat_map(|s| {
        s.objects
            .windows(2)
            .map(move |two| (s, addr(&two[0]), addr(&two[1]), two))
    });
    let pairs = neighbours.filter(|(s, a, b, two)| {
        s.model[a].parent == s.model[b].parent && two.iter().all(|o| text(o, "kind") != "other")
    });
    for (s, a, b, _) in pairs.take(budget) {
        create_ungroup(src, s, &a, &b, c);
    }
    let mut left = budget;
    for s in &src.slides {
        for at in s
            .objects
            .iter()
            .filter(|o| text(o, "kind") == "group")
            .map(addr)
        {
            let children = s
                .model
                .keys()
                .filter(|id| parent(&s.model, id).is_some_and(|p| p == at));
            let changed: Vec<&str> = children.map(String::as_str).chain([at.as_str()]).collect();
            regroup("object.ungroup", src, s, &at, &changed, &mut left, c);
            regroup("object.fit", src, s, &at, &[&at], &mut left, c);
        }
    }
}

/// deck runs the path and group laws on the deck at path; budget bounds the
/// objects or pairs each law writes, and the untargeted checks on groups.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let (mut c, doc) = (Counts::default(), private(path));
    let Ok(src) = Source::of(&doc.path) else {
        c.add("geometry unreadable", 1);
        return c;
    };
    path_laws(
        &src,
        budget,
        &mut Rand::new_pcg(path.len() as u64, 4),
        &mut c,
    );
    group_laws(&src, budget, &mut c);
    c
}

/// A group whose extent would round to 0 while its children have one is not
/// refitted; an extent that was 0, or that the children do not have, stays 0.
#[test]
fn fit_keeps_extents() {
    use crate::deck_test::{deck, slide};
    for (h, child, refused) in [
        (3000000, 1000000, true),
        (3000000, 0, false),
        (0, 1000000, false),
        (9000000, 1000000, false),
    ] {
        let group = format!(
            concat!(
                r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"#,
                r#"<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="4000000" cy="{h}"/><a:chOff x="0" y="0"/><a:chExt cx="4000000" cy="9000000000000"/></a:xfrm></p:grpSpPr>"#,
                r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name=""/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1000000" cy="{child}"/></a:xfrm></p:spPr></p:sp></p:grpSp>"#,
            ),
            h = h,
            child = child,
        );
        let src = deck(&slide(&[group]));
        let dir = TempDir::new();
        let got = apply_plan(
            &src,
            &dir.file("fit.pptx"),
            &[op("object.fit", "slide1/s2", &[])],
        );
        assert_eq!(
            got.is_err_and(|e| e.is(&prop::err_inexpressible())),
            refused,
            "{h} {child}"
        );
    }
}

/// The path and group laws on every committed fixture deck.
#[test]
fn geometry_laws() {
    let mut c = Counts::default();
    for (_, path) in crate::deck_test::all() {
        c.merge(deck(&path, 1000));
    }
    c.want(&[
        "rebuild identical",
        "path read back",
        "switch to custom and back",
        "path atomic",
        "create and ungroup",
        "create and ungroup shown the same",
        "create and ungroup identical",
        "object.ungroup",
        "object.ungroup untargeted",
        "object.fit",
        "object.fit untargeted",
        "object.fit changed the slide",
    ]);
}
