use crate::*;
use ooxml_xmlscan as xmlscan;
use std::rc::Rc;
use xlsx_edit::{SheetKind, SheetRef};

/// SheetSet is sheet.set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SheetSet {
    #[tag(json = "at", doc = "The sheet: sheet:Budget, or $name.")]
    pub at: SheetAddress,
    #[tag(
        json = "state",
        doc = "visible, hidden or very_hidden (hidden from Excel's Unhide list too), as read shows it.",
        enum_ = "visible,hidden,very_hidden"
    )]
    pub state: Option<SheetState>,
    #[tag(
        json = "freeze",
        doc = "The first cell that scrolls, as read shows it: B2 keeps row 1 and column A in view, A2 the top row, B1 the first column; A1 unfreezes."
    )]
    pub freeze: Option<String>,
}

/// opSheetSet is sheet.set's entry in the operation table.
pub(crate) fn op_sheet_set() -> OpDef {
    let op = new_op::<SheetSet>(
        "sheet.set",
        "Hides or shows a sheet, and freezes or unfreezes its panes. A workbook keeps at least one visible sheet; hiding the active sheet makes the nearest visible sheet active, as Excel does. A freeze is set in every view of the sheet, scrolled to its top left. A value read shows writes nothing (a sheet without freeze reads as A1).",
    );
    OpDef {
        rules: sheet_set_rules(),
        refuses: vec![
            no("hiding the only visible sheet").at("state"),
            no("freeze on a sheet that is not a worksheet (a chartsheet, dialog or macro sheet)")
                .at("freeze"),
            no("sheet views that cannot be read").unreadable(),
        ],
        ..op
    }
}

impl Spec for SheetSet {
    /// Run applies sheet.set. not_found for the sheet. state: the same state is a no-op;
    /// hiding the last visible sheet is operation_failed (path state). A
    /// sheet hidden while a workbookView's activeTab names it moves that
    /// view to the nearest visible sheet to its right, else to its left
    /// (Excel's choice; no bookViews is one view on sheet 0) and selects the
    /// new active worksheet's tab; a hidden worksheet's tab is never left
    /// selected. freeze: a worksheet only
    /// (operation_failed on a chartsheet or other sheet); a freeze the
    /// first sheetView already has (sheet.Freeze, so a frozenSplit pane
    /// counts) in every view is a no-op (FrozenAt: A1 over a pane that does
    /// not parse is one too); otherwise FreezeViews over sheetViews.
    fn run(&self, env: &Rc<Env>) -> gostd::Result<()> {
        let Some(ref_) = env.ws.sheet_ref(&self.at.name) else {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "at",
                format!("sheet {} not found", self.at.name),
            )
            .into());
        };
        let mut changed = false;
        if let Some(state) = &self.state {
            changed |= set_state(state.stored(), env, &ref_)?;
        }
        if let Some(freeze) = &self.freeze {
            changed |= set_freeze(freeze, env, &ref_)?;
        }
        if changed {
            env.changed_sheet(&ref_.name, 0);
        }
        Ok(())
    }
}

/// setState applies want, a state as stored, to ref and reports whether anything changed.
pub(crate) fn set_state(want: &str, env: &Env, ref_: &SheetRef) -> gostd::Result<bool> {
    if ref_.state == want {
        return Ok(false);
    }
    if want != "visible"
        && !env
            .ws
            .sheets()
            .iter()
            .any(|s| s.index != ref_.index && s.state == "visible")
    {
        let msg = format!(
            "{} is the only visible sheet; a workbook keeps at least one visible sheet",
            ref_.name
        );
        return Err(refuse(cli::CODE_OPERATION_FAILED, "state", msg).into());
    }
    env.ws
        .set_sheet_state(ref_.index, want)
        .map_err(|err| from_edit(err, "at"))?;
    if want == "visible" {
        return Ok(true);
    }
    // A hidden sheet is never left selected: Excel groups selected tabs,
    // so edits would reach it.
    select_tab(env, ref_, false)?;
    for (view, tab) in (0..).zip(env.ws.active_tabs()?) {
        if tab != ref_.index {
            continue;
        }
        let next = nearest_visible(&env.ws.sheets(), ref_.index);
        env.ws.set_active_tab(view, next)?;
        if view == 0 {
            select_tab(env, &env.ws.sheets()[next as usize], true)?;
        }
    }
    Ok(true)
}

