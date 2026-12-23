use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

gostd::sentinel! {
    /// ErrMergeCut: deleting the rows or columns would remove the cell
    /// that holds a merged region while the region reaches past them, so
    /// what the remaining part shows is not determined.
    pub fn err_merge_cut = "the change cuts a merged cell"
}

gostd::sentinel! {
    /// ErrLastLine: a table keeps at least one row and one column.
    pub fn err_last_line = "a table keeps at least one row and one column"
}

/// Line is a table's row or column axis.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum Line {
    #[default]
    Rows = 0,
    Columns = 1,
}

impl Line {
    /// String returns "row" or "column".
    pub fn string(self) -> String {
        match self {
            Line::Rows => "row",
            Line::Columns => "column",
        }
        .to_string()
    }
}

impl std::fmt::Display for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.string())
    }
}

/// maxEMU is the largest ST_PositiveCoordinate, the frame's a:ext cx and
/// cy, and the largest ST_Coordinate (a:ST_CoordinateUnqualified), a row's
/// height or a column's width; minCoord is the smallest ST_Coordinate
/// (internal/ooxml/schema, dml_table.go).
pub(crate) const MAX_EMU: i64 = 27273042316900;

pub(crate) const MIN_COORD: i64 = -27273042329600;

/// SizeError is a table size outside the range its schema type allows:
/// a stored row height, column width or frame size (Stored, wrapped in
/// ErrTableUnreadable: the table cannot be edited along that axis), or
/// the frame size an edit would write. Sizes are EMU; Describe words the
/// error in a plan's units.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SizeError {
    /// "column 2's width", "the table's height"
    pub what: String,
    /// the size, exact up to float64 when it overflows int64
    pub emu: f64,
    pub min: f64,
    pub max: f64,
    pub stored: bool,
}

impl gostd::ErrorValue for SizeError {
    fn message(&self) -> String {
        self.describe(&mut |v| gostd::strconv::format_float(v, 'f', -1, 64) + " EMU")
    }
}

impl SizeError {
    /// Describe words the error with length formatting each size in a
    /// plan's units.
    pub fn describe(&self, length: &mut dyn FnMut(f64) -> String) -> String {
        let (emu, min, max) = (length(self.emu), length(self.min), length(self.max));
        if self.stored {
            return format!(
                "{} is {emu}, outside the {min} to {max} the schema allows",
                self.what
            );
        }
        format!(
            "{} would be {emu}, outside the {min} to {max} a table frame holds",
            self.what
        )
    }
}

/// extent returns "width" for columns, "height" for rows.
pub(crate) fn extent(l: Line) -> &'static str {
    match l {
        Line::Columns => "width",
        Line::Rows => "height",
    }
}

/// checkSizes refuses an edit along l of a branch whose stored sizes
/// along l leave their schema range: a row height or column width
/// outside ST_Coordinate, or a frame size outside ST_PositiveCoordinate
/// (ErrTableUnreadable with a *SizeError).
pub(crate) fn check_sizes(b: &TableBranch, l: Line) -> std::result::Result<(), gostd::Error> {
    let unreadable = |what: String, emu: i64, min: i64| {
        let err = gostd::Error::of(SizeError {
            what,
            emu: emu as f64,
            min: min as f64,
            max: MAX_EMU as f64,
            stored: true,
        });
        gostd::errorf!(wrap err_table_unreadable(), err; "{}: {err}", err_table_unreadable())
    };
    let (cur, sizes) = b.sizes(l);
    if !(0..=MAX_EMU).contains(&cur) {
        return Err(unreadable(format!("the frame's {}", extent(l)), cur, 0));
    }
    for (i, v) in sizes.iter().enumerate() {
        if v.0 < MIN_COORD || v.0 > MAX_EMU {
            return Err(unreadable(
                format!("{l} {}'s {}", i + 1, extent(l)),
                v.0,
                MIN_COORD,
            ));
        }
    }
    Ok(())
}

