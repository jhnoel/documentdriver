use crate::*;
use gostd::{Error, Result};
use ooxml_tree::ScanNode;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Dangling is what the input's worksheets name past the cellXfs list,
/// as the integrity check found it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dangling {
    /// XF holds each cellXfs index past the list that a cell, row or
    /// column style names.
    pub xf: BTreeSet<i64>,
    /// XFMore is set when a worksheet names more distinct such indices
    /// than the check keeps by value: every index past the list may be
    /// named.
    pub xf_more: bool,
}

impl Workspace {
    /// SetDangling sets the source of the input's dangling indices: fn is
    /// called at most once, at the plan's first cellXfs append. Without one
    /// (a workspace no plan runs on) no append is refused for it.
    pub fn set_dangling(&self, fn_: Rc<dyn Fn() -> Dangling>) {
        *self.dangling_fn.borrow_mut() = Some(fn_);
    }
}

impl Styles {
    /// xfNamedAt returns *Unreadable when a cell, row or column style of the
    /// workbook as the plan has left it names cellXfs index id, the index
    /// apply is about to append at. The first call records the input's
    /// dangling indices (danglingFn) and the list's length then (the
    /// input's); an id they do not name passes, and one they name (or may)
    /// is judged by a scan of the worksheets as they are now, whose result
    /// replaces the record.
    pub(crate) fn xf_named_at(&self, id: i64) -> Result<()> {
        let w = &self.w;
        let source = w.dangling_fn.borrow().clone();
        let Some(source) = source else {
            return Ok(());
        };
        let kept = w.dangling.borrow().clone();
        let dangling = match kept {
            Some(d) => d,
            None => {
                let d = Rc::new(source());
                *w.dangling.borrow_mut() = Some(d.clone());
                w.xfs_in.set(id);
                d
            }
        };
        if !dangling.xf.contains(&id) && !dangling.xf_more {
            return Ok(());
        }
        let xfs_in = w.xfs_in.get();
        let now = w.xf_scan_from(xfs_in)?;
        *w.dangling.borrow_mut() = Some(Rc::new(Dangling {
            xf: now.keys().copied().collect(),
            xf_more: false,
        }));
        let Some(place) = now.get(&id) else {
            return Ok(());
        };
        let mut target = self.part.borrow().clone();
        if target.is_empty() {
            target = w.wb.clone();
        }
        let detail = format!(
            "a cell, row or column style of the input names cellXfs entry {id}, which does not exist ({place} with {xfs_in} cell formats); the tool does not add a cell format there"
        );
        Err(Error::of(Unreadable { target, detail }))
    }
}

impl Workspace {
    /// xfScanFrom returns the cellXfs indices of at least from that a cell,
    /// row or column style of a worksheet names, as the plan has left the
    /// worksheets (an open sheet's current text, Sheet.Text; any other's
    /// through partText), each with the first place naming it in tab order
    /// ("style 5 at Budget!A1"). A worksheet that cannot be read or is not
    /// well formed is skipped: nothing reads a style from it.
    pub(crate) fn xf_scan_from(&self, from: i64) -> Result<BTreeMap<i64, String>> {
        let mut named = BTreeMap::new();
        let sheets = self.sheets.borrow().clone();
        for r in sheets {
            if r.part.is_empty() || r.kind != SheetKind::KindWorksheet {
                continue;
            }
            let mut scan = |src: &str| {
                let mut v = XfScan {
                    sheet: r.name.clone(),
                    from,
                    ..Default::default()
                };
                v.scan(src);
                for (id, place) in v.named {
                    named.entry(id).or_insert(place);
                }
            };
            let open = self.open.borrow().get(&opc::part_key(&r.part)).cloned();
            match open {
                Some(s) => scan(&s.text()?),
                None => {
                    self.part_text_(&r.part, &mut scan)?;
                }
            }
        }
        Ok(named)
    }
}

/// xfScan is the tree.Scan visitor of xfScanFrom over one worksheet: it
/// records each cellXfs index of at least from that a c or row s, or a
/// col style, of the SpreadsheetML main namespace names, with the first
/// place naming it, in the integrity check's words.
#[derive(Default)]
pub(crate) struct XfScan<'a> {
    pub(crate) ns: ooxml_tree::ScanStack<'a>,
    pub(crate) sheet: String,
    pub(crate) from: i64,
    pub(crate) row: i64,
    pub(crate) named: BTreeMap<i64, String>,
}

impl<'a> ooxml_tree::ScanVisitor<'a> for XfScan<'a> {
    /// Start records the style an element names.
    fn start(&mut self, n: ScanNode<'a>) -> Result<()> {
        self.ns.push(n);
        if !xlsx_sml::is_main(self.ns.space(n)) {
            return Ok(());
        }
        let local = n.local();
        let attr = match local {
            "row" => {
                self.row += 1;
                if let Some(i) = n.attr("r").and_then(|r| xlsx_sml::parse_index(&r)) {
                    self.row = i;
                }
                "s"
            }
            "c" => "s",
            "col" => "style",
            _ => return Ok(()),
        };
        let Some(val) = n.attr(attr) else {
            return Ok(());
        };
        let Some(i) = xlsx_sml::parse_index(&val).filter(|&i| i >= self.from) else {
            return Ok(());
        };
        if self.named.contains_key(&i) {
            return Ok(());
        }
        let row = || format!("row {}", self.row);
        let place = match local {
            "row" => row(),
            "c" => n.attr("r").map_or_else(row, |r| r.into_owned()),
            _ => format!("column {}", n.attr("min").unwrap_or_default()),
        };
        self.named
            .insert(i, format!("style {val} at {}!{place}", self.sheet));
        Ok(())
    }

    /// End pops the element's namespace declarations.
    fn end(&mut self, _n: ScanNode<'a>) -> Result<()> {
        self.ns.pop();
        Ok(())
    }

    /// Leaf ignores text and other leaves.
    fn leaf(&mut self, _n: ScanNode<'a>) -> Result<()> {
        Ok(())
    }
}

impl<'a> XfScan<'a> {
    /// scan scans src, keeping what it found only when src is well formed.
    pub(crate) fn scan(&mut self, src: &'a str) {
        if ooxml_tree::scan_borrowed(src, self).is_err() {
            self.named.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_first_place_of_each_style() {
        let src = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cols><col min="2" max="3" style="6"/></cols><sheetData><row s="7"><c r="A1" s="5"/><c s="6"/></row><row r="9"><c s="8"/><c s="5"/><c s="2"/></row><row s="9"/></sheetData></worksheet>"#;
        let mut v = XfScan {
            sheet: "Budget".into(),
            from: 5,
            ..Default::default()
        };
        v.scan(src);
        let got: Vec<&str> = v.named.values().map(String::as_str).collect();
        assert_eq!(
            got,
            [
                "style 5 at Budget!A1",
                "style 6 at Budget!column 2",
                "style 7 at Budget!row 1",
                "style 8 at Budget!row 9",
                "style 9 at Budget!row 10",
            ]
        );
        // A worksheet that is not well formed names nothing.
        let mut v = XfScan {
            from: 5,
            ..Default::default()
        };
        let src = src.replace("</sheetData>", "");
        v.scan(&src);
        assert!(v.named.is_empty());
    }
}
