use crate::*;
use ooxml_tree::Kind;
use ooxml_tree::Node;
use std::cell::Cell;

/// propChanges are the property-change records and the snapshot each keeps
/// of the properties before the change (numberingChange keeps none).
pub(crate) static PROP_CHANGES: &[(&str, &str)] = &[
    ("numberingChange", ""),
    ("pPrChange", "pPr"),
    ("rPrChange", "rPr"),
    ("sectPrChange", "sectPr"),
    ("tblGridChange", "tblGrid"),
    ("tblPrChange", "tblPr"),
    ("tcPrChange", "tcPr"),
    ("trPrChange", "trPr"),
];

/// snapshot_of returns the snapshot a property-change record named local
/// keeps ("" for none), or None when local is not a record.
pub(crate) fn snapshot_of(local: &str) -> Option<&'static str> {
    PROP_CHANGES
        .iter()
        .find(|(record, _)| *record == local)
        .map(|&(_, inner)| inner)
}

/// isRecord reports whether n is a property-change record, by local name
/// in any namespace, as docxdriver matches revision kinds.
pub(crate) fn is_record(n: Node) -> bool {
    docx_model::is_element(n) && snapshot_of(n.local()).is_some()
}

/// settledSnapshot returns the snapshot property-change record n keeps (""
/// for none) when n is a record Settle resolves: every isRecord, and a
/// w:tblPrExChange, which the listing gives among the table changes (structure_revisions).
pub(crate) fn settled_snapshot(n: Node) -> Option<&'static str> {
    if docx_model::is_w(n, "tblPrExChange") {
        return Some("tblPrEx");
    }
    snapshot_of(n.local()).filter(|_| is_record(n))
}

/// nextRecord returns the first record (settledSnapshot) at or after from in document order,
/// within scope, that ok accepts.
pub(crate) fn next_record(
    from: Node,
    scope: Node,
    ok: &mut dyn FnMut(Node) -> bool,
) -> Option<Node> {
    let found = Cell::new(None);
    let mut visit = |n: Node| {
        if found.get().is_some() {
            return false;
        }
        if n != scope && settled_snapshot(n).is_some() && ok(n) {
            found.set(Some(n));
            return false;
        }
        true
    };
    from.walk(&mut visit);
    let mut n = from;
    while found.get().is_none()
        && n != scope
        && let Some(parent) = n.parent()
    {
        let mut s = n.next_sibling();
        while let Some(next) = s.filter(|_| found.get().is_none()) {
            next.walk(&mut visit);
            s = next.next_sibling();
        }
        n = parent;
    }
    found.get()
}

impl Settler {
    /// properties settles the selected property-change records one at a time,
    /// first first: accept drops the record, reject restores its snapshot into
    /// the live container. Resolving a record changes only its container, so
    /// the scan resumes at the container's parent; rejecting can bring a
    /// record out of a snapshot (an rPrChange in a pPrChange's snapshot), which
    /// the scan then meets.
    pub(crate) fn properties(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        for region in self.regions(scope) {
            let mut from = region;
            while let Some(r) = next_record(from, region, &mut |n| self.picked(n)) {
                // A record in the region's own container is a grandchild of
                // scope: the scan stays in the region.
                from = r
                    .parent()
                    .filter(|&p| p != region)
                    .and_then(|p| p.parent())
                    .unwrap_or(region);
                self.resolve_property(r)?;
                self.count += 1;
            }
        }
        Ok(())
    }