/// tableBranch is one mc:AlternateContent branch of a table frame, read
/// before an edit: the grid, the frame's a:ext and its size.
#[derive(Clone, Debug)]
pub(crate) struct TableBranch {
    pub(crate) ext: Node,
    pub(crate) grid: pptx_derive::Table,
    /// the a:tr and a:gridCol elements, in order
    pub(crate) rows: Vec<Node>,
    pub(crate) cols: Vec<Node>,
    pub(crate) cx: pptx_derive::EMU,
    pub(crate) cy: pptx_derive::EMU,
}

impl Workspace {
    /// tableBranches resolves the table frame at ref in every branch and
    /// reads each branch's grid. Every part of the grid (widths, heights,
    /// cells) and the frame's size must be readable, since an edit changes
    /// them all: ErrTableUnreadable otherwise. ErrNoObject for an object that
    /// is not a table.
    pub(crate) fn table_branches(
        &self,
        ref_: &Ref,
    ) -> std::result::Result<(Vec<TableBranch>, Vec<Node>), gostd::Error> {
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        let br = counterparts(e)?;
        let mut out = Vec::with_capacity(br.len());
        for &b in &br {
            let tbl = if pptx_derive::is(b, pptx_derive::PML, "graphicFrame") {
                pptx_derive::table_elem(b)
            } else {
                None
            };
            let tbl = match tbl {
                None => {
                    gostd::bail!(wrap err_no_object(); "{}: the object is not a table, so it has no rows or columns", err_no_object())
                }
                Some(None) => {
                    gostd::bail!(wrap err_table_unreadable(); "{}: the frame has no a:tbl", err_table_unreadable())
                }
                Some(Some(tbl)) => tbl,
            };
            let grid = pptx_derive::read_table(tbl);
            if let Some(err) = [&grid.cells_err, &grid.cols_err, &grid.rows_err]
                .into_iter()
                .flatten()
                .next()
            {
                gostd::bail!(wrap err_table_unreadable(), err; "{}: {err}", err_table_unreadable());
            }
            let ext = pptx_derive::path(b, pptx_derive::PML, &["xfrm"]);
            let ext = pptx_derive::child(ext, pptx_derive::DML, "ext");
            let (cx, cy) = (
                pptx_derive::attr_emu(ext, "cx"),
                pptx_derive::attr_emu(ext, "cy"),
            );
            let (ext, cx, cy) = match (ext, cx, cy) {
                (Some(ext), Ok(cx), Ok(cy)) => (ext, cx, cy),
                (_, cx, cy) => {
                    let err = gostd::errors::join(cx.err().into_iter().chain(cy.err()).collect())
                        .unwrap_or_else(pptx_derive::err_absent);
                    gostd::bail!(wrap err_table_unreadable(), err; "{}: the frame's size: {err}", err_table_unreadable());
                }
            };
            let rows = tbl
                .elements_seq()
                .filter(|&c| pptx_derive::is(c, pptx_derive::DML, "tr"))
                .collect();
            let mut cols = Vec::new();
            if let Some(g) = pptx_derive::child(tbl, pptx_derive::DML, "tblGrid") {
                cols.extend(
                    g.elements_seq()
                        .filter(|&c| pptx_derive::is(c, pptx_derive::DML, "gridCol")),
                );
            }
            out.push(TableBranch {
                ext,
                grid,
                rows,
                cols,
                cx,
                cy,
            });
        }
        Ok((out, br))
    }
}

impl TableBranch {
    /// sizes returns the frame's size and the lines' sizes along l.
    fn sizes(&self, l: Line) -> (i64, &[pptx_derive::EMU]) {
        match l {
            Line::Rows => (self.cy.0, &self.grid.rows),
            Line::Columns => (self.cx.0, &self.grid.cols),
        }
    }

    /// count returns the number of rows or columns of the branch.
    pub(crate) fn count(&self, l: Line) -> i64 {
        match l {
            Line::Columns => self.cols.len() as i64,
            Line::Rows => self.rows.len() as i64,
        }
    }
}

/// span returns a cell's span along l: rowSpan for rows, gridSpan for
/// columns.
pub(crate) fn span(c: pptx_derive::TableCell, l: Line) -> i64 {
    match l {
        Line::Columns => c.grid_span,
        Line::Rows => c.row_span,
    }
}

