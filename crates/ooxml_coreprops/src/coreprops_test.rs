use crate::*;
use gostd::Result;
use ooxml_ctypes as ctypes;
use ooxml_tree::{Document, Node};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The head of an Office-authored core.xml (NEW_PART's).
fn office_head() -> &'static str {
    NEW_PART.strip_suffix("</cp:coreProperties>").unwrap()
}

/// An Office-form part whose content is body.
fn office(body: &str) -> String {
    format!("{}{body}</cp:coreProperties>", office_head())
}

/// An Office-form part with every property read shows.
fn office_core() -> String {
    office(concat!(
        "<dc:title>T &amp; U</dc:title><dc:subject>S</dc:subject><dc:creator>Ada</dc:creator>",
        "<cp:keywords>k1; k2</cp:keywords><dc:description>D</dc:description><cp:lastModifiedBy>Bob</cp:lastModifiedBy>",
        r#"<cp:revision>3</cp:revision><dcterms:created xsi:type="dcterms:W3CDTF">2020-01-02T03:04:05Z</dcterms:created>"#,
        r#"<dcterms:modified xsi:type="dcterms:W3CDTF">2021-01-02T03:04:05Z</dcterms:modified><cp:category>C</cp:category>"#,
        "<cp:contentStatus>Draft</cp:contentStatus>",
    ))
}

/// Returns an opened package whose package relationships relate core.xml
/// (by rel_type; none when it is "", the OPC type twice for "two", and for
/// "both" a missing docProps/none.xml by the officedocument spelling beside
/// core.xml by the OPC type) holding body.
fn pkg_with(rel_type: &str, body: &str) -> Rc<opc::Package> {
    let rel = |id: &str, typ: &str, target: &str| {
        format!(r#"<Relationship Id="{id}" Type="{typ}" Target="docProps/{target}.xml"/>"#)
    };
    let core = ctypes::REL_METADATA_CORE_PROPERTIES;
    let other = ctypes::REL_HTTP_SCHEMAS_OPENXMLFORMATS_ORG_OFFICEDOCUMENT2006_RELATIONSHIPS_METADATA_CORE_PROPERTIES;
    let rels = match rel_type {
        "" => String::new(),
        "two" => rel("rId1", core, "core") + &rel("rId2", core, "core"),
        "both" => rel("rId1", other, "none") + &rel("rId2", core, "core"),
        typ => rel("rId1", typ, "core"),
    };
    let types = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{}"/><Override PartName="/docProps/core.xml" ContentType="{}"/></Types>"#,
        ctypes::CT_PACKAGE_RELATIONSHIPS,
        ctypes::CT_PACKAGE_CORE_PROPERTIES
    );
    let rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#
    );
    let mut members = vec![("[Content_Types].xml", types), ("_rels/.rels", rels)];
    if !body.is_empty() {
        members.push(("docProps/core.xml", body.to_string()));
    }
    let members: Vec<_> = members
        .into_iter()
        .map(|(n, body)| opc::ZipMember {
            name: n.into(),
            body,
        })
        .collect();
    opc::open_bytes(&opc::build_zip(&members).unwrap(), opc::Limits::default()).unwrap()
}

/// FIELDS holds each key as cli::snake makes it.
#[test]
fn test_field_keys() {
    for f in FIELDS {
        assert_eq!(f.key, cli::snake(f.local));
    }
}

