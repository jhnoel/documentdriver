use crate::*;
use gostd::fmt::q;
use gostd::{Error, Result, bail, errorf};
use pptx_ops_edit::Line;
use pptx_ops_prop::Units;
use std::rc::Rc;

/// maxLines bounds count on the row and column operations, as docx bounds
/// its structural edits.
pub(crate) const MAX_LINES: i64 = 1000;

/// RowInsertSpec is row.insert: count empty rows before or after the row
/// at, a table row such as slide3/s17/row:2.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RowInsertSpec {
    #[tag(
        json = "at",
        doc = "A table row, such as slide3/s17/row:2 (1-based, as read lists the table's cells)."
    )]
    pub at: String,
    #[tag(
        json = "position",
        plan = "needed",
        enum_ = "before,after",
        doc = "Before or after at."
    )]
    pub pos: Opt<String>,
    #[tag(json = "count", doc = "How many rows, 1 to 1000; default 1.")]
    pub count: Opt<i64>,
}

impl PlanOp for RowInsertSpec {
    fn op_name(&self) -> String {
        "row.insert".into()
    }
}

/// RowDeleteSpec is row.delete: count rows from the row at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RowDeleteSpec {
    #[tag(
        json = "at",
        doc = "A table row, such as slide3/s17/row:2: the first row deleted."
    )]
    pub at: String,
    #[tag(json = "count", doc = "How many rows, 1 to 1000; default 1.")]
    pub count: Opt<i64>,
}

impl PlanOp for RowDeleteSpec {
    fn op_name(&self) -> String {
        "row.delete".into()
    }
}

/// ColumnInsertSpec is column.insert: count empty columns before or after
/// the grid column at, such as slide3/s17/column:2.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ColumnInsertSpec {
    #[tag(
        json = "at",
        doc = "A table's grid column, such as slide3/s17/column:2 (1-based; cell:C of a row is column C)."
    )]
    pub at: String,
    #[tag(
        json = "position",
        plan = "needed",
        enum_ = "before,after",
        doc = "Before or after at."
    )]
    pub pos: Opt<String>,
    #[tag(json = "count", doc = "How many columns, 1 to 1000; default 1.")]
    pub count: Opt<i64>,
}

impl PlanOp for ColumnInsertSpec {
    fn op_name(&self) -> String {
        "column.insert".into()
    }
}

/// ColumnDeleteSpec is column.delete: count grid columns from the column
/// at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ColumnDeleteSpec {
    #[tag(
        json = "at",
        doc = "A table's grid column, such as slide3/s17/column:2: the first column deleted."
    )]
    pub at: String,
    #[tag(json = "count", doc = "How many columns, 1 to 1000; default 1.")]
    pub count: Opt<i64>,
}

impl PlanOp for ColumnDeleteSpec {
    fn op_name(&self) -> String {
        "column.delete".into()
    }
}

/// lineSuffix splits a row or column address, slide3/s17/row:2 or
/// $name/column:3, into the object's address and the 1-based line. l
/// names the suffix wanted; any other suffix, or none, is an error.
pub(crate) fn line_suffix(at: &str, l: Line) -> Result<(String, i64)> {
    let key = format!("/{l}:");
    let example = format!("slide3/s17{key}2");
    let i = at.rfind('/').filter(|&i| at[i..].starts_with(&key));
    let Some(i) = i else {
        bail!("{} is not a table {l}; give one such as {example}", q(at));
    };
    match positive(&at[i + key.len()..]) {
        Ok(n) => Ok((at[..i].to_string(), n)),
        Err(_) => bail!(
            "{}: {l}s count from 1, with no leading zero, such as {example}",
            q(at)
        ),
    }
}

impl Compiler {
    /// lineOp compiles a row or column operation's address and count: the
    /// slide and object of the table, the line and the count (default 1).
    pub(crate) fn line_op(
        &mut self,
        at: &str,
        l: Line,
        count: Opt<i64>,
    ) -> (String, String, i64, i64) {
        let (mut slide, mut id, mut line) = Default::default();
        match line_suffix(at, l) {
            Err(err) => self.fail("at", err.to_string()),
            Ok((obj, n)) => {
                line = n;
                (slide, id) = self.addr("at", &obj, true).unwrap_or_default();
            }
        }
        let mut n = 1;
        if count.set {
            n = count.v;
            if !(1..=MAX_LINES).contains(&n) {
                self.fail("count", format!("count is 1 to {MAX_LINES}, not {n}"));
            }
        }
        (slide, id, line, n)
    }

    /// position compiles an insert's required position, before or after.
    pub(crate) fn position(&mut self, pos: &Opt<String>, at: &str) -> bool {
        if !pos.set {
            let e = err_missing();
            self.check(Err(errorf!(wrap e; "{e}: position (before or after {at})")));
        } else if pos.v != "before" && pos.v != "after" {
            self.fail(
                "position",
                format!("position is before or after, not {}", q(&pos.v)),
            );
        }
        pos.v == "after"
    }
}

/// LineInsert is row.insert or column.insert: Count empty rows (or
/// columns) before or after line At (1-based) of the table frame Target
/// on Slide (edit.Workspace.InsertLines).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LineInsert {
    pub slide: String,
    pub target: String,
    pub line: Line,
    pub at: i64,
    pub count: i64,
    pub after: bool,
    /// the plan's, for the sizes in messages
    pub units: Units,
}

impl Op for LineInsert {
    fn name(&self) -> String {
        LineInsert::name(self)
    }
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        LineInsert::apply(self, t)
    }
}