/// spanAttr is the attribute holding a cell's span along l.
pub(crate) fn span_attr(l: Line) -> &'static str {
    match l {
        Line::Columns => "gridSpan",
        Line::Rows => "rowSpan",
    }
}

/// anchor is a cell that holds a merged region along an axis: its
/// position (0-based, along the axis and across it) and its spans.
///
/// (Go: `anchor`)
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct AnchorInner {
    pub(crate) cell: pptx_derive::TableCell,
    /// index along the axis edited, and across it
    pub(crate) along: i64,
    pub(crate) over: i64,
    /// span along the axis, span across it
    pub(crate) span: i64,
    pub(crate) cross: i64,
}

/// anchors returns the cells of g that span more than one line along l
/// (and are not themselves merged away).
pub(crate) fn anchors(g: &pptx_derive::Table, l: Line) -> Vec<AnchorInner> {
    let mut out = spanning(g, l);
    out.retain(|a| !a.cell.merged());
    out
}

/// spanning returns every cell of g whose span along l is above 1, the
/// merged-away ones included: PowerPoint and Google Slides repeat a
/// block's gridSpan on the first cell of each row it covers (beside
/// vMerge) and its rowSpan on the first cell of each column (beside
/// hMerge), and an edit along l changes those as it changes the anchor's.
pub(crate) fn spanning(g: &pptx_derive::Table, l: Line) -> Vec<AnchorInner> {
    let mut out = Vec::new();
    for (r, row) in g.cells.iter().enumerate() {
        for (c, &cell) in row.iter().enumerate() {
            if span(cell, l) < 2 {
                continue;
            }
            let (r, c) = (r as i64, c as i64);
            out.push(match l {
                Line::Rows => AnchorInner {
                    cell,
                    along: r,
                    over: c,
                    span: cell.row_span,
                    cross: cell.grid_span,
                },
                Line::Columns => AnchorInner {
                    cell,
                    along: c,
                    over: r,
                    span: cell.grid_span,
                    cross: cell.row_span,
                },
            });
        }
    }
    out
}

/// LineIDs gives the fresh a16:rowId and a16:colId values of an edit: a
/// 32-bit value for a key, the same value for the same key within a
/// transaction (derived from the transaction's ids.Source). InsertLines
/// keys each value by the table, the axis, the new line's place among
/// the lines inserted and an attempt number, so that the ids a table
/// gets do not depend on what other operations of the plan minted.
pub type LineIDs = Rc<dyn Fn(&str) -> u32>;

impl Workspace {
    /// InsertLines inserts count empty rows (or columns) into the table frame
    /// at ref, before or after line at (1-based), in every branch, and
    /// declares the frame as the plan's target.
    ///
    /// Each new row copies row at's a:tr (its height and attributes, every
    /// cell's a:tcPr) and each new column copies, in every row, the cell in
    /// column at, with the a:gridCol's width; every new cell's text body
    /// keeps its a:bodyPr, a:lstStyle and its first paragraph's a:pPr and
    /// a:endParaRPr and loses all text (a cell without one gets an empty
    /// a:txBody). New cells lose their spans and merge flags, except where
    /// the insertion falls strictly inside a merged region: the anchor's span
    /// grows by count, with the copies of it the block's merged cells repeat,
    /// and the new cells it covers are merged into it (vMerge, hMerge). The frame's a:ext grows by the new lines' size. A copied
    /// a16:rowId or a16:colId gets a new value from ids, unique in the table
    /// (unusedID).
    pub fn insert_lines(
        &self,
        ref_: &Ref,
        l: Line,
        at: i64,
        count: i64,
        after: bool,
        ids: &mut dyn FnMut(&str) -> u32,
    ) -> std::result::Result<(), gostd::Error> {
        let (brs, frames) = self.table_branches(ref_)?;
        for b in &brs {
            if at < 1 || at > b.count(l) {
                gostd::bail!(wrap err_no_object(); "{}: the table has {} {l}s; there is no {l} {at}", err_no_object(), b.count(l));
            }
            check_sizes(b, l)?;
        }
        let h = self.core.target(&ref_.part, &ref_.string(), &frames);
        // One set of fresh ids for every branch, so that the branches stay
        // alike, unused in all of them.
        let mut used = HashSet::new();
        for b in &brs {
            used_line_ids(b, &mut used);
        }
        let mut fresh: Vec<u32> = Vec::new();
        for b in &brs {
            let mut k = 0;
            let mut next = || {
                if k == fresh.len() {
                    let v = unused_id(&used, &mut |attempt| {
                        ids(&format!("{ref_}/{l}/{k}/{attempt}"))
                    });
                    used.insert(v);
                    fresh.push(v);
                }
                k += 1;
                fresh[k - 1]
            };
            self.insert_branch(&h, &ref_.part, b, l, at - 1, count, after, &mut next)?;
        }
        Ok(())
    }
}

