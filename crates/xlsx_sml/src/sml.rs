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

/// main_scope reports, for the element n just pushed on ns, whether its
/// name is in a namespace is accepts, and whether the default namespace in
/// it is one. outer is the second answer for its parent, None for the root:
/// the default namespace is looked up only where it can change, so a sheet
/// compares no namespace for each of its cells.
#[inline]
pub fn main_scope(
    ns: &ooxml_tree::ScanStack<'_>,
    n: ooxml_tree::ScanNode<'_>,
    outer: Option<bool>,
    is: impl Fn(&str) -> bool,
) -> (bool, bool) {
    let default = match outer {
        Some(outer) if !n.declares() => outer,
        _ => is(ns.lookup("").unwrap_or_default()),
    };
    (
        if n.prefix().is_empty() {
            default
        } else {
            is(ns.space(n))
        },
        default,
    )
}

/// IsRel reports whether uri is a relationships namespace (Transitional or
/// Strict), the namespace of r:id.
pub fn is_rel(uri: &str) -> bool {
    uri == NS_REL || uri == NS_REL_STRICT
}

/// MainChild returns the first element child of n whose name is local in
/// a SpreadsheetML main namespace, or nil.
pub fn main_child(n: Node, local: &str) -> Option<Node> {
    n.elements_seq()
        .find(|e| e.local() == local && is_main(e.space()))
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
    s.bytes().try_fold(0, |n, c| {
        c.is_ascii_digit().then(|| n * 10 + (c - b'0') as i64)
    })
}

/// MaxSharedIndex is the largest si of a shared formula, an unsigned
/// 32-bit number (CT_CellFormula, ECMA-376 Part 1 §18.3.1.40).
pub const MAX_SHARED_INDEX: i64 = u32::MAX as i64;

/// ParseSharedIndex parses the si of a shared formula: an unsigned decimal
/// up to MaxSharedIndex, no sign, no spaces. It names a group and counts
/// nothing, so its size costs nothing. It reports None for anything else.
pub fn parse_shared_index(s: &str) -> Option<i64> {
    if !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok().map(i64::from)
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
        for (s, want) in [
            ("0", Some(0)),
            ("007", Some(7)),
            ("1000000000", Some(1000000000)),
            ("4294967295", Some(MAX_SHARED_INDEX)),
            ("4294967296", None),
            ("", None),
            ("-1", None),
            ("+1", None),
            (" 1", None),
            ("1_0", None),
        ] {
            assert_eq!(parse_shared_index(s), want, "parse_shared_index({s:?})");
        }
        for (s, want) in [
            ("1", true),
            ("true", true),
            ("0", false),
            ("false", false),
            ("TRUE", false),
            ("", false),
        ] {
            assert_eq!(is_true(s), want, "is_true({s:?})");
        }
        assert!(is_main(NS_MAIN) && is_main(NS_STRICT) && !is_main(NS_REL));
        assert!(is_rel(NS_REL) && is_rel(NS_REL_STRICT) && !is_rel(NS_MAIN));
    }

    #[test]
    fn main_child_skips_other_namespaces() {
        let src = format!(
            r#"<styleSheet xmlns="{NS_MAIN}" xmlns:o="urn:o"><o:numFmts/><numFmts count="1"/><fonts/></styleSheet>"#
        );
        let root = ooxml_tree::parse(src.as_bytes()).unwrap().root().unwrap();
        assert_eq!(main_child(root, "numFmts").unwrap().prefix(), "");
        assert!(main_child(root, "fills").is_none());
    }
}

#[cfg(test)]
mod scope_tests {
    use super::*;
    use ooxml_tree::{ScanNode, ScanStack, ScanVisitor};

    /// Scopes notes for each element what main_scope and plain lookups say.
    #[derive(Default)]
    struct Scopes<'a> {
        ns: ScanStack<'a>,
        outer: Vec<bool>,
        seen: Vec<(&'a str, bool)>,
    }

    impl<'a> ScanVisitor<'a> for Scopes<'a> {
        fn start(&mut self, n: ScanNode<'a>) -> Result<(), gostd::Error> {
            self.ns.push(n);
            let (main, default) = main_scope(&self.ns, n, self.outer.last().copied(), is_main);
            assert_eq!(main, is_main(self.ns.space(n)), "{}", n.name());
            assert_eq!(
                default,
                is_main(self.ns.lookup("").unwrap_or_default()),
                "{}",
                n.name()
            );
            self.outer.push(default);
            self.seen.push((n.name(), main));
            Ok(())
        }
        fn end(&mut self, _: ScanNode<'a>) -> Result<(), gostd::Error> {
            self.ns.pop();
            self.outer.pop();
            Ok(())
        }
        fn leaf(&mut self, _: ScanNode<'a>) -> Result<(), gostd::Error> {
            Ok(())
        }
    }

    /// main_scope follows declarations made, changed and undone at any depth.
    #[test]
    fn main_scope_as_lookup() {
        let src = format!(
            r#"<a xmlns="{NS_MAIN}" xmlns:m="{NS_STRICT}" xmlns:o="urn:o"><b/><o:c><d/><m:e/></o:c><g xmlns=""><h/><m:i xmlns:m="urn:o"><m:j/></m:i><k xmlns="{NS_STRICT}"><l/></k><m/></g><n xmlns:p="{NS_MAIN}"><p:q/><r/></n></a>"#
        );
        let mut v = Scopes::default();
        ooxml_tree::scan_borrowed(&src, &mut v).unwrap();
        let main: Vec<&str> = v
            .seen
            .iter()
            .filter(|(_, main)| *main)
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(main, ["a", "b", "d", "m:e", "k", "l", "n", "p:q", "r"]);
        assert_eq!(v.seen.len(), 15);
    }
}
