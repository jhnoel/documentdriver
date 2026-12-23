use crate::*;
use ooxml_tree::{Document, Kind, Node};
use std::rc::Rc;

/// storyRoots are the part roots whose parts are divided into units.
pub(crate) static STORY_ROOTS: &[&str] = &["document", "hdr", "ftr"];

/// units divides WordprocessingML parts for the verifier (plan.Units).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Units;

impl plan::Units for Units {
    fn describe(&self, e: Node) -> String {
        let what = if is(e, "p") {
            if let Some(id) = e.attr_ns(w14().uris[0], "paraId") {
                return format!("paragraph {id}");
            }
            "paragraph"
        } else if is(e, "tbl") {
            "table"
        } else if is(e, "tr") {
            "row"
        } else if is(e, "tc") {
            "cell"
        } else if is(e, "sectPr") {
            "section"
        } else if is(e, "sdt") {
            "content control"
        } else if is(e, "sdtContent") {
            "content control content"
        } else if is(e, "customXml") {
            "custom XML"
        } else {
            e.name()
        };
        what.into()
    }
    /// The main document, header and footer parts. Other parts (styles,
    /// numbering, comments, settings) are declared as a whole.
    fn has_units(&self, doc: Document) -> bool {
        doc.root()
            .is_some_and(|r| wml().has(r) && STORY_ROOTS.contains(&r.local()))
    }
    fn is_unit(&self, e: Node) -> bool {
        is_unit(e)
    }
}

/// Units returns the docx units the verifier compares, for law harnesses
/// that hold plans to the same division (internal/laws).
pub fn units() -> Rc<dyn plan::Units> {
    Rc::new(Units)
}

/// IsUnit reports whether element e is a unit the verifier compares on its
/// own: w:body; every w:p, w:tbl, w:tr and w:tc; a w:sectPr outside
/// w:sectPrChange; and a w:sdt, with its w:sdtContent, or a w:customXml
/// that is not inside a paragraph (block, row or cell level). Part roots
/// are units by plan.Verify itself.
pub fn is_unit(e: impl Into<Option<Node>>) -> bool {
    let Some(e) = e.into() else { return false };
    // The name first: it rules out most elements at less cost than the
    // namespace.
    if e.kind() != Kind::ElementNode
        || !matches!(
            e.local(),
            "body" | "p" | "tbl" | "tr" | "tc" | "sectPr" | "sdt" | "sdtContent" | "customXml"
        )
        || !wml().has(e)
    {
        return false;
    }
    let p = e.parent();
    match e.local() {
        "body" | "p" | "tbl" | "tr" | "tc" => true,
        "sectPr" => !is(p, "sectPrChange"),
        "sdt" | "customXml" => is_root(p) || is_unit(p) && !is(p, "p"),
        "sdtContent" => is(p, "sdt") && is_unit(p),
        _ => false,
    }
}

/// Type returns the schema complex type of WordprocessingML element e
/// (w:p is w:CT_P), and false when the schema does not tabulate it (w:tbl,
/// whose content model the slot tables cannot express) or e is not
/// WordprocessingML.
pub fn type_(e: impl Into<Option<Node>>) -> Option<&'static str> {
    let t = type_of(e);
    if t.is_empty() {
        return None;
    }
    ooxml_schema::slots(t).map(|_| t)
}

