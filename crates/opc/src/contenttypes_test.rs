use crate::util_test::*;
use crate::*;
use gostd::Result;
use gostd::strings::equal_fold;
use ooxml_tree::Node;
use std::rc::Rc;

/// A stream with a duplicate Override (the first wins), Defaults in mixed
/// case and a non-ASCII extension, and an element in another namespace
/// that must be ignored.
const FIXTURE: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8"?>"#,
    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types" xmlns:o="urn:other">"#,
    r#"<Default Extension="XML" ContentType="t/xml"/>"#,
    r#"<Default Extension="rels" ContentType="t/rels"/>"#,
    r#"<Default Extension="ÄBC" ContentType="t/abc"/>"#,
    r#"<Default Extension="xml" ContentType="t/second-xml"/>"#,
    r#"<o:Override PartName="/b.bin" ContentType="t/foreign"/>"#,
    r#"<Override PartName="/A.xml" ContentType="t/a"/>"#,
    r#"<Override PartName="/a.XML" ContentType="t/a-dup"/>"#,
    r#"<Override PartName="/c.xml" ContentType="t/c"/>"#,
    "</Types>"
);

/// Overridden, duplicated, Default-typed, case-varied and untyped names,
/// and the names the edits introduce.
const NAMES: [&str; 13] = [
    "/A.xml", "/a.xml", "a.xml", "/c.xml", "/b.bin", "/d.xml", "/x.rels", "/x.RELS", "/y.äbc",
    "/e.png", "/f.xml", "/g.png", "/z",
];

const PRISTINE: &str = "/A.xml=t/a /a.xml=t/a a.xml=t/a /c.xml=t/c /b.bin=- /d.xml=t/xml /x.rels=t/rels /x.RELS=t/rels /y.äbc=t/abc /e.png=- /f.xml=t/xml /g.png=- /z=-";

fn fixture() -> (Rc<Package>, Rc<ContentTypes>) {
    let p = open_mem(&zip_of(&[
        ("[Content_Types].xml", FIXTURE),
        ("A.xml", "<a/>"),
        ("c.xml", "<c/>"),
    ]));
    let ct = p.content_types().unwrap();
    (p, ct)
}

/// Lookup by definition: the first Override whose part name equals name
/// ignoring case, else the first Default whose extension equals name's.
fn naive_lookup(ct: &ContentTypes, name: &str) -> String {
    let find = |local, attr, want: &str| {
        let kids = ct.root.unwrap().elements();
        let e = kids
            .into_iter()
            .find(|e| e.is(ct.ns, local) && equal_fold(&e.attr(attr).unwrap_or_default(), want));
        e.map(|e| e.attr("ContentType").unwrap().into_owned())
    };
    find("Override", "PartName", &rooted(name))
        .or_else(|| find("Default", "Extension", extension(name)))
        .unwrap_or("-".into())
}

fn lookups(of: impl Fn(&str) -> String) -> String {
    NAMES.map(|n| format!("{n}={}", of(n))).join(" ")
}

fn indexed(ct: &ContentTypes) -> String {
    lookups(|n| ct.lookup(n).map_or("-".into(), |t| t.into_owned()))
}

fn element(ct: &ContentTypes, attr: &str, val: &str) -> Node {
    ct.root
        .unwrap()
        .elements_seq()
        .find(|e| e.attr(attr).as_deref() == Some(val))
        .unwrap()
}

