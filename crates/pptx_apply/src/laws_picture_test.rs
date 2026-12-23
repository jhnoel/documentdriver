//! The picture laws: the picture codecs (image, svg, crop, fit, fill_rect,
//! locks) agree with the view, write back as shown without a change and read
//! back as set, and the media behind the pictures is shared and collected
//! when pictures are added, copied, replaced and deleted.
use crate::deck_test::{all, slides};
use crate::laws_test::*;
use crate::*;
use gostd::Result;
use gostd::image::{RGBA, png, rect};
use gostd::json::{RawMessage, Value, raw_object};
use laws::{Suite, Target, TempDir, kept, parts, private, snapshot};
use ooxml_tree::Node;
use pptx_ops_edit as edit;
use pptx_ops_prop as prop;
use std::collections::BTreeMap;
use std::rc::Rc;

/// JPEG is an 8 by 6 baseline JPEG up to its frame header, which is all that
/// adding a picture reads.
const JPEG: &[u8] = b"\xff\xd8\xff\xe0\x00\x10JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00\
\xff\xc0\x00\x11\x08\x00\x06\x00\x08\x03\x01\x22\x00\x02\x11\x01\x03\x11\x01\xff\xd9";

/// GIF is a GIF of one pixel.
const GIF: &[u8] = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\xff\xc0\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;";

/// SVG is a drawing of one rectangle.
const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30" viewBox="0 0 40 30"><rect width="40" height="30" fill="#4472C4"/></svg>"##;

/// images writes a.png, b.png, c.jpeg, d.gif and e.svg into a new directory.
fn images() -> TempDir {
    let dir = TempDir::new();
    let png = |w, h| png::encode(&RGBA::new(rect(0, 0, w, h))).unwrap();
    for (name, data) in [
        ("a.png", png(4, 3)),
        ("b.png", png(5, 2)),
        ("c.jpeg", JPEG.into()),
        ("d.gif", GIF.into()),
        ("e.svg", SVG.into()),
    ] {
        std::fs::write(dir.file(name), data).unwrap();
    }
    dir
}

/// refused reports whether e refuses a value or an object that the picture
/// operations document they cannot write.
fn refused(e: &gostd::Error) -> bool {
    inexpressible(e)
        || [
            edit::err_branch(),
            prop::err_read_only(),
            prop::err_not_derived(),
        ]
        .iter()
        .any(|r| e.is(r))
}

/// locks are the locks a picture shows, with the two the inverse law sets
/// stated even when they are off.
fn locks(o: &RawObj) -> BTreeMap<String, Value> {
    let off = ["no_grp", "no_change_aspect"].map(|name| (name.to_string(), false.into()));
    let shown = o
        .get("locks")
        .map(|l| raw_object(l).unwrap())
        .unwrap_or_default();
    off.into_iter()
        .chain(
            shown
                .into_iter()
                .map(|(name, on)| (name, (on.as_str() == "true").into())),
        )
        .collect()
}

/// picture_fields are the fields object.set takes back for a picture, as a
/// JSON object; None for any other object.
fn picture_fields(o: &RawObj) -> Option<String> {
    if text(o, "kind") != "picture" {
        return None;
    }
    let shown = ["image", "svg", "crop", "fit", "fill_rect"]
        .into_iter()
        .filter_map(|k| Some((k.to_string(), Value::Raw(o.get(k)?.clone()))));
    let mut fields: BTreeMap<_, _> = shown.collect();
    if fields.contains_key("image") {
        fields.entry("svg".into()).or_insert("none".into());
    }
    fields.insert("locks".into(), Value::Object(locks(o)));
    Some(gostd::json::to_string(&Value::Object(fields)).unwrap())
}

