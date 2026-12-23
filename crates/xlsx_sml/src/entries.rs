use crate::*;
use ooxml_tree::Node;

/// NSMC is the markup compatibility namespace (mc:AlternateContent,
/// ECMA-376 Part 3), the same in Transitional and Strict packages.
pub const NSMC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// Entries returns the entries of the list element c whose entries are
/// main-namespace elements named member (cellXfs and xf, fonts and
/// font), in index order: the index a cell's s or an xf's fontId names
/// is a position in this list. A member child is one entry. An
/// mc:AlternateContent child stands for the members of the branch a
/// consumer takes: this tool understands no Choice's Requires, so it
/// takes the Fallback (ECMA-376 Part 3 §10.2.1), as Excel does for a
/// vendor namespace (a Hancell writer wraps xfs, fonts and borders in
/// AlternateContent with an hs: Choice: apache-poi
/// style-alternate-content.xlsx). Its entries are the Fallback's
/// members. Other children (other namespaces) are not entries.
///
/// The positions after an AlternateContent are known only when every
/// branch holds the same number of members (a missing Fallback holds
/// none) and none nests another AlternateContent: then every consumer
/// counts the same entries, whichever branch it takes. When one does not,
/// ok is false and the entries after it are not derived; out holds the
/// entries before it.
pub fn entries(c: Node, member: &str) -> (Vec<Node>, bool) {
    let mut out = Vec::new();
    for e in c.elements_seq() {
        if is_main(e.space()) && e.local() == member {
            out.push(e);
        } else if e.space() == NSMC && e.local() == "AlternateContent" {
            let Some(fallback) = alternate_entries(e, member) else {
                return (out, false);
            };
            out.extend(fallback);
        }
    }
    (out, true)
}

/// alternateEntries returns the members of an mc:AlternateContent's
/// Fallback, and whether every branch (each Choice and the Fallback, an
/// absent Fallback counting as empty) holds as many members and none
/// holds a nested AlternateContent.
pub(crate) fn alternate_entries(ac: Node, member: &str) -> Option<Vec<Node>> {
    let mut fallback = None;
    let mut counts = Vec::new();
    for b in ac.elements_seq() {
        if b.space() != NSMC || b.local() != "Choice" && b.local() != "Fallback" {
            continue;
        }
        let mut members = Vec::new();
        for e in b.elements_seq() {
            if e.space() == NSMC && e.local() == "AlternateContent" {
                return None;
            }
            if is_main(e.space()) && e.local() == member {
                members.push(e);
            }
        }
        counts.push(members.len());
        if b.local() == "Fallback" && fallback.is_none() {
            fallback = Some(members);
        }
    }
    let fallback = fallback.unwrap_or_default();
    counts
        .iter()
        .all(|&n| n == fallback.len())
        .then_some(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// entries holds to its rule: members are entries, an
    /// mc:AlternateContent is its Fallback's members when every branch holds
    /// as many, other elements are not entries, and a disagreeing or nested
    /// AlternateContent stops the indexing.
    #[test]
    fn entries_index_the_members() {
        let head =
            format!(r#"<cellXfs xmlns="{NS_MAIN}" xmlns:mc="{NSMC}" xmlns:o="urn:test:other">"#);
        let xf = r#"<xf numFmtId="1"/>"#;
        let ac = |choice: &str, fallback: &str| {
            format!(
                r#"<mc:AlternateContent><mc:Choice Requires="o">{choice}</mc:Choice>{fallback}</mc:AlternateContent>"#
            )
        };
        let fb = format!("<mc:Fallback>{xf}</mc:Fallback>");
        for (name, body, n, ok, ids) in [
            ("plain", format!("{xf}{xf}"), 2, true, "11"),
            ("other namespace", format!("{xf}<o:xf/>{xf}"), 2, true, "11"),
            (
                "alternate",
                format!(
                    "{xf}{}{xf}",
                    ac(xf, r#"<mc:Fallback><xf numFmtId="2"/></mc:Fallback>"#)
                ),
                3,
                true,
                "121",
            ),
            (
                "alternate of two",
                ac(
                    &format!("{xf}{xf}"),
                    r#"<mc:Fallback><xf numFmtId="2"/><xf numFmtId="3"/></mc:Fallback>"#,
                ),
                2,
                true,
                "23",
            ),
            (
                "empty alternate",
                format!("{xf}{}{xf}", ac("<o:x/>", "<mc:Fallback/>")),
                2,
                true,
                "11",
            ),
            (
                "branches differ",
                format!("{xf}{}{xf}", ac(&format!("{xf}{xf}"), &fb)),
                1,
                false,
                "1",
            ),
            (
                "no fallback",
                format!("{xf}{}{xf}", ac(xf, "")),
                1,
                false,
                "1",
            ),
            ("nested", ac(&ac(xf, &fb), &fb), 0, false, ""),
        ] {
            let doc = ooxml_tree::parse(format!("{head}{body}</cellXfs>").as_bytes()).unwrap();
            let (got, got_ok) = entries(doc.root().unwrap(), "xf");
            let got_ids: String = got
                .iter()
                .map(|e| e.attr("numFmtId").unwrap_or_default())
                .collect();
            assert_eq!(
                (got.len(), got_ok, got_ids.as_str()),
                (n, ok, ids),
                "{name}"
            );
        }
    }
}