impl LineInsert {
    /// Name implements Op.
    pub fn name(&self) -> String {
        format!("{}.insert", self.line)
    }

    /// apply inserts the rows or columns.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let ref_ = t.resolve(&self.slide, &self.target)?;
        t.ws.insert_lines(
            &ref_,
            self.line,
            self.at,
            self.count,
            self.after,
            &mut |key| t.line_id(key),
        )
        .map_err(|err| {
            table_err(
                &line_addr(&self.slide, &self.target, self.line, self.at),
                &self.units,
                err,
            )
        })?;
        t.log_insert(&ref_, self.line, self.at, self.count, self.after);
        Ok(())
    }
}

/// LineDelete is row.delete or column.delete: Count rows (or columns)
/// from line At (1-based) of the table frame Target on Slide
/// (edit.Workspace.DeleteLines).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LineDelete {
    pub slide: String,
    pub target: String,
    pub line: Line,
    pub at: i64,
    pub count: i64,
    /// the plan's, for the sizes in messages
    pub units: Units,
}

impl Op for LineDelete {
    fn name(&self) -> String {
        LineDelete::name(self)
    }
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        LineDelete::apply(self, t)
    }
}

impl LineDelete {
    /// Name implements Op.
    pub fn name(&self) -> String {
        format!("{}.delete", self.line)
    }

    /// apply deletes the rows or columns.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let ref_ = t.resolve(&self.slide, &self.target)?;
        t.ws.delete_lines(&ref_, self.line, self.at, self.count)
            .map_err(|err| {
                table_err(
                    &line_addr(&self.slide, &self.target, self.line, self.at),
                    &self.units,
                    err,
                )
            })?;
        t.log_delete(&ref_, self.line, self.at, self.count);
        Ok(())
    }
}

/// tableErr classifies a table edit's failure at the address the plan
/// wrote (addr): a size outside its schema range (edit.SizeError) is
/// unreadable_target when the file stores it and operation_failed when
/// the edit would write it, both at at and in the plan's units u; an
/// unreadable grid is unreadable_target at at, a merge the delete would
/// cut or a delete of every line operation_failed at at, an object that
/// is not a table or a line it lacks not_found at at (addrNotFound),
/// each worded without the edit layer's prefix; the rest stand.
pub(crate) fn table_err(addr: &str, u: &Units, err: Error) -> Error {
    let unreadable = |detail: String| {
        cli::Error::new(
            cli::CODE_UNREADABLE_TARGET,
            "at",
            "the target stores a value this operation needs in a form that cannot be read",
        )
        .with_detail(detail)
    };
    let size = err.with_as(|se: &pptx_ops_edit::SizeError| {
        let why = se.describe(&mut |v| format!("{} {}", u.length(v), unit_name(u)));
        let why = format!("{addr}: {why}");
        if se.stored {
            unreadable(why)
        } else {
            cli::Error::new(cli::CODE_OPERATION_FAILED, "at", why)
        }
    });
    let text = err.to_string();
    let text = text.strip_prefix("edit: ").unwrap_or(&text);
    let e = if let Some(e) = size {
        e
    } else if err.is(&pptx_ops_edit::err_table_unreadable()) {
        unreadable(format!("{addr}: {text}"))
    } else if err.is(&pptx_ops_edit::err_merge_cut()) || err.is(&pptx_ops_edit::err_last_line()) {
        cli::Error::new(cli::CODE_OPERATION_FAILED, "at", text)
    } else {
        return addr_not_found("at", addr, err);
    };
    cli::Error {
        cause: Some(err),
        ..e
    }
    .into()
}

/// unitName names u as messages write a length: "pt" or "EMU".
pub(crate) fn unit_name(u: &Units) -> &'static str {
    if u.0 == pptx_ops_prop::EMU {
        "EMU"
    } else {
        "pt"
    }
}

/// lineAddr returns a row or column address as a plan writes it
/// (slide3/s17/row:2, $t/column:1).
pub(crate) fn line_addr(slide: &str, id: &str, l: Line, at: i64) -> String {
    format!("{}/{l}:{at}", written(slide, id))
}

impl Tx {
    /// lineID returns the a16:rowId or a16:colId value for key (edit.LineIDs):
    /// FNV-1a over a salt and the key. The salt is one GUID from the
    /// transaction's id source, drawn when the plan first needs an id, so a
    /// fixed source gives the same ids and the real one ids no other plan
    /// shares (PowerPoint's ids look random), and an operation's ids do not
    /// depend on how many other operations of the plan drew GUIDs before it.
    pub(crate) fn line_id(&self, key: &str) -> u32 {
        if self.line_salt.borrow().is_empty() {
            let salt = self.ids().guid();
            *self.line_salt.borrow_mut() = salt;
        }
        gostd::hash::fnv32a(format!("{}/{key}", self.line_salt.borrow()).as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_line_addresses() {
        let split = |at: &str, l| line_suffix(at, l).map_err(|e| e.to_string());
        assert_eq!(
            split("slide3/s17/row:2", Line::Rows),
            Ok(("slide3/s17".into(), 2))
        );
        assert_eq!(split("$t/column:3", Line::Columns), Ok(("$t".into(), 3)));
        let none = "is not a table column; give one such as slide3/s17/column:2";
        for at in ["$t/row:3", "$t", "$t/column:3/cell:1"] {
            assert_eq!(split(at, Line::Columns), Err(format!("\"{at}\" {none}")));
        }
        assert_eq!(
            split("$t/row:03", Line::Rows),
            Err(
                r#""$t/row:03": rows count from 1, with no leading zero, such as slide3/s17/row:2"#
                    .into()
            )
        );
    }
}