/// picture_suite is every field of a picture, varied in its crop, fit, fill
/// rectangle and locks.
fn picture_suite(budget: usize) -> Suite<'static, String, String> {
    let vary = |_: &mut _, cur: &String| {
        let mut o = raw_object(cur.as_bytes()).unwrap();
        let mut locks = locks(&o);
        let aspect = locks["no_change_aspect"].as_bool().unwrap();
        locks.extend([
            ("no_grp".to_string(), true.into()),
            ("no_change_aspect".to_string(), (!aspect).into()),
        ]);
        let locks = gostd::json::to_string(&Value::Object(locks)).unwrap();
        for (key, v) in [
            ("crop", r#"{"left":5,"top":6.5,"right":7,"bottom":8.125}"#),
            ("fit", r#""stretch""#),
            ("fill_rect", r#"{"left":1,"top":2,"right":3,"bottom":4}"#),
            ("locks", &locks),
        ] {
            o.insert(key.into(), RawMessage::from(v.to_string()));
        }
        gostd::json::to_string(&Value::Object(
            o.into_iter().map(|(k, v)| (k, Value::Raw(v))).collect(),
        ))
        .unwrap()
    };
    Suite {
        set: Box::new(|t, v| {
            let fields = raw_object(v.as_bytes()).unwrap();
            let fields: Vec<_> = fields
                .iter()
                .map(|(k, v)| (k.as_str(), Value::Raw(v.clone())))
                .collect();
            op("object.set", &t.addr, &fields)
        }),
        refused: Box::new(refused),
        ..raw_suite("picture", budget, picture_fields, vary)
    }
}

/// SlideRefs resolves a slide's relationships for reading the codecs outside
/// a transaction.
struct SlideRefs(Rc<opc::Rels>);

impl prop::MediaRefs for SlideRefs {
    /// target is the part an internal relationship targets.
    fn target(&self, rid: &str) -> Option<String> {
        let rel = self.0.get(rid).filter(|r| !r.external())?;
        self.0.target_part(&rel).ok()
    }
    /// embed refuses: the codecs are only read.
    fn embed(&self, _: &str) -> Result<String> {
        Err(gostd::errorf!("read only"))
    }
}

/// pairing fails unless each picture codec shows what the view shows.
fn pairing(path: &str, s: &RawSlide, w: &Rc<edit::Workspace>, rels: Rc<opc::Rels>, c: &mut Counts) {
    let refs = Rc::new(SlideRefs(rels));
    for o in s.objects.iter().filter(|o| text(o, "kind") == "picture") {
        c.add("picture pictures", 1);
        let at = addr(o);
        let Ok(h) = resolve(w, &at) else { continue };
        // A linked image is shown by its URL, not read by the codec.
        if o.contains_key("image") {
            assert_eq!(
                (prop::image(refs.clone()).read)(&h, 0).get(),
                Some(text(o, "image")),
                "{path} {at} image"
            );
        }
        assert_eq!(
            (prop::svg(refs.clone()).read)(&h, 0)
                .get()
                .unwrap_or_default(),
            text(o, "svg"),
            "{path} {at} svg"
        );
        let shown = |key: &str| o.get(key).map_or("none", |v| v.as_str()).to_string();
        let fill = format!(
            "crop={} fit={} fillRect={}",
            shown("crop"),
            text(o, "fit"),
            shown("fill_rect")
        );
        let codec = prop::pic_fill();
        assert_eq!(
            (codec.show)(&(codec.read)(&h, 0).get().unwrap_or_default()),
            fill,
            "{path} {at}"
        );
        let on: Vec<String> = (prop::locks().read)(&h, 0)
            .get()
            .unwrap_or_default()
            .iter()
            .map(|l| cli::snake(l))
            .collect();
        let on: BTreeMap<String, Value> = on.into_iter().map(|l| (l, true.into())).collect();
        let view = o.get("locks").map_or("{}", |v| v.as_str());
        assert_eq!(
            gostd::json::to_string(&Value::Object(on)).unwrap(),
            view,
            "{path} {at} locks"
        );
        c.add(
            "picture paired",
            ["image", "svg", "crop", "fit", "fill_rect", "locks"]
                .iter()
                .filter(|k| o.contains_key(**k))
                .count(),
        );
    }
}

/// references are the package's internal relationships: the part that has
/// each, its id and its target's part key.
fn references(path: &str) -> Vec<(String, String, String)> {
    let p = Opened(opc::open(path).unwrap());
    let mut out = Vec::new();
    for name in p.0.names() {
        let Some((dir, file)) = name.split_once("/_rels/") else {
            continue;
        };
        let source = format!("{dir}/{}", file.trim_end_matches(".rels"));
        let Ok(rels) = p.0.rels(&source) else {
            continue;
        };
        for r in rels.all().into_iter().filter(|r| !r.external()) {
            if let Ok(target) = rels.target_part(&r) {
                out.push((source.clone(), r.id, opc::part_key(&target)));
            }
        }
    }
    out
}

/// relationships are the relationships of a part, by id.
fn relationships(path: &str, part: &str) -> BTreeMap<String, opc::Relationship> {
    let p = Opened(opc::open(path).unwrap());
    p.0.rels(part)
        .unwrap()
        .all()
        .into_iter()
        .map(|r| (r.id.clone(), r))
        .collect()
}

/// changes fails unless the deck at dst differs from src only in the picture
/// t, its slide's relationships and media: a part that is gone is media that
/// no relationship targets any more, every new part is media (which alone may
/// change the content types), and every other object keeps its own bytes. It
/// returns the parts gone and the parts new.
fn changes(src: &str, dst: &str, t: &Target) -> (Vec<String>, Vec<String>) {
    let (before, after) = (parts(src).unwrap(), parts(dst).unwrap());
    let media = |n: &str| opc::part_key(n).starts_with("/ppt/media/");
    let new: Vec<String> = after
        .keys()
        .filter(|n| !before.contains_key(*n))
        .cloned()
        .collect();
    assert!(
        new.iter().all(|n| media(n)),
        "{src} {}: new parts {new:?}",
        t.addr
    );
    let gone: Vec<String> = before
        .keys()
        .filter(|n| !after.contains_key(*n))
        .cloned()
        .collect();
    let refs = references(dst);
    for n in &gone {
        let targeted = refs
            .iter()
            .any(|(_, _, target)| *target == opc::part_key(n));
        assert!(media(n) && !targeted, "{src} {}: part {n} removed", t.addr);
    }
    let free = [t.part.clone(), opc::rels_name(&t.part)];
    for (n, b) in before
        .iter()
        .filter(|(n, _)| !free.contains(n) && !gone.contains(n))
    {
        let types = !new.is_empty() && n == opc::CONTENT_TYPES_NAME;
        assert!(
            types || after[n] == *b,
            "{src} {}: part {n} changed",
            t.addr
        );
    }
    // The wrapper of an object in mc:AlternateContent goes with it.
    let of_target = |e: Node| {
        let mut any = owns(t, e);
        if ["AlternateContent", "Choice", "Fallback"].contains(&e.local()) {
            e.walk(&mut |n| {
                any |= owns(t, n);
                !any
            });
        }
        any
    };
    kept(src, dst, &t.part, &*edit::units(), &of_target)
        .unwrap_or_else(|e| panic!("{src} {}: {e}", t.addr));
    (gone, new)
}

/// Picture is a picture whose image is a part of the deck at path.
struct Picture<'a> {
    path: &'a str,
    t: Target,
    /// media holds the image part and the SVG part, "" for no SVG.
    media: [String; 2],
    /// shared reports whether anything but this picture refers to its image.
    shared: bool,
    imgs: &'a TempDir,
    dir: TempDir,
}

impl Picture<'_> {
    /// apply applies operations as one plan and returns the output, None when
    /// they are refused, which it counts.
    fn apply(&self, name: &str, ops: &[String], c: &mut Counts) -> Option<String> {
        let dst = self.dir.file(&format!("{name}.pptx"));
        match apply_plan(self.path, &dst, ops) {
            Ok(()) => Some(dst),
            Err(e) if refused(&e) => {
                c.add(format!("picture {name} refused"), 1);
                None
            }
            Err(e) => panic!("{} {} {name}: {e}", self.path, self.t.addr),
        }
    }

    /// image is the image part the picture shows in the deck at path.
    fn image(&self, path: &str) -> String {
        let slides = read_raw_only(path, slide_of(&self.t.addr)).unwrap();
        text(
            slides[0]
                .objects
                .iter()
                .find(|o| addr(o) == self.t.addr)
                .unwrap(),
            "image",
        )
    }

    /// collected fails unless the image part went from dst exactly when
    /// nothing else refers to it.
    fn collected(&self, name: &str, gone: &[String], c: &mut Counts) {
        let is_gone = gone
            .iter()
            .any(|n| opc::part_key(n) == opc::part_key(&self.media[0]));
        assert_eq!(
            is_gone, !self.shared,
            "{} {} {name}: {} collected",
            self.path, self.t.addr, self.media[0]
        );
        c.add(
            format!(
                "picture {name} {}",
                if is_gone { "collected" } else { "kept" }
            ),
            1,
        );
    }

    /// laws deletes the picture, replaces the image of a copy and its own,
    /// and fails a plan after a replacement.
    fn laws(&self, c: &mut Counts) {
        let at = &self.t.addr;
        if let Some(dst) = self.apply("delete", &[op("object.delete", at, &[])], c) {
            let (gone, new) = changes(self.path, &dst, &self.t);
            assert!(
                new.is_empty(),
                "{} {at} delete: new parts {new:?}",
                self.path
            );
            let (before, after) = (
                relationships(self.path, &self.t.part),
                relationships(&dst, &self.t.part),
            );
            assert!(
                after.iter().all(|(id, r)| before.get(id) == Some(r)),
                "{} {at} delete: a new or changed relationship",
                self.path
            );
            if before.len() == after.len() {
                let rels = opc::rels_name(&self.t.part);
                assert!(
                    parts(self.path).unwrap().get(&rels) == parts(&dst).unwrap().get(&rels),
                    "{} {at} delete: {rels} rewritten",
                    self.path
                );
                assert!(
                    gone.is_empty(),
                    "{} {at} delete: {gone:?} gone, the slide's relationships unchanged",
                    self.path
                );
            }
            self.collected("delete", &gone, c);
        }

        let mut fields = vec![("image", self.imgs.file("b.png").into())];
        if !self.media[1].is_empty() {
            fields.push(("svg", self.imgs.file("e.svg").into()));
        }
        let copy = [
            op("object.duplicate", at, &[("as", "c".into())]),
            op("object.set", "$c", &fields),
        ];
        if let Some(dst) = self.apply("copy", &copy, c) {
            assert_eq!(
                self.image(&dst),
                self.media[0],
                "{} {at}: replacing the copy's image changed the original's",
                self.path
            );
            let has = Opened(opc::open(&dst).unwrap()).0.has(&self.media[0]);
            assert!(
                has,
                "{} {at}: the shared media {} was removed",
                self.path, self.media[0]
            );
            c.add("picture copy shared", 1);
        }

        let set = op("object.set", at, &fields);
        let Some(dst) = self.apply("replace", std::slice::from_ref(&set), c) else {
            return;
        };
        let image = self.image(&dst);
        assert!(
            image != self.media[0] && image.starts_with("/ppt/media/"),
            "{} {at} replace: shows {image}",
            self.path
        );
        let (gone, new) = changes(self.path, &dst, &self.t);
        let own = |n: &String| {
            self.media
                .iter()
                .any(|m| opc::part_key(m) == opc::part_key(n))
        };
        assert!(
            gone.iter().all(own) && new.len() <= 2,
            "{} {at} replace: {gone:?} gone, {new:?} new",
            self.path
        );
        self.collected("replace", &gone, c);

        let before = snapshot(self.path);
        assert!(
            apply_plan(self.path, self.path, &[set, failing()]).is_err(),
            "{} {at}: failing plan succeeded",
            self.path
        );
        before
            .same(self.path)
            .unwrap_or_else(|e| panic!("{} {at}: failed picture plan: {e}", self.path));
        c.add("picture atomic", 1);
    }
}