/// Lookup answers from an index while the stream is unmodified, and after
/// every kind of change what a scan of the stream answers.
#[test]
fn index_follows_edits() {
    let (_, ct) = fixture();
    assert_eq!(indexed(&ct), PRISTINE);
    assert_eq!(lookups(|n| naive_lookup(&ct, n)), PRISTINE);
    type Edit = fn(&Package, &ContentTypes) -> Result<()>;
    let edits: [(&str, Edit); 13] = [
        ("SetOverride new", |_, ct| ct.set_override("/f.xml", "t/f")),
        ("SetOverride existing", |_, ct| {
            ct.set_override("/a.xml", "t/a2")
        }),
        ("SetDefault new", |_, ct| ct.set_default("PNG", "t/png")),
        ("SetDefault existing", |_, ct| {
            ct.set_default("Xml", "t/xml2")
        }),
        ("RemoveOverride", |_, ct| {
            assert!(ct.remove_override("/A.XML"));
            Ok(())
        }),
        ("RemoveDefault", |_, ct| {
            assert!(ct.remove_default("xml"));
            Ok(())
        }),
        ("AddPart", |p, _| p.add_part("/g.png", b"", "t/g").map(drop)),
        ("DeletePart", |p, _| p.delete_part("/c.xml")),
        ("tree: rename a part name", |_, ct| {
            element(ct, "PartName", "/c.xml").set_attr("PartName", "/d.xml")
        }),
        ("tree: change an extension", |_, ct| {
            element(ct, "Extension", "rels").set_attr("Extension", "png")
        }),
        ("tree: remove an Override", |_, ct| {
            element(ct, "PartName", "/A.xml").remove()
        }),
        ("tree: insert an Override", |_, ct| {
            let el = ooxml_tree::new_element(ct.ns, "", "Override")?;
            el.set_attr("PartName", "/E.png")?;
            el.set_attr("ContentType", "t/e")?;
            ct.root.unwrap().insert_at(0, el)
        }),
        ("tree: rename an element", |_, ct| {
            element(ct, "PartName", "/c.xml").rename("Default")
        }),
    ];
    for (name, edit) in edits {
        let (p, ct) = fixture();
        assert_eq!(indexed(&ct), PRISTINE);
        assert!(
            ct.idx.borrow().is_some(),
            "index not built on the unmodified stream"
        );
        edit(&p, &ct).unwrap();
        let got = indexed(&ct);
        assert_eq!(got, lookups(|n| naive_lookup(&ct, n)), "after {name}");
        assert_ne!(
            got, PRISTINE,
            "{name} changed nothing: the edit does not test the index"
        );
    }
}

/// The index matches Default extensions as strings.EqualFold does, on
/// Unicode case pairs.
#[test]
fn default_fold() {
    let exts = ["k", "\u{212a}", "ß", "ẞ", "ſ", "S", "\u{fffd}", "Ä", "ä"];
    for stored in exts {
        let body = format!(
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="{stored}" ContentType="t/x"/></Types>"#
        );
        let ct = open_mem(&zip_of(&[("[Content_Types].xml", &body)]))
            .content_types()
            .unwrap();
        for q in exts {
            assert_eq!(
                ct.default(q).is_some(),
                equal_fold(stored, q),
                "{stored:?} stored, {q:?} looked up"
            );
        }
        assert!(ct.idx.borrow().is_some());
    }
}

/// add_parts leaves what add_part of each leaves, over a stale Override, a
/// Default that gives the type and a deleted part; and adds none when one is
/// there or named twice.
#[test]
fn add_parts_is_add_part_of_each() {
    let parts = [
        ("/f.bin".to_string(), &b"f"[..]),
        ("/c.XML".to_string(), b"<c/>"),
        ("/b.bin".to_string(), b"b"),
        ("/y.\u{e4}bc".to_string(), b"y"),
        ("/new.rels".to_string(), b"<r/>"),
    ];
    for typ in ["t/c", "t/abc", "t/rels", "t/new", ""] {
        let [one, all] = [(); 2].map(|()| fixture());
        for (p, _) in [&one, &all] {
            p.delete_part("/c.xml").unwrap();
        }
        for (name, data) in &parts {
            one.0.add_part(name, data, typ).unwrap();
        }
        all.0.add_parts(&parts, typ).unwrap();
        let text = |ct: &ContentTypes| String::from_utf8(ct.doc.bytes().to_vec()).unwrap();
        assert_eq!(text(&one.1), text(&all.1), "{typ}");
        assert_eq!(one.0.names(), all.0.names());
        for (name, data) in &parts {
            assert_eq!(&*all.0.part(name).unwrap().bytes().unwrap(), *data);
        }
    }
    for bad in ["/A.XML", "/N.bin", "/x//y"] {
        let (p, ct) = fixture();
        let parts = [("/n.bin".to_string(), &b"n"[..]), (bad.to_string(), b"")];
        assert!(p.add_parts(&parts, "t/new").is_err(), "{bad}");
        assert!(!p.has("/n.bin") && !ct.doc.modified());
    }
}
