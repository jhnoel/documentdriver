use crate::*;
use ooxml_schema::Particle;
use ooxml_tree::ScanNode;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

/// worksheetModel is the content model of CT_Worksheet by child name.
pub(crate) static WORKSHEET_MODEL: LazyLock<HashMap<&'static str, Particle>> =
    LazyLock::new(|| {
        let children =
            ooxml_schema::content_model("x:CT_Worksheet").map_or(&[][..], |m| m.children);
        children.iter().map(|p| (p.local, *p)).collect()
    });

/// cellTypes is the enumeration of ST_CellType, plus "d" (an ISO 8601 date),
/// which the pinned ECMA-376 first-edition transitional schema lacks and ISO
/// 29500 and Excel 2010 onward have.
pub(crate) static CELL_TYPES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let t = ooxml_schema::attr_type("x:CT_Cell", "t").unwrap_or_default();
    ooxml_schema::enum_(t)
        .iter()
        .copied()
        .chain(["d"])
        .collect()
});

/// containers are the worksheet children that must hold at least one
/// child: those whose complex type, in the generated sml table, has a
/// required child (minOccurs of at least 1). An element the schema allows
/// empty (tableParts, rowBreaks, colBreaks) is not one (ruling C19).
pub(crate) static CONTAINERS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    let needs_child = |p: &Particle| {
        ooxml_schema::content_model(p.type_).is_some_and(|m| m.children.iter().any(|c| c.required))
    };
    WORKSHEET_MODEL
        .values()
        .filter(|p| needs_child(p))
        .map(|p| p.local)
        .collect()
});

/// headerCell is a table header cell as the sheet stores it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct HeaderCell {
    /// the cell's t attribute
    pub(crate) t: String,
    /// v, or the inline string's text
    pub(crate) text: String,
    pub(crate) set: bool,
}

/// sheetScan checks one worksheet in a single streaming pass. What it
/// keeps: per-row cursor state, the shared-formula groups, the merges, the
/// header cells tables ask for.
#[derive(Default)]
pub(crate) struct SheetScan<'a> {
    pub(crate) f: Rc<Findings>,
    pub(crate) part: String,
    pub(crate) sheet: String,
    /// cellXfs and shared strings counts, -1 unknown
    pub(crate) nxf: i64,
    pub(crate) nsst: i64,
    /// dxfs entries, -1 unknown
    pub(crate) ndxf: i64,
    pub(crate) wants: BTreeMap<i64, Vec<[i64; 2]>>,
    pub(crate) hdr: BTreeMap<[i64; 2], HeaderCell>,
    pub(crate) ns: ooxml_tree::ScanStack<'a>,
    pub(crate) frames: Vec<Frame<'a>>,
    pub(crate) skip: i64,
    pub(crate) dead: bool,
    /// the worksheet's children
    pub(crate) last_rank: i64,
    pub(crate) counts: HashMap<&'a str, i64>,
    pub(crate) cont_n: i64,
    /// rows and cells
    pub(crate) last_row: i64,
    pub(crate) cur_row: i64,
    pub(crate) last_col: i64,
    pub(crate) in_cell: bool,
    pub(crate) cell_col: i64,
    pub(crate) cell_col_ok: bool,
    pub(crate) cell_t: Cow<'a, str>,
    pub(crate) cell_s: Cow<'a, str>,
    pub(crate) v_text: String,
    pub(crate) v_len: i64,
    pub(crate) is_len: i64,
    pub(crate) in_is: bool,
    pub(crate) in_r_ph: bool,
    pub(crate) is_text: String,
    /// formula
    pub(crate) f_attr_t: Cow<'a, str>,
    pub(crate) f_attr_si: Cow<'a, str>,
    pub(crate) f_attr_ref: Cow<'a, str>,
    pub(crate) f_has_ref: bool,
    pub(crate) f_len: i64,
    pub(crate) masters: BTreeSet<Cow<'a, str>>,
    pub(crate) children: BTreeSet<Cow<'a, str>>,
    pub(crate) merges: Vec<Rect>,
    pub(crate) last_col_max: i64,
}

