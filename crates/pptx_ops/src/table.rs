use crate::*;
use gostd::fmt::q;
use gostd::{Result, bail, errorf};
use pptx_ops_edit::Handle;
use std::rc::Rc;

/// CellAt is a table cell's place in its table: Row and Col count from 1,
/// and since a row holds one cell per grid column, Col is the grid
/// column. The zero CellAt names the object itself.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellAt {
    pub row: i64,
    pub col: i64,
}

impl CellAt {
    /// IsZero reports whether c names no cell.
    pub fn is_zero(self) -> bool {
        self == CellAt::default()
    }
}

/// cellSuffix splits a cell address, slide3/s17/row:2/cell:1 (or
/// $name/row:2/cell:1), into the object's address and the cell. An
/// address without /row: is the object's, with the zero CellAt. A
/// malformed suffix is an error.
pub(crate) fn cell_suffix(at: &str) -> Result<(String, CellAt)> {
    let Some(i) = at.find("/row:") else {
        return Ok((at.to_string(), CellAt::default()));
    };
    let (table, rest) = (&at[..i], &at[i + 1..]);
    let cell = rest
        .split_once('/')
        .and_then(|(r, c)| Some((r.strip_prefix("row:")?, c.strip_prefix("cell:")?)));
    let Some((r, c)) = cell else {
        bail!(
            "{}: a cell is row:R/cell:C after the table, such as {table}/row:1/cell:2",
            q(at)
        );
    };
    let (Ok(row), Ok(col)) = (positive(r), positive(c)) else {
        bail!(
            "{}: row and cell count from 1, with no leading zero, such as {table}/row:1/cell:2",
            q(at)
        );
    };
    Ok((table.to_string(), CellAt { row, col }))
}

/// positive parses a decimal integer of at least 1, digits only, with no
/// leading zero (the form read shows; docx addresses refuse one too).
pub(crate) fn positive(s: &str) -> Result<i64> {
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
        bail!("not a number");
    }
    if s.starts_with('0') && s.len() > 1 {
        bail!("a leading zero");
    }
    match gostd::strconv::atoi(s) {
        Ok(n) if n >= 1 => Ok(n),
        _ => bail!("not positive"),
    }
}

impl Tx {
    /// textTarget resolves the target of a text operation: the object at id
    /// on slide, or with a cell its table's cell (cellTarget).
    pub(crate) fn text_target(&self, slide: &str, id: &str, cell: CellAt) -> Result<Rc<Handle>> {
        if !cell.is_zero() {
            return self.cell_target(slide, id, cell);
        }
        let h = self
            .target(slide, id)
            .map_err(|err| refuse_at("at", "", err))?;
        holds_text(&h).map_err(|err| refuse_at("at", "", err))?;
        Ok(h)
    }
}

/// holdsText fails unless the object may hold text: a shape (p:sp) does;
/// a connector, picture or group has no text body in the schema.
pub(crate) fn holds_text(h: &Handle) -> Result<()> {
    let k = h.kind();
    if k != "sp" {
        bail!(
            "{} is a {}, which holds no text; only shapes do",
            h.ref_(),
            pptx_ops_edit::kind_name(&k)
        );
    }
    Ok(())
}

impl Tx {
    /// cellTarget resolves the cell of the table frame at id on slide and
    /// declares the frame as the operation's target (edit.Workspace.TableCell).
    /// A table frame is otherwise read-only; its cells' text bodies are the
    /// part a text operation writes. A table whose grid cannot be read is
    /// refused as unreadable (prop.ErrNotDerived, unreadable_target); a
    /// merged-away cell or one without a text body is refused.
    pub(crate) fn cell_target(&self, slide: &str, id: &str, cell: CellAt) -> Result<Rc<Handle>> {
        let ref_ = self.resolve(slide, id)?;
        self.ws
            .table_cell(&ref_, cell.row, cell.col)
            .map_err(|err| {
                if err.is(&pptx_ops_edit::err_table_unreadable()) {
                    let e = pptx_ops_prop::err_not_derived();
                    return errorf!(wrap e, err; "{e}: {err}");
                }
                let addr = format!("{}/row:{}/cell:{}", written(slide, id), cell.row, cell.col);
                if err.is(&pptx_ops_edit::err_no_object())
                    || err.is(&pptx_ops_edit::err_bad_address())
                {
                    return addr_not_found("at", &addr, err);
                }
                refuse_at("at", &addr, err)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_cell_addresses() {
        let split = |at: &str| cell_suffix(at).map_err(|e| e.to_string());
        assert_eq!(
            split("slide3/s17"),
            Ok(("slide3/s17".into(), CellAt::default()))
        );
        assert_eq!(
            split("$t/row:2/cell:10"),
            Ok(("$t".into(), CellAt { row: 2, col: 10 }))
        );
        assert_eq!(
            split("slide3/s17/row:2"),
            Err(r#""slide3/s17/row:2": a cell is row:R/cell:C after the table, such as slide3/s17/row:1/cell:2"#.into())
        );
        for at in [
            "$t/row:0/cell:1",
            "$t/row:01/cell:1",
            "$t/row:1/cell:",
            "$t/row:1/cell:1/x",
            "$t/row:9223372036854775808/cell:1",
        ] {
            assert_eq!(
                split(at),
                Err(format!(
                    "\"{at}\": row and cell count from 1, with no leading zero, such as $t/row:1/cell:2"
                ))
            );
        }
    }
}
