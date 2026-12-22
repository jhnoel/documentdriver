use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;

/// SheetEntry is one <sheet> of a workbook's <sheets>, in tab order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetEntry {
    /// Pos is the 0-based position in <sheets>, which a defined name's
    /// localSheetId refers to.
    pub pos: i64,
    /// Name is sheet@name as stored; State is sheet@state ("visible" when
    /// absent).
    pub name: String,
    pub state: String,
    /// SheetID is sheet@sheetId (ParseIndex), 0 when absent or malformed.
    pub sheet_id: i64,
    /// RID is the r:id, found by namespace (Transitional or Strict), not
    /// by prefix; "" when absent.
    pub rid: String,
}

/// SheetEntries returns the <sheet> children of sheets (which may be nil)
/// in the namespace of sheets itself, in order.
pub fn sheet_entries(sheets: impl Into<Option<Node>>) -> Vec<SheetEntry> {
    let Some(sheets) = sheets.into() else {
        return Vec::new();
    };
    let ns = sheets.space();
    let mut out: Vec<SheetEntry> = Vec::new();
    for e in sheets.elements_seq().filter(|e| e.is(ns, "sheet")) {
        out.push(SheetEntry {
            pos: out.len() as i64,
            name: e.attr("name").unwrap_or_default().into_owned(),
            state: e
                .attr("state")
                .map_or_else(|| "visible".into(), |v| v.into_owned()),
            sheet_id: e.attr("sheetId").and_then(|v| parse_index(&v)).unwrap_or(0),
            rid: e
                .attr_ns(NS_REL, "id")
                .or_else(|| e.attr_ns(NS_REL_STRICT, "id"))
                .unwrap_or_default()
                .into_owned(),
        });
    }
    out
}

/// RelsByID maps rels' relationships by id, the first of a repeated id
/// winning (as opc.Rels.Get answers). Build it once per source part: a
/// Get per entry would walk every relationship each time. A nil rels gives
/// an empty map.
pub fn rels_by_id(rels: Option<&opc::Rels>) -> BTreeMap<String, opc::Relationship> {
    let mut m = BTreeMap::new();
    if let Some(rels) = rels {
        for r in rels.all() {
            m.entry(r.id.clone()).or_insert(r);
        }
    }
    m
}

/// SheetKind is what a <sheet> entry's relationship points at.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum SheetKind {
    #[default]
    KindMissing = 0,
    KindWorksheet = 1,
    KindChartsheet = 2,
    KindDialogsheet = 3,
    KindMacrosheet = 4,
    KindOther = 5,
}

/// ResolveSheet resolves entry e of the workbook whose relationships are
/// rels (the workbook part's) to its part and kind. byID, from RelsByID
/// over the same rels and built once, finds the relationship; rels only
/// resolves its target against the workbook part (TargetPart), never
/// looks one up. part is "" for KindMissing. problem says, in the read
/// notes' words, why the entry is KindMissing or KindOther ("" for the
/// four sheet kinds).
pub fn resolve_sheet(
    e: &SheetEntry,
    rels: Option<&opc::Rels>,
    by_id: &BTreeMap<String, opc::Relationship>,
    pkg: &opc::Package,
) -> (String, SheetKind, String) {
    let missing = |problem: &str| (String::new(), SheetKind::KindMissing, problem.to_string());
    let (Some(r), Some(rels)) = (by_id.get(&e.rid), rels) else {
        return missing("the sheet has no relationship");
    };
    if r.external() {
        return missing("the sheet's relationship is external");
    }
    let part = match rels.target_part(r) {
        Ok(part) if pkg.has(&part) => part,
        _ => return missing("the sheet's part is missing"),
    };
    for (rel, kind) in [
        (ooxml_ctypes::REL_WORKSHEET, SheetKind::KindWorksheet),
        (ooxml_ctypes::REL_CHARTSHEET, SheetKind::KindChartsheet),
        (ooxml_ctypes::REL_DIALOGSHEET, SheetKind::KindDialogsheet),
        (ooxml_ctypes::REL_XL_MACROSHEET, SheetKind::KindMacrosheet),
    ] {
        if ooxml_ctypes::is(&r.type_, rel) {
            return (part, kind, String::new());
        }
    }
    (
        part,
        SheetKind::KindOther,
        "the sheet's relationship is not a worksheet".to_string(),
    )
}