/// unusedID returns the first of candidate(0), candidate(1), ... that
/// used does not hold. Earlier operations of the plan probed the same keys
/// (a key names the table, the axis and the new line's place, not the
/// operation, so that an operation's ids depend only on the table it
/// edits), so the probe runs past every id the table holds; should the
/// hashed candidates all be taken, the first unused value after the last
/// one is returned, which exists while the table holds fewer than 2^32
/// ids.
pub(crate) fn unused_id(used: &HashSet<u32>, candidate: &mut dyn FnMut(i64) -> u32) -> u32 {
    let mut v = 0;
    for attempt in 0..used.len() as i64 + 64 {
        v = candidate(attempt);
        if !used.contains(&v) {
            return v;
        }
    }
    while used.contains(&v) {
        v = v.wrapping_add(1);
    }
    v
}

impl Workspace {
    /// insertBranch is InsertLines on one branch; at is 0-based.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert_branch(
        &self,
        h: &ooxml_edit::Handle,
        part: &str,
        b: &TableBranch,
        l: Line,
        at: i64,
        count: i64,
        after: bool,
        next: &mut dyn FnMut() -> u32,
    ) -> std::result::Result<(), gostd::Error> {
        // the boundary the new lines go in: before line p
        let p = if after { at + 1 } else { at };
        // Regions the insertion falls strictly inside grow; the new cells in
        // their columns (rows) are merged into them.
        let mut crossed: HashMap<i64, Covered> = HashMap::new(); // index across the axis -> what a new cell states
        for a in spanning(&b.grid, l) {
            if a.along < p && p < a.along + a.span {
                h.set_node_attr(
                    a.cell.elem,
                    span_attr(l),
                    &a.span.wrapping_add(count).to_string(),
                )?;
                if a.cell.merged() {
                    continue; // the block's anchor marks the new cells
                }
                for o in a.over..a.over + a.cross {
                    crossed.insert(o, covered_cell(l, o == a.over, a.cross));
                }
            }
        }
        let within = |i: usize| crossed.get(&(i as i64)).copied().unwrap_or_default();
        let start = |tmpl: Node| {
            if after {
                ooxml_edit::just_after(tmpl)
            } else {
                ooxml_edit::before(tmpl)
            }
        };
        let ix = at as usize;
        let size = match l {
            Line::Rows => {
                let tmpl = b.rows[ix];
                let mut pos = start(tmpl);
                for _ in 0..count {
                    let cp = self.core.copy(tmpl)?;
                    self.core.insert(part, pos, cp, &[])?;
                    pos = ooxml_edit::just_after(cp);
                    fresh_id(h, cp, "rowId", next)?;
                    let cells: Vec<Node> = cp
                        .elements_seq()
                        .filter(|&tc| pptx_derive::is(tc, pptx_derive::DML, "tc"))
                        .collect();
                    for (c, tc) in cells.into_iter().enumerate() {
                        self.empty_cell(h, part, tc, within(c))?;
                    }
                }
                b.grid.rows[ix]
            }
            Line::Columns => {
                let tmpl = b.cols[ix];
                let mut pos = start(tmpl);
                for _ in 0..count {
                    let cp = self.core.copy(tmpl)?;
                    self.core.insert(part, pos, cp, &[])?;
                    pos = ooxml_edit::just_after(cp);
                    fresh_id(h, cp, "colId", next)?;
                }
                for (r, row) in b.grid.cells.iter().enumerate() {
                    let tmpl = row[ix].elem;
                    let mut pos = start(tmpl);
                    for _ in 0..count {
                        let cp = self.core.copy(tmpl)?;
                        self.core.insert(part, pos, cp, &[])?;
                        pos = ooxml_edit::just_after(cp);
                        self.empty_cell(h, part, cp, within(r))?;
                    }
                }
                b.grid.cols[ix]
            }
        };
        resize(h, b, l, grown(b, l, size, count))
    }
}

