//! The laws of document.set_properties, how the deck summary shows the
//! properties, and what a plan or a deck with faults gives.
use crate::deck_test as decks;
use crate::laws_shape_text_test::{damaged, run_ops, seed};
use crate::laws_test::*;
use crate::*;
use gostd::Result;
use gostd::json::Value;
use laws::{Suite, Target};
use ooxml_coreprops as coreprops;
use ooxml_ctypes as ctypes;
use pptx_model::Omission;
use std::collections::BTreeMap;

/// CORE is the core properties part of a deck this crate gave one.
const CORE: &str = "/docProps/core.xml";

/// ALL is a value for every writable property.
const ALL: [(&str, &str); 7] = [
    ("title", "T"),
    ("subject", "S"),
    ("creator", "C"),
    ("keywords", "K"),
    ("description", "D"),
    ("category", "G"),
    ("content_status", "Draft"),
];

/// Props are properties by key.
type Props = BTreeMap<String, String>;

/// props are the properties of pairs.
fn props(pairs: &[(&str, &str)]) -> Props {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// set is the document.set_properties operation of v.
fn set(v: &Props) -> String {
    let fields = v.iter().map(|(k, v)| (k.clone(), Value::from(&**v)));
    let op = ("op".to_string(), Value::from("document.set_properties"));
    gostd::json::to_string(&Value::Object(fields.chain([op]).collect())).unwrap()
}

/// set_title is the operation setting the title alone.
fn set_title(title: &str) -> String {
    set(&props(&[("title", title)]))
}

/// move_shape is an edit of a slide.
fn move_shape() -> String {
    op("object.move", "slide1/s2", &[("dx", 10.into())])
}

/// Shown is what the summary of a deck shows of its properties, and its core
/// properties part ("" for none) or why that cannot be told.
struct Shown {
    props: Props,
    notes: Vec<Omission>,
    part: Result<String>,
}

/// shown is the Shown of the deck at path. It fails where read gives no
/// summary: the deck or its slide list cannot be read.
fn shown(path: &str) -> Result<Shown> {
    let (open, d) = open_read(path)?;
    d.list()?;
    let (props, notes) = d.properties();
    Ok(Shown {
        props,
        notes,
        part: coreprops::locate(&open.0),
    })
}

/// writable are the properties of v that document.set_properties writes, in
/// the order of the fields.
fn writable(v: &Props) -> Vec<(String, String)> {
    let shown = |f: &coreprops::Field| v.get_key_value(f.key).filter(|_| f.writable);
    coreprops::FIELDS
        .iter()
        .filter_map(shown)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// props_suite has one target per writable property the summary shows, its
/// part the core properties, the only part a new value changes.
fn props_suite(budget: usize) -> Suite<'static, String, String> {
    Suite {
        name: "properties".into(),
        read: Box::new(|path| {
            let s = shown(path)?;
            let part = s.part?;
            Ok(writable(&s.props)
                .into_iter()
                .filter(|_| !part.is_empty())
                .map(|(k, v)| {
                    (
                        Target {
                            part: part.clone(),
                            addr: k,
                        },
                        v,
                    )
                })
                .collect())
        }),
        show: Box::new(|v| q(v)),
        set: Box::new(|t, v| set(&props(&[(&t.addr, v)]))),
        vary: Box::new(|rng, _, cur| format!("{cur}\tlaw & <{}>", rng.int_n(10000))),
        apply: Box::new(|src, dst, ops| run_ops(src, dst, ops, &Options::default()).map(drop)),
        refused: Box::new(|_| false),
        units: pptx_ops_edit::units(),
        owns: Box::new(|_, _| true),
        fail: Box::new(failing),
        undo: None,
        sticky: None,
        budget,
    }
}

/// deck runs the property laws on the deck at path: the properties read
/// shows, sent back, write nothing; a new title reads back, the part made
/// where there is none, changing only the core properties, the content types
/// and the package relationships; then the suite, except on a deck with a
/// member that cannot be read, which it cannot compare. A refusal must be
/// one the contract has for a broken file.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    let Ok(s) = shown(path) else {
        c.add("properties no summary", 1);
        return c;
    };
    c.add("properties notes", s.notes.len());
    let dir = laws::TempDir::new();
    let back: Props = writable(&s.props).into_iter().collect();
    if !back.is_empty() {
        let same = run_ops(
            path,
            &dir.file("same.pptx"),
            &[set(&back)],
            &Options::default(),
        )
        .unwrap_or_else(|e| panic!("{path}: identity: {e}"))
        .result;
        assert!(
            same.saved.is_empty() && same.parts.is_empty(),
            "{path}: identity wrote {:?}",
            same.parts
        );
        c.add("properties identity", 1);
    }
    let (title, out) = ("Corpus <title> & co", dir.file("titled.pptx"));
    let done = match run_ops(path, &out, &[set_title(title)], &Options::default()) {
        Ok(done) => done.result,
        Err(err) => {
            let e = err
                .with_as(cli::Error::clone)
                .unwrap_or_else(|| panic!("{path}: set: {err}"));
            assert!(
                [cli::CODE_UNREADABLE_TARGET, cli::CODE_OPERATION_FAILED].contains(&&*e.code),
                "{path}: set: {e}"
            );
            c.add(format!("properties refused: {}", e.code), 1);
            return c;
        }
    };
    let located = s.part.unwrap_or_default();
    let may = [&located, CORE, opc::CONTENT_TYPES_NAME, "/_rels/.rels"].map(opc::part_key);
    let other: Vec<_> = done
        .parts
        .iter()
        .filter(|p| !may.contains(&opc::part_key(p)))
        .collect();
    assert!(other.is_empty(), "{path}: set changed {other:?}");
    assert_eq!(
        shown(&out).unwrap().props.get("title").map(String::as_str),
        Some(title),
        "{path}"
    );
    c.add("properties set", 1);
    c.add("properties part added", located.is_empty().into());
    if !damaged("properties", path, &mut c) {
        c.report("properties", props_suite(budget).check(path, seed(path)));
    }
    c
}