/// DefinedName is one <definedName> of a workbook.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefinedName {
    /// Name is definedName@name; Text the element's text (the formula).
    pub name: String,
    pub text: String,
    /// Local is localSheetId: -1 when absent (workbook scope), -2 when it
    /// is not the position of a sheet (not ParseIndex, or not below the
    /// sheet count): a scope that matches no sheet and not the workbook.
    pub local: i64,
    /// Hidden is definedName@hidden (IsTrue).
    pub hidden: bool,
}

/// DefinedNames returns the <definedName> children of el (which may be
/// nil) in the namespace of el itself, in order; nsheets is the number of
/// sheets, which bounds a valid localSheetId.
pub fn defined_names(el: impl Into<Option<Node>>, nsheets: i64) -> Vec<DefinedName> {
    let Some(el) = el.into() else {
        return Vec::new();
    };
    let ns = el.space();
    let mut out = Vec::new();
    for e in el.elements_seq().filter(|e| e.is(ns, "definedName")) {
        out.push(DefinedName {
            name: e.attr("name").unwrap_or_default().into_owned(),
            local: match e.attr("localSheetId") {
                None => -1,
                Some(v) => parse_index(&v).filter(|&id| id < nsheets).unwrap_or(-2),
            },
            text: e.text().into_owned(),
            hidden: e.attr("hidden").is_some_and(|v| is_true(&v)),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use opc::ZipMember;

    fn parse(s: &str) -> Node {
        ooxml_tree::parse(s.as_bytes()).unwrap().root().unwrap()
    }

    #[test]
    fn sheets_in_tab_order() {
        let root = parse(&format!(
            r#"<workbook xmlns="{NS_MAIN}" xmlns:r="{NS_REL}" xmlns:s="{NS_REL_STRICT}"><sheets><sheet name="A" sheetId="1" r:id="rId1"/><sheet name="B" sheetId="x" state="hidden" s:id="rId2"/><other name="C"/><sheet name="D"/></sheets></workbook>"#
        ));
        let entry = |pos, name: &str, state: &str, sheet_id, rid: &str| SheetEntry {
            pos,
            name: name.into(),
            state: state.into(),
            sheet_id,
            rid: rid.into(),
        };
        assert_eq!(
            sheet_entries(main_child(root, "sheets")),
            [
                entry(0, "A", "visible", 1, "rId1"),
                entry(1, "B", "hidden", 0, "rId2"),
                entry(2, "D", "visible", 0, "")
            ]
        );
        assert!(sheet_entries(None).is_empty());
    }

    /// book builds a package whose workbook relationships are rels (Id,
    /// Type, Target, TargetMode) and whose parts are parts.
    fn book(rels: &[[&str; 4]], parts: &[&str]) -> std::rc::Rc<opc::Package> {
        let mut rx = format!(r#"<Relationships xmlns="{NS_PACKAGE_REL}">"#);
        for [id, typ, target, mode] in rels {
            let mode = if mode.is_empty() {
                String::new()
            } else {
                format!(r#" TargetMode="{mode}""#)
            };
            rx += &format!(r#"<Relationship Id="{id}" Type="{typ}" Target="{target}"{mode}/>"#);
        }
        rx += "</Relationships>";
        let mut members = vec![
            (
                "[Content_Types].xml",
                format!(
                    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{}"/><Default Extension="xml" ContentType="application/xml"/></Types>"#,
                    ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS
                ),
            ),
            (
                "_rels/.rels",
                format!(
                    r#"<Relationships xmlns="{NS_PACKAGE_REL}"><Relationship Id="rId1" Type="{}" Target="xl/workbook.xml"/></Relationships>"#,
                    ooxml_ctypes::REL_OFFICE_DOCUMENT
                ),
            ),
            (
                "xl/workbook.xml",
                format!(r#"<workbook xmlns="{NS_MAIN}"/>"#),
            ),
            ("xl/_rels/workbook.xml.rels", rx),
        ];
        members.extend(parts.iter().map(|&p| (p, "<x/>".to_string())));
        let members: Vec<_> = members
            .into_iter()
            .map(|(name, body)| ZipMember {
                name: name.into(),
                body,
            })
            .collect();
        opc::open_bytes(&opc::build_zip(&members).unwrap(), opc::default_limits()).unwrap()
    }

    #[test]
    fn sheets_resolve() {
        use SheetKind::*;
        let pkg = book(
            &[
                [
                    "rId1",
                    ooxml_ctypes::REL_WORKSHEET,
                    "worksheets/sheet1.xml",
                    "",
                ],
                [
                    "rId2",
                    ooxml_ctypes::REL_CHARTSHEET,
                    "chartsheets/sheet1.xml",
                    "",
                ],
                [
                    "rId3",
                    ooxml_ctypes::REL_DIALOGSHEET,
                    "dialogsheets/d.xml",
                    "",
                ],
                [
                    "rId4",
                    ooxml_ctypes::REL_XL_MACROSHEET,
                    "macrosheets/m.xml",
                    "",
                ],
                ["rId5", ooxml_ctypes::REL_STYLES, "styles.xml", ""],
                [
                    "rId6",
                    ooxml_ctypes::REL_WORKSHEET,
                    "http://example.com/x.xml",
                    "External",
                ],
                [
                    "rId7",
                    ooxml_ctypes::REL_WORKSHEET,
                    "worksheets/gone.xml",
                    "",
                ],
                [
                    "rId1",
                    ooxml_ctypes::REL_CHARTSHEET,
                    "chartsheets/sheet1.xml",
                    "",
                ], // a repeated id: the first wins
            ],
            &[
                "xl/worksheets/sheet1.xml",
                "xl/chartsheets/sheet1.xml",
                "xl/dialogsheets/d.xml",
                "xl/macrosheets/m.xml",
                "xl/styles.xml",
            ],
        );
        let rels = pkg.rels("/xl/workbook.xml").unwrap();
        let by_id = rels_by_id(Some(&rels));
        assert_eq!(by_id.len(), 7);
        assert_eq!(by_id["rId1"].type_, ooxml_ctypes::REL_WORKSHEET);
        let entry = |rid: &str| SheetEntry {
            rid: rid.into(),
            ..Default::default()
        };
        for (rid, want, has_part, want_problem) in [
            ("rId1", KindWorksheet, true, ""),
            ("rId2", KindChartsheet, true, ""),
            ("rId3", KindDialogsheet, true, ""),
            ("rId4", KindMacrosheet, true, ""),
            (
                "rId5",
                KindOther,
                true,
                "the sheet's relationship is not a worksheet",
            ),
            (
                "rId6",
                KindMissing,
                false,
                "the sheet's relationship is external",
            ),
            ("rId7", KindMissing, false, "the sheet's part is missing"),
            ("rId9", KindMissing, false, "the sheet has no relationship"),
            ("", KindMissing, false, "the sheet has no relationship"),
        ] {
            let (part, kind, problem) = resolve_sheet(&entry(rid), Some(&rels), &by_id, &pkg);
            assert_eq!(
                (kind, problem.as_str(), !part.is_empty()),
                (want, want_problem, has_part),
                "{rid}"
            );
            assert!(!has_part || pkg.has(&part), "{rid}");
        }
        assert!(rels_by_id(None).is_empty());
        assert_eq!(
            resolve_sheet(&entry("rId1"), None, &by_id, &pkg).1,
            KindMissing
        );
    }

    #[test]
    fn names_and_their_scope() {
        let root = parse(&format!(
            r#"<workbook xmlns="{NS_MAIN}"><definedNames><definedName name="Tax">Sheet1!$A$1</definedName><definedName name="L" localSheetId="1" hidden="1">B!A1</definedName><definedName name="Bad" localSheetId="2">1</definedName><definedName name="Neg" localSheetId="-1" hidden="0">2</definedName><x name="no"/></definedNames></workbook>"#
        ));
        let name = |name: &str, text: &str, local, hidden| DefinedName {
            name: name.into(),
            text: text.into(),
            local,
            hidden,
        };
        assert_eq!(
            defined_names(main_child(root, "definedNames"), 2),
            [
                name("Tax", "Sheet1!$A$1", -1, false),
                name("L", "B!A1", 1, true),
                name("Bad", "1", -2, false),
                name("Neg", "2", -2, false)
            ]
        );
        assert!(defined_names(None, 1).is_empty());
    }
}
