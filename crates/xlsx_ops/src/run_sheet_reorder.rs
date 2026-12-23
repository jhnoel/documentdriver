use crate::*;
use gostd::Result;
use std::rc::Rc;
use xlsx_edit::{SheetKind, Unreadable};

/// SheetReorder is sheet.reorder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SheetReorder {
    #[tag(json = "at", doc = "The sheet to move: sheet:Budget, or $name.")]
    pub at: SheetAddress,
    #[tag(json = "to", doc = "The sheet it goes next to.")]
    pub to: SheetAddress,
    #[tag(json = "position", doc = "Before or after to.", enum_ = "before,after")]
    pub position: Position,
}

/// opSheetReorder is sheet.reorder's entry in the operation table.
pub(crate) fn op_sheet_reorder() -> OpDef {
    OpDef {
        rules: sheet_reorder_rules(),
        refuses: vec![
            no("a to naming no sheet")
                .code(cli::CODE_NOT_FOUND)
                .at("to"),
            no("a to naming the sheet itself").at("to"),
        ],
        ..new_op::<SheetReorder>(
            "sheet.reorder",
            "Moves a sheet's tab before or after another sheet. Sheet-scoped names and the active sheet follow it; a 3-D reference (Jan:Mar!B2) covers the sheets between its ends in the new order, as in Excel, and its cached values go stale (a stale_values hazard; other moves have none). A move that leaves the order as it was writes nothing.",
        )
    }
}

impl Spec for SheetReorder {
    /// Run applies sheet.reorder: not_found for either sheet (path at or
    /// to); a sheet moved next to itself is operation_failed (path to); a
    /// move that leaves the order as it was is a no-op. edit.MoveSheet moves
    /// the entry and renumbers what names a sheet by index. If any cell
    /// formula on a worksheet or defined name has a 3-D span whose sheets
    /// change (SpanMoved), the save asks for recalculation (MarkValues: the
    /// stale_values hazard). Changed: the moved sheet.
    fn run(&self, env: &Rc<Env>) -> Result<()> {
        let ws = &env.ws;
        let Some(ref_) = ws.sheet_ref(&self.at.name) else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "at",
                format!("sheet {} not found", self.at.name),
            )
            .into());
        };
        let Some(to) = ws.sheet_ref(&self.to.name) else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "to",
                format!("sheet {} not found", self.to.name),
            )
            .into());
        };
        if to.index == ref_.index {
            return Err(refuse(
                cli::CODE_OPERATION_FAILED,
                "to",
                "a sheet cannot move next to itself",
            )
            .into());
        }
        let before = ws.order();
        let perm = ws
            .move_sheet(ref_.index, to.index, self.position.0 == AFTER)
            .map_err(|e| from_edit(e, "at"))?;
        if perm[ref_.index as usize] == ref_.index {
            return Ok(());
        }
        if spans_moved(env, &before, &ws.order())? {
            ws.mark_values();
        }
        env.changed_sheet(&ref_.name, 0);
        Ok(())
    }
}

/// spansMoved reports whether a defined name or a worksheet's cell
/// formula has a 3-D span the move changed; a worksheet that cannot be
/// read counts as changed.
pub(crate) fn spans_moved(env: &Env, before: &[String], after: &[String]) -> Result<bool> {
    let ws = &env.ws;
    if ws
        .defined_names()?
        .iter()
        .any(|n| span_moved(&n.text, before, after))
    {
        return Ok(true);
    }
    for sr in ws.sheets() {
        if sr.kind != SheetKind::KindWorksheet {
            continue;
        }
        // A sheet that cannot be read is not the target: its formulas
        // cannot be checked, so the values are taken as stale (§10).
        let s = match ws.sheet(&sr.name) {
            Ok(s) => s,
            Err(err) if err.find::<Unreadable>().is_some() => return Ok(true),
            Err(err) => return Err(err),
        };
        let moved = span_moved_in_sheet(&s.text()?, before, after);
        ws.release(&sr.name);
        match moved {
            Ok(false) => {}
            Ok(true) => return Ok(true),
            Err(err)
                if err.find::<Unreadable>().is_some()
                    || err.is(&xlsx_sheet::err_not_worksheet()) =>
            {
                return Ok(true);
            }
            Err(err) => return Err(err),
        }
    }
    Ok(false)
}