/// typeOf returns e's complex type, tabulated or not, or "". It walks up
/// to the nearest element whose type is fixed by its name (a paragraph,
/// run, row, cell, body or part root), at most the tree's depth.
pub(crate) fn type_of(e: impl Into<Option<Node>>) -> &'static str {
    let Some(e) = e.into() else { return "" };
    if e.kind() != Kind::ElementNode || !wml().has(e) {
        return "";
    }
    if is_root(e) {
        return ooxml_schema::root_type("w", e.local()).unwrap_or("");
    }
    match e.local() {
        "p" => return "w:CT_P",
        "tbl" => return "w:CT_Tbl",
        "tr" => return "w:CT_Row",
        "tc" => return "w:CT_Tc",
        // A run is w:CT_R wherever it stands, also under parents whose
        // type is not tabulated.
        "r" => return "w:CT_R",
        // Likewise: it can stand in an insertion, whose type is not
        // tabulated.
        "hyperlink" => return "w:CT_Hyperlink",
        "body" => return "w:CT_Body",
        _ => {}
    }
    let pt = type_of(e.parent());
    if pt == "w:CT_Tbl" {
        // w:CT_Tbl is untabulated (range markup sits both before
        // w:tblPr and among the rows); its other children are fixed.
        return match e.local() {
            "tblPr" => "w:CT_TblPr",
            "tblGrid" => "w:CT_TblGrid",
            "sdt" => "w:CT_SdtRow",
            "customXml" => "w:CT_CustomXmlRow",
            _ => "",
        };
    }
    match ooxml_schema::slots(pt) {
        Some(slots) => ooxml_schema::find(slots, "w", e.local()).1.type_,
        None => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const BODY: &str = r#"<w:body><w:p><w:pPr><w:sectPr><w:pgSz w:w="11906"/></w:sectPr></w:pPr><w:r><w:t>one</w:t></w:r></w:p><w:tbl><w:tblPr><w:tblW w:w="0"/></w:tblPr><w:tblGrid><w:gridCol/></w:tblGrid><w:tr><w:tc><w:tcPr/><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr><w:sdt><w:sdtPr/><w:sdtContent><w:tr><w:tc><w:p/></w:tc></w:tr></w:sdtContent></w:sdt></w:tbl><w:sdt><w:sdtPr/><w:sdtContent><w:p><w:sdt><w:sdtContent><w:r><w:t>in</w:t></w:r></w:sdtContent></w:sdt></w:p></w:sdtContent></w:sdt><w:sectPr><w:sectPrChange w:id="1"><w:sectPr/></w:sectPrChange></w:sectPr></w:body>"#;

    /// document parses a main document in namespace uri.
    fn document(uri: &str) -> Document {
        ooxml_tree::parse(format!(r#"<w:document xmlns:w="{uri}">{BODY}</w:document>"#).as_bytes())
            .unwrap()
    }

    #[test]
    fn units_of_a_document_in_both_classes() {
        for uri in wml().uris {
            let doc = document(uri);
            assert!(units().has_units(doc));
            let mut count = BTreeMap::new();
            doc.root().unwrap().walk(&mut |n| {
                if is_unit(n) {
                    *count.entry(n.local()).or_insert(0) += 1;
                }
                true
            });
            // sdt: the block one and the row one, not the run one inside a
            // paragraph; sdtContent likewise. sectPr: in pPr and the body's,
            // not the one in w:sectPrChange.
            let want = [
                ("body", 1),
                ("p", 4),
                ("tbl", 1),
                ("tr", 2),
                ("tc", 2),
                ("sdt", 2),
                ("sdtContent", 2),
                ("sectPr", 2),
            ];
            assert_eq!(count, BTreeMap::from(want));
        }
    }

    /// A block w:customXml is a unit, wherever paragraphs stand, and one
    /// around runs in a paragraph is not.
    #[test]
    fn custom_xml_units() {
        let uri = &wml().uris[0];
        let xml = format!(
            r#"<w:body xmlns:w="{uri}"><w:customXml w:element="block"><w:customXml w:element="nested"><w:p><w:customXml w:element="run"><w:r/></w:customXml></w:p></w:customXml></w:customXml><w:tbl><w:tr><w:tc><w:customXml w:element="cell"><w:p/></w:customXml></w:tc></w:tr></w:tbl></w:body>"#
        );
        let doc = ooxml_tree::parse(xml.as_bytes()).unwrap();
        let got: Vec<bool> = doc
            .root()
            .unwrap()
            .find_all(uri, "customXml")
            .into_iter()
            .map(is_unit)
            .collect();
        assert_eq!(got, [true, true, false, true]);
    }

    #[test]
    fn types_of_elements() {
        let uri = &wml().uris[0];
        let root = document(uri).root().unwrap();
        for (local, i, want) in [
            ("p", 0, "w:CT_P"),
            ("r", 0, "w:CT_R"),
            ("pPr", 0, "w:CT_PPr"),
            ("pgSz", 0, "w:CT_PageSz"),
            ("tblPr", 0, "w:CT_TblPr"),
            ("tr", 0, "w:CT_Row"),
            ("tcPr", 0, "w:CT_TcPr"),
            ("sdt", 0, "w:CT_SdtRow"),
            ("sdt", 1, "w:CT_SdtBlock"),
            ("sdt", 2, "w:CT_SdtRun"),
            ("body", 0, "w:CT_Body"),
        ] {
            assert_eq!(
                type_(root.find_all(uri, local)[i]),
                Some(want),
                "{local} {i}"
            );
        }
        assert_eq!(type_(root.find(uri, "tbl")), None);
    }

    // A hyperlink has its type in an insertion too, whose own type is not
    // tabulated, so its content can be placed.
    #[test]
    fn hyperlink_in_an_insertion_has_its_type() {
        let uri = &wml().uris[0];
        let xml = format!(
            r#"<w:p xmlns:w="{uri}"><w:ins w:id="1"><w:hyperlink w:anchor="a"><w:r/></w:hyperlink></w:ins></w:p>"#
        );
        let p = ooxml_tree::parse(xml.as_bytes()).unwrap().root().unwrap();
        assert_eq!(type_(p.find(uri, "hyperlink")), Some("w:CT_Hyperlink"));
    }
}
