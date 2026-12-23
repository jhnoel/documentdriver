use crate::*;
use gostd::strings;
use std::collections::BTreeMap;

/// likeness is what the positions of a shared group's references say
/// about its members under an edit.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Likeness {
    /// unsure: the members' formulas have to be compared.
    Unsure,
    /// same: every member reads true from the shifted master.
    Same,
    /// differ: some member does not.
    Differ,
}
use Likeness::{Differ, Same, Unsure};

/// alike decides by position, without writing any member's formula,
/// whether the members of a shared group still read true from one shifted
/// master after an edit: the cost is the group's references once, not
/// once a member.
pub(crate) struct Alike<'a> {
    master: FormulaCell,
    edit: &'a Edit,
    pub(crate) refs: Vec<AlikeRef>,
    /// ok is false for a text that does not lex cleanly, which is never
    /// decided here.
    pub(crate) ok: bool,
    /// plain says that each reference stands apart from the text around
    /// it, whatever cells it names (Reach::write).
    pub(crate) plain: bool,
}

/// alikeRef is one reference of the master's text; edited is set when it
/// may be on the edited sheet, span for a 3-D one; pos is where its text
/// starts, text and prefix the lengths of its text and of the prefix in it.
pub(crate) struct AlikeRef {
    pub(crate) r: Range,
    pub(crate) edited: bool,
    pub(crate) span: bool,
    pub(crate) pos: i64,
    pub(crate) text: i64,
    pub(crate) prefix: i64,
}

impl AlikeRef {
    /// ends are the places of the reference's ends along the edit's axis,
    /// each with whether it is absolute; None when the edit cannot move it.
    fn ends(&self, e: &Edit) -> Option<[(i64, bool); 2]> {
        let (from, to) = (&self.r.from, &self.r.to);
        match (e.rows(), self.r.kind) {
            (true, RangeKind::Cols) | (false, RangeKind::Rows) => None,
            (true, _) => Some([(from.row, from.row_abs), (to.row, to.row_abs)]),
            (false, _) => Some([(from.col, from.col_abs), (to.col, to.col_abs)]),
        }
    }
}

/// newAlike reads the references of group g, whose cells are on the
/// edited sheet when onSheet.
pub(crate) fn new_alike<'a>(g: &Group, sh: &Sheets, e: &'a Edit, on_sheet: bool) -> Alike<'a> {
    let toks = lex(&g.text);
    let mut a = Alike {
        master: g.master,
        edit: e,
        refs: Vec::new(),
        ok: validate_tokens(&toks).is_ok(),
        plain: !sh.own.is_empty() && !g.text.contains('#'),
    };
    for (i, t) in toks.iter().enumerate() {
        if t.kind != Kind::Ref {
            continue;
        }
        let colon = |i: usize| toks.get(i).is_some_and(|t| t.text == ":");
        if i > 0 && colon(i - 1) || colon(i + 1) {
            a.plain = false;
        }
        let Some((pre, body)) = split_qualified(t.text) else {
            continue;
        };
        let Some((r, false)) = parse_ref_body(body) else {
            continue;
        };
        let span = pre.three_d();
        let edited = if pre.has_book || after_ref_error(&toks, i as i64) {
            false
        } else if span {
            true
        } else if pre.has_sheet() {
            strings::equal_fold(&pre.first, &e.sheet)
        } else {
            sh.own.is_empty() || on_sheet
        };
        a.refs.push(AlikeRef {
            r,
            edited,
            span,
            pos: t.pos,
            text: t.text.len() as i64,
            prefix: (t.text.len() - body.len()) as i64,
        });
    }
    a
}