impl<'a> ooxml_tree::ScanVisitor<'a> for SheetScan<'a> {
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.start(n);
        Ok(())
    }
    fn end(&mut self, _: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.end();
        Ok(())
    }
    fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.leaf(n);
        Ok(())
    }
}

/// newSheetScan returns a sheetScan checking part for sheet with the given counts and header requests.
pub(crate) fn new_sheet_scan(
    f: &Rc<Findings>,
    part: &str,
    sheet: &str,
    nxf: i64,
    ndxf: i64,
    nsst: i64,
    wants: BTreeMap<i64, Vec<[i64; 2]>>,
) -> SheetScan<'static> {
    SheetScan {
        f: f.clone(),
        part: part.into(),
        sheet: sheet.into(),
        nxf,
        ndxf,
        nsst,
        wants,
        ..SheetScan::default()
    }
}

impl<'a> SheetScan<'a> {
    /// at returns the sheet-qualified form of the cell ref ref.
    pub(crate) fn at(&self, ref_: &str) -> String {
        format!("{}!{ref_}", self.sheet)
    }

    /// Start handles a worksheet start element, checking it and recording any findings.
    fn start(&mut self, n: ScanNode<'a>) {
        self.ns.push(n);
        if self.dead {
            self.frames.push(Frame {
                local: "",
                skipped: true,
                default_main: false,
            });
            return;
        }
        let local = n.local();
        let outer = self.frames.last().map(|parent| parent.default_main);
        let (main, default_main) =
            xlsx_sml::main_scope(&self.ns, n, outer, |uri| uri == xlsx_sml::NS_MAIN);
        let d = self.frames.len() + 1;
        if self.skip > 0 || (d > 1 && !main) {
            self.skip += 1;
            self.frames.push(Frame {
                local,
                skipped: true,
                default_main,
            });
            return;
        }
        if d == 1 {
            if !main || local != "worksheet" {
                self.f.add(
                    WORKSHEET_ROOT,
                    &self.part,
                    "",
                    &format!("root element {}", n.name()),
                );
                self.dead = true;
            }
            self.frames.push(Frame {
                local,
                skipped: self.dead,
                default_main,
            });
            return;
        }
        self.frames.push(Frame {
            local,
            skipped: false,
            default_main,
        });
        let parent = self.frames[d - 2].local;
        if d > 2 && self.frames[1].local != "sheetData" {
            self.check_dxf(n, local);
        }
        match d {
            2 => self.top_child(n, local),
            3 => {
                self.cont_n += 1;
                match (parent, local) {
                    ("sheetData", "row") => self.start_row(n),
                    ("mergeCells", "mergeCell") => self.merge(n),
                    ("cols", "col") => self.col(n),
                    ("tableParts", "tablePart")
                        if self.ns.attr_ns(n, xlsx_sml::NS_REL, "id").is_none() =>
                    {
                        self.f.add(
                            WORKSHEET_TABLE_REL,
                            &self.part,
                            "",
                            "tablePart without r:id",
                        );
                    }
                    _ => {}
                }
            }
            4 if parent == "row" && local == "c" && self.frames[1].local == "sheetData" => {
                self.start_cell(n)
            }
            5 if self.in_cell && parent == "c" => self.cell_child(n, local),
            6 if self.in_is && local == "rPh" => self.in_r_ph = true,
            _ => {}
        }
    }

    /// topChild checks a top-level worksheet child for dimension, order and count faults.
    pub(crate) fn top_child(&mut self, n: ScanNode<'a>, local: &'a str) {
        self.cont_n = 0;
        if local == "dimension"
            && let Some(ref_) = n.attr("ref")
            && parse_range(&ref_).is_none()
        {
            self.f.add(
                WORKSHEET_DIMENSION,
                &self.part,
                "",
                &format!("dimension {ref_}"),
            );
        }
        let Some(p) = WORKSHEET_MODEL.get(local) else {
            return;
        };
        if p.rank != ooxml_schema::NO_RANK {
            if p.rank < self.last_rank {
                self.f.add(
                    WORKSHEET_CHILD_ORDER,
                    &self.part,
                    local,
                    &format!("{local} is out of order in {}", self.sheet),
                );
            }
            self.last_rank = self.last_rank.max(p.rank);
        }
        let count = self.counts.entry(local).or_insert(0);
        *count += 1;
        if p.max != ooxml_schema::UNBOUNDED && *count > p.max {
            let detail = format!("{local} occurs more than {} times in {}", p.max, self.sheet);
            self.f
                .add(WORKSHEET_CHILD_COUNT, &self.part, local, &detail);
        }
    }