/// Each property of an Office-form part, and the cases a property cannot be
/// read on its own.
#[test]
fn test_parse() {
    let (p, bad) = parse(office_core().as_bytes()).unwrap();
    assert!(bad.is_empty(), "{bad:?}");
    let want = [
        ("title", "T & U"),
        ("subject", "S"),
        ("creator", "Ada"),
        ("keywords", "k1; k2"),
        ("description", "D"),
        ("last_modified_by", "Bob"),
        ("revision", "3"),
        ("created", "2020-01-02T03:04:05Z"),
        ("modified", "2021-01-02T03:04:05Z"),
        ("category", "C"),
        ("content_status", "Draft"),
    ];
    assert_eq!(p.pairs(), want);
    let other = format!(
        r#"<p:coreProperties xmlns:p="{NS_CORE}"><title xmlns="{NSDC}">t</title></p:coreProperties>"#
    );
    type Case<'a> = (&'a str, String, &'a [(&'a str, &'a str)], &'a [&'a str]);
    let cases: [Case; 5] = [
        (
            "empty and absent",
            office("<dc:title/><dc:creator>  x </dc:creator>"),
            &[("title", ""), ("creator", "  x ")],
            &[],
        ),
        (
            "duplicate",
            office("<dc:title>a</dc:title><dc:title>b</dc:title><dc:subject>s</dc:subject>"),
            &[("subject", "s")],
            &["title is left out: /docProps/core.xml holds more than one dc:title"],
        ),
        (
            "keyword values",
            office("<cp:keywords>a<cp:value>b</cp:value></cp:keywords>"),
            &[],
            &[
                "keywords is left out: cp:keywords in /docProps/core.xml holds elements, not only text",
            ],
        ),
        ("other prefix", other, &[("title", "t")], &[]),
        (
            "wrong namespace",
            office("<cp:title>t</cp:title>"),
            &[],
            &[],
        ),
    ];
    for (name, body, want, left_out) in cases {
        let (p, bad) = parse(body.as_bytes()).unwrap();
        assert_eq!(
            p.map(),
            want.iter().map(|(k, v)| (*k, v.to_string())).collect(),
            "{name}"
        );
        assert_eq!(bad, left_out, "{name}");
    }
}

/// A part that cannot be read is an UnreadableError whose detail names the
/// part and carries no tokenizer error form (no "xml: line", no offset).
#[test]
fn test_parse_refuses() {
    for body in [
        "",
        "<cp:coreProperties",
        r#"<Properties xmlns="x"/>"#,
        "<a>&#x0;</a>",
        "\u{fffe}",
    ] {
        let e = parse(body.as_bytes()).unwrap_err();
        let detail = e.downcast_ref::<UnreadableError>().unwrap().detail.clone();
        assert!(
            detail.starts_with("/docProps/core.xml "),
            "{body:?}: {detail}"
        );
        assert!(
            !detail.contains("xml: line") && !detail.contains("(offset"),
            "{body:?}: {detail}"
        );
    }
}

/// The part is found through the package relationship, and every defect is
/// read around with a note.
#[test]
fn test_read() {
    let core = ctypes::REL_METADATA_CORE_PROPERTIES;
    let office = office_core();
    let malformed = format!("{}\n<dc:title>", office_head());
    for (name, rel, body, ok, at, note) in [
        ("office", core, office.as_str(), true, "", ""),
        (
            "officeDocument spelling",
            ctypes::REL_CORE_PROPERTIES,
            &office,
            true,
            "",
            "",
        ),
        ("none", "", "", false, "", ""),
        (
            "two",
            "two",
            &office,
            false,
            RELS_NAME,
            "the package has 2 relationships to core properties; it may have one",
        ),
        (
            "OPC type beside another spelling",
            "both",
            &office,
            true,
            "",
            "",
        ),
        (
            "part missing",
            core,
            "",
            false,
            RELS_NAME,
            "the package relationship to the core properties names /docProps/core.xml, which is not in the package",
        ),
        (
            "malformed",
            core,
            &malformed,
            false,
            "/docProps/core.xml",
            "/docProps/core.xml is not well-formed XML (line 3: element <dc:title> not closed)",
        ),
        (
            "wrong root",
            core,
            "<x/>",
            false,
            "/docProps/core.xml",
            "/docProps/core.xml has no cp:coreProperties root (its root is <x>)",
        ),
    ] {
        let (p, got, notes) = read(&pkg_with(rel, body));
        assert_eq!(got, ok, "{name}: {notes:?}");
        assert_eq!(p.len(), if ok { FIELDS.len() as i64 } else { 0 }, "{name}");
        let want: Vec<Note> = (!at.is_empty())
            .then(|| Note {
                at: at.into(),
                reason: format!("{LEFT_OUT}{note}"),
            })
            .into_iter()
            .collect();
        assert_eq!(notes, want, "{name}");
    }
}

/// plan::Units with no units: every part is declared whole.
struct NoUnits;

impl plan::Units for NoUnits {
    fn has_units(&self, _: Document) -> bool {
        false
    }
    fn is_unit(&self, _: Node) -> bool {
        false
    }
    fn describe(&self, e: Node) -> String {
        e.name().to_string()
    }
}

/// A format that writes no vocabulary of its own.
fn format() -> ooxml_edit::Format {
    let units = Rc::new(NoUnits);
    ooxml_edit::Format {
        vocab: Default::default(),
        units,
        type_: None,
        bound: None,
        property_choices: Default::default(),
    }
}

/// Runs set on a workspace over pkg and verifies the write set.
fn set_in(pkg: &Rc<opc::Package>, v: &[(&str, &str)]) -> Result<bool> {
    let w = ooxml_edit::new(pkg, &format());
    let v: BTreeMap<String, String> = v
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let changed = set(pkg, &w, &v, &mut |_, _, _, _| {
        gostd::bail!("no part may be added here")
    })?;
    w.verify().unwrap();
    Ok(changed)
}

/// Returns core.xml's current text.
fn part_text(pkg: &Rc<opc::Package>) -> String {
    String::from_utf8(pkg.part(PART_NAME).unwrap().bytes().unwrap().to_vec()).unwrap()
}

/// Writes into an existing part: a value changed in place, a new element at
/// the end (declaring its namespace when the root does not), and identity
/// writing nothing.
#[test]
fn test_set() {
    let core = ctypes::REL_METADATA_CORE_PROPERTIES;
    let pkg = pkg_with(core, &office_core());
    assert!(
        !set_in(
            &pkg,
            &[
                ("title", "T & U"),
                ("creator", "Ada"),
                ("content_status", "Draft")
            ]
        )
        .unwrap()
    );
    assert!(pkg.changed_parts().unwrap().is_empty());
    assert!(set_in(&pkg, &[("title", "New <t>"), ("subject", "")]).unwrap());
    let want = office_core()
        .replace("T &amp; U", "New &lt;t&gt;")
        .replace("<dc:subject>S</dc:subject>", "<dc:subject></dc:subject>");
    assert_eq!(part_text(&pkg), want);

    let bare = format!(
        r#"<cp:coreProperties xmlns:cp="{NS_CORE}"><cp:revision>1</cp:revision></cp:coreProperties>"#
    );
    let pkg = pkg_with(core, &bare);
    set_in(&pkg, &[("title", "a\tb\r\nc"), ("category", "x")]).unwrap();
    let got = part_text(&pkg);
    let want = format!(
        "<cp:coreProperties xmlns:cp=\"{NS_CORE}\"><cp:revision>1</cp:revision><dc:title xmlns:dc=\"{NSDC}\">a\tb&#13;\nc</dc:title><cp:category>x</cp:category></cp:coreProperties>"
    );
    assert_eq!(got, want);
    assert_eq!(
        parse(got.as_bytes()).unwrap().0.get("title"),
        Some("a\tb\r\nc")
    );

    // A defect elsewhere in the part never blocks a write to a readable
    // property.
    let pkg = pkg_with(
        core,
        &office("<dc:title>a</dc:title><dc:title>b</dc:title>"),
    );
    assert!(set_in(&pkg, &[("creator", "x")]).unwrap());
}

/// Every refusal names its code and path, says why, and changes nothing.
#[test]
fn test_set_refuses() {
    let office_core = office_core();
    let unclosed = format!("{}<dc:title>", office_head());
    let double = office("<dc:title>a</dc:title><dc:title>b</dc:title>");
    let values = office("<cp:keywords><cp:value>b</cp:value></cp:keywords>");
    let invalid = cli::CODE_INVALID_OPERATION;
    let unreadable = cli::CODE_UNREADABLE_TARGET;
    for (name, body, v, code, path, detail) in [
        ("nothing", &office_core, None, invalid, "", ""),
        (
            "not writable",
            &office_core,
            Some(("modified", "x")),
            invalid,
            "modified",
            "",
        ),
        (
            "unknown",
            &office_core,
            Some(("version", "x")),
            invalid,
            "version",
            "",
        ),
        (
            "control character",
            &office_core,
            Some(("title", "a\x01")),
            invalid,
            "title",
            "",
        ),
        (
            "malformed",
            &unclosed,
            Some(("title", "x")),
            unreadable,
            "",
            "/docProps/core.xml is not well-formed XML (line 2: element <dc:title> not closed)",
        ),
        (
            "wrong root",
            &"<x/>".to_string(),
            Some(("title", "x")),
            unreadable,
            "",
            "/docProps/core.xml has no cp:coreProperties root (its root is <x>)",
        ),
        (
            "duplicate",
            &double,
            Some(("title", "x")),
            unreadable,
            "title",
            "/docProps/core.xml holds more than one dc:title",
        ),
        (
            "keyword values",
            &values,
            Some(("keywords", "x")),
            unreadable,
            "keywords",
            "cp:keywords in /docProps/core.xml holds elements, not only text",
        ),
    ] {
        let pkg = pkg_with(ctypes::REL_METADATA_CORE_PROPERTIES, body);
        let e = set_in(&pkg, v.as_slice()).unwrap_err();
        let e = e.downcast_ref::<cli::Error>().unwrap();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            (code, path),
            "{name}: {e}"
        );
        if code == unreadable {
            let want = match path {
                "" => REFUSED.to_string(),
                p => format!(
                    "{p} cannot be read in the document's properties, so document.set_properties cannot set it"
                ),
            };
            assert_eq!(
                (e.message.as_str(), e.detail.as_str()),
                (want.as_str(), detail),
                "{name}"
            );
        }
        assert!(
            pkg.changed_parts().unwrap().is_empty(),
            "{name}: refused but changed a part"
        );
    }
}