impl Alike<'_> {
    /// members decides for cells, moved giving a cell's place after the edit
    /// (None for one the edit deletes).
    pub(crate) fn members(
        &self,
        cells: &[FormulaCell],
        moved: &dyn Fn(FormulaCell) -> Option<FormulaCell>,
    ) -> Likeness {
        if !self.ok {
            return Unsure;
        }
        // The least and greatest coordinates; whether the members do not
        // all move alike.
        let mut span: Option<(FormulaCell, FormulaCell, (i64, i64))> = None;
        let mut mixed = false;
        for &c in cells {
            let Some(c2) = moved(c) else {
                continue;
            };
            let by = (c2.row - c.row, c2.col - c.col);
            let (lo, hi, first) = span.get_or_insert((c, c, by));
            lo.row = lo.row.min(c.row);
            lo.col = lo.col.min(c.col);
            hi.row = hi.row.max(c.row);
            hi.col = hi.col.max(c.col);
            mixed |= by != *first;
        }
        let Some((mut lo, mut hi, _)) = span else {
            return Unsure;
        };
        lo.row -= self.master.row;
        hi.row -= self.master.row;
        lo.col -= self.master.col;
        hi.col -= self.master.col;
        let mut out = Same;
        for r in &self.refs {
            // A reference some member's distance takes off the grid refuses
            // or not by member.
            for c in [&r.r.from, &r.r.to] {
                let row = r.r.kind != RangeKind::Cols && !c.row_abs;
                let col = r.r.kind != RangeKind::Rows && !c.col_abs;
                if row && (c.row + lo.row < 1 || c.row + hi.row > MAX_ROWS)
                    || col && (c.col + lo.col < 1 || c.col + hi.col > MAX_COLS)
                {
                    return Unsure;
                }
            }
            match self.one(r, lo, hi, mixed) {
                Unsure => out = Unsure,
                Differ if out == Same => out = Differ,
                _ => {}
            }
        }
        out
    }

    /// one decides for one reference, whose relative coordinates the members
    /// move by lo to hi: mixed says the members do not all move alike.
    fn one(&self, r: &AlikeRef, lo: FormulaCell, hi: FormulaCell, mixed: bool) -> Likeness {
        let e = self.edit;
        let Some(ends) = r.ends(e) else {
            return Same;
        };
        let (master, dlo, dhi) = if e.rows() {
            (self.master.row, lo.row, hi.row)
        } else {
            (self.master.col, lo.col, hi.col)
        };
        if ends[0].1 && ends[1].1 {
            return Same; // the edit changes it the same way for every member
        }
        if !r.edited {
            // It stays, at two distances from its members when they move
            // apart.
            return if mixed { Differ } else { Same };
        }
        if r.span && mixed {
            return Unsure; // it refuses for the members that move
        }
        let beyond = self.beyond();
        if !e.insert()
            && !ends[0].1
            && !ends[1].1
            && ends[0].0.min(ends[1].0) + dlo >= e.at
            && ends[0].0.max(ends[1].0) + dhi < beyond
        {
            return Same; // deleted, for every member
        }
        for (at, abs) in ends {
            if abs {
                if !e.insert() && at >= e.at && at < beyond {
                    return Unsure; // clipped, by where the other end is
                }
                continue;
            }
            let (from, to) = (at + dlo, at + dhi);
            if to == e.limit() || e.insert() && to >= e.at && to + e.count > e.limit() {
                return Unsure; // the end of the sheet stays, or refuses
            }
            if mixed {
                if at != master {
                    return Unsure;
                }
                continue; // each member's own row or column: it moves with it
            }
            if to < e.at || from >= beyond {
                continue;
            }
            // The first member's stays, the last one's moves; or unknown.
            return if from < e.at && to >= beyond {
                Differ
            } else {
                Unsure
            };
        }
        Same
    }

    /// beyond is the first place of the edited sheet that moves.
    fn beyond(&self) -> i64 {
        if self.edit.insert() {
            self.edit.at
        } else {
            self.edit.at + self.edit.count
        }
    }

    /// runs parts cells, whose own places stay, where the edit reaches one of
    /// the references they read: within a run no reference passes from before
    /// the edit to inside it or beyond it.
    pub(crate) fn runs(&self, cells: &[FormulaCell]) -> Vec<Vec<FormulaCell>> {
        let e = self.edit;
        let along = |c: &FormulaCell| if e.rows() { c.row } else { c.col };
        let mut cuts = Vec::new();
        for r in self.refs.iter().filter(|r| r.edited) {
            for (at, abs) in r.ends(e).into_iter().flatten() {
                if !abs {
                    let at = at - along(&self.master);
                    cuts.extend([e.at - at, self.beyond() - at]);
                }
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        let mut runs: BTreeMap<usize, Vec<FormulaCell>> = BTreeMap::new();
        for c in cells {
            let i = cuts.partition_point(|&cut| cut <= along(c));
            runs.entry(i).or_default().push(*c);
        }
        runs.into_values().collect()
    }
}
