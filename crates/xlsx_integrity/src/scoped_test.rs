use crate::build_test::*;
use crate::*;
use std::collections::{BTreeMap, HashSet, VecDeque};

const COPY1: &str = "/xl/worksheets/sheet1.xml";
const COPY2: &str = "/xl/worksheets/sheet2.xml";
const COPY3: &str = "/xl/worksheets/sheet3.xml";
const ONE: &str = r#"<row r="1"><c r="A1"><v>1</v></c></row>"#;

/// scope is a Scope of parts and (copy, source) pairs.
fn scope(copies: &[(&str, &str)], parts: &[&str]) -> Scope {
    Scope {
        parts: parts.iter().map(|s| s.to_string()).collect(),
        copies: copies
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

/// scoped_book has a sheet A with a style fault the input already had, and
/// a sheet B with rows.
fn scoped_book(rows: &str) -> Vec<u8> {
    let a = Tab {
        name: "A",
        rows: r#"<row r="1"><c r="A1" s="5"><v>1</v></c></row>"#.into(),
        ..Tab::default()
    };
    book(
        &[
            a,
            Tab {
                name: "B",
                rows: rows.into(),
                ..Tab::default()
            },
        ],
        Some(&[]),
    )
}

#[test]
fn gate_matches_full_check() {
    for data in [scoped_book(ONE), scoped_book(r#"<row r="2"/><row r="1"/>"#)] {
        let full = check(&data);
        assert_eq!(
            full.kinds(),
            check_scoped(&data, &scope(&[], &[COPY1, COPY2])).kinds()
        );
        let one = check_scoped(&data, &scope(&[], &[COPY2]));
        for k in one.kinds() {
            assert_ne!(k.part, COPY1, "an out-of-scope sheet was checked");
            assert_eq!(full.count(&k), one.count(&k), "{}", k.string());
        }
    }
}

#[test]
fn gate_scoped_edits() {
    let input = scoped_book(ONE);
    let b = scope(&[], &[COPY2]);
    // The pre-existing fault in sheet A never blocks an edit of B.
    gate_scoped(
        &input,
        &scoped_book(r#"<row r="1"><c r="A1"><v>2</v></c></row>"#),
        &b,
    )
    .unwrap();
    // A fault introduced in B is refused.
    let bad = scoped_book(r#"<row r="1"><c r="A1" s="7"><v>2</v></c></row>"#);
    assert_eq!(refused(gate_scoped(&input, &bad, &b)), [WORKSHEET_STYLE]);
}

/// A table in scope is checked with its sheet.
#[test]
fn scoped_table_brings_sheet() {
    let tab = Tab {
        name: "A",
        rows: r#"<row r="1"><c r="A1" t="inlineStr"><is><t>X</t></is></c></row>"#.into(),
        table: r#"<table id="1" name="T" displayName="T" ref="A1:A2"><tableColumns count="1"><tableColumn id="1" name="Y"/></tableColumns></table>"#.into(),
        ..Tab::default()
    };
    let got = check_scoped(
        &book(&[tab], Some(&[])),
        &scope(&[], &["/xl/tables/table1.xml"]),
    );
    assert!(got.has_kind(TABLE_HEADER_MISMATCH), "{}", got.dump());
}

/// copy_source is a worksheet with two defects the input already has: a
/// cell naming cellXfs entry 5, which does not exist, and an empty
/// mergeCells (the schema requires a mergeCell in it).
fn copy_source(name: &'static str) -> Tab {
    Tab {
        name,
        rows: r#"<row r="1"><c r="A1" s="5"><v>1</v></c></row>"#.into(),
        tail: r#"<mergeCells count="0"/>"#.into(),
        ..Tab::default()
    }
}

/// A part the plan added as a copy of an input part (Scope::copies) may
/// hold the findings its source held in the input, as often as the source
/// held them: they are the input's defects, carried, not the tool's
/// (contract §10). Anything more, or anything in a copy of a part the input
/// lacks, is introduced as before.
#[test]
fn gate_copies() {
    let copies = |names: &[&'static str]| {
        book(
            &names.iter().map(|n| copy_source(n)).collect::<Vec<_>>(),
            Some(&[]),
        )
    };
    let input = copies(&["A"]);
    let copied = copies(&["A", "B"]);
    let both = [WORKSHEET_EMPTY, WORKSHEET_STYLE];
    let two_of_one = scope(&[(COPY2, COPY1)], &[COPY2]);

    // A copy carries its source's defects; they are still findings of the
    // output (reported as hazards).
    let after = gate_scoped(&input, &copied, &two_of_one).unwrap();
    assert!(
        after.has(&finding(WORKSHEET_EMPTY, COPY2, "mergeCells")),
        "{}",
        after.dump()
    );
    assert!(
        after.has(&finding(WORKSHEET_STYLE, COPY2, "5")),
        "{}",
        after.dump()
    );

    // A copy's findings name its source sheet: the agent is told where a
    // carried defect came from, by the input sheet's address; a copy of a
    // copy names the input sheet. The label is not part of a finding's
    // identity.
    let three = copies(&["A", "B", "C"]);
    let after = gate_scoped(
        &input,
        &three,
        &scope(&[(COPY2, COPY1), (COPY3, COPY2)], &[COPY2, COPY3]),
    )
    .unwrap();
    let carried: Vec<Finding> = after
        .kinds()
        .into_iter()
        .filter(|k| k.part == COPY2 || k.part == COPY3)
        .collect();
    assert_eq!(carried.len(), 4, "{}", after.dump());
    for k in carried {
        assert_eq!(k.from, "sheet:A");
        assert!(
            k.string()
                .ends_with("; copied from sheet:A, which has it in the input"),
            "{}",
            k.string()
        );
        assert!(
            after.has(&k) && after.has(&finding(&k.kind, &k.part, &k.key)) && after.count(&k) == 1,
            "{}",
            k.string()
        );
    }

    // The same part not declared a copy is refused.
    assert_eq!(
        refused(gate_scoped(&input, &copied, &scope(&[], &[COPY2]))),
        both
    );

    // More of a kind than the source had, or a kind the source lacks, is
    // refused.
    for rows in [
        r#"<row r="1"><c r="A1" s="5"><v>1</v></c><c r="B1" s="5"><v>2</v></c></row>"#,
        r#"<row r="1"><c r="A1" s="7"><v>1</v></c></row>"#,
    ] {
        let more = book(
            &[
                copy_source("A"),
                Tab {
                    rows: rows.into(),
                    ..copy_source("B")
                },
            ],
            Some(&[]),
        );
        assert_eq!(
            refused(gate_scoped(&input, &more, &two_of_one)),
            [WORKSHEET_STYLE],
            "{rows}"
        );
    }

    // A copy of a part the input lacks carries nothing: sheet2 is new (not
    // a copy); sheet3 copies it.
    let err = gate_scoped(&input, &three, &scope(&[(COPY3, COPY2)], &[COPY2, COPY3])).unwrap_err();
    let parts = err
        .with_as::<GateFailure, _>(|g| {
            g.introduced
                .iter()
                .map(|f| f.part.clone())
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert!(
        parts.len() == 4 && parts.iter().all(|p| p == COPY2 || p == COPY3),
        "{parts:?}"
    );

    // A cycle in copies ends.
    let cycle = scope(&[(COPY2, COPY3), (COPY3, COPY2)], &[COPY2]);
    assert_eq!(refused(gate_scoped(&input, &copied, &cycle)), both);

    // Part names compare as part names.
    let cased = scope(
        &[("/XL/worksheets/Sheet2.xml", "/xl/Worksheets/sheet1.XML")],
        &[COPY2],
    );
    gate_scoped(&input, &copied, &cased).unwrap();
}

// A conditional format rule's dxfId names an entry of the styles part's
// dxfs list: one at or past its end, or one that is not an index, is a
// WORKSHEET_DXF finding keyed by the value, so the gate refuses a rule the
// plan wrote that names a missing entry and never a dangling dxfId the
// input already had (contract section 10).

const DXF: &str = "<dxf><font><b/></font></dxf>";

/// dxf_book is a workbook whose dxfs list holds dxfs and whose one sheet
/// has the conditional formats tail.
fn dxf_book(dxfs: &[&str], tail: &str) -> Vec<u8> {
    book(
        &[Tab {
            name: "A",
            rows: ONE.into(),
            tail: tail.into(),
            ..Tab::default()
        }],
        Some(dxfs),
    )
}

/// cf is a conditionalFormatting element on A1 for each id, with one rule
/// naming it (none when it is "").
fn cf(ids: &[&str]) -> String {
    let mut out = String::new();
    for (i, id) in ids.iter().enumerate() {
        let attr = if id.is_empty() {
            String::new()
        } else {
            format!(r#" dxfId="{id}""#)
        };
        out += &format!(
            r#"<conditionalFormatting sqref="A1"><cfRule type="cellIs"{attr} priority="{}" operator="greaterThan"><formula>0</formula></cfRule></conditionalFormatting>"#,
            i + 1
        );
    }
    out
}

#[test]
fn dxf_range() {
    let filter = |x: &str| {
        format!(r#"<autoFilter ref="A1"><filterColumn colId="0">{x}</filterColumn></autoFilter>"#)
    };
    let view = filter(r#"<colorFilter dxfId="7"/>"#);
    // Which entry an id past an AlternateContent whose branches differ
    // names is not derived: no finding.
    let ambiguous = format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice Requires="x14">{DXF}{DXF}</mc:Choice><mc:Fallback>{DXF}</mc:Fallback></mc:AlternateContent>"#
    );
    let cases: &[(&str, &[&str], String, &[&str])] = &[
        ("in range", &[DXF], cf(&["0"]), &[]),
        ("no dxfId", &[DXF], cf(&[""]), &[]),
        ("one past the end", &[DXF], cf(&["1"]), &["1"]),
        ("empty dxfs", &[], cf(&["0"]), &["0"]),
        ("not an index", &[DXF], cf(&["x"]), &["x"]),
        ("two dangling", &[DXF], cf(&["0", "4", "4"]), &["4"]),
        // Every ST_DxfId attribute of a worksheet, not only a rule's: a
        // color filter and a sort condition, top-level, in a filter, and in
        // a custom view's filter.
        ("color filter past the end", &[DXF], filter(r#"<colorFilter dxfId="3"/>"#), &["3"]),
        ("color filter in range", &[DXF], filter(r#"<colorFilter dxfId="0"/>"#), &[]),
        ("color filter without dxfId", &[DXF], filter("<colorFilter/>"), &[]),
        (
            "sort condition past the end",
            &[DXF],
            r#"<sortState ref="A1"><sortCondition ref="A1" sortBy="cellColor" dxfId="2"/></sortState>"#.into(),
            &["2"],
        ),
        (
            "filter's sort condition not an index",
            &[DXF],
            r#"<autoFilter ref="A1"><sortState ref="A1"><sortCondition ref="A1" sortBy="fontColor" dxfId="y"/></sortState></autoFilter>"#.into(),
            &["y"],
        ),
        (
            "custom view's color filter",
            &[DXF],
            format!(r#"<customSheetViews><customSheetView guid="{{00000000-0000-0000-0000-000000000001}}">{view}</customSheetView></customSheetViews>"#),
            &["7"],
        ),
        ("ambiguous dxfs", &[&ambiguous], cf(&["5"]), &[]),
    ];
    for (name, dxfs, tail, want) in cases {
        let f = check(&dxf_book(dxfs, tail));
        let got: Vec<Finding> = f
            .kinds()
            .into_iter()
            .filter(|k| k.kind == WORKSHEET_DXF)
            .collect();
        let want: Vec<Finding> = want
            .iter()
            .map(|key| finding(WORKSHEET_DXF, COPY1, key))
            .collect();
        assert_eq!(got, want, "{name}: {}", f.dump());
    }
    // The second "4" is a second occurrence.
    let f = check(&dxf_book(&[DXF], &cf(&["0", "4", "4"])));
    assert_eq!(f.count(&finding(WORKSHEET_DXF, COPY1, "4")), 2);
}

/// With no styles part there is no dxfs entry, so every dxfId dangles.
#[test]
fn dxf_range_no_styles() {
    let f = check(&book(
        &[Tab {
            name: "A",
            rows: ONE.into(),
            tail: cf(&["0"]),
            ..Tab::default()
        }],
        None,
    ));
    assert!(f.has(&finding(WORKSHEET_DXF, COPY1, "0")), "{}", f.dump());
}

/// The scoped gate refuses an output whose rules name a missing dxfs entry
/// the input's rules did not, and passes an input's own dangling dxfId
/// through any edit.
#[test]
fn gate_dxf() {
    let sheet = scope(&[], &[COPY1]);
    let input = dxf_book(&[DXF], &cf(&["3"]));
    let cases: &[(&str, &[&str], &[&str], bool)] = &[
        (
            "input's dangling rule kept, a good rule added",
            &[DXF],
            &["3", "0"],
            false,
        ),
        ("input's dangling rule removed", &[DXF], &["0"], false),
        ("an entry appended", &[DXF, DXF], &["3", "1"], false),
        ("a rule naming a missing entry", &[DXF], &["3", "1"], true),
        (
            "a second rule naming the input's missing entry",
            &[DXF],
            &["3", "3"],
            true,
        ),
        (
            "a rule changed to a missing entry",
            &[DXF],
            &["3", "7"],
            true,
        ),
    ];
    for (name, dxfs, ids, refuse) in cases {
        let res = gate_scoped(&input, &dxf_book(dxfs, &cf(ids)), &sheet);
        if *refuse {
            assert_eq!(refused(res), [WORKSHEET_DXF], "{name}");
        } else {
            assert!(res.is_ok(), "{name}: {res:?}");
        }
    }
    // Out of scope, the sheet is not read: its dangling dxfId is no finding
    // of the scoped check.
    assert!(
        !check_scoped(&dxf_book(&[DXF], &cf(&["9"])), &Scope::default()).has_kind(WORKSHEET_DXF)
    );
}

/// A rule in the extension list (x14, its format inline as x14:dxf) is not
/// read: no finding whatever it holds.
#[test]
fn dxf_range_x14() {
    let end = r#"<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:cfRule type="cellIs" dxfId="9" priority="1" operator="greaterThan" id="{00000000-0000-0000-0000-000000000001}"><xm:f>0</xm:f></x14:cfRule><xm:sqref>A1</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>"#;
    let f = check(&book(
        &[Tab {
            name: "A",
            rows: ONE.into(),
            end: end.into(),
            ..Tab::default()
        }],
        Some(&[]),
    ));
    assert!(!f.has_kind(WORKSHEET_DXF), "{}", f.dump());
}

/// The attributes the worksheet scan checks (sml::is_dxf_attr) include
/// every one the pinned schema types ST_DxfId under CT_Worksheet (a
/// conditional format rule's, a color filter's, a sort condition's dxfId),
/// derived here from the generated table, not listed by hand.
#[test]
fn worksheet_dxf_attrs() {
    let mut got: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut seen = HashSet::new();
    let mut queue = VecDeque::from([("worksheet", "x:CT_Worksheet")]);
    while let Some((local, ctype)) = queue.pop_front() {
        let Some(m) = ooxml_schema::content_model(ctype) else {
            continue;
        };
        for a in m
            .attrs
            .iter()
            .filter(|a| a.type_ == "x:ST_DxfId" && a.prefix.is_empty())
        {
            let attrs = got.entry(local).or_default();
            if !attrs.contains(&a.local) {
                attrs.push(a.local);
            }
        }
        for p in m
            .children
            .iter()
            .filter(|p| p.prefix == "x" && !p.type_.is_empty())
        {
            if seen.insert((p.local, p.type_)) {
                queue.push_back((p.local, p.type_));
            }
        }
    }
    let want = BTreeMap::from(
        ["cfRule", "colorFilter", "sortCondition"].map(|elem| (elem, vec!["dxfId"])),
    );
    assert_eq!(got, want);
    for elem in want.keys() {
        assert!(
            xlsx_sml::is_dxf_attr(elem, "dxfId"),
            "the worksheet scan would not check {elem}"
        );
    }
}