    /// startRow checks a row element and updates the current row from its r attribute.
    pub(crate) fn start_row(&mut self, n: ScanNode<'a>) {
        let mut r = self.last_row + 1;
        if let Some(v) = n.attr("r") {
            match xlsx_sml::parse_index(&v) {
                Some(i) => r = i,
                None => {
                    self.f.add(
                        WORKSHEET_ROW_ORDER,
                        &self.part,
                        "r",
                        &format!("row r={v} is not a number in {}", self.sheet),
                    );
                }
            }
        }
        if !(1..=MAX_ROWS).contains(&r) {
            self.f.add(
                LIMIT_ROW,
                &self.part,
                "",
                &format!("row {r} in {}", self.sheet),
            );
        } else if r <= self.last_row {
            let detail = format!("row {r} follows row {} in {}", self.last_row, self.sheet);
            self.f.add(WORKSHEET_ROW_ORDER, &self.part, "", &detail);
        }
        (self.cur_row, self.last_row, self.last_col) = (r, self.last_row.max(r), 0);
        if let Some(v) = n.attr("s") {
            self.check_style(&v, || format!("row {r}"));
        }
    }

    /// checkStyle records a WorksheetStyle finding when style v is invalid or out of range.
    pub(crate) fn check_style(&self, v: &str, where_: impl FnOnce() -> String) {
        if xlsx_sml::parse_index(v).is_none_or(|i| self.nxf >= 0 && i >= self.nxf) {
            let detail = format!(
                "style {v} at {} with {} cell formats",
                self.at(&where_()),
                self.nxf
            );
            self.f.add(WORKSHEET_STYLE, &self.part, v, &detail);
        }
    }

    /// checkDxf checks the ST_DxfId attributes of element n (named local:
    /// a conditional format rule, a color filter, a sort condition; the
    /// attributes are sml.IsDxfAttr's, the one list the dxf append guard
    /// reads too) against the dxfs entries: a value that is not an index,
    /// or names no entry, is a WorksheetDxf finding keyed by the value (each
    /// reference one occurrence, so a plan's rule naming the entry an input
    /// rule already misses is still one more). Nothing is checked when the
    /// count is unknown.
    pub(crate) fn check_dxf(&self, n: ScanNode<'a>, local: &str) {
        if self.ndxf < 0 {
            return;
        }
        for (a, v) in n.attrs_seq() {
            if !xlsx_sml::is_dxf_attr(local, a) {
                continue;
            }
            if xlsx_sml::parse_index(&v).is_none_or(|i| i >= self.ndxf) {
                let what = if local == "cfRule" {
                    "a conditional format rule".to_string()
                } else {
                    format!("a {local} element")
                };
                let detail = format!(
                    "{what} in {} has {a}={v}, the styles part has {} dxfs entries",
                    self.sheet, self.ndxf
                );
                self.f.add(WORKSHEET_DXF, &self.part, &v, &detail);
            }
        }
    }

    /// merge records a mergeCell element's ref, or a finding when it is invalid or out of limits.
    pub(crate) fn merge(&mut self, n: ScanNode<'a>) {
        let ref_ = scan_attr(n, "ref");
        match parse_range(&ref_).filter(|r| r.in_limits()) {
            Some(r) => self.merges.push(r),
            None => self.f.add(
                WORKSHEET_MERGE_REF,
                &self.part,
                "",
                &format!("merge {ref_} in {}", self.sheet),
            ),
        }
    }

