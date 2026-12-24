use crate::*;

const PREFIXES: [&str; 8] = ["p", "a", "w", "x", "s", "r", "xml", "v"];

fn resolves(typ: &str) -> bool {
    typ.starts_with("xsd:") || simple_type(typ).is_some()
}

/// Every lookup is a binary search.
#[test]
fn tables_are_sorted() {
    fn sorted<T>(t: &[(&str, T)]) -> bool {
        t.is_sorted_by(|a, b| a.0 < b.0)
    }
    for p in PREFIXES {
        let (types, attrs, simple) = tables(p);
        assert!(
            sorted(types)
                && sorted(attrs)
                && sorted(simple)
                && attrs.iter().all(|(_, a)| sorted(a)),
            "{p}"
        );
    }
    assert!(
        [
            WML_ROOTS,
            SML_ROOTS,
            V_ROOTS,
            WML_UNTABULATED,
            SML_UNTABULATED
        ]
        .iter()
        .all(|t| sorted(t))
    );
    assert!(sorted(WML_MODELS) && sorted(SML_MODELS) && sorted(INT_RANGES));
}

/// Every tabulated name stays in its own vocabulary's table, and every
/// simple type an attribute names, and every union member, is tabulated or
/// an XSD built-in.
#[test]
fn tables_resolve() {
    for p in &PREFIXES[..5] {
        let (types, attrs, simple) = tables(p);
        let own = |name: &str| prefix(name) == *p;
        for (name, _) in types {
            assert!(
                own(name) && slots(name).is_some(),
                "{name} in the {p} table"
            );
        }
        for (ct, attrs) in attrs {
            assert!(own(ct), "{ct} in the {p} table");
            for (a, typ) in *attrs {
                assert!(resolves(typ), "{ct}@{a}: {typ}");
            }
        }
        for (name, st) in simple {
            assert!(
                own(name)
                    && st.union.iter().all(|m| resolves(m))
                    && (st.list.is_empty() || resolves(st.list)),
                "{name}"
            );
        }
    }
    for (ct, _) in WML_UNTABULATED.iter().chain(SML_UNTABULATED) {
        assert!(
            slots(ct).is_none(),
            "{ct} is both tabulated and untabulated"
        );
    }
}

/// Every tabulated pattern is one pattern_matches reads.
#[test]
fn patterns_compile() {
    for p in PREFIXES {
        for (name, st) in tables(p).2 {
            assert!(
                st.patterns.iter().all(|p| pattern_matches(p, "").is_some()),
                "{name}: {:?}",
                st.patterns
            );
        }
    }
}

#[test]
fn pattern_language() {
    for (p, yes, no) in [
        ("[01]*", &["", "0110"][..], &["2", "0 ", "01\n"][..]),
        ("a|b?c", &["a", "c", "bc"], &["", "ab", "b", "acc"]),
        ("(a|bc)+x{2}", &["axx", "bcaxx"], &["xx", "ax", "axxx"]),
        ("a{2,}", &["aa", "aaaaa"], &["a", ""]),
        ("a{1,3}b", &["ab", "aaab"], &["b", "aaaab"]),
        ("(a*)*", &["", "aaa"], &["b", "é"]),
        ("[+-]?\\d+(\\.\\d+)?", &["5", "-1.50"], &["1.", "٣", "+"]),
    ] {
        assert!(
            yes.iter().all(|v| pattern_matches(p, v) == Some(true)),
            "{p}"
        );
        assert!(
            no.iter().all(|v| pattern_matches(p, v) == Some(false)),
            "{p}"
        );
    }
    for p in [
        "a.b", "[^a]", "(a", "a)", "\\w", "[a", "a{", "*", "^a$", "é",
    ] {
        assert_eq!(pattern_matches(p, "a"), None, "{p}");
    }
}

#[test]
fn wordprocessing_ml() {
    let order = child_order("w:CT_P").unwrap();
    assert_eq!(
        (order.len(), &order[0][..]),
        (2, &["w:pPr".to_string()][..])
    );
    assert!(order[1].iter().any(|n| n == "w:r"));
    let s = slots("w:CT_P").unwrap();
    assert!(s[1].multi && !s[0].multi);
    // The pinned transitional schema makes a run's properties
    // (EG_RPrBase) a repeated choice, so their order is free; the change
    // record comes after them.
    let s = slots("w:CT_RPr").unwrap();
    let (b, _) = find(s, "w", "b");
    let (sz, c) = find(s, "w", "sz");
    let (chg, _) = find(s, "w", "rPrChange");
    assert!(b >= 0 && sz == b && s[b as usize].multi && chg > b && c.type_ == "w:CT_HpsMeasure");
    // An extension's content follows its base type's.
    assert_eq!(
        child_type("w:CT_SdtBlock", "w:sdtContent"),
        Some("w:CT_SdtContentBlock")
    );
    // Elements of schemas that are not tabulated keep their prefix.
    let (k, c) = find(slots("w:CT_Body").unwrap(), "m", "oMath");
    assert!(k >= 0 && c.type_.is_empty());
    assert_eq!(find(s, "w", "nope"), (-1, Child::default()));
    assert!(untabulated("w:CT_Tbl").unwrap().contains("two positions"));
    assert_eq!(untabulated("w:CT_P"), None);
}