/// A package without the part has it added, through the caller, and one
/// that has it unrelated is refused.
#[test]
fn test_create() {
    let pkg = pkg_with("", "");
    let w = ooxml_edit::new(&pkg, &format());
    let v = BTreeMap::from([("title".to_string(), "x".to_string())]);
    let add = &mut |name: &str, data: &[u8], ct: &str, rel: &str| {
        pkg.add_part(name, data, ct)?;
        w.declare_part(name);
        w.declare_part(opc::CONTENT_TYPES_NAME);
        relate(&pkg, &w, rel, name)
    };
    assert!(set(&pkg, &w, &v, add).unwrap());
    w.verify().unwrap();
    assert_eq!(part_text(&pkg), office("<dc:title>x</dc:title>"));
    assert_eq!(read(&pkg).0.pairs(), [("title", "x")]);

    let e = set_in(&pkg_with("", &office_core()), &[("title", "x")]).unwrap_err();
    assert_eq!(
        e.with_as(|e: &cli::Error| e.code.clone()).unwrap(),
        cli::CODE_OPERATION_FAILED
    );
}

/// modified becomes the clock's second in UTC, in the element there is or a
/// new one that is a W3CDTF date whatever the root binds; what cannot be
/// read is left alone.
#[test]
fn test_stamp_modified() {
    let core = ctypes::REL_METADATA_CORE_PROPERTIES;
    let clock = gostd::time::parse(gostd::time::RFC3339, "2031-02-03T06:05:06+02:00").unwrap();
    let stamp = |pkg: &Rc<opc::Package>| {
        let w = ooxml_edit::new(pkg, &format());
        stamp_modified(pkg, &w, clock).unwrap();
        w.verify().unwrap();
    };
    const WANT: &str = "2031-02-03T04:05:06Z";
    let pkg = pkg_with(core, &office_core());
    stamp(&pkg);
    let want = office_core().replace("2021-01-02T03:04:05Z", WANT);
    assert_eq!(part_text(&pkg), want);
    let other = office("").replace(NSDC_TERMS, "urn:other");
    for body in [office(""), other] {
        let pkg = pkg_with(core, &body);
        stamp(&pkg);
        let text = part_text(&pkg);
        let e = ooxml_tree::parse(text.as_bytes()).unwrap().root().unwrap();
        let e = e.child(NSDC_TERMS, "modified").expect(&text);
        assert_eq!(e.text(), WANT, "{text}");
        assert_eq!(e.lookup_prefix("dcterms"), Some(NSDC_TERMS), "{text}");
        let kind = e.attr_ns(NSXSI, "type");
        assert_eq!(kind.as_deref(), Some("dcterms:W3CDTF"), "{text}");
    }
    let none = pkg_with("", "");
    stamp(&none);
    assert!(none.changed_parts().unwrap().is_empty());
    let twice = "<dcterms:modified>a</dcterms:modified><dcterms:modified>b</dcterms:modified>";
    for body in ["<a", "<a/>", &office(twice)] {
        let pkg = pkg_with(core, body);
        stamp(&pkg);
        assert!(pkg.changed_parts().unwrap().is_empty(), "{body}");
    }
}