    /// col checks a col element's column range, order, limit and style.
    pub(crate) fn col(&mut self, n: ScanNode<'a>) {
        let (min, max) = (scan_attr(n, "min"), scan_attr(n, "max"));
        let hi = xlsx_sml::parse_index(&max);
        match (xlsx_sml::parse_index(&min), hi) {
            (Some(lo), Some(hi)) if lo >= 1 && hi >= lo => {
                if hi > MAX_COLS {
                    self.f.add(
                        LIMIT_COLUMN,
                        &self.part,
                        "",
                        &format!("col max={hi} in {}", self.sheet),
                    );
                } else if lo <= self.last_col_max {
                    let detail = format!(
                        "col min={lo} overlaps or follows an earlier col in {}",
                        self.sheet
                    );
                    self.f.add(WORKSHEET_COLS, &self.part, "order", &detail);
                }
            }
            _ => self.f.add(
                WORKSHEET_COLS,
                &self.part,
                "range",
                &format!("col min={min} max={max} in {}", self.sheet),
            ),
        }
        if let Some(hi) = hi {
            self.last_col_max = self.last_col_max.max(hi);
        }
        if let Some(v) = n.attr("style") {
            self.check_style(&v, || format!("column {min}"));
        }
    }
}

/// attr returns the value of node n's attribute name, or "" when absent.
pub(crate) fn attr(n: ooxml_tree::Node, name: &str) -> Cow<'static, str> {
    n.attr(name).unwrap_or_default()
}

/// scan_attr is attr for a node of a scan.
fn scan_attr<'a>(n: ScanNode<'a>, name: &str) -> Cow<'a, str> {
    n.attr(name).unwrap_or_default()
}

impl<'a> SheetScan<'a> {
    /// startCell checks a cell element and starts recording its type, style and reference.
    pub(crate) fn start_cell(&mut self, n: ScanNode<'a>) {
        self.in_cell = true;
        self.v_text.clear();
        self.is_text.clear();
        (self.v_len, self.is_len) = (0, 0);
        (self.in_is, self.in_r_ph) = (false, false);
        (self.cell_t, self.cell_s) = (Cow::Borrowed(""), Cow::Borrowed(""));
        (self.cell_col, self.cell_col_ok) = (self.last_col + 1, true);
        for (name, v) in n.attrs_seq() {
            match name {
                "t" => self.cell_t = v,
                "s" => self.cell_s = v,
                "r" => match parse_cell(&v) {
                    None => {
                        self.f.add(
                            WORKSHEET_CELL_REF,
                            &self.part,
                            "",
                            &format!("cell r={v} in {}", self.sheet),
                        );
                        self.cell_col_ok = false;
                    }
                    Some((col, row)) => {
                        if row != self.cur_row {
                            let detail =
                                format!("cell {v} is in row {} of {}", self.cur_row, self.sheet);
                            self.f.add(WORKSHEET_CELL_ROW, &self.part, "", &detail);
                        }
                        self.cell_col = col;
                    }
                },
                _ => {}
            }
        }
        if self.cell_col_ok {
            if self.cell_col <= self.last_col {
                let (cell, last) = (
                    cell_name(self.cell_col, self.cur_row),
                    xlsx_formula::column_name(self.last_col),
                );
                self.f.add(
                    WORKSHEET_CELL_ORDER,
                    &self.part,
                    "",
                    &format!("cell {cell} follows column {last} in {}", self.sheet),
                );
            }
            if self.cell_col > MAX_COLS {
                self.f.add(
                    LIMIT_COLUMN,
                    &self.part,
                    "",
                    &format!("cell in column {} of {}", self.cell_col, self.sheet),
                );
            }
            self.last_col = self.last_col.max(self.cell_col);
        }
    }

    /// cellChild records a cell child's formula attributes or marks an inline string.
    pub(crate) fn cell_child(&mut self, n: ScanNode<'a>, local: &str) {
        match local {
            "f" => {
                self.f_len = 0;
                (self.f_attr_t, self.f_attr_si) = (scan_attr(n, "t"), scan_attr(n, "si"));
                let ref_ = n.attr("ref");
                self.f_has_ref = ref_.is_some();
                self.f_attr_ref = ref_.unwrap_or_default();
            }
            "is" => self.in_is = true,
            _ => {}
        }
    }