#[test]
fn spreadsheet_ml() {
    // The worksheet's head and tail elements are placed by this order.
    let order = child_order("x:CT_Worksheet").unwrap();
    let at = |name: &str| {
        order
            .iter()
            .position(|s| s.iter().any(|n| n == name))
            .unwrap()
    };
    let places = [
        "x:dimension",
        "x:cols",
        "x:sheetData",
        "x:mergeCells",
        "x:extLst",
    ]
    .map(at);
    assert!(
        places.is_sorted_by(|a, b| a < b) && places[4] == order.len() - 1,
        "{places:?}"
    );
    let s = slots("x:CT_Row").unwrap();
    let (k, c) = find(s, "x", "c");
    assert!(s[k as usize].multi && c.type_ == "x:CT_Cell");
    // The workbook's calcPr, which the recalculation policy ensures.
    assert_eq!(child_type("x:CT_Workbook", "x:calcPr"), Some("x:CT_CalcPr"));
    // Elements of schemas that are not tabulated keep their prefix.
    let (k, c) = find(slots("x:CT_ObjectAnchor").unwrap(), "xdr", "from");
    assert!(k >= 0 && c.type_.is_empty());

    let m = content_model("x:CT_Worksheet").unwrap();
    assert!(
        m.children
            .iter()
            .any(|p| p.local == "sheetData" && p.required && p.max == 1)
    );
    let r = ModelAttr {
        prefix: "",
        local: "r",
        type_: "x:ST_CellRef",
        required: false,
    };
    assert!(content_model("x:CT_Cell").unwrap().attrs.contains(&r));
    for (local, typ) in [
        ("worksheet", "x:CT_Worksheet"),
        ("workbook", "x:CT_Workbook"),
        ("sst", "x:CT_Sst"),
        ("styleSheet", "x:CT_Stylesheet"),
        ("calcChain", "x:CT_CalcChain"),
    ] {
        assert_eq!(root_type("x", local), Some(typ));
    }
    // The prefixes dispatch: a wml root is not an sml one.
    assert_eq!(root_type("x", "document"), None);
    assert!(content_model("x:CT_P").is_none() && untabulated("x:CT_Worksheet").is_none());
}

#[test]
fn content_models() {
    let m = content_model("w:CT_P").unwrap();
    let p = m
        .children
        .iter()
        .find(|p| p.prefix == "w" && p.local == "pPr")
        .unwrap();
    assert!(p.max == 1 && p.type_ == "w:CT_PPr" && p.rank != NO_RANK);
    // Untabulated as slots.
    assert!(
        content_model("w:CT_Tbl")
            .unwrap()
            .children
            .iter()
            .any(|p| p.local == "tblGrid" && p.required)
    );
    let val = ModelAttr {
        prefix: "w",
        local: "val",
        type_: "w:ST_Jc",
        required: true,
    };
    assert!(content_model("w:CT_Jc").unwrap().attrs.contains(&val));
    let space = ModelAttr {
        prefix: "xml",
        local: "space",
        type_: "xml:space",
        required: false,
    };
    assert!(content_model("w:CT_Text").unwrap().attrs.contains(&space));
    assert_eq!(root_type("w", "document"), Some("w:CT_Document"));
    assert!(simple_type("r:ST_RelationshipId").is_some() && simple_type("xml:space").is_some());
    assert!(check_value("xml:space", "keep").is_err());
}

/// Shape's full order, PageSheet's leading interleaved Cell/Trigger slot
/// then Section, and the PageContents, Section and Text orders.
#[test]
fn visio_child_order() {
    let shape: &[&[&str]] = &[
        &["v:Cell"],
        &["v:Section"],
        &["v:Text"],
        &["v:ForeignData"],
        &["v:Data1", "v:Data2", "v:Data3"],
        &["v:Shapes"],
    ];
    assert_eq!(child_order("v:Shape").unwrap(), shape);
    let page_sheet: &[&[&str]] = &[&["v:Cell", "v:Trigger"], &["v:Section"]];
    assert_eq!(child_order("v:PageSheet").unwrap()[..2], *page_sheet);
    for (ctype, want) in [
        ("v:PageContents", &[&["v:Shapes"][..], &["v:Connects"]][..]),
        ("v:Section", &[&["v:Cell"], &["v:Row"]]),
        ("v:Text", &[&["v:cp", "v:pp", "v:tp", "v:fld"]]),
    ] {
        assert_eq!(child_order(ctype).unwrap(), want, "{ctype}");
    }
    assert_eq!(child_order("v:Nope"), None);
}

