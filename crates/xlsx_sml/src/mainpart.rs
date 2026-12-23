use std::rc::Rc;

/// MainKind names the workbook part in opc's open failure wording.
pub const MAIN_KIND: &str = "workbook";

/// WorkbookPart returns the workbook part's name: the target of the
/// package's one internal officeDocument relationship (Transitional or
/// Strict type), as opc's MainPart, the resolver all four tools share,
/// finds it (ruling R7). It is the one way read, find, apply, recalc and
/// the integrity check find the main part. Every failure is opc's: an
/// *opc.MainPartError when there is no such relationship or several, or
/// when its target is not in the package, and an *opc.PartError when the
/// package relationships cannot be read.
pub fn workbook_part(pkg: &Rc<opc::Package>) -> std::result::Result<String, gostd::Error> {
    pkg.main_part(MAIN_KIND, &[ooxml_ctypes::REL_OFFICE_DOCUMENT])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;
    use opc::ZipMember;

    fn member(name: &str, body: String) -> ZipMember {
        ZipMember {
            name: name.into(),
            body,
        }
    }

    /// The workbook part is the target of the package's one internal
    /// officeDocument relationship; none, several, or a target the package
    /// lacks is an opc::MainPartError with one message each, worded as it
    /// words it for every tool; several is "the package has N officeDocument
    /// relationships; it may have one".
    #[test]
    fn workbook_part_is_the_one_target() {
        let rel = |id: &str, typ: &str, target: &str, mode: &str| {
            let mode = if mode.is_empty() {
                String::new()
            } else {
                format!(r#" TargetMode="{mode}""#)
            };
            format!(r#"<Relationship Id="{id}" Type="{typ}" Target="{target}"{mode}/>"#)
        };
        let office = ooxml_ctypes::REL_OFFICE_DOCUMENT;
        let strict = "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument";
        let two = "the package has 2 officeDocument relationships; it may have one";
        let none = "the package has no workbook part";
        let one = rel("rId1", office, "xl/workbook.xml", "");
        let ext = |id: &str| rel(id, office, "http://example.com/x.xlsx", "External");
        for (name, rels, want, msg, miss) in [
            ("one", Some(one.clone()), "/xl/workbook.xml", "", ""),
            (
                "absolute target",
                Some(rel("rId1", office, "/xl/workbook.xml", "")),
                "/xl/workbook.xml",
                "",
                "",
            ),
            (
                "strict type",
                Some(rel("rId1", strict, "xl/workbook.xml", "")),
                "/xl/workbook.xml",
                "",
                "",
            ),
            (
                "case differs",
                Some(rel("rId1", office, "XL/Workbook.XML", "")),
                "/XL/Workbook.XML",
                "",
                "",
            ),
            (
                "external not counted",
                Some(ext("rId9") + &one),
                "/xl/workbook.xml",
                "",
                "",
            ),
            (
                "other types ignored",
                Some(
                    rel(
                        "rId2",
                        ooxml_ctypes::REL_CORE_PROPERTIES,
                        "docProps/core.xml",
                        "",
                    ) + &one,
                ),
                "/xl/workbook.xml",
                "",
                "",
            ),
            (
                "two, first missing",
                Some(
                    rel("rId1", office, "xl/gone.xml", "")
                        + &rel("rId2", office, "xl/workbook.xml", ""),
                ),
                "",
                two,
                "",
            ),
            (
                "two, both present",
                Some(one.clone() + &rel("rId2", office, "xl/workbook.xml", "")),
                "",
                two,
                "",
            ),
            (
                "target missing",
                Some(rel("rId1", office, "xl/gone.xml", "")),
                "",
                "the package has no workbook part: its relationship names /xl/gone.xml, which is not in the package",
                "/xl/gone.xml",
            ),
            ("no relationship", Some(String::new()), "", none, ""),
            ("no package relationships", None, "", none, ""),
            ("external only", Some(ext("rId1")), "", none, ""),
        ] {
            let mut members = vec![
                member(
                    "[Content_Types].xml",
                    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#.into(),
                ),
                member("xl/workbook.xml", format!(r#"<workbook xmlns="{NS_MAIN}"/>"#)),
            ];
            if let Some(rels) = rels {
                members.push(member(
                    "_rels/.rels",
                    format!(r#"<Relationships xmlns="{NS_PACKAGE_REL}">{rels}</Relationships>"#),
                ));
            }
            let pkg =
                opc::open_bytes(&opc::build_zip(&members).unwrap(), opc::default_limits()).unwrap();
            let got = workbook_part(&pkg);
            if msg.is_empty() {
                assert_eq!(got.unwrap(), want, "{name}");
                continue;
            }
            let err = got.unwrap_err();
            let mp = err.find::<opc::MainPartError>().expect(name);
            assert_eq!(mp.value().explain().as_deref(), Some(msg), "{name}");
            let mp = mp.downcast_ref::<opc::MainPartError>().unwrap();
            if miss.is_empty() {
                assert!(mp.err.is_none(), "{name}: {err}");
            } else {
                assert!(
                    err.is(&opc::err_no_part()) && mp.name == miss,
                    "{name}: {err}"
                );
            }
        }
    }

    /// Package relationships that are not well formed are opc's part error,
    /// worded as opc words it for every tool.
    #[test]
    fn unreadable_relationships() {
        let data = opc::build_zip(&[
            member(
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#
                    .into(),
            ),
            member("_rels/.rels", "<Relationships".into()),
        ])
        .unwrap();
        let pkg = opc::open_bytes(&data, opc::default_limits()).unwrap();
        let err = workbook_part(&pkg).unwrap_err();
        assert!(err.find::<opc::MainPartError>().is_none(), "{err}");
        let pe = err
            .find::<opc::PartError>()
            .unwrap()
            .value()
            .explain()
            .unwrap();
        assert!(
            pe.starts_with("/_rels/.rels is not well-formed XML (line "),
            "{pe}"
        );
    }
}
