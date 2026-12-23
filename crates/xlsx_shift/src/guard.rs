use crate::*;
use gostd::Result;
use gostd::errorf;
use gostd::fmt::q;
use gostd::strings;
use ooxml_tree::ScanNode;
use xlsx_formula::{EditKind, RangeKind};

/// Parts are the texts Guard checks, read by Apply: the edited sheet's
/// relationship types, its drawing part, its legacy VML drawing and
/// comments parts, its threaded comments part, every pivot cache
/// definition and every external link part of the workbook ("" or nil
/// for none).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Parts<'a> {
    pub sheet_rel_types: Vec<String>,
    pub drawing: &'a str,
    pub vml: &'a str,
    pub comments: &'a str,
    pub threaded_comments: &'a str,
    pub pivot_caches: Vec<&'a str>,
    pub external_links: Vec<&'a str>,
}

/// Guard refuses e when it would cut or move a construct on the refused
/// list that lives outside the sheet's own XML (each a *Refused naming
/// it): a pivot table on the sheet (a pivotTable relationship type in
/// SheetRelTypes) or a pivot cache whose worksheetSource, or a rangeSet
/// of whose consolidation, in this workbook, names the sheet at or after the point; drawing anchors (xdr:from/xdr:to rows or
/// columns) at or after the point; VML anchors (x:Anchor) of what is not a
/// comment's box at or after the point; an external link part whose sheetNames list the
/// sheet. Nothing at or after the point is never a refusal.
///
/// Comments, their boxes and threads are no refusal: the result is whether
/// one is at or after the point, for the caller to move.
pub fn guard<'a>(p: &Parts<'a>, sheet: &str, e: &xlsx_formula::Edit) -> Result<bool> {
    let mut comments = false;
    for rel in &p.sheet_rel_types {
        if rel == ooxml_ctypes::REL_PIVOT_TABLE {
            return Err(Refused {
                construct: format!("a pivot table on {sheet}"),
            }
            .into());
        }
    }
    let groups: [(&str, &[&'a str]); 6] = [
        ("drawing", &[p.drawing]),
        ("VML drawing", &[p.vml]),
        ("threaded comment", &[p.threaded_comments]),
        ("comment", &[p.comments]),
        ("pivot cache", &p.pivot_caches),
        ("external link", &p.external_links),
    ];
    for (kind, parts) in groups {
        for src in parts {
            if src.is_empty() {
                continue;
            }
            let mut v = GuardVisitor {
                kind,
                sheet,
                edit: e,
                ns: Default::default(),
                stack: Vec::new(),
                text: String::new(),
                hit: false,
                comments: false,
                note: None,
            };
            if let Err(err) = ooxml_tree::scan_borrowed(src, &mut v) {
                return Err(errorf!(wrap err; "checking {kind}: {err}"));
            }
            comments |= v.comments;
            if v.hit {
                let an = if kind == "external link" { "an" } else { "a" };
                return Err(Refused {
                    construct: format!("{an} {kind} on {sheet}"),
                }
                .into());
            }
        }
    }
    Ok(comments)
}

/// Note is what an x:ClientData of a comment's box has said so far: its cell,
/// and whether that or the box reaches the point.
#[derive(Default)]
struct Note {
    row: Option<i64>,
    col: Option<i64>,
    hit: bool,
}

pub(crate) struct GuardVisitor<'g, 'a> {
    pub(crate) kind: &'g str,
    pub(crate) sheet: &'g str,
    pub(crate) edit: &'g xlsx_formula::Edit,
    pub(crate) ns: ooxml_tree::ScanStack<'a>,
    pub(crate) stack: Vec<&'a str>,
    pub(crate) text: String,
    pub(crate) hit: bool,
    /// Whether a comment or a comment's box reaches the point.
    pub(crate) comments: bool,
    /// The comment whose box the open x:ClientData describes: its cell as far
    /// as read, and whether the box or the cell reaches the point.
    note: Option<Note>,
}

impl<'a> ooxml_tree::ScanVisitor<'a> for GuardVisitor<'_, 'a> {
    /// Start records whether an element of the visited part reaches the edit point.
    fn start(&mut self, n: ScanNode<'a>) -> Result<()> {
        let name = n.local();
        self.stack.push(name);
        self.ns.push(n);
        self.text.clear();
        match self.kind {
            "pivot cache" if xlsx_sml::pivot_source(&self.ns, n) => {
                if strings::equal_fold(&n.attr("sheet").unwrap_or_default(), self.sheet) {
                    match n.attr("ref") {
                        None => self.hit = true,
                        Some(ref_) => self.hit |= self.range_hit(&ref_)?,
                    }
                }
            }
            "external link" if name == "sheetName" && self.parent() == "sheetNames" => {
                self.hit |= strings::equal_fold(&n.attr("val").unwrap_or_default(), self.sheet);
            }
            "comment" | "threaded comment" if matches!(name, "comment" | "threadedComment") => {
                if let Some(ref_) = n.attr("ref") {
                    self.comments |= self.range_hit(&ref_)?;
                }
            }
            "VML drawing" if name == "ClientData" => {
                self.note = (n.attr("ObjectType").as_deref() == Some("Note")).then(Note::default);
            }
            _ => {}
        }
        Ok(())
    }

    /// End records whether a drawing or VML anchor coordinate reaches the edit point.
    fn end(&mut self, n: ScanNode<'a>) -> Result<()> {
        let name = n.local();
        let text = std::mem::take(&mut self.text);
        let text = strings::trim_space(&text);
        if self.kind == "drawing"
            && matches!(self.parent(), "from" | "to")
            && name == if self.rows() { "row" } else { "col" }
        {
            self.coordinate(text)?;
        }
        if self.kind == "VML drawing" {
            if name == if self.rows() { "Row" } else { "Column" } {
                self.coordinate(text)?;
            }
            if name == "Anchor" {
                let fields = strings::split(text, ",");
                if fields.len() != 8 {
                    return Err(errorf!("invalid VML anchor {}", q(text)));
                }
                for i in if self.rows() { [2, 6] } else { [0, 4] } {
                    self.coordinate(strings::trim_space(fields[i]))?;
                }
            }
            if let Some(note) = &mut self.note {
                let cell = gostd::strconv::atoi(text).ok().map(|n| n + 1);
                match name {
                    "Row" => note.row = cell,
                    "Column" => note.col = cell,
                    _ => {}
                }
            }
            if name == "ClientData"
                && let Some(note) = self.note.take()
                && note.hit
            {
                // A box that names no cell cannot follow it.
                match (note.row, note.col) {
                    (Some(_), Some(_)) => self.comments = true,
                    _ => self.hit = true,
                }
            }
        }
        self.stack.pop();
        self.ns.pop();
        Ok(())
    }

    /// Leaf accumulates text-node content for a later anchor check.
    fn leaf(&mut self, n: ScanNode<'a>) -> Result<()> {
        if n.kind() == ooxml_tree::Kind::TextNode {
            self.text.push_str(n.raw());
        }
        Ok(())
    }
}

impl<'a> GuardVisitor<'_, 'a> {
    /// parent is the local name of the element around the open one, "" for
    /// the root.
    fn parent(&self) -> &'a str {
        self.stack.iter().rev().nth(1).copied().unwrap_or_default()
    }

    /// rows reports whether the edit inserts or deletes rows.
    pub(crate) fn rows(&self) -> bool {
        matches!(self.edit.kind, EditKind::InsertRows | EditKind::DeleteRows)
    }

    /// rangeHit reports whether reference s reaches the edit point, erroring on a bad reference.
    pub(crate) fn range_hit(&self, s: &str) -> Result<bool> {
        let Some(r) = xlsx_formula::parse_range(s) else {
            return Err(errorf!("invalid reference {}", q(s)));
        };
        if self.rows() {
            return Ok(r.kind == RangeKind::Cols || r.from.row.max(r.to.row) >= self.edit.at);
        }
        Ok(r.kind == RangeKind::Rows || r.from.col.max(r.to.col) >= self.edit.at)
    }

    /// coordinate records an anchor coordinate at or after the edit point, erroring when invalid.
    pub(crate) fn coordinate(&mut self, s: &str) -> Result<()> {
        match gostd::strconv::atoi(s) {
            Ok(n) if n >= 0 => {
                if n >= self.edit.at - 1 {
                    match &mut self.note {
                        Some(note) => note.hit = true,
                        None => self.hit = true,
                    }
                }
                Ok(())
            }
            _ => Err(errorf!("invalid anchor coordinate {}", q(s))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::tests::{edit, is_refused};
    use EditKind::*;

    #[test]
    fn parts_after_the_point() {
        let e = edit(InsertRows, 3, 1);
        for (name, p, want) in [
            (
                "comment before",
                Parts {
                    comments: r#"<comments><comment ref="A2"/></comments>"#,
                    ..Default::default()
                },
                false,
            ),
            (
                "pivot before",
                Parts {
                    pivot_caches: vec![
                        r#"<cache><worksheetSource sheet="budget" ref="A1:B2"/></cache>"#,
                    ],
                    ..Default::default()
                },
                false,
            ),
            (
                "pivot crossing",
                Parts {
                    pivot_caches: vec![
                        r#"<cache><worksheetSource sheet="budget" ref="A1:B3"/></cache>"#,
                    ],
                    ..Default::default()
                },
                true,
            ),
            (
                "external",
                Parts {
                    external_links: vec![
                        r#"<external><sheetNames><sheetName val="BUDGET"/></sheetNames></external>"#,
                    ],
                    ..Default::default()
                },
                true,
            ),
            (
                "vml",
                Parts {
                    vml: "<xml><Anchor>0, 0, 0, 0, 1, 0, 2, 0</Anchor></xml>",
                    ..Default::default()
                },
                true,
            ),
        ] {
            let got = guard(&p, "Budget", &e);
            assert_eq!(got.is_err(), want, "{name}: {got:?}");
            assert!(!want || is_refused(got), "{name}");
        }
        // Comments and their boxes are the caller's to move.
        let note = "<xml><ClientData ObjectType=\"Note\"><Anchor>0, 0, 0, 0, 1, 0, 2, 0</Anchor><Row>0</Row><Column>0</Column></ClientData></xml>";
        for (p, want) in [
            (
                Parts {
                    threaded_comments: r#"<comments><threadedComment ref="A3"/></comments>"#,
                    ..Default::default()
                },
                true,
            ),
            (
                Parts {
                    comments: r#"<comments><comment ref="A2"/></comments>"#,
                    ..Default::default()
                },
                false,
            ),
            (
                Parts {
                    vml: note,
                    ..Default::default()
                },
                true,
            ),
        ] {
            assert_eq!(guard(&p, "Budget", &e).unwrap(), want, "{p:?}");
        }
    }

    #[test]
    fn drawings_and_pivot_tables() {
        let drawing = r#"<xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing"><xdr:twoCellAnchor><xdr:from><xdr:col>0</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>4</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:to><xdr:col>3</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>9</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to></xdr:twoCellAnchor></xdr:wsDr>"#;
        let p = Parts {
            drawing,
            ..Default::default()
        };
        assert!(is_refused(guard(&p, "Budget", &edit(InsertRows, 2, 1))));
        assert!(guard(&p, "Budget", &edit(InsertRows, 20, 1)).is_ok());
        let p = Parts {
            sheet_rel_types: vec![ooxml_ctypes::REL_PIVOT_TABLE.into()],
            ..Default::default()
        };
        assert!(is_refused(guard(&p, "Budget", &edit(InsertRows, 2, 1))));
    }

    // A pivot cache's consolidation ranges are guarded as its worksheet
    // source is.
    #[test]
    fn consolidation_ranges() {
        let cache = r#"<cache><cacheSource type="consolidation"><consolidation><rangeSets><rangeSet ref="A10:B20" sheet="Data"/></rangeSets></consolidation></cacheSource></cache>"#;
        for (sheet, at, refuse) in [
            ("Data", 5, true),
            ("data", 20, true),
            ("Data", 21, false),
            ("Other", 5, false),
        ] {
            let p = Parts {
                pivot_caches: vec![cache],
                ..Default::default()
            };
            let got = guard(&p, sheet, &edit(InsertRows, at, 1));
            assert_eq!(is_refused(got), refuse, "{sheet} at {at}");
        }
    }

    // A pivot cache's source in another workbook does not count as a range
    // of the sheet it shares a name with.
    #[test]
    fn other_workbook() {
        for name in ["rangeSet", "worksheetSource"] {
            let cache = format!(
                r#"<cache xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><{name} ref="A1:B9" sheet="Data" r:id="rId1"/></cache>"#
            );
            let p = Parts {
                pivot_caches: vec![&cache],
                ..Default::default()
            };
            guard(&p, "Data", &edit(InsertRows, 3, 1)).unwrap();
        }
    }
}
