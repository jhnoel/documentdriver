use ooxml_tree::Node;

/// NSMain is the Transitional SpreadsheetML main namespace.
pub const NS_MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// NSStrict is the Strict SpreadsheetML main namespace.
pub const NS_STRICT: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";

/// NSRel is the Transitional relationships namespace (r:id).
pub const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// NSRelStrict is the Strict relationships namespace.
pub const NS_REL_STRICT: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";

/// NSPackageRel is the namespace of a .rels part.
pub const NS_PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// The namespaces of a legacy VML drawing (xl/drawings/vmlDrawingN.vml,
/// as Excel writes it: corpus closedxml CommentAndButton.xlsx, apache-poi
/// 45544.xlsx): VML shapes (v:), Office extensions (o:) and Excel's
/// client data (x:).
pub const NSVML: &str = "urn:schemas-microsoft-com:vml";

pub const NSVML_OFFICE: &str = "urn:schemas-microsoft-com:office:office";

pub const NSVML_EXCEL: &str = "urn:schemas-microsoft-com:office:excel";

/// NSX14 is the Excel 2010 SpreadsheetML extension namespace (x14:).
pub const NSX14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";

/// NSRevision is the Excel revision namespace of xr:uid.
pub const NS_REVISION: &str = "http://schemas.microsoft.com/office/spreadsheetml/2014/revision";

/// NSRevision2 is the namespace of xr2:uid.
pub const NS_REVISION2: &str = "http://schemas.microsoft.com/office/spreadsheetml/2015/revision2";

/// NSRevision3 is the namespace of xr3:uid.
pub const NS_REVISION3: &str = "http://schemas.microsoft.com/office/spreadsheetml/2016/revision3";

/// IsRevision reports whether uri is one of Excel's revision namespaces
/// (xr, xr2, xr3), whose uid attributes are per-object GUIDs.
pub fn is_revision(uri: &str) -> bool {
    uri == NS_REVISION || uri == NS_REVISION2 || uri == NS_REVISION3
}

/// IsMain reports whether uri is a SpreadsheetML main namespace
/// (Transitional or Strict).
pub fn is_main(uri: &str) -> bool {
    uri == NS_MAIN || uri == NS_STRICT
}

/// IsRel reports whether uri is a relationships namespace (Transitional or
/// Strict), the namespace of r:id.
pub fn is_rel(uri: &str) -> bool {
    uri == NS_REL || uri == NS_REL_STRICT
}

/// MainChild returns the first element child of n whose name is local in
/// a SpreadsheetML main namespace, or nil.
pub fn main_child(n: Node, local: &str) -> Option<Node> {
    n.elements_seq().find(|e| e.local() == local && is_main(e.space()))
}

/// IsTrue reports whether a boolean attribute value is true: "1" or
/// "true", as Excel writes them. Anything else, absent included, is
/// false.
pub fn is_true(s: &str) -> bool {
    s == "1" || s == "true"
}

/// ParseIndex parses an index or count attribute: an unsigned decimal of
/// one to nine digits, no sign, no spaces (so the value fits any int). It
/// reports false for anything else.
pub fn parse_index(s: &str) -> Option<i64> {
    if s.is_empty() || s.len() > 9 {
        return None;
    }
    s.bytes().try_fold(0, |n, c| c.is_ascii_digit().then(|| n * 10 + (c - b'0') as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_grammars() {
        for (s, want) in [
            ("0", Some(0)),
            ("42", Some(42)),
            ("999999999", Some(999999999)),
            ("1000000000", None),
            ("", None),
            ("-1", None),
            ("+1", None),
            (" 1", None),
            ("1a", None),
        ] {
            assert_eq!(parse_index(s), want, "parse_index({s:?})");
        }
        for (s, want) in [("1", true), ("true", true), ("0", false), ("false", false), ("TRUE", false), ("", false)] {
            assert_eq!(is_true(s), want, "is_true({s:?})");
        }
        assert!(is_main(NS_MAIN) && is_main(NS_STRICT) && !is_main(NS_REL));
        assert!(is_rel(NS_REL) && is_rel(NS_REL_STRICT) && !is_rel(NS_MAIN));
    }

    #[test]
    fn main_child_skips_other_namespaces() {
        let src = format!(r#"<styleSheet xmlns="{NS_MAIN}" xmlns:o="urn:o"><o:numFmts/><numFmts count="1"/><fonts/></styleSheet>"#);
        let root = ooxml_tree::parse(src.as_bytes()).unwrap().root().unwrap();
        assert_eq!(main_child(root, "numFmts").unwrap().prefix(), "");
        assert!(main_child(root, "fills").is_none());
    }
}
