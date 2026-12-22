use crate::build_test::*;
use crate::*;

const LISTS: [(&str, &str); 8] = [
    (
        "numFmts",
        r#"<numFmt numFmtId="164" formatCode="0.0"/><numFmt numFmtId="165" formatCode="0.00"/>"#,
    ),
    ("fonts", "<font/><font><b/></font>"),
    ("fills", "<fill/><fill/>"),
    ("borders", "<border/><border/>"),
    ("cellStyleXfs", "<xf/><xf/>"),
    (
        "cellXfs",
        r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0"/>"#,
    ),
    (
        "cellStyles",
        r#"<cellStyle name="Normal" xfId="0" builtinId="0"/><cellStyle name="Other" xfId="1"/>"#,
    ),
    ("dxfs", "<dxf/><dxf/>"),
];

/// with_count is the base workbook with two entries in every list of its
/// styles part and the count attribute of the list name as count says ("-"
/// drops it).
fn with_count(name: &str, count: &str) -> Parts {
    let mut lists = String::new();
    for (list, body) in LISTS {
        lists += &match count {
            "-" if list == name => format!("<{list}>{body}</{list}>"),
            _ => format!(
                r#"<{list} count="{}">{body}</{list}>"#,
                if list == name { count } else { "2" }
            ),
        };
    }
    base_parts().set(
        STYLES,
        format!("{HDR}<styleSheet {XMLNS}>{lists}</styleSheet>"),
    )
}