/// nearestVisible is the index of the visible sheet nearest to index:
/// the first to its right, else the last to its left (the caller has
/// made sure there is one).
pub(crate) fn nearest_visible(sheets: &[SheetRef], index: i64) -> i64 {
    let visible = |i: &i64| {
        sheets
            .get(*i as usize)
            .is_some_and(|s| s.state == "visible")
    };
    (index + 1..sheets.len() as i64)
        .find(visible)
        .or_else(|| (0..index).rev().find(visible))
        .unwrap_or(index)
}

/// selectTab sets (on) or clears tabSelected on a worksheet's
/// sheetViews, and clears it on a chartsheet's; another kind of sheet is
/// left alone.
pub(crate) fn select_tab(env: &Env, ref_: &SheetRef, on: bool) -> gostd::Result<()> {
    if ref_.kind == SheetKind::KindChartsheet && !on {
        return deselect_chartsheet(env, ref_);
    }
    if ref_.kind != SheetKind::KindWorksheet {
        return Ok(());
    }
    let s = env.sheet(&ref_.name, "at")?;
    let Some(views) = s.element("sheetViews")? else {
        return Ok(());
    };
    let out = select_views(&views, on)?;
    if out == views {
        return Ok(());
    }
    s.set_element("sheetViews", &out)?;
    env.changed_sheet(&ref_.name, 0);
    Ok(())
}

/// deselectChartsheet clears tabSelected in the sheetViews of chartsheet
/// ref. A part that cannot be read is left alone: its defect does not
/// block hiding the sheet.
fn deselect_chartsheet(env: &Env, ref_: &SheetRef) -> gostd::Result<()> {
    let Ok(text) = env.ws.part_text(&ref_.part) else {
        return Ok(());
    };
    let Some((start, end)) = child_span(&text, "sheetViews") else {
        return Ok(());
    };
    let views = &text[start as usize..end as usize];
    let Ok(out) = select_views(views, false) else {
        return Ok(());
    };
    if out == views {
        return Ok(());
    }
    let new = [&text[..start as usize], &out, &text[end as usize..]].concat();
    env.ws
        .set_part_text(&ref_.part, &new)
        .map_err(|err| from_edit(err, "at"))?;
    env.changed_sheet(&ref_.name, 0);
    Ok(())
}

/// childSpan returns the span of the first child element named local of
/// the root of src, a part's text; None when there is none or src does
/// not lex that far.
fn child_span(src: &str, local: &str) -> Option<(i64, i64)> {
    let mut in_root = false;
    let mut i = 0;
    while i < src.len() as i64 {
        let t = xmlscan::next(src, i).ok()?;
        i = t.end;
        if !t.is_element() {
            continue;
        }
        if !in_root {
            in_root = true;
            continue;
        }
        i = xmlscan::element_end(src, t).ok()?.1;
        if t.local(src) == local {
            return Some((t.start, i));
        }
    }
    None
}

/// setFreeze applies freeze to ref and reports whether anything changed.
pub(crate) fn set_freeze(freeze: &str, env: &Env, ref_: &SheetRef) -> gostd::Result<bool> {
    if ref_.kind != SheetKind::KindWorksheet {
        let msg = format!(
            "{} is not a worksheet; only a worksheet has panes",
            ref_.name
        );
        return Err(refuse(cli::CODE_OPERATION_FAILED, "freeze", msg).into());
    }
    let cell = xlsx_formula::parse_cell(freeze).unwrap_or_default();
    let s = env.sheet(&ref_.name, "at")?;
    let views = s.element("sheetViews")?.unwrap_or_default();
    if frozen_at(&views, cell).unwrap_or(false) {
        return Ok(false);
    }
    let out = freeze_views(&views, &s.prefix(), cell).map_err(|err| {
        refuse(
            cli::CODE_UNREADABLE_TARGET,
            "at",
            format!("the sheet's views cannot be read: {err}"),
        )
    })?;
    if out == views {
        return Ok(false);
    }
    s.set_element("sheetViews", &out)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_visible_sheet() {
        let sheets = |states: &str| -> Vec<SheetRef> {
            states
                .chars()
                .map(|c| SheetRef {
                    state: if c == 'v' { "visible" } else { "hidden" }.into(),
                    ..Default::default()
                })
                .collect()
        };
        for (states, index, want) in [
            ("vhhv", 1, 3),
            ("vvhh", 2, 1),
            ("hh", 0, 0),
            ("hv", 0, 1),
            ("vhh", 2, 0),
        ] {
            assert_eq!(
                nearest_visible(&sheets(states), index),
                want,
                "{states} at {index}"
            );
        }
    }
}
