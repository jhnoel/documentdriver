use crate::*;
use gostd::strconv::atoi;
use gostd::{Error, Result, errorf};
use ooxml_edit::Handle;
use ooxml_tree::{Document, Node};
use std::rc::Rc;
use vsdx_sheet::Key;
use vsdx_vsd as vsd;

/// writtenSheet is one shape or page sheet element whose cells the plan
/// wrote, and its part.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct WrittenSheet {
    pub(crate) part: String,
    pub(crate) el: Node,
}

impl Workspace {
    /// noteWritten records that the plan writes cells of the sheet el of
    /// part, once per element, in first-write order.
    pub(crate) fn note_written(&self, part: &str, el: Node) {
        if self.sheet_seen.borrow_mut().insert(el, true).is_none() {
            self.sheets.borrow_mut().push(WrittenSheet {
                part: part.to_string(),
                el,
            });
        }
    }

    /// cellTarget returns the core's target handle on the sheet el of part
    /// (labelled label) for a cell write, recording el for SettleCells.
    pub(crate) fn cell_target(&self, part: &str, label: &str, el: Node) -> Rc<Handle> {
        self.note_written(part, el);
        self.core.target(part, label, &[el])
    }
}

/// Settlement is a judge's ruling on one written cell (SettleCells).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum Settlement {
    #[default]
    Keep = 0,
    Restore = 1,
    Drop = 2,
    Follow = 3,
}

/// WrittenCell is one cell SettleCells offers its judge: the sheet it
/// belongs to (a Shape or PageSheet element), its key in that sheet,
/// whether the plan made it, its V, U and F now, and, for a cell of the
/// input, the V, U and F the input stored ("" for an attribute it had
/// not; HadV says whether it had a V).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct WrittenCell {
    /// Part is the name of the part that holds Sheet.
    pub part: String,
    pub sheet: Option<Node>,
    pub key: vsdx_sheet::Key,
    pub made: bool,
    /// PageSheet is true for a cell of a page's PageSheet (pages.xml).
    pub page_sheet: bool,
    pub v: String,
    pub u: String,
    pub f: String,
    pub orig_v: String,
    pub orig_u: String,
    pub orig_f: String,
    pub had_v: bool,
}

impl Workspace {
    /// SettleCells offers judge each cell the plan changed or made in the
    /// sheets of the input whose cells it wrote, and carries out its
    /// rulings, a sheet at a time once all its cells are judged (Follow
    /// depends on the others): Restore puts the input's V, U and F of an input cell back
    /// byte for byte (core.Handle.RestoreAttr), Drop removes a cell the
    /// plan made, then the Row and the Section that held it when the plan
    /// made them and they are now empty. A ruling that does not fit the
    /// cell (Restore of a made cell, Drop of an input cell) is ignored. A
    /// sheet that is no longer in its part's tree, or that the plan made,
    /// is skipped, and so is one whose part went with its page. Each sheet is
    /// walked once, into changed or made elements only, not into its nested
    /// shapes. Call it after the plan's last operation, before anything
    /// decides which parts the plan wrote.
    pub fn settle_cells(&self, judge: &mut dyn FnMut(&WrittenCell) -> Settlement) -> Result<()> {
        let sheets = self.sheets.borrow().clone();
        for s in &sheets {
            if !self.pkg.has(&s.part) {
                continue;
            }
            let d = self.core.tree(&s.part).map_err(wrap_edit)?;
            let Some(root) = d.root() else { continue };
            if !in_tree(s.el, root) || self.core.created(s.el) || !s.el.modified() {
                continue;
            }
            let h = self.core.target(&s.part, "settle", &[s.el]);
            let page = is_elem(s.el, vsd::ELEM_PAGE_SHEET);
            let mut judged: Vec<JudgedCell> = Vec::new();
            let mut kept = false;
            for c in written_cells(&self.core, s.el) {
                let Some(wc) = self.written_cell(d, &s.part, s.el, c, page) else {
                    continue;
                };
                let ruling = judge(&wc);
                kept = kept || ruling == Settlement::Keep;
                judged.push(JudgedCell { c, wc, ruling });
            }
            for j in &judged {
                let ruling = match j.ruling {
                    Settlement::Follow if kept => Settlement::Keep,
                    Settlement::Follow if j.wc.made => Settlement::Drop,
                    Settlement::Follow => Settlement::Restore,
                    ruling => ruling,
                };
                self.settle_cell(&h, s.el, j.c, &j.wc, ruling)?;
            }
        }
        Ok(())
    }
}

/// judgedCell is one written cell of a sheet, what SettleCells offered
/// the judge for it, and the judge's ruling.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct JudgedCell {
    pub(crate) c: Node,
    pub(crate) wc: WrittenCell,
    pub(crate) ruling: Settlement,
}