/// add_picture is the object.add of a picture named and aliased name.
fn add_picture(
    imgs: &TempDir,
    slide: &str,
    name: &str,
    image: &str,
    more: &[(&str, Value)],
) -> String {
    let own = [
        ("kind", "picture".into()),
        ("as", name.into()),
        ("name", name.into()),
        ("box", raw("[10,10,40,30]")),
        ("image", imgs.file(image).into()),
        ("fit", "stretch".into()),
        ("geom", "rect".into()),
    ];
    op("object.add", slide, &[&own, more].concat())
}

/// add_pictures adds a PNG, the same PNG again, a JPEG, a GIF and an SVG with
/// its PNG fallback to a slide, and checks the media parts, relationships and
/// content types they leave; added and deleted in one plan, they leave
/// nothing.
fn add_pictures(path: &str, slide: &str, part: &str, imgs: &TempDir, c: &mut Counts) {
    let dir = TempDir::new();
    let dst = dir.file("add.pptx");
    let add = |name: &str, image: &str, more: &[(&str, Value)]| {
        add_picture(imgs, slide, name, image, more)
    };
    let svg = [("svg", imgs.file("e.svg").into())];
    let mut ops = vec![
        add("p1", "a.png", &[]),
        add(
            "p2",
            "a.png",
            &[("locks", raw(r#"{"no_change_aspect":true}"#))],
        ),
        add("p3", "c.jpeg", &[("crop", raw(r#"{"left":10}"#))]),
        add("p4", "d.gif", &[]),
        add("p5", "b.png", &svg),
    ];
    match apply_plan(path, &dst, &ops) {
        // A shape tree holding elements the schema table does not know.
        Err(e) if e.is(&edit::err_ambiguous_place()) => return c.add("picture add refused", 1),
        res => res.unwrap_or_else(|e| panic!("{path} {slide} add pictures: {e}")),
    }

    ops.push(op("object.duplicate", "$p5", &[("as", "p6".into())]));
    ops.extend(["$p5", "$p1", "$p4", "$p6", "$p2", "$p3"].map(|at| op("object.delete", at, &[])));
    let before = snapshot(path);
    apply_plan(path, path, &ops)
        .unwrap_or_else(|e| panic!("{path} {slide} add and delete pictures: {e}"));
    before.same(path).unwrap_or_else(|e| {
        panic!("{path} {slide}: adding and deleting pictures in one plan: {e}")
    });
    c.add("picture add and delete", 1);

    let slides = read_raw_only(&dst, slide).unwrap();
    let find = |name: &str| {
        slides[0]
            .objects
            .iter()
            .rfind(|o| text(o, "name") == name)
            .unwrap_or_else(|| panic!("{path} {slide}: no {name}"))
    };
    let [p1, p2, p3, p4, p5] = ["p1", "p2", "p3", "p4", "p5"].map(find);
    assert!(
        !text(p1, "image").is_empty(),
        "{path} {slide}: p1 has no image"
    );
    assert_eq!(
        text(p1, "image"),
        text(p2, "image"),
        "{path} {slide}: the same PNG added twice"
    );
    for (o, want) in [
        (p1, "image/png"),
        (p3, "image/jpeg"),
        (p4, "image/gif"),
        (p5, "image/png"),
    ] {
        let media = raw_object(&o["media"]).unwrap();
        assert_eq!(
            (text(&media, "type").as_str(), media.contains_key("px")),
            (want, true),
            "{path} {}",
            addr(o)
        );
    }
    assert!(
        text(p5, "svg").ends_with(".svg"),
        "{path} {slide}: p5's svg {}",
        text(p5, "svg")
    );
    assert_eq!(
        p2["locks"].as_str(),
        r#"{"no_change_aspect":true}"#,
        "{path} {slide}"
    );
    assert_eq!(
        p3["crop"].as_str(),
        r#"{"left":10,"top":0,"right":0,"bottom":0}"#,
        "{path} {slide}"
    );

    // At most one new image relationship per media part, and none to a part
    // the slide already had one to.
    let image_rels = |path: &str| {
        let mut n: BTreeMap<String, usize> = BTreeMap::new();
        for r in relationships(path, part)
            .into_values()
            .filter(|r| r.type_.ends_with("/image"))
        {
            *n.entry(r.target).or_default() += 1;
        }
        n
    };
    let had = image_rels(path);
    for (target, n) in image_rels(&dst) {
        let want = had.get(&target).copied().unwrap_or(1);
        assert_eq!(n, want, "{path} {slide}: image relationships to {target}");
    }
    let p = Opened(opc::open(&dst).unwrap());
    let types = p.0.content_types().unwrap();
    for (ext, want) in [
        ("png", "image/png"),
        ("jpeg", "image/jpeg"),
        ("gif", "image/gif"),
        ("svg", "image/svg+xml"),
    ] {
        assert_eq!(
            types.default(ext).as_deref(),
            Some(want),
            "{path}: the content type Default {ext}"
        );
    }
    c.add("picture added", 1);
}

/// used_elsewhere reports whether anything but the picture itself refers to
/// the media part: a relationship from another part, or on its slide, whose
/// bytes are slide, an attribute outside the picture's bytes pic naming a
/// relationship to it.
fn used_elsewhere(
    refs: &[(String, String, String)],
    part: &str,
    slide: &[u8],
    pic: &[u8],
    media: &str,
) -> bool {
    let [slide, pic] = [slide, pic].map(|b| String::from_utf8_lossy(b));
    let rest = slide.replacen(&*pic, "", 1);
    let to_media = refs
        .iter()
        .filter(|(_, _, target)| *target == opc::part_key(media));
    to_media.into_iter().any(|(source, id, _)| {
        opc::part_key(source) != opc::part_key(part) || rest.contains(&format!("\"{id}\""))
    })
}

/// deck runs the picture laws on the deck at path; budget bounds the pictures
/// written one by one.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    c.report(
        "picture",
        picture_suite(budget).check(path, path.len() as u64),
    );
    let doc = private(path);
    let path = doc.path.as_str();
    let Ok(slides) = read_raw(path) else { return c };
    let imgs = images();
    let p = Opened(opc::open(path).unwrap());
    let w = edit::new(&p.0);
    for s in &slides {
        pairing(path, s, &w, p.0.rels(&s.part).unwrap(), &mut c);
    }
    let refs = references(path);
    let pictures = slides
        .iter()
        .flat_map(|s| s.objects.iter().map(move |o| (s, o)));
    for (s, o) in pictures
        .filter(|(_, o)| text(o, "kind") == "picture" && resolve(&w, &addr(o)).is_ok())
        .take(budget)
    {
        let (t, media) = (
            Target {
                part: s.part.clone(),
                addr: addr(o),
            },
            ["image", "svg"].map(|k| text(o, k)),
        );
        if !media[0].starts_with('/') || !p.0.has(&media[0]) {
            continue;
        }
        let slide = p.0.part(&s.part).unwrap().bytes().unwrap();
        let shared = used_elsewhere(&refs, &s.part, &slide, &s.model[&t.addr].xml(), &media[0]);
        Picture {
            path,
            t,
            media,
            shared,
            imgs: &imgs,
            dir: TempDir::new(),
        }
        .laws(&mut c);
    }
    if let Some(s) = slides.first() {
        add_pictures(path, &s.name, &s.part, &imgs, &mut c);
    }
    c
}

/// The picture laws on every committed fixture deck and on the deck of the
/// slide operations, which has several pictures on a slide.
#[test]
fn picture_laws() {
    let mut c = Counts::default();
    for path in all().into_iter().map(|(_, path)| path).chain([slides()]) {
        c.merge(deck(&path, 1000));
    }
    c.want(&[
        "picture identity_plans",
        "picture inverse_ok",
        "picture atomic_stages",
        "picture sequence_pairs",
        "picture paired",
    ]);
    c.want(&[
        "picture delete collected",
        "picture delete kept",
        "picture replace collected",
        "picture replace kept",
    ]);
    c.want(&[
        "picture copy shared",
        "picture atomic",
        "picture added",
        "picture add and delete",
    ]);
}