    /// Leaf accumulates a cell's value, formula or inline-string text.
    fn leaf(&mut self, n: ScanNode<'a>) {
        if self.dead || self.skip > 0 || !self.in_cell || !is_text(n) {
            return;
        }
        const KEEP: usize = 4 * MAX_CELL_CHARS as usize + 16;
        let k = self.frames.len();
        let top = self.frames[k - 1].local;
        if k == 5 && top == "v" {
            let data = n.data();
            self.v_len += utf16_len(&data);
            if self.v_text.len() < KEEP {
                self.v_text.push_str(&data);
            }
        } else if k == 5 && top == "f" {
            self.f_len += utf16_len(&n.data());
        } else if self.in_is && !self.in_r_ph && top == "t" {
            let data = n.data();
            self.is_len += utf16_len(&data);
            if self.is_text.len() < KEEP {
                self.is_text.push_str(&data);
            }
        }
    }

    /// End closes a worksheet element, finishing cells, formulas and containers.
    fn end(&mut self) {
        let d = self.frames.len();
        if let Some(&Frame { local, skipped, .. }) = self.frames.last() {
            if skipped {
                self.skip -= i64::from(!self.dead);
            } else {
                match (d, local) {
                    (2, _) if self.cont_n == 0 && CONTAINERS.contains(local) => {
                        self.f.add(
                            WORKSHEET_EMPTY,
                            &self.part,
                            local,
                            &format!("{local} has no children in {}", self.sheet),
                        );
                    }
                    (4, "c") if self.in_cell => self.end_cell(),
                    (5, "f") if self.in_cell => self.end_formula(),
                    (5, "is") => self.in_is = false,
                    (6, "rPh") => self.in_r_ph = false,
                    (1, _) => self.finish(),
                    _ => {}
                }
            }
        }
        self.frames.pop();
        self.ns.pop();
    }

    /// endFormula checks a formula's length and shared or array reference when it ends.
    pub(crate) fn end_formula(&mut self) {
        if self.f_len > MAX_FORMULA_LEN {
            let at = self.at(&cell_name(self.cell_col, self.cur_row));
            self.f.add(
                LIMIT_FORMULA,
                &self.part,
                "",
                &format!("formula of {} characters at {at}", self.f_len),
            );
        }
        match &*self.f_attr_t {
            "shared" => {
                let si = self.f_attr_si.clone();
                if self.f_has_ref || self.f_len > 0 {
                    if self.masters.contains(&si) {
                        let detail = format!(
                            "shared formula group {si} has two masters in {}",
                            self.sheet
                        );
                        self.f.add(WORKSHEET_SHARED_DUP, &self.part, &si, &detail);
                    }
                    self.masters.insert(si);
                } else {
                    self.children.insert(si);
                }
                if self.f_has_ref {
                    self.check_array_ref(&self.f_attr_ref, false);
                }
            }
            "array" | "dataTable" => self.check_array_ref(&self.f_attr_ref, true),
            _ => {}
        }
    }

    /// checkArrayRef records a finding for an invalid or out-of-limits formula ref, or one excluding its cell when containment is required.
    pub(crate) fn check_array_ref(&self, ref_: &str, must_contain: bool) {
        let where_ = || self.at(&cell_name(self.cell_col, self.cur_row));
        match parse_range(ref_).filter(|r| r.in_limits()) {
            None => self.f.add(
                WORKSHEET_ARRAY_REF,
                &self.part,
                "",
                &format!("formula ref {ref_} at {}", where_()),
            ),
            Some(r)
                if must_contain && self.cell_col_ok && !r.contains(self.cell_col, self.cur_row) =>
            {
                self.f.add(
                    WORKSHEET_ARRAY_REF,
                    &self.part,
                    "",
                    &format!("formula ref {ref_} does not contain {}", where_()),
                );
            }
            Some(_) => {}
        }
    }

