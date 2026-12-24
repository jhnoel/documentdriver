//! The laws of document.set_properties, and the core properties part it
//! adds or refuses.
use crate::laws_section_test::{apply_ops, section_mode_suite, stored_section_ids};
use crate::laws_test::*;
use docx_read::{Object, ReadResult};
use gostd::Result;
use gostd::json::Value;
use laws::{ModeClass, Suite, Target, TempDir};
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

/// WRITABLE are the core properties the operation writes, in the order
/// Office writes them.
const WRITABLE: [&str; 7] = [
    "title",
    "subject",
    "creator",
    "keywords",
    "description",
    "category",
    "content_status",
];

/// CORE_TYPE is the content type of a core properties part.
const CORE_TYPE: &str = ooxml_ctypes::CT_PACKAGE_CORE_PROPERTIES;

/// CORE is the core properties part the operation adds.
const CORE: &str = "docProps/core.xml";

/// props_op is document.set_properties setting one property, as JSON.
fn props_op(key: &str, v: &str) -> String {
    let op =
        [("op", "document.set_properties"), (key, v)].map(|(k, v)| (k.to_string(), Value::from(v)));
    docx_read::encode(&Value::Object(BTreeMap::from(op)), false).unwrap()
}

/// read_document is docx read --kind document of the file at path.
fn read_document(path: &str) -> Result<ReadResult> {
    let opt = docx_read::Options {
        equation: Some(Rc::new(|n: Node| docx_math::omml_to_la_te_x(n))),
        ..Default::default()
    };
    docx_read::read(&read_file(path), "document", "", &opt)
}

/// properties is the properties object of a read.
fn properties(r: &ReadResult) -> &Object {
    r.value
        .get("properties")
        .and_then(Value::as_object)
        .expect("read shows a properties object")
}

/// core_part is the name of the package's core properties part.
fn core_part(path: &str) -> Result<Option<String>> {
    let pkg = opc::open(path)?;
    let is_core = |n: &String| {
        pkg.part(n)
            .and_then(|p| p.content_type())
            .is_ok_and(|t| t == CORE_TYPE)
    };
    Ok(pkg.names().into_iter().find(is_core))
}

/// read_props are the core properties read shows of the document at path.
fn read_props(path: &str) -> Result<BTreeMap<String, String>> {
    let text = |(k, v): (&String, &Value)| {
        (
            k.clone(),
            v.as_str()
                .unwrap_or_else(|| panic!("read shows properties.{k} as {v:?}"))
                .to_string(),
        )
    };
    Ok(properties(&read_document(path)?).iter().map(text).collect())
}

/// part_of is the text of a part of the package at path.
pub(crate) fn part_of(path: &str, name: &str) -> String {
    let key = opc::part_key(name);
    let part = laws::parts(path)
        .unwrap()
        .into_iter()
        .find(|(n, _)| opc::part_key(n) == key);
    String::from_utf8(part.unwrap_or_else(|| panic!("{path} has no {name}")).1).unwrap()
}

/// props_suite is document.set_properties's five laws: one target per
/// writable property the core properties part holds (a document without
/// the part has none: adding it is not an untargeted change).
fn props_suite() -> Suite<'static, String, String> {
    Suite {
        name: "document.set_properties".into(),
        read: Box::new(|path| {
            let Some(part) = core_part(path)? else {
                return Ok(Vec::new());
            };
            let mut props = read_props(path)?;
            Ok(WRITABLE
                .iter()
                .filter_map(|&k| {
                    Some((
                        Target {
                            part: part.clone(),
                            addr: k.into(),
                        },
                        props.remove(k)?,
                    ))
                })
                .collect())
        }),
        show: Box::new(|v| gostd::strconv::quote(v)),
        set: Box::new(|t, v| props_op(&t.addr, v)),
        vary: Box::new(|rng, _, v| format!("{v} <&> {}", rng.int_n(1000))),
        apply: Box::new(|src, dst, ops| apply_ops(src, dst, laws::DIRECT, ops)),
        refused: Box::new(|e| refusal(e).is_some()),
        units: docx_edit::units(),
        owns: Box::new(|_, _| true),
        fail: Box::new(|| r#"{"op":"section.set_margins","at":"section:999","top":1}"#.into()),
        undo: None,
        sticky: None,
        budget: 0,
    }
}

/// with_properties writes mixed.docx given every writable property by a
/// plan (which adds the part) to dir, and returns its path.
fn with_properties(dir: &TempDir) -> String {
    let made = dir.file("mixed-props.docx");
    let ops = r#"[{"op":"document.set_properties","title":"T","subject":"S","creator":"C","keywords":"K","description":"D","category":"G","content_status":"Draft"}]"#;
    let [_, mixed, _] = law_inputs();
    run_plan(&mixed, &made, laws::DIRECT, ops).unwrap();
    made
}

