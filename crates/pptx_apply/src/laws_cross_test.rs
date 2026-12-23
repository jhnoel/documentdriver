//! The cross-feature laws: the text, path, group and picture features
//! compose on one slide. Each result is read back through the views;
//! untargeted objects and parts keep their bytes.
use crate::deck_test::minimal;
use crate::laws_test::*;
use gostd::json::Value;
use laws::{TempDir, parts, snapshot};

const LINK_A: &str = "https://example.invalid/cross-a";
const LINK_B: &str = "https://example.invalid/cross-b";
const SLIDE: &str = "/ppt/slides/slide1.xml";
const RELS: &str = "/ppt/slides/_rels/slide1.xml.rels";
const LOGO: &str = "/ppt/media/image1.png";

/// Read is a deck read back: its only slide and its parts.
struct Read {
    slide: RawSlide,
    parts: std::collections::BTreeMap<String, Vec<u8>>,
}

impl Read {
    /// of reads the deck at path.
    fn of(path: &str) -> Read {
        let mut slides = read_raw_only(path, "slide1").unwrap();
        assert_eq!(slides.len(), 1);
        Read {
            slide: slides.remove(0),
            parts: parts(path).unwrap(),
        }
    }

    /// at is the object at an address.
    fn at(&self, at: &str) -> &RawObj {
        self.slide
            .objects
            .iter()
            .find(|o| addr(o) == at)
            .unwrap_or_else(|| panic!("no {at}"))
    }

    /// having are the objects whose field key is v, in document order.
    fn having(&self, key: &str, v: &str) -> Vec<&RawObj> {
        self.slide
            .objects
            .iter()
            .filter(|o| text(o, key) == v)
            .collect()
    }

    /// parent is the address of the group the object is in, "" for none.
    fn parent(&self, at: &str) -> String {
        text(self.at(at), "parent")
    }

    /// xml is an object's element.
    fn xml(&self, at: &str) -> Vec<u8> {
        self.slide.model[at].element_xml()
    }

    /// part is a part as text.
    fn part(&self, name: &str) -> &str {
        std::str::from_utf8(&self.parts[name]).unwrap()
    }