/// Covered is what a new cell inside a merged region states: its merge
/// flags, and the attribute and value of the region's span across the axis
/// edited, for a cell that repeats it. The default is a cell outside every
/// region.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Covered {
    h_merge: bool,
    v_merge: bool,
    span: Option<(&'static str, i64)>,
}

/// covered_cell returns what a new cell inside a region along l states, as
/// PowerPoint writes a block's covered cells: the first across the axis is
/// merged along l only and repeats cross, the region's span across the
/// axis, when it is above 1; the others are merged both ways.
pub(crate) fn covered_cell(l: Line, first: bool, cross: i64) -> Covered {
    let across = match l {
        Line::Rows => Line::Columns,
        Line::Columns => Line::Rows,
    };
    Covered {
        h_merge: l == Line::Columns || !first,
        v_merge: l == Line::Rows || !first,
        span: (first && cross > 1).then(|| (span_attr(across), cross)),
    }
}

/// grown returns the frame's size along l once count new lines of size
/// each are added. Sizes are float64: checkSizes bounds the stored ones,
/// so the sum is exact wherever it is in range.
pub(crate) fn grown(b: &TableBranch, l: Line, size: pptx_derive::EMU, count: i64) -> f64 {
    b.sizes(l).0 as f64 + size.0 as f64 * count as f64
}

/// resize sets the frame's a:ext along l to v, refusing a size outside
/// ST_PositiveCoordinate (a *SizeError).
pub(crate) fn resize(
    h: &ooxml_edit::Handle,
    b: &TableBranch,
    l: Line,
    v: f64,
) -> std::result::Result<(), gostd::Error> {
    let attr = match l {
        Line::Columns => "cx",
        Line::Rows => "cy",
    };
    if v < 0.0 || v > MAX_EMU as f64 {
        return Err(gostd::Error::of(SizeError {
            what: format!("the table's {}", extent(l)),
            emu: v,
            min: 0.0,
            max: MAX_EMU as f64,
            stored: false,
        }));
    }
    h.set_node_attr(b.ext, attr, &(v as i64).to_string())
}

/// usedLineIDs adds the a16:rowId and a16:colId values the branch holds
/// to used.
pub(crate) fn used_line_ids(b: &TableBranch, used: &mut HashSet<u32>) {
    for &e in b.rows.iter().chain(&b.cols) {
        let Some(s) = line_id(e).and_then(|id| id.attr("val")) else {
            continue;
        };
        if let Ok(v) = gostd::strconv::parse_uint(&s, 10, 32) {
            used.insert(v as u32);
        }
    }
}

/// lineID returns the a16:rowId or a16:colId of a row or grid column
/// (in its a:extLst), or nil.
pub(crate) fn line_id(e: Node) -> Option<Node> {
    let lst = pptx_derive::child(e, pptx_derive::DML, "extLst")?;
    for ext in lst.elements_seq() {
        for c in ext.elements_seq() {
            if pptx_derive::is(c, pptx_derive::A16, "rowId")
                || pptx_derive::is(c, pptx_derive::A16, "colId")
            {
                return Some(c);
            }
        }
    }
    None
}

/// freshID gives the copied row or grid column e a new a16 id (local
/// rowId or colId), when it has one.
pub(crate) fn fresh_id(
    h: &ooxml_edit::Handle,
    e: Node,
    local: &str,
    next: &mut dyn FnMut() -> u32,
) -> std::result::Result<(), gostd::Error> {
    match line_id(e) {
        Some(id) if id.local() == local => h.set_node_attr(id, "val", &next().to_string()),
        _ => Ok(()),
    }
}