impl Workspace {
    /// writtenCell returns what SettleCells offers the judge for cell c of
    /// sheet el (in document d of part), and false for a cell with no key
    /// or a changed cell that is not of the input.
    pub(crate) fn written_cell(
        &self,
        d: Document,
        part: &str,
        el: Node,
        c: Node,
        page: bool,
    ) -> Option<WrittenCell> {
        let key = cell_key(el, c)?;
        let attr = |name: &str| c.attr(name).unwrap_or_default().into_owned();
        let mut wc = WrittenCell {
            part: part.to_string(),
            sheet: Some(el),
            key,
            made: self.core.created(c),
            page_sheet: page,
            v: attr("V"),
            u: attr("U"),
            f: attr("F"),
            ..WrittenCell::default()
        };
        if !wc.made {
            c.span_in(d)?;
            let v = c.original_attr("V");
            wc.had_v = v.is_some();
            wc.orig_v = v.unwrap_or_default().into_owned();
            wc.orig_u = c.original_attr("U").unwrap_or_default().into_owned();
            wc.orig_f = c.original_attr("F").unwrap_or_default().into_owned();
        }
        Some(wc)
    }

    /// settleCell carries out ruling on cell c of sheet el (offered as wc),
    /// through handle h.
    pub(crate) fn settle_cell(
        &self,
        h: &Handle,
        el: Node,
        c: Node,
        wc: &WrittenCell,
        ruling: Settlement,
    ) -> Result<()> {
        let cell_err = |err: Error| errorf!(wrap err; "vsdx edit: cell {}: {err}", wc.key.cell);
        match ruling {
            Settlement::Restore if !wc.made => {
                for a in ["V", "U", "F"] {
                    h.restore_attr(c, a).map_err(cell_err)?;
                }
            }
            Settlement::Drop if wc.made => {
                let mut at = c.parent();
                h.remove_node(c).map_err(cell_err)?;
                while let Some(p) = at {
                    if p == el || !self.made_empty(p) {
                        break;
                    }
                    at = p.parent();
                    h.remove_node(p)
                        .map_err(|err| errorf!(wrap err; "vsdx edit: {}: {err}", p.local()))?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// inTree reports whether n is root or inside it, walking the parent
/// chain no further than the tokenizer's depth cap.
pub(crate) fn in_tree(n: impl Into<Option<Node>>, root: Node) -> bool {
    let mut at = n.into();
    for _ in 0..=ooxml_tree::MAX_DEPTH + 1 {
        match at {
            None => return false,
            Some(n) if n == root => return true,
            Some(n) => at = n.parent(),
        }
    }
    false
}

/// writtenCells returns the Cell elements of sheet el that the plan
/// changed or made, in document order: el's own cells and those of its
/// Sections and Rows, descending only into elements that changed or
/// that the plan made, and never into a nested Shapes.
pub(crate) fn written_cells(cw: &ooxml_edit::Workspace, el: Node) -> Vec<Node> {
    /// walk collects under n, a sheet (depth 0), section or row.
    fn walk(cw: &ooxml_edit::Workspace, n: Node, depth: i64, out: &mut Vec<Node>) {
        for c in n.elements_seq() {
            if !vsd::is_main(c.space()) {
                continue;
            }
            match c.local() {
                vsd::ELEM_CELL if c.modified() || cw.created(c) => out.push(c),
                vsd::ELEM_SECTION | vsd::ELEM_ROW
                    if depth < 2 && (c.modified() || cw.created(c)) =>
                {
                    walk(cw, c, depth + 1, out)
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(cw, el, 0, &mut out);
    out
}

/// cellKey returns the sheet key of Cell c of sheet el, as sheet.Index
/// keys it: a cell of el itself, of a Section, or of a named or indexed
/// Row of a Section. It reports false for a cell, row or section it
/// cannot key (no name, a bad IX).
pub(crate) fn cell_key(el: Node, c: Node) -> Option<vsdx_sheet::Key> {
    let name = c.attr("N").filter(|n| !n.is_empty())?;
    let mut p = c.parent()?;
    if p == el {
        return Some(vsdx_sheet::shape_cell(name.clone()));
    }
    let mut row = None;
    if is_elem(p, vsd::ELEM_ROW) {
        row = Some(p);
        p = p.parent()?;
    }
    if !is_elem(p, vsd::ELEM_SECTION) || p.parent() != Some(el) {
        return None;
    }
    let sec = p.attr("N").filter(|n| !n.is_empty())?;
    let section_ix = match p.attr("IX") {
        Some(v) => atoi(&v).ok().filter(|ix| *ix >= 0)?,
        None => -1,
    };
    let mut k = Key {
        section: sec,
        section_ix,
        row_ix: -1,
        cell: name,
        ..Key::default()
    };
    if let Some(row) = row {
        (k.row, k.row_ix) = recompute_row_id(row)?;
    }
    Some(k)
}
