//! Drawings that say the same in another form: a plan does on each what it
//! does on the ordinary one.
use crate::testdrawing::{Drawing, Members, fixture, members_of, write};
use crate::*;

/// Plans that write every kind of new element a page and the page list
/// take, for the fixture v5-glue.
const PLANS: [&str; 17] = [
    r#"{"op":"object.move","at":"page0/s1","dx":36}"#,
    r##"{"op":"object.set","at":"page0/s1","fill":{"hex":"#FF0000"}}"##,
    r##"{"op":"object.set","at":"page0/s1","line":{"width":2,"color":"#00FF00","dash":2}}"##,
    r#"{"op":"object.set","at":"page0/s3","from_glue":"none"}"#,
    r#"{"op":"object.set","at":"page0/s5","to_glue":"s2:1"}"#,
    r#"{"op":"object.set","at":"page0/s1","hyperlinks":[{"address":"https://a.example/"}]}"#,
    r#"{"op":"text.set","at":"page0/s1","html":"<p>a <b>b</b></p><p>c</p>"}"#,
    r#"{"op":"prop.add","at":"page0/s1","name":"Cost","type":"number","value":3}"#,
    r#"{"op":"page.set","at":"page0","layers":[{"name":"L"}]}"#,
    r#"{"op":"page.set","at":"page0","size":[595,842]}"#,
    r#"{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"html":"<p>n</p>"}"#,
    r#"{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:1","to_glue":"s2:1"}"#,
    r#"{"op":"object.duplicate","at":"page0/s1","dx":9}"#,
    r#"{"op":"object.group","at":["page0/s1","page0/s2"]}"#,
    r#"{"op":"object.delete","at":"page0/s1"}"#,
    r#"{"op":"page.add","name":"New"}"#,
    r#"{"op":"page.rename","at":"page0","name":"New"}"#,
];

/// read_page returns what read shows of page0 of the drawing at path.
fn read_page(path: &str) -> String {
    let input = std::fs::read(path).unwrap();
    let page = vsdx_read::page(&input[..], "", "page0", &vsdx_read::Options::default()).unwrap();
    String::from_utf8(page).unwrap()
}

/// apply_to applies plan to d and returns the result without its paths and
/// hashes, what read shows of the output's page0, and the output's path. A
/// part the result does not name keeps its bytes.
fn apply_to(d: &Drawing, plan: &str) -> (String, String, String) {
    let out = d.dir.file("out.vsdx");
    let _ = std::fs::remove_file(&out);
    let (plan, errs) = vsdx_ops::parse_plan(format!("{{\"ops\":[{plan}]}}").as_bytes());
    assert!(errs.is_empty(), "{errs:?}");
    let opt = Options {
        out: out.clone(),
        ..Default::default()
    };
    let res = run(&d.path, plan.as_ref(), &opt).unwrap();
    let hazards: Vec<_> = res.hazards.iter().map(|h| (&h.kind, &h.detail)).collect();
    let shown = format!("{:?} {:?} {hazards:?}", res.changed, res.deleted);
    if res.parts.is_empty() {
        return (shown, String::new(), out);
    }
    let after = laws::parts(&out).unwrap();
    for (name, bytes) in laws::parts(&d.path).unwrap() {
        assert!(
            res.parts.contains(&opc::part_key(&name)) || after.get(&name) == Some(&bytes),
            "{name} changed and the result does not name it"
        );
    }
    (shown, read_page(&out), out)
}