/// of's keys are exactly the writable fields, so the op fields and the read
/// model cannot drift.
#[test]
fn test_writable_keys() {
    let got = of(
        Some("a"),
        Some("b"),
        Some("c"),
        Some("d"),
        Some("e"),
        Some("f"),
        Some("g"),
    );
    let mut want: Vec<&str> = FIELDS
        .iter()
        .filter(|f| f.writable)
        .map(|f| f.key)
        .collect();
    assert_eq!(want, WRITABLE);
    want.sort_unstable();
    assert_eq!(got.keys().collect::<Vec<_>>(), want);
    assert_eq!(check(&got), None);
    assert_eq!(
        of(None, None, Some("c"), None, None, None, None),
        BTreeMap::from([("creator".into(), "c".into())])
    );
}

/// The seeds of the Go fuzz target.
#[test]
fn test_fuzz_seeds() {
    let defects = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>{}<cp:coreProperties xmlns:cp="{NS_CORE}" xmlns:dc="{NSDC}"><dc:title>a &amp; b</dc:title><dc:title/><cp:keywords xml:lang="en">x<cp:value>y</cp:value></cp:keywords></cp:coreProperties>"#,
        "\r\n"
    );
    let (p, bad) = parse(defects.as_bytes()).unwrap();
    assert_eq!((p.len(), bad.len()), (0, 2));
    let unclosed =
        format!(r#"<cp:coreProperties xmlns:cp="{NS_CORE}"><title xmlns="{NSDC}">t</title>"#);
    assert!(parse(unclosed.as_bytes()).is_err());
}