    /// endCell checks a finished cell and records it as a table header when requested.
    pub(crate) fn end_cell(&mut self) {
        self.in_cell = false;
        let at = |s: &Self| s.at(&cell_name(s.cell_col, s.cur_row));
        if !self.cell_s.is_empty() {
            self.check_style(&self.cell_s, || cell_name(self.cell_col, self.cur_row));
        }
        if !self.cell_t.is_empty() && !CELL_TYPES.contains(&&*self.cell_t) {
            self.f.add(
                WORKSHEET_CELL_TYPE,
                &self.part,
                &self.cell_t,
                &format!("cell {} has t={}", at(self), self.cell_t),
            );
        }
        if self.v_len > MAX_CELL_CHARS || self.is_len > MAX_CELL_CHARS {
            self.f.add(
                LIMIT_CELL_TEXT,
                &self.part,
                "",
                &format!("cell {} has more than 32,767 characters", at(self)),
            );
        }
        let mut idx = 0;
        if self.cell_t == "s" {
            let v = gostd::strings::trim_space(&self.v_text);
            match xlsx_sml::parse_index(v) {
                None => self.f.add(
                    WORKSHEET_SST,
                    &self.part,
                    "nan",
                    &format!("cell {} has shared string index {v}", at(self)),
                ),
                Some(i) => {
                    if self.nsst >= 0 && i >= self.nsst {
                        let detail = format!(
                            "cell {} has shared string index {i} of {}",
                            at(self),
                            self.nsst
                        );
                        self.f
                            .add(WORKSHEET_SST, &self.part, &i.to_string(), &detail);
                    }
                    idx = i;
                }
            }
        }
        if !self.cell_col_ok {
            return;
        }
        let Some(cols) = self.wants.get(&self.cur_row) else {
            return;
        };
        if cols
            .iter()
            .any(|c| self.cell_col >= c[0] && self.cell_col <= c[1])
        {
            let text = match &*self.cell_t {
                "s" => idx.to_string(),
                "inlineStr" => self.is_text.clone(),
                _ => self.v_text.clone(),
            };
            self.hdr.insert(
                [self.cur_row, self.cell_col],
                HeaderCell {
                    t: self.cell_t.to_string(),
                    text,
                    set: true,
                },
            );
        }
    }

    /// finish checks the sheet's shared formulas for orphans and its merges for overlaps.
    pub(crate) fn finish(&mut self) {
        for si in self.children.difference(&self.masters) {
            let detail = format!("shared formula group {si} has no master in {}", self.sheet);
            self.f.add(WORKSHEET_SHARED_ORPH, &self.part, si, &detail);
        }
        self.check_merges();
    }

    /// checkMerges finds overlapping merges by a sweep over the merges sorted
    /// by their first row, keeping the ones still open. The work is capped, so
    /// a sheet of hostile merges costs bounded time; the cap is noted.
    pub(crate) fn check_merges(&mut self) {
        const BUDGET: i64 = 5_000_000;
        gostd::sort::sort_func(&mut self.merges, |a, b| a.r1.cmp(&b.r1));
        let mut open: Vec<Rect> = Vec::new();
        let mut work = 0;
        let mut found = 0;
        for m in &self.merges {
            open.retain(|o| o.r2 >= m.r1);
            for o in &open {
                work += 1;
                if work > BUDGET {
                    self.f.note(&format!(
                        "merge overlap check of {} stopped at its work budget",
                        self.sheet
                    ));
                    return;
                }
                if o.overlaps(*m) {
                    found += 1;
                    let area = |r: &Rect| cell_name(r.c1, r.r1) + ":" + &cell_name(r.c2, r.r2);
                    let detail = format!(
                        "merges overlap in {}: {} and {}",
                        self.sheet,
                        area(o),
                        area(m)
                    );
                    self.f.add(WORKSHEET_MERGE_OVER, &self.part, "", &detail);
                    if found >= MAX_INSTANCES {
                        return;
                    }
                }
            }
            open.push(*m);
        }
    }
}