    /// links counts the slide's hyperlink relationships.
    fn links(&self) -> usize {
        self.part(RELS)
            .matches(r#"relationships/hyperlink""#)
            .count()
    }
}

/// step applies operations to the deck at src as one plan, writing name in
/// dir, and reads the result.
fn step(dir: &TempDir, src: &str, name: &str, ops: &[String]) -> (String, Read) {
    let dst = dir.file(name);
    apply_plan(src, &dst, ops).unwrap_or_else(|e| panic!("{name}: {e}"));
    let read = Read::of(&dst);
    (dst, read)
}

/// drawn fails unless o has a path of its own.
fn drawn(o: &RawObj) {
    assert!(
        text(o, "geom") == "custom" && !text(o, "path").is_empty(),
        "{}: geom {:?} path {:?}",
        addr(o),
        text(o, "geom"),
        text(o, "path")
    );
}

/// normal is html as the views show it.
fn normal(html: &str) -> String {
    pptx_ops_text::normalise(html).unwrap()
}

/// add is an object.add of kind into at, named name.
fn add(kind: &str, at: &str, name: &str, fields: &[(&str, Value)]) -> String {
    op(
        "object.add",
        at,
        &[&[("kind", kind.into()), ("name", name.into())], fields].concat(),
    )
}

/// group is a object.group of the objects at the addresses.
fn group(at: &[&str], name: &str, alias: &str) -> String {
    format!(
        r#"{{"op":"object.group","at":["{}"],"name":"{name}","as":"{alias}"}}"#,
        at.join(r#"",""#)
    )
}

/// Text on a freeform, text.set on a shape inside a group the same plan
/// created, a shape added into that group, a path on a picture and the
/// duplicate of the group; then links through ungroup and group, a cropped
/// picture with a path in a group that is copied, media released with the
/// groups while other links stay, and a failing plan.
#[test]
fn cross_feature() {
    let (src, dir) = (minimal(), TempDir::new());
    let before = Read::of(&src);
    let linked = format!(r#"<p><a href="{LINK_A}">API</a> Gateway</p>"#);
    let linked2 = format!(r#"<p><a href="{LINK_A}">API</a> Gateway <s>v2</s></p>"#);
    let free = format!(r#"<p>free <a href="{LINK_B}">form</a></p>"#);
    let freeform = [
        ("as", "ff".into()),
        ("box", raw("[100,300,200,100]")),
        ("path", "M0 0 L200 0 L100 100 Z".into()),
        ("html", free.as_str().into()),
        ("text_block", raw(r#"{"valign":"bottom","wrap":"none"}"#)),
    ];
    let inside = [
        ("geom", "rect".into()),
        ("box", raw("[80,150,50,20]")),
        ("html", "<p>in group</p>".into()),
        ("descr", "inner".into()),
    ];
    let ops = [
        op("text.set", "slide1/s2", &[("html", linked.as_str().into())]),
        add("shape", "slide1", "FF", &freeform),
        op(
            "object.set",
            "slide1/s5",
            &[("path", "M0 0 L36 0 L18 36 Z".into())],
        ),
        group(&["slide1/s2", "slide1/s5"], "G", "g"),
        op(
            "text.set",
            "slide1/s2",
            &[("html", linked2.as_str().into())],
        ),
        add("shape", "$g", "In", &inside),
        op(
            "object.duplicate",
            "$g",
            &[("as", "g2".into()), ("dy", 200.into())],
        ),
    ];
    let (out, after) = step(&dir, &src, "cross.pptx", &ops);

    // Untargeted: the other shape, the connector and every part but the
    // slide and its relationships.
    for at in ["slide1/s3", "slide1/s4"] {
        assert_eq!(before.xml(at), after.xml(at), "untargeted {at}");
    }
    for (name, b) in before
        .parts
        .iter()
        .filter(|(name, _)| ![SLIDE, RELS].contains(&name.as_str()))
    {
        assert!(after.parts.get(name) == Some(b), "part {name} changed");
    }
    // Two links, two relationships: the second text.set shares the first's.
    assert_eq!(after.links(), before.links() + 2);

    // Text on a freeform: path, html and body settings.
    let ff = after.having("name", "FF")[0];
    drawn(ff);
    assert_eq!(text(ff, "html"), normal(&free));
    let xml = String::from_utf8(after.xml(&addr(ff))).unwrap();
    let body = xml
        .split_once("<a:custGeom>")
        .and_then(|(_, rest)| rest.split_once("<a:bodyPr"))
        .and_then(|(_, rest)| rest.split_once('>'))
        .unwrap()
        .0;
    assert!(
        body.contains(r#" anchor="b""#) && body.contains(r#" wrap="none""#),
        "{body}"
    );

    // The group, its children and the text set inside it.
    let (g, inner) = (after.parent("slide1/s2"), after.having("name", "In")[0]);
    assert_eq!(text(after.at(&g), "kind"), "group");
    assert_eq!(
        (after.parent("slide1/s5"), text(inner, "parent")),
        (g.clone(), g.clone())
    );
    assert_eq!(text(after.at("slide1/s2"), "html"), normal(&linked2));
    assert_eq!(
        (text(inner, "html").as_str(), text(inner, "descr").as_str()),
        ("<p>in group</p>", "inner")
    );
    // A path on a picture keeps its image.
    let logo = after.at("slide1/s5");
    drawn(logo);
    assert_eq!(text(logo, "image"), text(before.at("slide1/s5"), "image"));

    // The duplicate: the same children, the picture sharing its media and
    // the text keeping its link.
    let groups = after.having("kind", "group");
    let copy = addr(
        groups
            .iter()
            .find(|o| addr(o) != g)
            .expect("a duplicated group"),
    );
    let kids = after.having("parent", &copy);
    assert_eq!(kids.len(), 3);
    let kid = |kind: &str, name: &str| {
        *kids
            .iter()
            .find(|o| text(o, "kind") == kind && text(o, "name") == name)
            .unwrap_or_else(|| panic!("no copy of {name}"))
    };
    let logo_copy = kid("picture", "Logo");
    assert_eq!(
        ["image", "path"].map(|k| text(logo_copy, k)),
        ["image", "path"].map(|k| text(logo, k))
    );
    assert_eq!(
        text(kid("shape", "API"), "html"),
        text(after.at("slide1/s2"), "html")
    );

    // Links survive ungroup, and group and ungroup of the freeform with
    // another shape; a path set on the linked shape keeps its text.
    let ops = [
        op("object.ungroup", &g, &[]),
        group(&[&addr(ff), "slide1/s3"], "H", "h"),
        op("object.ungroup", "$h", &[]),
        op(
            "object.set",
            "slide1/s2",
            &[("path", "M0 0 L180 0 L180 90 L0 90 Z".into())],
        ),
    ];
    let (_, ungrouped) = step(&dir, &out, "ungrouped.pptx", &ops);
    assert_eq!(ungrouped.parent("slide1/s2"), "");
    assert_eq!(
        text(ungrouped.at("slide1/s2"), "html"),
        text(after.at("slide1/s2"), "html")
    );
    assert_eq!(text(ungrouped.at("slide1/s2"), "geom"), "custom");
    assert_eq!(text(ungrouped.at(&addr(ff)), "html"), text(ff, "html"));
    assert_eq!(ungrouped.part(RELS), after.part(RELS));

    // A picture added into the group, cropped and given a path, then the
    // group duplicated: the copies share the media.
    let png = dir.file("logo.png");
    std::fs::write(&png, &after.parts[LOGO]).unwrap();
    let picture = [
        ("as", "p".into()),
        ("box", raw("[150,40,40,40]")),
        ("image", png.into()),
        ("crop", raw(r#"{"left":10,"right":10}"#)),
        ("descr", "logo".into()),
    ];
    let ops = [
        add("picture", &g, "Pic2", &picture),
        op(
            "object.set",
            "$p",
            &[("path", "M0 0 L40 0 L20 40 Z".into())],
        ),
        op(
            "object.duplicate",
            &g,
            &[("as", "g3".into()), ("dy", 100.into())],
        ),
    ];
    let (_, pictured) = step(&dir, &out, "pictured.pptx", &ops);
    let pics = pictured.having("name", "Pic2");
    assert_eq!(pics.len(), 2);
    for &p in &pics {
        drawn(p);
        assert_eq!(
            (text(p, "descr").as_str(), text(p, "image")),
            ("logo", text(logo, "image"))
        );
        assert_eq!(
            p["crop"].as_str(),
            r#"{"left":10,"top":0,"right":10,"bottom":0}"#
        );
    }
    let [own, copied] = [0, 1].map(|i: usize| text(pics[i], "parent"));
    assert!(
        own == g && copied != g && !copied.is_empty(),
        "picture parents {own:?}, {copied:?}"
    );

    // Deleting both groups releases the media and keeps the freeform's link.
    let ops = [&g, &copy].map(|at| op("object.delete", at, &[]));
    let (_, deleted) = step(&dir, &out, "deleted.pptx", &ops);
    assert!(
        !deleted.parts.contains_key(LOGO),
        "media kept after its last pictures were deleted"
    );
    assert!(
        !deleted.part(RELS).contains("media/image1.png") && deleted.links() >= 1,
        "{}",
        deleted.part(RELS)
    );
    assert_eq!(text(deleted.at(&addr(ff)), "html"), text(ff, "html"));

    // Atomicity.
    let deck = laws::private(&out);
    let state = snapshot(&deck.path);
    let ops = [
        op("object.ungroup", &g, &[]),
        op("text.set", "slide1/s2", &[("html", linked.into())]),
        op("object.delete", "slide1/s999", &[]),
    ];
    assert!(
        apply_plan(&deck.path, &deck.path, &ops).is_err(),
        "failing plan succeeded"
    );
    state.same(&deck.path).unwrap();
}
