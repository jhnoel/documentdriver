use crate::build_test::*;
use crate::*;

#[test]
fn clean_workbook() {
    let f = base_parts().check();
    assert!(f.empty(), "{}{:?}", f.dump(), f.instances());
    assert!(
        !f.notes().is_empty(),
        "no pending note for the formula lexer"
    );
    let g = base_parts().with_table("").check();
    assert!(g.empty(), "{}{:?}", g.dump(), g.instances());
}

#[test]
fn kinds_found() {
    let rows = |r: &str| base_parts().set(SHEET1, sheet(r, ""));
    let row1 = |cells: &str| rows(&format!(r#"<row r="1">{cells}</row>"#));
    let tail = |x: &str| {
        base_parts().set(
            SHEET1,
            sheet(
                r#"<row r="1"><c r="A1"/><c r="B1"/></row><row r="2"><c r="A2"/><c r="B2"/></row>"#,
                x,
            ),
        )
    };
    let whole = |children: &str| base_parts().set(SHEET1, worksheet(children));
    let data = r#"<sheet name="Data" sheetId="1" r:id="rId1"/>"#;
    let sh = |name: &str, id: &str, rid: &str| {
        base_parts().set(
            "xl/workbook.xml",
            workbook(&format!(
                r#"<sheets>{data}<sheet name="{name}" sheetId="{id}" r:id="{rid}"/></sheets>"#
            )),
        )
    };
    let names = |xml: &str| {
        base_parts().set(
            "xl/workbook.xml",
            workbook(&format!(
                r#"<sheets>{data}<sheet name="Two" sheetId="2" r:id="rId1"/></sheets>{xml}"#
            )),
        )
    };
    let name = |attrs: &str| {
        names(&format!(
            "<definedNames><definedName {attrs}>Data!$A$1</definedName></definedNames>"
        ))
    };
    let x = |n: usize| "x".repeat(n);
    let styles_type = override_(STYLES, "styles");
    let doc = |list: &[&str]| {
        let rels: Vec<_> = list
            .iter()
            .map(|target| {
                (
                    if *target == list[0] { "rId1" } else { "rId2" },
                    "officeDocument",
                    *target,
                )
            })
            .collect();
        base_parts().set("_rels/.rels", relationships(&rels))
    };
    let cases: Vec<(&str, Parts, &str)> = vec![
        ("row order", rows(r#"<row r="2"><c r="A2"/></row><row r="1"><c r="A1"/></row>"#), WORKSHEET_ROW_ORDER),
        ("row repeated", rows(r#"<row r="1"/><row r="1"/>"#), WORKSHEET_ROW_ORDER),
        ("cell order", row1(r#"<c r="B1"/><c r="A1"/>"#), WORKSHEET_CELL_ORDER),
        ("cell row", row1(r#"<c r="A2"/>"#), WORKSHEET_CELL_ROW),
        ("cell ref", row1(r#"<c r="1A"/>"#), WORKSHEET_CELL_REF),
        ("cell type", row1(r#"<c r="A1" t="q"><v>1</v></c>"#), WORKSHEET_CELL_TYPE),
        ("style range", row1(r#"<c r="A1" s="2"/>"#), WORKSHEET_STYLE),
        ("row style range", rows(r#"<row r="1" s="9" customFormat="1"/>"#), WORKSHEET_STYLE),
        ("sst range", row1(r#"<c r="A1" t="s"><v>2</v></c>"#), WORKSHEET_SST),
        ("row limit", rows(r#"<row r="1048577"/>"#), LIMIT_ROW),
        ("column limit", row1(r#"<c r="XFE1"/>"#), LIMIT_COLUMN),
        ("cell text limit", row1(&format!(r#"<c r="A1" t="inlineStr"><is><t>{}</t></is></c>"#, x(32768))), LIMIT_CELL_TEXT),
        ("cell text limit v", row1(&format!(r#"<c r="A1" t="str"><v>{}</v></c>"#, x(32768))), LIMIT_CELL_TEXT),
        ("formula limit", row1(&format!(r#"<c r="A1"><f>{}1</f></c>"#, "1+".repeat(4097))), LIMIT_FORMULA),
        ("shared orphan", row1(r#"<c r="A1"><f t="shared" si="3"/></c>"#), WORKSHEET_SHARED_ORPH),
        (
            "shared two masters",
            row1(r#"<c r="A1"><f t="shared" ref="A1:A2" si="0">1+1</f></c><c r="B1"><f t="shared" ref="B1:B2" si="0">1+1</f></c>"#),
            WORKSHEET_SHARED_DUP,
        ),
        ("array ref", row1(r#"<c r="C1"><f t="array" ref="A1:B2">1</f></c>"#), WORKSHEET_ARRAY_REF),
        ("merge overlap", tail(r#"<mergeCells count="2"><mergeCell ref="A1:B2"/><mergeCell ref="B2:C3"/></mergeCells>"#), WORKSHEET_MERGE_OVER),
        ("merge ref", tail(r#"<mergeCells count="1"><mergeCell ref="A1:Q"/></mergeCells>"#), WORKSHEET_MERGE_REF),
        ("empty mergeCells", tail(r#"<mergeCells count="0"/>"#), WORKSHEET_EMPTY),
        ("empty cols", whole("<cols/><sheetData/>"), WORKSHEET_EMPTY),
        ("cols overlap", whole(r#"<cols><col min="1" max="3"/><col min="2" max="4"/></cols><sheetData/>"#), WORKSHEET_COLS),
        ("head order", whole(r#"<sheetData/><cols><col min="1" max="1"/></cols>"#), WORKSHEET_CHILD_ORDER),
        ("child count", whole("<sheetData/><sheetData/>"), WORKSHEET_CHILD_COUNT),
        ("dimension", whole(r#"<dimension ref="A1:"/><sheetData/>"#), WORKSHEET_DIMENSION),
        ("root", base_parts().set(SHEET1, format!("{HDR}<other {XMLNS}/>")), WORKSHEET_ROOT),
        ("malformed sheet", base_parts().set(SHEET1, "<worksheet><sheetData></worksheet>"), XML_MALFORMED),
        (
            "table header",
            base_parts().with_table("").set(SST, sst(r#"count="2" uniqueCount="2""#, "<si><t>Name</t></si><si><t>Other</t></si>")),
            TABLE_HEADER_MISMATCH,
        ),
        ("table header cell missing", base_parts().with_table("").edit(SHEET1, r#"<c r="B1" t="s"><v>1</v></c>"#, ""), TABLE_HEADER_MISSING),
        ("table headerRowCount", base_parts().with_table(r#"headerRowCount="2""#), TABLE_HEADER_ROWS),
        ("table columns", base_parts().with_table("").edit(TABLE1, r#"ref="A1:B2""#, r#"ref="A1:C2""#), TABLE_COLUMN_COUNT),
        ("sheet name dup", sh("data", "2", "rId1"), SHEET_NAME_DUPLICATE),
        ("sheet name char", sh("a:b", "2", "rId1"), SHEET_NAME_INVALID),
        ("sheet name long", sh(&x(32), "2", "rId1"), LIMIT_SHEET_NAME),
        ("sheet name history", sh("History", "2", "rId1"), SHEET_NAME_HISTORY),
        ("sheet name apostrophe", sh("'x", "2", "rId1"), SHEET_NAME_APOSTROPHE),
        ("sheet id dup", sh("Two", "1", "rId1"), SHEET_ID_DUPLICATE),
        ("sheet rid dup", sh("Two", "2", "rId1"), SHEET_RID_DUPLICATE),
        ("sheet rid unresolved", sh("Two", "2", "rId9"), SHEET_RID_UNRESOLVED),
        (
            "no visible",
            base_parts().set("xl/workbook.xml", workbook(r#"<sheets><sheet name="Data" sheetId="1" state="hidden" r:id="rId1"/></sheets>"#)),
            WORKBOOK_NO_VISIBLE,
        ),
        ("no sheets", base_parts().set("xl/workbook.xml", workbook("<sheets></sheets>")), WORKBOOK_NO_SHEETS),
        (
            "name dup",
            names(r#"<definedNames><definedName name="Foo">Data!$A$1</definedName><definedName name="FOO">Data!$A$2</definedName></definedNames>"#),
            NAME_DUPLICATE,
        ),
        ("name ref shaped", name(r#"name="TAX2023""#), NAME_REF_SHAPED),
        ("name r1c1", name(r#"name="R1C1""#), NAME_REF_SHAPED),
        ("name invalid", name(r#"name="a b""#), NAME_INVALID),
        ("name local sheet", name(r#"name="a" localSheetId="7""#), NAME_LOCAL_SHEET),
        ("names empty", names("<definedNames/>"), NAME_EMPTY_CONTAINER),
        (
            "styles range",
            base_parts().edit(
                STYLES,
                r#"fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>"#,
                r#"fontId="5" fillId="0" borderId="0" xfId="0"/></cellXfs>"#,
            ),
            STYLES_RANGE,
        ),
        ("styles numFmt", base_parts().edit(STYLES, r#"numFmtId="14""#, r#"numFmtId="170""#), STYLES_RANGE),
        ("styles count", base_parts().edit(STYLES, r#"<cellXfs count="2">"#, r#"<cellXfs count="7">"#), STYLES_COUNT),
        ("sst unique", base_parts().edit(SST, r#"uniqueCount="2""#, r#"uniqueCount="9""#), SST_UNIQUE_COUNT),
        ("sst item limit", base_parts().set(SST, sst(r#"uniqueCount="1""#, &format!("<si><t>{}</t></si>", x(32768)))), LIMIT_SST_ITEM_LEN),
        ("missing part", base_parts().set(SST, ""), PACKAGE_PART_MISSING),
        (
            "no content type",
            base_parts().edit(TYPES, &styles_type, "").edit(TYPES, r#"<Default Extension="xml" ContentType="application/xml"/>"#, ""),
            PACKAGE_NO_TYPE,
        ),
        ("styles type default", base_parts().edit(TYPES, &styles_type, ""), PACKAGE_TYPE_MISMATCH),
        ("content type mismatch", base_parts().edit(TYPES, "spreadsheetml.styles+xml", "spreadsheetml.sharedStrings+xml"), PACKAGE_TYPE_MISMATCH),
        ("calcChain without rel", base_parts().set("xl/calcChain.xml", format!("{HDR}<calcChain {XMLNS}/>")), PACKAGE_CALC_CHAIN),
        ("no workbook", doc(&[]), PACKAGE_NO_WORKBOOK),
        ("two workbooks", doc(&["xl/gone.xml", "xl/workbook.xml"]), PACKAGE_NO_WORKBOOK),
        ("workbook target missing", doc(&["xl/gone.xml"]), PACKAGE_PART_MISSING),
        ("workbook root", base_parts().set("xl/workbook.xml", format!("{HDR}<styleSheet {XMLNS}/>")), WORKBOOK_ROOT),
        ("workbook malformed", base_parts().set("xl/workbook.xml", "<workbook>"), XML_MALFORMED),
    ];
    for (name, parts, want) in cases {
        let f = parts.check();
        assert!(
            f.has_kind(want),
            "{name}: want {want}, got:\n{}{:?}",
            f.dump(),
            f.instances()
        );
    }
}

/// A case's fault does not drag in unrelated kinds.
#[test]
fn only_what_was_broken() {
    let f = base_parts()
        .set(SHEET1, sheet(r#"<row r="2"/><row r="1"/>"#, ""))
        .check();
    assert_eq!(
        f.dump(),
        "worksheet.row-order in /xl/worksheets/sheet1.xml x1\n"
    );
}

#[test]
fn not_a_zip() {
    let mut empty = b"PK\x05\x06".to_vec();
    empty.extend([0; 18]);
    for input in [&b""[..], b"not a zip", &empty] {
        let f = check(input);
        assert!(
            f.has_kind(PACKAGE_UNREADABLE) || f.has_kind(PACKAGE_NO_WORKBOOK),
            "{input:?}: {}",
            f.dump()
        );
    }
}

/// A malformed part is a finding or a note; the rest of the workbook is
/// still checked and nothing fails for the whole workbook.
#[test]
fn defects() {
    let two = r#"<sheets><sheet name="Data" sheetId="1" r:id="rId1"/><sheet name="Two" sheetId="2" r:id="rId4"/></sheets>"#;
    let rel = format!(
        r#"<Relationship Id="rId4" Type="{REL_NS}worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#
    );
    let f = base_parts()
        .set("xl/workbook.xml", workbook(two))
        .edit("xl/_rels/workbook.xml.rels", "</Relationships>", &rel)
        .set(
            "xl/worksheets/sheet2.xml",
            r#"<worksheet><sheetData><row r="1"><c r="A1"></row></sheetData></worksheet>"#,
        )
        .edit(
            TYPES,
            "</Types>",
            &(override_("xl/worksheets/sheet2.xml", "worksheet") + "</Types>"),
        )
        .set(SHEET1, sheet(r#"<row r="2"/><row r="1"/>"#, ""))
        .check();
    assert!(
        f.has(&finding(XML_MALFORMED, "/xl/worksheets/sheet2.xml", "")),
        "malformed sheet not found:\n{}",
        f.dump()
    );
    assert!(
        f.has_kind(WORKSHEET_ROW_ORDER),
        "the other sheet was not checked:\n{}",
        f.dump()
    );
    for (name, bad) in [(STYLES, "<styleSheet"), (SST, "<sst><si>")] {
        let f = base_parts().set(name, bad).check();
        assert!(f.has_kind(XML_MALFORMED), "{name}: {}", f.dump());
    }
}

#[test]
fn introduced_findings() {
    let rows = |r: &str| base_parts().set(SHEET1, sheet(r, ""));
    let before = rows(r#"<row r="2"/><row r="1"/>"#);
    // The same fault moved: not introduced.
    let moved = rows(r#"<row r="5"/><row r="1"/>"#);
    assert_eq!(introduced(&before.check(), &moved.check()), []);
    // A second instance is introduced.
    let worse = rows(r#"<row r="2"/><row r="1"/><row r="1"/>"#);
    let got = introduced(&before.check(), &worse.check());
    assert_eq!(
        got.iter().map(|f| f.kind.as_ref()).collect::<Vec<&str>>(),
        [WORKSHEET_ROW_ORDER]
    );
    // A clean input and a clean output: no gate.
    let (clean, broken) = (base_parts().zip(), before.zip());
    gate(&clean, &clean).unwrap();
    let err = gate(&clean, &broken).unwrap_err();
    assert!(err.to_string().contains("row 1 follows row 2"), "{err}");
    assert_eq!(refused(Err::<(), _>(err)).len(), 1);
    // An existing fault never blocks, and fixing it passes.
    gate(&broken, &broken).unwrap();
    gate(&broken, &clean).unwrap();
}

#[test]
fn ref_helpers() {
    assert_eq!(parse_cell("AB12"), Some((28, 12)));
    // A surrogate pair is one char but two UTF-16 units.
    let got = xlsx_sml::unescape_x("_xD83D__xDE00_");
    assert_eq!((got.as_ref(), got.encode_utf16().count()), ("\u{1F600}", 2));
}

/// A header that is a number, has a newline or has rich-text runs matches
/// the column name as Excel writes it.
#[test]
fn header_forms() {
    let rows = r#"<row r="1"><c r="A1"><v>2020</v></c><c r="B1" t="inlineStr"><is><r><t>Line</t></r><r><t>&#10;two</t></r></is></c></row><row r="2"><c r="A2"/><c r="B2"/></row>"#;
    let f = base_parts()
        .with_table("")
        .set(
            SHEET1,
            sheet(
                rows,
                r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts>"#,
            ),
        )
        .edit(TABLE1, r#"name="Name""#, r#"name="2020""#)
        .edit(TABLE1, r#"name="Value""#, r#"name="Line_x000a_two""#)
        .check();
    assert!(f.empty(), "{}{:?}", f.dump(), f.instances());
}

#[test]
fn strict_is_not_checked() {
    let f = base_parts()
        .set(
            "xl/workbook.xml",
            format!(r#"{HDR}<workbook xmlns="http://purl.oclc.org/ooxml/spreadsheetml/main"/>"#),
        )
        .check();
    assert_eq!(f.dump(), "package.strict in /xl/workbook.xml x1\n");
}

/// An empty worksheet container is a worksheet.empty-container finding only
/// when the pinned schema requires a child in it (minOccurs of at least 1).
/// tableParts, rowBreaks and colBreaks allow none (CT_TableParts,
/// CT_PageBreak, the same in Transitional and Strict sml.xsd); mergeCells,
/// cols and hyperlinks require one.
#[test]
fn empty_containers() {
    for (xml, want) in [
        (r#"<sheetData/><tableParts count="0"/>"#, false),
        (r#"<sheetData/><rowBreaks count="0"/>"#, false),
        ("<sheetData/><colBreaks/>", false),
        (r#"<sheetData/><mergeCells count="0"/>"#, true),
        ("<cols/><sheetData/>", true),
        ("<sheetData/><hyperlinks/>", true),
    ] {
        let f = base_parts().set(SHEET1, worksheet(xml)).check();
        assert_eq!(f.has_kind(WORKSHEET_EMPTY), want, "{xml}: {}", f.dump());
        assert!(want || f.empty(), "{xml}: {}", f.dump());
    }
}

/// The containers set is exactly the worksheet children whose complex type
/// in the generated sml table has a required child; it is never written by
/// hand. The members are listed here as a reading of sml.xsd (Transitional;
/// the Strict sml.xsd declares the same minOccurs for these sixteen types),
/// so a regenerated table that changes them fails here.
#[test]
fn containers_from_schema() {
    let mut got: Vec<&str> = CONTAINERS.iter().copied().collect();
    got.sort_unstable();
    let want = [
        "cellWatches",
        "cols",
        "conditionalFormatting",
        "controls",
        "customProperties",
        "customSheetViews",
        "dataValidations",
        "hyperlinks",
        "ignoredErrors",
        "mergeCells",
        "oleObjects",
        "protectedRanges",
        "scenarios",
        "sheetViews",
        "smartTags",
        "webPublishItems",
    ];
    assert_eq!(got, want);
}
