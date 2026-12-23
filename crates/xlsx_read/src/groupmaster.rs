use crate::*;
use xlsx_formula::FormulaCell;
use xlsx_sheet::{Index, Master};

/// MasterGroup is a shared-formula master, by its position in Index.masters,
/// and the group its cells go to.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct MasterGroup {
    master: i64,
    group: i64,
}

impl Grouper {
    /// of returns the group of a cell whose master is the given one of ix (at
    /// least 1): the group of the master of the same si before it when this
    /// master's text is that one's formula written for its cell, else a group
    /// of its own. The cells come in document order, so a master is compared
    /// once, with the one before it.
    pub(crate) fn of(&self, ix: &Index, master: i64) -> i64 {
        let Some(m) = ix.master_at(master) else {
            return master;
        };
        let last = self.last.borrow().get(&m.si).copied();
        if let Some(last) = last.filter(|l| l.master == master) {
            return last.group;
        }
        let same = last.filter(|l| ix.master_at(l.master).is_some_and(|p| continues(&p, &m)));
        let group = same.map_or(master, |l| l.group);
        let mut last = self.last.borrow_mut();
        last.insert(m.si, MasterGroup { master, group });
        group
    }
}

/// continues reports whether m's text is p's formula written for m's cell.
fn continues(p: &Master, m: &Master) -> bool {
    let at = |m: &Master| FormulaCell {
        row: m.row,
        col: m.col,
        ..FormulaCell::default()
    };
    xlsx_formula::translate(&p.text, at(p), at(m)).is_ok_and(|text| *text == *m.text)
}