/// The five laws and the change-mode law (Word records no revision for a
/// property, so both modes write the same) hold on every input with core
/// properties.
#[test]
fn set_properties_laws() {
    let dir = TempDir::new();
    let mut inputs = vec![with_properties(&dir)];
    inputs.extend(
        law_inputs()
            .into_iter()
            .filter(|p| core_part(p).unwrap().is_some()),
    );
    for input in inputs {
        let rep = props_suite().check(&stored_section_ids(&input).path, 5);
        assert!(
            rep.targets > 0 && rep.inverse_ok == rep.targets,
            "{input}: {rep:?}"
        );
        section_mode_suite(
            ModeClass::Same,
            r#"[{"op":"document.set_properties","title":"Mode law","creator":""}]"#,
        )
        .check(&input);
    }
}

/// A document without core properties gets the part (Office's root and
/// namespaces, the elements written), its Override and its package
/// relationship; read shows the values; a second identical plan writes
/// nothing.
#[test]
fn set_properties_new_part() {
    let dir = TempDir::new();
    let dst = dir.file("new.docx");
    let ops = r#"[{"op":"document.set_properties","title":"A & B","keywords":""}]"#;
    let [_, mixed, _] = law_inputs();
    run_plan(&mixed, &dst, laws::DIRECT, ops).unwrap();
    let want = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        "\r\n",
        r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">"#,
        "<dc:title>A &amp; B</dc:title><cp:keywords></cp:keywords>",
    );
    let mut got = read_props(&dst).unwrap();
    let time = got.remove("modified").expect("the time of the save");
    let modified = format!(
        r#"<dcterms:modified xsi:type="dcterms:W3CDTF">{time}</dcterms:modified></cp:coreProperties>"#
    );
    assert_eq!(part_of(&dst, CORE), format!("{want}{modified}"));
    let part = core_part(&dst)
        .unwrap()
        .expect("a part of the core properties type");
    assert_eq!(opc::part_key(&part), opc::part_key(CORE));
    assert!(
        part_of(&dst, "_rels/.rels").contains(CORE),
        "the package relates to the part"
    );
    let props = [("keywords", ""), ("title", "A & B")].map(|(k, v)| (k.to_string(), v.to_string()));
    assert_eq!(got, BTreeMap::from(props));
    let before = read_file(&dst);
    run_plan(&dst, &dst, laws::DIRECT, ops).unwrap();
    assert_eq!(
        read_file(&dst),
        before,
        "the same plan again rewrote the document"
    );
}

/// with_part writes a copy of the package at src, with the part name
/// holding body, to dst.
pub(crate) fn with_part(src: &str, dst: &str, name: &str, body: &str) {
    let mut parts = laws::parts(src).unwrap();
    parts.retain(|n, _| opc::part_key(n) != opc::part_key(name));
    let member = |name: &str, body: Vec<u8>| opc::ZipMember {
        name: name.trim_start_matches('/').into(),
        body: String::from_utf8(body).unwrap(),
    };
    let mut members: Vec<_> = parts.into_iter().map(|(n, b)| member(&n, b)).collect();
    members.sort_by_key(|m| m.name != "[Content_Types].xml");
    members.push(member(name, body.into()));
    std::fs::write(dst, opc::build_zip(&members).unwrap()).unwrap();
}

/// A core properties part that cannot be read is left out of read with a
/// note, never blocks an edit elsewhere or its save, and
/// document.set_properties on it refuses with unreadable_target at the
/// operation (docs/contract.md, section 10).
#[test]
fn set_properties_defects() {
    let made = TempDir::new();
    let input = with_properties(&made);
    let malformed = r#"<?xml version="1.0"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties"><dc:title>"#;
    for (name, body, note) in [
        ("malformed", malformed, "cannot be read"),
        (
            "wrong root",
            r#"<Properties xmlns="x"/>"#,
            "has no cp:coreProperties root",
        ),
    ] {
        let dir = TempDir::new();
        let (src, other) = (dir.file("damaged.docx"), dir.file("other.docx"));
        with_part(&input, &src, CORE, body);
        let r = read_document(&src).unwrap_or_else(|e| panic!("{name}: read: {e}"));
        assert!(properties(&r).is_empty(), "{name}: {:?}", properties(&r));
        assert!(
            r.notes
                .iter()
                .any(|n| n.at == format!("/{CORE}") && n.reason.contains(note)),
            "{name}: notes {:?}",
            r.notes
        );
        run_plan(
            &src,
            &other,
            laws::DIRECT,
            r#"[{"op":"document.set_even_odd_headers","even_and_odd":true}]"#,
        )
        .unwrap_or_else(|e| panic!("{name}: an edit elsewhere: {e}"));
        assert_eq!(
            part_of(&other, CORE),
            body,
            "{name}: the damaged part changed"
        );
        let e = run_plan(
            &src,
            &dir.file("set.docx"),
            laws::DIRECT,
            r#"[{"op":"document.set_properties","title":"x"}]"#,
        )
        .expect_err(name);
        let d = refusal(&e).unwrap_or_else(|| panic!("{name}: {e}"));
        assert_eq!(
            (d.code.as_str(), d.path.as_str()),
            ("unreadable_target", "ops[0]"),
            "{name}: {}",
            d.message
        );
    }
}