    /// resolveProperty settles one property-change record (revisions.rs
    /// resolve_property_change).
    pub(crate) fn resolve_property(&mut self, r: Node) -> std::result::Result<(), gostd::Error> {
        let inner = settled_snapshot(r).unwrap_or("");
        let Some(parent) = r.parent() else {
            return self.remove(r);
        };
        if self.drop_record_props && inner == "rPr" && is_mark_r_pr(parent) {
            // Settling the record can leave the mark's properties empty: a
            // tracked change created them to hold it, or the change emptied
            // what the input held. emptiedMarkProps drops them then, as it
            // does for a settled mark revision.
            self.mark_props.push(parent);
        }
        if self.drop_record_props
            && inner == "pPr"
            && docx_model::is_w(parent, "pPr")
            && docx_model::is_w(parent.parent(), "p")
        {
            // Settling a w:pPrChange can leave the paragraph's properties
            // empty (an accepted change that removed its only property):
            // emptiedMarkProps drops them then. An empty w:pPr the input
            // stored held no record and is kept (R4).
            self.para_props.push(parent);
        }
        if self.accept || inner.is_empty() {
            return self.remove(r);
        }
        // An empty paragraph or run record (no snapshot) records properties
        // that were empty before the change (LibreOffice writes one for a
        // paragraph that had only its default style, UnknownStyleInRedline
        // .docx): rejecting it restores none.
        let mut old = match docx_model::child_w(r, inner) {
            Some(snapshot) => snapshot.children(),
            // A table grid, section or table record with no snapshot only
            // goes: restoring an empty one would break its container.
            None if inner != "pPr" && inner != "rPr" => return self.remove(r),
            None => Vec::new(),
        };
        // A paragraph mark's rPr snapshot can hold the mark's own revision
        // (w:del, w:ins, w:moveFrom, w:moveTo): restoring it would bring back a
        // revision this settle already resolved, so reject-all would leave one.
        // docxdriver restores it (n830205.docx keeps a w:del); it is dropped.
        // The mark's current revision, when this settle leaves it pending
        // (another author's, under a narrowed selection), stays in place: it
        // is CT_ParaRPr's first child, before the restored properties. A row's
        // and a cell's marker this settle leaves pending stays the same way, after the restored properties,
        // and so does a cell's w:cellMerge until merges settles it.
        let markers = markers_of(inner);
        old.retain(|&c| !is_any_w(c, markers));
        let mut current = parent.children();
        if inner == "rPr" {
            current.retain(|&c| !is_any_w(c, markers));
        }
        let kept: &[&str] = match inner {
            "pPr" => &["rPr", "sectPr"],
            "sectPr" => &["headerReference", "footerReference"],
            _ => &[],
        };
        let (mut retained, replaced): (Vec<Node>, Vec<Node>) =
            current.into_iter().partition(|&c| {
                is_any_w(c, kept)
                    || is_any_w(c, markers) && (!self.picked(c) || docx_model::is_w(c, "cellMerge"))
            });
        // Imported documents can put sectPr before rPr: the CT_PPr tail goes
        // back in schema order.
        retained.sort_by_key(|&c| docx_model::is_w(c, "sectPr"));
        if inner == "pPr" {
            // A snapshot that holds the mark's properties or a section break,
            // which are no part of it, gives way to the paragraph's own.
            old.retain(|&c| !retained.iter().any(|k| docx_model::is_w(c, k.local())));
        }
        let append_all = |nodes: &[Node]| -> std::result::Result<(), gostd::Error> {
            for &c in nodes.iter().filter(|c| c.kind() == Kind::ElementNode) {
                wrap(self.h.append(parent, c))?;
            }
            Ok(())
        };
        if inner == "sectPr" {
            append_all(&retained)?;
        }
        append_all(&old)?;
        for c in replaced {
            self.remove(c)?;
        }
        if inner != "sectPr" {
            append_all(&retained)?;
        }
        // A row (its table property exceptions included), cell or paragraph that had no properties before the change
        // gets none back, rather than an empty optional container (a tracked
        // change creates the container to hold its record; R2). The container
        // held the record, so it is never one the input stored empty (R4).
        let paragraph = inner == "pPr" && docx_model::is_w(parent.parent(), "p");
        if (matches!(inner, "trPr" | "tblPrEx" | "tcPr") || paragraph)
            && parent.first_child().is_none()
            && !parent.has_attrs()
        {
            return self.remove(parent);
        }
        Ok(())
    }