/// with_all is the minimal deck given every writable property.
fn with_all() -> String {
    let out = format!("{}/props.pptx", decks::temp_dir());
    run_ops(
        &decks::minimal(),
        &out,
        &[set(&props(&ALL))],
        &Options::default(),
    )
    .unwrap();
    out
}

/// A deck without core properties gets the part, its content type and its
/// relationship; the summary shows every property; and the laws hold before
/// and after. A slide edit in the same plan changes its own part.
#[test]
fn set_properties() {
    let src = decks::minimal();
    let none = shown(&src).unwrap();
    assert!(none.props.is_empty() && none.notes.is_empty() && none.part.unwrap().is_empty());
    deck(&src, 1000).want(&["properties set", "properties part added"]);

    let out = format!("{}/props.pptx", decks::temp_dir());
    let done = run_ops(&src, &out, &[set(&props(&ALL))], &Options::default())
        .unwrap()
        .result;
    assert_eq!(done.parts, ["/[Content_Types].xml", "/_rels/.rels", CORE]);
    assert!(
        done.deleted.is_empty() && done.hazards.is_empty(),
        "{done:?}"
    );
    let [document] = &done.changed[..] else {
        panic!("{done:?}")
    };
    let document = gostd::json::raw_object(document.as_str().as_bytes()).unwrap();
    assert_eq!(document["id"].as_str(), r#""document""#);
    let changed = gostd::json::parse(document["properties"].as_str().as_bytes()).unwrap();
    for (key, value) in props(&ALL) {
        let got = changed.get(&key).and_then(Value::as_str);
        assert_eq!(got, Some(&*value), "{key}");
    }
    let mut all = shown(&out).unwrap();
    assert!(all.props.remove("modified").is_some());
    assert_eq!(
        (all.props, all.notes, all.part.unwrap()),
        (props(&ALL), vec![], CORE.to_string())
    );
    let open = Opened(opc::open(&out).unwrap());
    assert_eq!(
        open.0.part(CORE).unwrap().content_type().unwrap(),
        ctypes::CT_PACKAGE_CORE_PROPERTIES
    );

    let c = deck(&out, 1000);
    c.want(&[
        "properties identity",
        "properties set",
        "properties identity_plans",
        "properties atomic_plans",
        "properties atomic_stages",
        "properties sequence_pairs",
    ]);
    assert_eq!(c.0["properties inverse_ok"], 7, "{c:?}");

    let both = format!("{}/both.pptx", decks::temp_dir());
    let done = run_ops(
        &out,
        &both,
        &[set_title("Second"), move_shape()],
        &Options::default(),
    )
    .unwrap()
    .result;
    assert_eq!(done.parts, [CORE, "/ppt/slides/slide1.xml"]);
    let changed: Vec<&str> = done.changed.iter().map(|c| c.as_str()).collect();
    assert_eq!(changed.len(), 2);
    assert_eq!(
        changed[0],
        r#"{"id":"document","properties":{"title":"Second"}}"#
    );
}

/// The summary shows the properties between layouts and notes, keys sorted,
/// {} when the deck has none, and values as stored, without HTML escaping.
#[test]
fn summary() {
    let summary = |path: &str| {
        let (_open, d) = open_read(path).unwrap();
        let ((layouts, mut notes), (props, more)) = (d.layouts(), d.properties());
        notes.extend(more);
        String::from_utf8(pptx_view::slide_list(&[], &layouts, &props, &notes, "").unwrap())
            .unwrap()
    };
    let (src, out) = (
        decks::minimal(),
        format!("{}/props.pptx", decks::temp_dir()),
    );
    let values = props(&[("title", "A <b> & c"), ("creator", ""), ("category", "x")]);
    let clock = gostd::time::parse(gostd::time::RFC3339, "2031-02-03T04:05:06Z").unwrap();
    let opt = Options {
        ids: Some(ids::fixed(0, clock)),
        ..Default::default()
    };
    run_ops(&src, &out, &[set(&values)], &opt).unwrap();
    for (path, want) in [
        (&src, "{}"),
        (
            &out,
            r#"{"category":"x","creator":"","modified":"2031-02-03T04:05:06Z","title":"A <b> & c"}"#,
        ),
    ] {
        let got = summary(path);
        assert!(
            got.contains(&format!(
                r#","properties":{want},"hazards":[],"notes":[]}}"#
            )),
            "{got}"
        );
    }
}

/// The faults of a plan found without the deck, each at its path and all
/// together: no property, a control character, null, and a field that is not
/// writable.
#[test]
fn plan_faults() {
    let src = decks::minimal();
    let set = |fields: &str| format!(r#"{{"op":"document.set_properties"{fields}}}"#);
    for (ops, want) in [
        (
            vec![
                set(""),
                set(r#","title":"a\u0001""#),
                set(r#","content_status":"\u001f""#),
            ],
            vec![
                "invalid_operation ops[0]",
                "invalid_operation ops[1].title",
                "invalid_operation ops[2].content_status",
            ],
        ),
        (
            vec![set(r#","title":null"#)],
            vec!["invalid_plan ops[0].title"],
        ),
        (
            vec![set(r#","modified":"2020-01-01T00:00:00Z""#)],
            vec!["invalid_plan ops[0].modified"],
        ),
        (
            vec![set(r#","at":"slide1","title":"x""#)],
            vec!["invalid_plan ops[0].at"],
        ),
    ] {
        let err = run_ops(
            &src,
            "",
            &ops,
            &Options {
                dry_run: true,
                ..Options::default()
            },
        )
        .expect_err("a faulty plan ran");
        let got: Vec<String> = cli::as_errors(&err)
            .iter()
            .map(|e| format!("{} {}", e.code, e.path))
            .collect();
        assert_eq!(got, want, "{ops:?}: {err}");
    }
}

/// zipped is a new deck of parts by name.
pub(crate) fn zipped(parts: BTreeMap<String, Vec<u8>>) -> String {
    let member = |(name, data): (String, Vec<u8>)| decks::Member {
        name: name.trim_start_matches('/').into(),
        data,
        method: gostd::zip::STORE,
    };
    decks::write(
        "deck.pptx",
        &parts.into_iter().map(member).collect::<Vec<_>>(),
        false,
        "",
    )
}

/// changed is the deck at src with one part replaced or added.
fn changed(src: &str, name: &str, body: String) -> String {
    let mut parts = laws::parts(src).unwrap();
    parts.insert(name.into(), body.into_bytes());
    zipped(parts)
}

/// refusal is the code and path of the refusal of a new title.
fn refusal(path: &str) -> (String, String) {
    let err = run_ops(
        path,
        "",
        &[set_title("x")],
        &Options {
            dry_run: true,
            ..Options::default()
        },
    )
    .expect_err("a title was set");
    err.with_as(|e: &cli::Error| (e.code.clone(), e.path.clone()))
        .unwrap_or_else(|| panic!("not a contract error: {err}"))
}

/// Core properties that cannot be read (contract section 10) are left out of
/// the summary with a note at the part and never block an edit elsewhere;
/// document.set_properties refuses at the operation or, for one broken
/// property, at that field, while another property still applies. A
/// core.xml the package does not relate is never adopted.
#[test]
fn defects() {
    let made = with_all();
    let scratch = decks::temp_dir();
    let out = format!("{scratch}/out.pptx");
    let head = format!(
        r#"<cp:coreProperties xmlns:cp="{}" xmlns:dc="{}">"#,
        coreprops::NS_CORE,
        coreprops::NSDC
    );
    let unreadable = |path: &str| (cli::CODE_UNREADABLE_TARGET.to_string(), path.to_string());
    let notes = |s: &Shown| s.notes.iter().map(|n| n.prop.clone()).collect::<Vec<_>>();
    for (name, body, path, still) in [
        ("not well formed", format!("{head}<dc:title>"), "ops[0]", 0),
        ("another root", "<x/>".into(), "ops[0]", 0),
        (
            "a title stored twice",
            format!(
                "{head}<dc:title>a</dc:title><dc:title>b</dc:title><dc:subject>s</dc:subject></cp:coreProperties>"
            ),
            "ops[0].title",
            1,
        ),
    ] {
        let deck = changed(&made, CORE, body);
        let s = shown(&deck).unwrap();
        assert_eq!(
            (s.props.len(), notes(&s), s.part.is_ok()),
            (still, vec![CORE.to_string()], true),
            "{name}"
        );
        run_ops(&deck, &out, &[move_shape()], &Options::default())
            .unwrap_or_else(|e| panic!("{name}: an edit elsewhere was blocked: {e}"));
        assert_eq!(refusal(&deck), unreadable(path), "{name}");
        if still > 0 {
            run_ops(
                &deck,
                &out,
                &[set(&props(&[("subject", "t")]))],
                &Options::default(),
            )
            .unwrap_or_else(|e| panic!("{name}: another property refused: {e}"));
        }
    }

    // Two relationships to core properties: the note is at the package's
    // relationships.
    let rel = |id: usize, kind: &str, target: &str| {
        format!(r#"<Relationship Id="rId{id}" Type="{kind}" Target="{target}"/>"#)
    };
    let core = |id| {
        rel(
            id,
            ctypes::REL_METADATA_CORE_PROPERTIES,
            "docProps/core.xml",
        )
    };
    let rels = [
        rel(1, ctypes::REL_OFFICE_DOCUMENT, "ppt/presentation.xml"),
        core(2),
        core(3),
    ]
    .concat();
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
    );
    let twice = changed(&made, "/_rels/.rels", rels);
    let s = shown(&twice).unwrap();
    assert_eq!(
        (s.props.len(), notes(&s)),
        (0, vec!["/_rels/.rels".to_string()])
    );
    assert_eq!(refusal(&twice), unreadable("ops[0]"));

    let unrelated = changed(
        &decks::minimal(),
        CORE,
        format!("{head}<dc:title>x</dc:title></cp:coreProperties>"),
    );
    let s = shown(&unrelated).unwrap();
    assert_eq!(
        (s.props.len(), notes(&s), s.part.is_ok()),
        (0, vec![], true)
    );
    assert_eq!(
        refusal(&unrelated),
        (cli::CODE_OPERATION_FAILED.to_string(), "ops[0]".to_string())
    );
}