impl Workspace {
    /// emptyCell makes the new cell tc empty: no spans or merge flags but
    /// those of within, the merge it falls inside, its a:extLst removed, its text body reduced to the first paragraph's a:pPr and
    /// a:endParaRPr after a:bodyPr and a:lstStyle; a cell without a text body
    /// gets an empty one, first in the cell as CT_TableCell orders it.
    pub(crate) fn empty_cell(
        &self,
        h: &ooxml_edit::Handle,
        part: &str,
        tc: Node,
        within: Covered,
    ) -> std::result::Result<(), gostd::Error> {
        for a in ["gridSpan", "rowSpan", "hMerge", "vMerge"] {
            h.remove_node_attr(tc, a)?;
        }
        if let Some((attr, span)) = within.span {
            h.set_node_attr(tc, attr, &span.to_string())?;
        }
        if within.h_merge {
            h.set_node_attr(tc, "hMerge", "1")?;
        }
        if within.v_merge {
            h.set_node_attr(tc, "vMerge", "1")?;
        }
        if let Some(lst) = pptx_derive::child(tc, pptx_derive::DML, "extLst") {
            h.remove_node(lst)?;
        }
        let Some(body) = pptx_derive::child(tc, pptx_derive::DML, "txBody") else {
            return self.new_cell_body(part, tc);
        };
        let mut first = true;
        let mut drop = Vec::new();
        for c in body.elements_seq() {
            if !pptx_derive::is(c, pptx_derive::DML, "p") {
                continue;
            }
            if !first {
                drop.push(c);
                continue;
            }
            first = false;
            for pc in c.elements_seq() {
                if !pptx_derive::is(pc, pptx_derive::DML, "pPr")
                    && !pptx_derive::is(pc, pptx_derive::DML, "endParaRPr")
                {
                    drop.push(pc);
                }
            }
        }
        for n in drop {
            h.remove_node(n)?;
        }
        if first {
            // A body without a paragraph (not schema-valid) gets one.
            return self.insert_fragment(part, body, None, "<%[1]sp/>");
        }
        Ok(())
    }

    /// newCellBody gives the new cell tc an empty text body, first in the
    /// cell.
    pub(crate) fn new_cell_body(
        &self,
        part: &str,
        tc: Node,
    ) -> std::result::Result<(), gostd::Error> {
        self.insert_fragment(
            part,
            tc,
            tc.first_element(),
            "<%[1]stxBody><%[1]sbodyPr/><%[1]slstStyle/><%[1]sp/></%[1]stxBody>",
        )
    }

    /// insertFragment parses layout (a format with %[1]s for the DrawingML
    /// prefix of in, "a:" or "" for a default namespace) in the scope of in
    /// and inserts it before before, or at the end of in when before is nil.
    pub(crate) fn insert_fragment(
        &self,
        part: &str,
        in_: Node,
        before: Option<Node>,
        layout: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let name = in_.name();
        let prefix = name.find(':').map_or("", |i| &name[..=i]);
        let nodes = self.core.parse(
            in_,
            layout.replace("%[1]s", prefix).as_bytes(),
            &Default::default(),
        )?;
        let [n] = nodes[..] else {
            gostd::bail!("a new cell body did not parse as one element");
        };
        let pos = match before {
            Some(before) => ooxml_edit::before(before),
            None => ooxml_edit::into(in_),
        };
        self.core.insert(part, pos, n, &[])
    }