    /// numbering settles the selected w:ins marks of w:numPr elements, which
    /// record that the paragraph was numbered: accept drops the mark, reject
    /// the w:numPr, and the w:pPr with it when it held nothing else.
    pub(crate) fn numbering(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        let marked = |s: &Self, n: Node| {
            docx_model::is_w(n, "ins") && docx_model::is_w(n.parent(), "numPr") && s.picked(n)
        };
        for region in self.regions(scope) {
            self.each(region, scope, &marked, &mut |s, m| {
                s.count += 1;
                if s.accept {
                    return s.remove(m);
                }
                let Some(num) = m.parent() else {
                    return Ok(());
                };
                let ppr = num.parent();
                s.remove(num)?;
                match ppr {
                    Some(ppr)
                        if docx_model::is_w(ppr, "pPr")
                            && docx_model::is_w(ppr.parent(), "p")
                            && ppr.first_child().is_none()
                            && !ppr.has_attrs() =>
                    {
                        s.remove(ppr)
                    }
                    _ => Ok(()),
                }
            })?;
        }
        Ok(())
    }
}

/// markersOf are the revisions a property container holds beside its
/// properties, by the container's name: those of a paragraph mark, a table
/// row and a cell.
fn markers_of(container: &str) -> &'static [&'static str] {
    match container {
        "rPr" => &["ins", "del", "moveFrom", "moveTo"],
        "trPr" => &["ins", "del"],
        "tcPr" => &["cellIns", "cellDel", "cellMerge"],
        _ => &[],
    }
}

/// isMarkRPr reports whether n is a paragraph mark's w:rPr: the w:rPr of
/// a story paragraph's own w:pPr (not one inside a pPrChange snapshot).
pub(crate) fn is_mark_r_pr(n: Node) -> bool {
    docx_model::is_w(n, "rPr")
        && n.parent()
            .is_some_and(|ppr| docx_model::is_w(ppr, "pPr") && docx_model::is_w(ppr.parent(), "p"))
}

/// recordAttrs are the attributes of a new property-change record named
/// record under bag: w:id, then w:author and w:date where the record's
/// schema type has them (w:tblGridChange is CT_Markup: an id alone).
pub(crate) fn record_attrs(bag: Node, record: &str, author: &str, date: &str) -> Vec<[String; 2]> {
    let typ = docx_edit::type_(bag)
        .and_then(|t| ooxml_schema::child_type(t, &format!("w:{record}")))
        .unwrap_or("");
    let mut out = vec![["w:id".to_string(), "0".to_string()]];
    for (name, value) in [("author", author), ("date", date)] {
        if typ.is_empty() || ooxml_schema::attr_type(typ, name).is_some() {
            out.push([format!("w:{name}"), value.to_string()]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::reviser::tests::{body_of, parse, private};
    use crate::{Options, scope, settle};

    // Rejecting one author's change of a row's or cell's properties leaves
    // another author's insertion, deletion or merge of it pending;
    // rejecting everything leaves none.
    #[test]
    fn reject_properties_keeps_other_markers() {
        let doc = r#"<w:tbl><w:tr><w:trPr><w:cantSplit/><w:ins w:id="1" w:author="Bob"/><w:trPrChange w:id="2" w:author="Ann"><w:trPr><w:tblHeader/></w:trPr></w:trPrChange></w:trPr><w:tc><w:tcPr><w:cellMerge w:id="3" w:author="Bob"/><w:tcPrChange w:id="4" w:author="Ann"><w:tcPr/></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#;
        let x = parse(doc);
        settle(
            &private(&x),
            scope(&x),
            &Options {
                select: Some(std::rc::Rc::new(|n| {
                    docx_model::attr_or(n, "author") == "Ann"
                })),
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(
            body_of(&x),
            r#"<w:tbl><w:tr><w:trPr><w:tblHeader/><w:ins w:id="1" w:author="Bob"/></w:trPr><w:tc><w:tcPr><w:cellMerge w:id="3" w:author="Bob"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#
        );
        let x = parse(
            r#"<w:tbl><w:tr><w:tc><w:tcPr><w:cellMerge w:id="3"/><w:tcPrChange w:id="4"><w:tcPr/></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#,
        );
        settle(&private(&x), scope(&x), &Options::default()).unwrap();
        assert_eq!(
            body_of(&x),
            "<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"
        );
    }
}