/// The 12 roots, and child_type as v:<child>.
#[test]
fn visio_roots_and_types() {
    assert_eq!(child_type("v:Shape", "Shapes"), Some("v:Shapes"));
    assert_eq!(child_type("w:CT_P", "r"), None);
    let roots = [
        "VisioDocument",
        "SolutionXML",
        "Masters",
        "MasterContents",
        "Pages",
        "PageContents",
        "Windows",
        "Solutions",
        "DataConnections",
        "DataRecordSets",
        "Validation",
        "Extensions",
    ];
    for r in roots {
        assert_eq!(root_type("v", r), Some(format!("v:{r}").as_str()));
    }
}

#[test]
fn check_attrs() {
    for (ctype, attr, v, why) in [
        ("a:CT_PresetGeometry2D", "prst", "roundRect", ""),
        (
            "a:CT_PresetGeometry2D",
            "prst",
            "notAShape",
            "want one of line, lineInv",
        ),
        ("a:CT_LineProperties", "w", "20116801", "from 0 to 20116800"),
        ("w:CT_Jc", "val", "center", ""),
        ("w:CT_Jc", "val", "middle", "want one of start"),
        ("w:CT_OnOff", "val", "true", ""),
        ("w:CT_OnOff", "val", "on", ""),
        ("w:CT_OnOff", "val", "yes", "; or "),
        ("w:CT_Color", "val", "auto", ""),
        ("w:CT_Color", "val", "FF0000", ""),
        ("w:CT_Color", "val", "red", "want one of auto"),
        ("w:CT_HpsMeasure", "val", "24", ""),
        ("x:CT_Cell", "t", "inlineStr", ""),
        ("x:CT_Cell", "t", "string", "want one of b"),
        // A list type: each whitespace-separated item is checked.
        ("x:CT_Selection", "sqref", "A1 B2:C3", ""),
        ("x:CT_Selection", "sqref", "", ""),
        // An anonymous union member: 0 to 180, or 255.
        ("x:CT_CellAlignment", "textRotation", "90", ""),
        ("x:CT_CellAlignment", "textRotation", "255", ""),
        (
            "x:CT_CellAlignment",
            "textRotation",
            "200",
            "at most 180; or want one of 255",
        ),
        ("x:CT_Row", "r", "-1", "from 0 to 4294967295"),
    ] {
        match check_attr(ctype, attr, v) {
            Ok(()) => assert!(why.is_empty(), "{ctype}@{attr}={v} accepted"),
            Err(e) => assert!(
                !why.is_empty() && e.is(&err_schema()) && e.to_string().contains(why),
                "{ctype}@{attr}={v}: {e}"
            ),
        }
    }
    let e = check_attr("w:CT_Jc", "nope", "x").unwrap_err();
    assert!(!e.is(&err_schema()));
    assert_eq!(e.to_string(), "schema: w:CT_Jc@nope is not tabulated");
    assert_eq!(
        enum_("a:ST_TextAnchoringType"),
        ["t", "ctr", "b", "just", "dist"]
    );
    assert_eq!(simple_type("x:ST_Sqref").unwrap().list, "x:ST_Ref");
}

/// The form results show an enumerated value in (cli::snake) names one
/// stored value: in every enumeration of the tables no two values have the
/// same, and none is how another value is stored.
#[test]
fn tokens_are_one_to_one() {
    let mut twice = Vec::new();
    let mut checked = 0;
    for table in [
        PML_SIMPLE,
        DML_SIMPLE,
        WML_SIMPLE,
        SML_SIMPLE,
        SHARED_SIMPLE,
    ] {
        for (name, simple) in table {
            checked += usize::from(!simple.enum_.is_empty());
            for v in simple.enum_ {
                let shown = cli::snake(v);
                let named = |s: &str| cli::token(s, simple.enum_) == Some(*v);
                if !named(&shown) || !named(v) {
                    twice.push(format!("{name}: {v}"));
                }
            }
        }
    }
    assert!(checked > 100, "{checked}");
    assert!(twice.is_empty(), "{twice:?}");
}