/// A count attribute the input already had wrong (too low, too high) is not
/// introduced by an output that keeps it, nor by one that corrects it or
/// rewrites another list; a count the output gets wrong where the input had
/// it right (or missing) is. For every count-bearing list of the styles
/// part, the shared strings' uniqueCount and a table's tableColumns count,
/// through gate_scoped with the scope a cell write gives (no part: the
/// styles, workbook and shared strings are always checked) and with the
/// table in scope.
#[test]
fn gate_count_pre_existing() {
    let scope = Scope {
        parts: vec![format!("/{SHEET1}"), format!("/{TABLE1}")],
        ..Scope::default()
    };
    let sheet_scope = Scope {
        parts: vec![format!("/{SHEET1}")],
        ..Scope::default()
    };
    let gate =
        |input: &Parts, output: &Parts, s: &Scope| gate_scoped(&input.zip(), &output.zip(), s);
    let wrong = ["1", "3"];
    for (name, _) in LISTS {
        for wrong in wrong {
            let bad = with_count(name, wrong);
            assert!(
                bad.check().has_kind(STYLES_COUNT),
                "{name} count {wrong}: the fixture has no styles.count finding"
            );
            // Kept as it was (a write elsewhere), corrected (a write that
            // appends to the list sets the true count) or dropped: none is
            // introduced.
            for count in [wrong, "2", "-"] {
                let res = gate(&bad, &with_count(name, count), &sheet_scope);
                assert!(res.is_ok(), "{name} count {wrong}, output {count}: {res:?}");
            }
            // Introduced: right (or missing) in the input, wrong in the
            // output.
            for count in ["2", "-"] {
                let got = refused(gate(&with_count(name, count), &bad, &sheet_scope));
                assert!(
                    got.iter().any(|k| k == STYLES_COUNT),
                    "{name} count {count} -> {wrong}: {got:?}"
                );
            }
        }
    }
    let sst = |unique: &str| {
        base_parts().edit(
            SST,
            r#"uniqueCount="2""#,
            &format!(r#"uniqueCount="{unique}""#),
        )
    };
    let table = |count: &str| {
        base_parts().with_table("").edit(
            TABLE1,
            r#"<tableColumns count="2">"#,
            &format!(r#"<tableColumns count="{count}">"#),
        )
    };
    for wrong in wrong {
        gate(&sst(wrong), &sst(wrong), &sheet_scope).unwrap();
        assert!(
            refused(gate(&sst("2"), &sst(wrong), &sheet_scope))
                .iter()
                .any(|k| k == SST_UNIQUE_COUNT),
            "{wrong}"
        );
        gate(&table(wrong), &table(wrong), &scope).unwrap();
        assert!(
            refused(gate(&table("2"), &table(wrong), &scope))
                .iter()
                .any(|k| k == TABLE_COLUMN_COUNT),
            "{wrong}"
        );
    }
}

const XF: &str = r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#;

/// alt_xfs is a styles part whose cellXfs entry 1 is an mc:AlternateContent
/// (its entries are its Fallback's xf), with count attribute count; choice
/// is the Choice branch's members.
fn alt_xfs(count: &str, choice: &str) -> String {
    format!(
        r#"{HDR}<styleSheet {XMLNS} xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="{count}">{XF}<mc:AlternateContent><mc:Choice Requires="hs">{choice}</mc:Choice><mc:Fallback><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0"/></mc:Fallback></mc:AlternateContent>{XF}</cellXfs></styleSheet>"#
    )
}

/// An mc:AlternateContent in a style list is the entries of its Fallback for
/// the count and for the cells' style indexes, so a count that counts it
/// once is right, one that leaves it out (what an append that counted plain
/// xfs only wrote) is a finding, and a cell's s of the last entry is in
/// range. When the branches hold different numbers of entries the list's
/// count and the indexes into it are not judged. Its Fallback xf's ids are
/// checked like any xf's.
#[test]
fn styles_alternate_content_count() {
    let with_cell = |styles: String| {
        base_parts().set(STYLES, styles).set(
            SHEET1,
            sheet(r#"<row r="1"><c r="A1" s="2"><v>1</v></c></row>"#, ""),
        )
    };
    let f = with_cell(alt_xfs("3", XF)).check();
    assert!(
        f.empty(),
        "count 3 with an AlternateContent entry: {}",
        f.dump()
    );
    let f = with_cell(alt_xfs("2", XF)).check();
    assert!(
        f.has(&finding(STYLES_COUNT, "/xl/styles.xml", "cellXfs")),
        "count 2 with three entries: {}",
        f.dump()
    );
    assert!(
        !f.has_kind(WORKSHEET_STYLE),
        "s=2 is entry 2 of three: {}",
        f.dump()
    );
    let f = with_cell(alt_xfs("2", &XF.repeat(2))).check();
    assert!(
        f.empty(),
        "branches of 2 and 1 entries are not judged: {}",
        f.dump()
    );
    let bad = with_cell(alt_xfs("3", XF)).edit(
        STYLES,
        r#"<mc:Fallback><xf numFmtId="14" fontId="0""#,
        r#"<mc:Fallback><xf numFmtId="14" fontId="7""#,
    );
    let f = bad.check();
    assert!(
        f.has(&finding(STYLES_RANGE, "/xl/styles.xml", "fontId")),
        "a Fallback xf naming font 7 of 1: {}",
        f.dump()
    );
}

/// The styles.count and styles.empty details state what is counted, the
/// list's entries (an mc:AlternateContent is its Fallback's entries), not
/// its child elements. Rows: a cellXfs of three entries, one of them an
/// AlternateContent (four child elements, counting its branches' members),
/// with count 2; an empty fonts list.
#[test]
fn styles_count_message() {
    let detail = |p: &Parts, kind: &str| {
        let f = p.check();
        f.instances()
            .into_iter()
            .find(|i| i.finding.kind == kind)
            .map(|i| i.detail)
            .unwrap_or_else(|| f.dump())
    };
    let p = base_parts().set(STYLES, alt_xfs("2", XF));
    assert_eq!(detail(&p, STYLES_COUNT), "cellXfs count 2, 3 entries");
    let p = base_parts().set(STYLES, alt_xfs("3", XF)).edit(
        STYLES,
        r#"<fonts count="1"><font/></fonts>"#,
        r#"<fonts count="0"></fonts>"#,
    );
    assert_eq!(detail(&p, STYLES_EMPTY), "fonts has no entries");
}