    /// DeleteLines deletes count rows (or columns) of the table frame at ref
    /// from line at (1-based), in every branch, and declares the frame as the
    /// plan's target. A region merged across the deleted lines and others
    /// loses the deleted ones from its span, on every cell that states it; a region whose anchor cell is
    /// deleted while it reaches past the deleted lines is refused
    /// (ErrMergeCut), and so is deleting every row or column (ErrLastLine).
    /// The frame's a:ext shrinks by the deleted lines' size, or becomes the
    /// remaining lines' size when it is smaller than the deleted ones
    /// (shrunk).
    pub fn delete_lines(
        &self,
        ref_: &Ref,
        l: Line,
        at: i64,
        count: i64,
    ) -> std::result::Result<(), gostd::Error> {
        let (brs, frames) = self.table_branches(ref_)?;
        for b in &brs {
            let n = b.count(l);
            if at < 1 || at > n {
                gostd::bail!(wrap err_no_object(); "{}: the table has {n} {l}s; there is no {l} {at}", err_no_object());
            }
            if (at - 1).wrapping_add(count) > n {
                gostd::bail!(wrap err_no_object(); "{}: the table has {n} {l}s; {count} from {l} {at} reach past the last", err_no_object());
            }
            if count >= n {
                gostd::bail!(wrap err_last_line(); "{}: deleting {count} of the {n} {l}s of the table would leave none; delete the table instead", err_last_line());
            }
        }
        // Check every branch before changing any.
        for b in &brs {
            check_sizes(b, l)?;
            check_cut(&b.grid, l, at - 1, count)?;
        }
        let h = self.core.target(&ref_.part, &ref_.string(), &frames);
        for b in &brs {
            delete_branch(&h, b, l, at - 1, count)?;
        }
        Ok(())
    }
}

/// checkCut refuses deleting lines [lo, lo+count) along l when a merged
/// region's anchor is among them while the region reaches past them.
pub(crate) fn check_cut(
    g: &pptx_derive::Table,
    l: Line,
    lo: i64,
    count: i64,
) -> std::result::Result<(), gostd::Error> {
    let hi = lo + count;
    for a in anchors(g, l) {
        if a.along >= lo && a.along < hi && a.along + a.span > hi {
            let (r, c) = match l {
                Line::Rows => (a.along, a.over),
                Line::Columns => (a.over, a.along),
            };
            gostd::bail!(wrap err_merge_cut();
                "{}: row {} cell {} spans {l}s {} to {}, and deleting {l}s {} to {hi} would delete the cell that holds the merge but not all the {l}s it covers; delete them all, or delete the others first",
                err_merge_cut(), r + 1, c + 1, a.along + 1, a.along + a.span, lo + 1);
        }
    }
    Ok(())
}

/// deleteBranch is DeleteLines on one branch, checked by checkCut; lo is
/// 0-based.
pub(crate) fn delete_branch(
    h: &ooxml_edit::Handle,
    b: &TableBranch,
    l: Line,
    lo: i64,
    count: i64,
) -> std::result::Result<(), gostd::Error> {
    let hi = lo + count;
    for a in spanning(&b.grid, l) {
        if a.along >= lo {
            continue; // after the deleted lines, or deleted with them
        }
        let overlap = (a.along + a.span).min(hi) - lo;
        if overlap <= 0 {
            continue;
        }
        match a.span - overlap {
            1 => h.remove_node_attr(a.cell.elem, span_attr(l))?,
            s => h.set_node_attr(a.cell.elem, span_attr(l), &s.to_string())?,
        }
    }
    match l {
        Line::Rows => {
            for i in lo..hi {
                h.remove_node(b.rows[i as usize])?;
            }
        }
        Line::Columns => {
            for i in lo..hi {
                h.remove_node(b.cols[i as usize])?;
            }
            for row in &b.grid.cells {
                for i in lo..hi {
                    h.remove_node(row[i as usize].elem)?;
                }
            }
        }
    }
    resize(h, b, l, shrunk(b, l, lo, hi))
}

/// shrunk returns the frame's size along l once lines [lo, hi) are
/// deleted: smaller by their size, or, when the frame is smaller than
/// the deleted lines (a frame smaller than its grid, as Google Slides
/// writes), the size of the lines that remain, since PowerPoint lays a
/// table out at least as large as its grid.
///
/// The sums are float64, as in grown, so that no number of lines
/// overflows; they are exact up to 2^53 EMU, far past the frame's range.
pub(crate) fn shrunk(b: &TableBranch, l: Line, lo: i64, hi: i64) -> f64 {
    let (cur, sizes) = b.sizes(l);
    let (mut del, mut rest) = (0.0, 0.0);
    for (i, v) in sizes.iter().enumerate() {
        if (lo..hi).contains(&(i as i64)) {
            del += v.0 as f64;
        } else {
            rest += v.0 as f64;
        }
    }
    let v = cur as f64 - del;
    if v >= 0.0 {
        return v;
    }
    rest
}
