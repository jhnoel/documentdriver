//! The leaf tests of the Go package: the gate, and check on the drawings
//! of testdata/vsdx.
use crate::fixture_test::package;
use crate::*;
use std::collections::BTreeMap;

const PART: &str = "/visio/pages/page1.xml";

/// style is an unresolved-style finding at at.
fn style(at: &str, attr: &str) -> Finding {
    Finding {
        kind: "unresolved-style".into(),
        part: PART.into(),
        at: at.into(),
        detail: format!("{at} has {attr} 77, which names no style sheet"),
    }
}

/// A copy may hold each kind its source held in the input, as often and
/// no more; a finding on a shape that is not a copy is judged by exact
/// match; findings on unchanged parts are ignored.
#[test]
fn gate_copies() {
    let master = Finding {
        kind: "unresolved-master".into(),
        part: PART.into(),
        at: "page0/s11".into(),
        detail: "page0/s11 has Master 99, which names no master".into(),
    };
    let input = [style("page0/s1", "LineStyle")];
    let shape = |id| ShapeRef {
        part: PART.into(),
        id,
    };
    let copies = BTreeMap::from([(shape(11), shape(1))]);
    let none = BTreeMap::new();
    let (line, fill) = (
        style("page0/s11", "LineStyle"),
        style("page0/s11", "FillStyle"),
    );
    let rows = [
        (
            vec![input[0].clone(), line.clone()],
            PART,
            &copies,
            vec![],
            // The input's own finding has no source.
            vec!["", "page0/s1"],
        ),
        (
            vec![line.clone(), fill.clone()],
            PART,
            &copies,
            vec![line.clone(), fill],
            vec![],
        ),
        (
            vec![line.clone(), master.clone()],
            PART,
            &copies,
            vec![master],
            vec!["page0/s1"],
        ),
        (vec![line.clone()], PART, &none, vec![line.clone()], vec![]),
        (vec![line], "/visio/pages/page2.xml", &none, vec![], vec![]),
    ];
    for (output, changed, copies, want, want_from) in rows {
        let (introduced, carried) = gate(&input, &output, &[changed.to_string()], copies);
        assert_eq!(introduced, want, "{output:?}");
        let from: Vec<&str> = carried.iter().map(|c| c.source.as_str()).collect();
        assert_eq!(from, want_from, "{output:?}");
    }
}

/// kinds_at checks the fixture with edits and returns the kind, part and
/// address of each finding.
fn kinds_at(name: &str, edits: &[(&str, &str, &str)]) -> Vec<String> {
    let findings = check(Some(&package(name, edits))).unwrap();
    findings
        .iter()
        .map(|f| format!("{} {} {}", f.kind, f.part, f.at))
        .collect()
}

#[test]
fn check_clean() {
    for name in ["v1-minimal", "v2-master", "v5-glue", "create/blank"] {
        assert!(
            kinds_at(name, &[]).is_empty(),
            "{name}: {:?}",
            kinds_at(name, &[])
        );
    }
    assert!(check(None).is_err());
}

#[test]
fn check_defects() {
    let want = [
        "dangling-connect /visio/pages/page1.xml page0/s0",
        "duplicate-shape-id /visio/pages/page1.xml page0/s7",
        "unresolved-master /visio/pages/page1.xml page0/s8",
        "missing-part /visio/pages/pages.xml page4",
        "duplicate-page-id /visio/pages/pages.xml page5",
    ];
    assert_eq!(kinds_at("v10-defects", &[]), want);
}

/// Each edit of a clean drawing gives exactly its finding.
#[test]
fn check_mutations() {
    let types = "[Content_Types].xml";
    let page = "visio/pages/page1.xml";
    let pages = "visio/pages/pages.xml";
    let rels = "visio/pages/_rels/pages.xml.rels";
    let rel = r#"<Relationship Id="rId1" Type="http://schemas.microsoft.com/visio/2010/relationships/page" Target="page1.xml"/>"#;
    let again = rel.replace("rId1", "rId99") + "</Relationships>";
    let override_ = r#"<Override PartName="/visio/pages/page1.xml" ContentType="application/vnd.ms-visio.page+xml"/>"#;
    let twice = format!("{override_}</Types>");
    let other = override_.replace("visio.page+xml", "visio.master+xml");
    let live = "<Shape ID='4' Type='Shape' MasterShape='6'/>";
    let rows = [
        (
            "v1-minimal",
            types,
            "</Types>",
            twice.as_str(),
            "duplicate-override /[Content_Types].xml /visio/pages/page1.xml",
        ),
        (
            "v1-minimal",
            rels,
            rel,
            "",
            "missing-part /visio/pages/pages.xml page0",
        ),
        (
            "v1-minimal",
            page,
            "<Shape ID='1'",
            "<Shape ID='1' Master='99'",
            "unresolved-master /visio/pages/page1.xml page0/s1",
        ),
        (
            "v1-minimal",
            pages,
            "<Page ID='0'",
            "<Page ID='0' BackPage='9'",
            "unresolved-backpage /visio/pages/pages.xml page0",
        ),
        (
            "v1-minimal",
            page,
            "LineStyle='3'",
            "LineStyle='99'",
            "unresolved-style /visio/pages/page1.xml page0/s1",
        ),
        (
            "v1-minimal",
            rels,
            "</Relationships>",
            &again,
            "duplicate-rel /visio/pages/_rels/pages.xml.rels /visio/pages/page1.xml",
        ),
        (
            "v1-minimal",
            types,
            override_,
            &other,
            "kind-mismatch /visio/pages/page1.xml page0",
        ),
        (
            "v2-master",
            page,
            live,
            "<Shape ID='4' Type='Shape' MasterShape='99'/>",
            "unresolved-master /visio/pages/page1.xml page0/s4",
        ),
        (
            "v2-master",
            page,
            live,
            "<Shape ID='5' Type='Shape' MasterShape='6'/>",
            "duplicate-shape-id /visio/pages/page1.xml page0/s5",
        ),
    ];
    for (name, member, old, new, want) in rows {
        assert_eq!(kinds_at(name, &[(member, old, new)]), [want]);
    }
    // Visio's deletion markers share one ID and are no duplicates.
    let deleted = "<Shape Del='1' MasterShape='6' ID='4294967295'/><Shape Del='1' MasterShape='7' ID='4294967295'/>";
    assert!(kinds_at("v2-master", &[(page, live, deleted)]).is_empty());
}