/// same_edits checks that every plan does on d what it does on the fixture
/// v5-glue, and that a plan that changes nothing writes nothing.
fn same_edits(d: &Drawing) {
    let plain = fixture("v5-glue");
    assert_eq!(read_page(&d.path), read_page(&plain.path));
    for plan in PLANS {
        let (want, got) = (apply_to(&plain, plan), apply_to(d, plan));
        assert_eq!((got.0, got.1), (want.0, want.1), "{plan}");
    }
    let (_, _, out) = apply_to(d, r#"{"op":"object.move","at":"page0/s1","dx":0}"#);
    assert!(!std::path::Path::new(&out).exists());
}

/// replace replaces every old text of the member name by new.
fn replace(members: &mut Members, name: &str, old: &str, new: &str) {
    let body = members.get_mut(name).unwrap();
    let text = String::from_utf8(std::mem::take(body)).unwrap();
    assert!(text.contains(old), "{name} has no {old:?}");
    *body = text.replace(old, new).into();
}

/// The page list is found by its relationship: under another name every
/// operation does what it does under the usual one.
#[test]
fn page_list_name() {
    let mut m = members_of("v5-glue");
    for (old, new) in [
        ("visio/pages/pages.xml", "visio/pages/list.xml"),
        (
            "visio/pages/_rels/pages.xml.rels",
            "visio/pages/_rels/list.xml.rels",
        ),
    ] {
        let body = m.remove(old).unwrap();
        m.insert(new.into(), body);
    }
    for name in ["[Content_Types].xml", "visio/_rels/document.xml.rels"] {
        replace(&mut m, name, "pages/pages.xml", "pages/list.xml");
    }
    same_edits(&write(&m));
}

/// RecalcDocument goes into the custom properties the drawing has, whatever
/// their part is called, and a part that cannot be read is named.
#[test]
fn custom_part_name() {
    let with = |body: &str| {
        let mut m = members_of("v5-glue");
        m.insert("docProps/own.xml".into(), body.into());
        replace(
            &mut m,
            "_rels/.rels",
            "</Relationships>",
            &format!(
                r#"<Relationship Id="rId9" Type="{}" Target="docProps/own.xml"/></Relationships>"#,
                ooxml_ctypes::REL_CUSTOM_PROPERTIES
            ),
        );
        replace(
            &mut m,
            "[Content_Types].xml",
            "</Types>",
            &format!(
                r#"<Override PartName="/docProps/own.xml" ContentType="{}"/></Types>"#,
                ooxml_ctypes::CT_CUSTOM_PROPERTIES
            ),
        );
        write(&m)
    };
    let d = with(
        r#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties"></Properties>"#,
    );
    let (_, _, out) = apply_to(&d, PLANS[0]);
    let parts = laws::parts(&out).unwrap();
    let own = String::from_utf8(parts["/docProps/own.xml"].clone()).unwrap();
    assert!(own.contains(r#"name="RecalcDocument""#), "{own}");
    assert!(!parts.contains_key("/docProps/custom.xml"));
    let empty = r#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties"></Properties>"#;
    for body in [
        "<Properties".to_string(),
        format!("{empty}{empty}"),
        format!("{empty}x"),
        empty.replace("></", "><a></b></"),
    ] {
        let d = with(&body);
        let (shown, _, out) = apply_to(&d, PLANS[0]);
        assert!(
            shown.contains("RecalcDocument not set: /docProps/own.xml cannot be read"),
            "{body}: {shown}"
        );
        let parts = laws::parts(&out).unwrap();
        assert_eq!(parts["/docProps/own.xml"], body.as_bytes());
    }
}

/// unprefixed returns the offset of the first tag of body with no prefix.
fn unprefixed(body: &str) -> Option<usize> {
    body.match_indices('<').map(|(at, _)| at).find(|&at| {
        let tag = body[at + 1..].trim_start_matches('/');
        let name = tag.split([' ', '\n', '/', '>']).next().unwrap_or_default();
        name.starts_with(|c: char| c.is_ascii_alphabetic()) && !name.contains(':')
    })
}

/// prefixed returns the text of a part with the default namespace of its
/// root bound to the prefix v, every element named with it, and other as
/// the default namespace ("" for none).
fn prefixed(body: &[u8], other: &str) -> Vec<u8> {
    let mut body = String::from_utf8(body.to_vec()).unwrap();
    while let Some(at) = unprefixed(&body) {
        let at = at + 1 + usize::from(body[at + 1..].starts_with('/'));
        body.insert_str(at, "v:");
    }
    let other = if other.is_empty() {
        String::new()
    } else {
        format!(" xmlns='{other}'")
    };
    body.replacen(" xmlns=", &format!("{other} xmlns:v="), 1)
        .into()
}

/// A drawing whose elements are named with a prefix takes every edit, and a
/// new element gets that prefix, also where the default namespace is another
/// vocabulary's.
#[test]
fn prefixed_names() {
    const DOCUMENT: &str = "visio/document.xml";
    const LIST: &str = "visio/pages/pages.xml";
    const PAGE: &str = "visio/pages/page1.xml";
    for (other, parts) in [
        ("", &[PAGE][..]),
        ("", &[LIST]),
        ("", &[DOCUMENT, LIST, PAGE]),
        ("urn:other", &[LIST, PAGE]),
    ] {
        let mut m = members_of("v5-glue");
        for name in parts {
            let body = m.get_mut(*name).unwrap();
            *body = prefixed(body, other);
        }
        let d = write(&m);
        same_edits(&d);
        for plan in PLANS {
            let (_, _, out) = apply_to(&d, plan);
            let after = laws::parts(&out).unwrap();
            for name in parts {
                let body = String::from_utf8(after[&format!("/{name}")].clone()).unwrap();
                if let Some(at) = unprefixed(&body) {
                    panic!("{plan}: {name} has no prefix at {}", &body[at..]);
                }
            }
        }
    }
}

/// RecalcDocument goes into a custom properties part under the prefix the
/// part uses.
#[test]
fn prefixed_custom_properties() {
    let mut m = members_of("v5-glue");
    m.insert(
        "docProps/custom.xml".into(),
        br#"<p:Properties xmlns:p="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties"></p:Properties>"#.to_vec(),
    );
    let d = write(&m);
    let (_, _, out) = apply_to(&d, PLANS[0]);
    let custom = laws::parts(&out).unwrap()["/docProps/custom.xml"].clone();
    let custom = String::from_utf8(custom).unwrap();
    assert!(
        custom.contains("<p:property ") && custom.contains("</p:property></p:Properties>"),
        "{custom}"
    );
}

/// every_member returns the fixture name with every member rewritten by
/// form.
fn every_member(name: &str, form: impl Fn(&[u8]) -> Vec<u8>) -> Drawing {
    let mut m = members_of(name);
    for body in m.values_mut() {
        *body = form(body);
    }
    write(&m)
}

/// same_find checks that find shows on the fixture v2-master with every
/// member rewritten by form what it shows on the fixture.
fn same_find(form: impl Fn(&[u8]) -> Vec<u8>) {
    let find = |d: &Drawing| {
        let input = std::fs::read(&d.path).unwrap();
        let req = vsdx_read::FindRequest {
            query: "e".into(),
            ..Default::default()
        };
        let res = vsdx_read::find(&input, "", &req).unwrap();
        let matches: Vec<_> = res
            .matches
            .iter()
            .map(|m| (m.at.clone(), m.text.clone()))
            .collect();
        let notes: Vec<_> = res
            .notes
            .iter()
            .map(|n| (n.at.clone(), n.reason.clone()))
            .collect();
        (matches, notes)
    };
    let want = find(&fixture("v2-master"));
    assert!(!want.0.is_empty());
    assert_eq!(find(&every_member("v2-master", form)), want);
}

/// A drawing whose parts start with a UTF-8 byte order mark is searched and
/// edited like one without.
#[test]
fn byte_order_mark() {
    const BOM: &[u8] = "\u{feff}".as_bytes();
    let form = |b: &[u8]| [BOM, b.strip_prefix(BOM).unwrap_or(b)].concat();
    same_find(form);
    same_edits(&every_member("v5-glue", form));
}

/// A drawing whose parts are stored in UTF-16, of either byte order, is read,
/// searched and edited like one in UTF-8, and an edit writes the parts it
/// changes in UTF-8 (apply_to holds the others to their bytes).
#[test]
fn utf16() {
    for bytes in [u16::to_le_bytes, u16::to_be_bytes] {
        let form = |b: &[u8]| -> Vec<u8> {
            let text = std::str::from_utf8(b).unwrap();
            let text = text.strip_prefix('\u{feff}').unwrap_or(text);
            let text = text.replacen("encoding=\"UTF-8\"", "encoding=\"UTF-16\"", 1);
            let units = std::iter::once(0xFEFF).chain(text.encode_utf16());
            units.flat_map(bytes).collect()
        };
        same_find(form);
        let d = every_member("v5-glue", form);
        same_edits(&d);
        let (_, _, out) = apply_to(&d, PLANS[0]);
        let page = laws::parts(&out).unwrap()["/visio/pages/page1.xml"].clone();
        let page = String::from_utf8(page).unwrap();
        assert!(page.starts_with('<') && !page.contains("UTF-16"), "{page}");
    }
}
