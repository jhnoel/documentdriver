use crate::*;
use pptx_ops_edit::{Line, Ref, slide_name};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// lineEdit is one row or column operation of the plan on a table: count
/// lines inserted at, or deleted from, the 0-based position lo of the
/// grid as it stood after the edits before it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LineEdit {
    pub(crate) insert: bool,
    pub(crate) lo: i64,
    pub(crate) count: i64,
}

/// lineLog follows a table's rows and columns through the plan: the
/// edits in order, per line kind, and the input lines (0-based) the
/// deletes removed. A row or column delete removes its cells whole and
/// never moves text between cells (a merge whose anchor would go while
/// it reaches past the deleted lines is refused), so a cell of the input
/// is deleted exactly when its row or its column is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LineLog {
    pub(crate) edits: RefCell<[Vec<LineEdit>; 2]>,
    pub(crate) deleted: RefCell<[BTreeMap<i64, bool>; 2]>,
}

impl LineLog {
    /// origin returns the input line (0-based) that line i of the grid as it
    /// stands after the logged edits of kind l was, or false for a line the
    /// plan inserted.
    pub(crate) fn origin(&self, l: Line, i: i64) -> Option<i64> {
        let mut i = i;
        for e in self.edits.borrow()[l as usize].iter().rev() {
            if i < e.lo {
                continue;
            }
            if !e.insert {
                i += e.count;
            } else if i >= e.lo + e.count {
                i -= e.count;
            } else {
                return None;
            }
        }
        Some(i)
    }
}

impl Tx {
    /// tableLog returns the line log of the table at ref, made on first use.
    pub(crate) fn table_log(&self, ref_: &Ref) -> Rc<LineLog> {
        self.lines
            .borrow_mut()
            .entry(table_key(ref_))
            .or_default()
            .clone()
    }
}

/// tableKey returns the address of the table at ref as read shows it
/// (slide3/s17).
pub(crate) fn table_key(ref_: &Ref) -> String {
    format!("{}/{}", slide_name(&ref_.part()), ref_.short())
}

impl Tx {
    /// logInsert records that count lines of kind l were inserted before or
    /// after line at (1-based) of the table at ref.
    pub(crate) fn log_insert(&self, ref_: &Ref, l: Line, at: i64, count: i64, after: bool) {
        let lo = if after { at } else { at - 1 };
        let g = self.table_log(ref_);
        g.edits.borrow_mut()[l as usize].push(LineEdit {
            insert: true,
            lo,
            count,
        });
    }

    /// logDelete records that count lines of kind l from line at (1-based)
    /// of the table at ref were deleted, and which input lines they were.
    pub(crate) fn log_delete(&self, ref_: &Ref, l: Line, at: i64, count: i64) {
        let g = self.table_log(ref_);
        for i in at - 1..at - 1 + count {
            if let Some(o) = g.origin(l, i) {
                g.deleted.borrow_mut()[l as usize].insert(o, true);
            }
        }
        g.edits.borrow_mut()[l as usize].push(LineEdit {
            insert: false,
            lo: at - 1,
            count,
        });
    }

    /// DeletedLines returns the input rows and columns (0-based) of the
    /// table at addr (slide3/s17, as read shows it) that the plan's row and
    /// column deletes removed; both are empty for a table no delete touched.
    pub fn deleted_lines(&self, addr: &str) -> (BTreeMap<i64, bool>, BTreeMap<i64, bool>) {
        let Some(g) = self.lines.borrow().get(addr).cloned() else {
            return Default::default();
        };
        let [rows, cols] = g.deleted.borrow().clone();
        (rows, cols)
    }

    /// inputCell returns the address of cell (row, col) (1-based, as the
    /// grid stands now) of the table at ref as the input addressed it
    /// (slide3/s17/row:R/cell:C), following the plan's row and column edits;
    /// a cell of a line the plan inserted keeps its current address, since
    /// the input had none.
    pub(crate) fn input_cell(&self, ref_: &Ref, row: i64, col: i64) -> String {
        let (key, mut row, mut col) = (table_key(ref_), row, col);
        let log = self.lines.borrow().get(&key).cloned();
        if let Some(g) = log
            && let (Some(r), Some(c)) = (
                g.origin(Line::Rows, row - 1),
                g.origin(Line::Columns, col - 1),
            )
        {
            (row, col) = (r + 1, c + 1);
        }
        format!("{key}/row:{row}/cell:{col}")
    }
}

/// inputAddresses rewrites addresses under the prefix at (as the plan
/// addressed the text) to the prefix in (as the input addressed it).
pub(crate) fn input_addresses(addrs: &[String], at: &str, in_: &str) -> Vec<String> {
    let inside = format!("{at}/");
    let input = |a: &String| match a.strip_prefix(&inside) {
        Some(rest) if at != in_ => format!("{in_}/{rest}"),
        _ => a.clone(),
    };
    addrs.iter().map(input).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The input line behind each line after an insert of two at 1 and a
    /// delete of two from 2: input 0 1 2 3, then 0 + + 1 2 3, then 0 + 2 3.
    #[test]
    fn follows_lines_to_the_input() {
        let g = LineLog::default();
        g.edits.borrow_mut()[Line::Rows as usize].extend([
            LineEdit {
                insert: true,
                lo: 1,
                count: 2,
            },
            LineEdit {
                insert: false,
                lo: 2,
                count: 2,
            },
        ]);
        let rows: Vec<_> = (0..4).map(|i| g.origin(Line::Rows, i)).collect();
        assert_eq!(rows, [Some(0), None, Some(2), Some(3)]);
        assert_eq!(g.origin(Line::Columns, 5), Some(5));
    }

    #[test]
    fn rewrites_addresses_to_the_input() {
        let addrs = [
            "slide3/s17/row:2/cell:1/equation:1".to_string(),
            "slide3/s17/row:2/cell:10/equation:1".to_string(),
        ];
        let got = input_addresses(&addrs, "slide3/s17/row:2/cell:1", "slide3/s17/row:1/cell:1");
        assert_eq!(
            got,
            [
                "slide3/s17/row:1/cell:1/equation:1",
                "slide3/s17/row:2/cell:10/equation:1"
            ]
        );
    }
}
