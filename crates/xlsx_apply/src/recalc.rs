use crate::*;
use gostd::Result;
use gostd::errors::path_error;
use plan::part_key;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use xlsx_integrity::{GateFailure, Scope};
use xlsx_sheet::FormulaType;

/// recalcCommit is the --recalc step (chunk G18), run after the gate
/// passed on sealed (the plan's output, not written: the first
/// transaction ran as a dry run). It:
///
///  1. computes the formula values with recalc.Compute(sealed);
///  2. opens sealed as a second plan transaction (written to a private
///     temporary file, opened with plan.Begin and edit.New) and writes each
///     computed value into its formula cell with edit.Sheet.SetCachedValue
///     (only formula cells; a value for a cell without a formula, or on a
///     sheet sealed does not have, is skipped), then Flush (not Finish: the
///     recalculation policy already ran) and seals;
///  3. holds the second output to integrity.GateScoped(input, second,
///     scope) with the scope widened by the parts the splice changed (a
///     computed value can land on a sheet no op touched, a formula that
///     reads a changed cell) (a finding the input lacks is
///     invalid_output, path ops, as the first gate);
///  4. gives the second output to report, which completes the result from it;
///  5. unless opt.DryRun, checks that the file at path still holds
///     input when target is path (in place: otherwise io,
///     "the workbook changed on disk while the plan ran"), and writes the
///     second output to target atomically (CommitSealed to target).
///
/// When every formula got a value, the workbook no longer asks Excel to
/// recalculate when it opens (Workspace.recalculated).
///
/// It returns the bytes as written (or as they would be), the parts changed
/// from input to them, sorted: scope's and the splice's, and whether every
/// formula got a value.
///
/// Errors: recalc.ErrUnavailable is operation_failed at path --recalc
/// with the hint "install LibreOffice or set DD_SOFFICE"; LibreOffice
/// failing or timing out is operation_failed at --recalc with its
/// message; nothing is written in any failure.
pub(crate) fn recalc_commit(
    input: &Rc<Vec<u8>>,
    sealed: &Rc<Vec<u8>>,
    path: &str,
    target: &str,
    mut scope: Scope,
    opt: &Options,
    report: &mut dyn FnMut(&Rc<Vec<u8>>) -> Result<()>,
) -> Result<Recalculated> {
    let asked = opt.recalc.as_deref().cloned().unwrap_or_default();
    let ropts = xlsx_recalc::Options {
        soffice: asked.soffice,
        timeout: asked.timeout,
    };
    let values = xlsx_recalc::compute(sealed, &ropts).map_err(|err| {
        let e = cli::err!(cli::CODE_OPERATION_FAILED, "--recalc", "{err}");
        if err.is(&xlsx_recalc::err_unavailable()) {
            e.with_hint("install LibreOffice or set DD_SOFFICE")
        } else {
            e
        }
    })?;
    let target = if target.is_empty() { path } else { target };
    let f = TempWorkbook::write(sealed)?;
    let (tx, ws) = begin(&f.path, opt)?;
    let tx = RollbackOnDrop(tx);
    let failed = |err: gostd::Error| gostd::errorf!(wrap err; "apply: recalc: {err}");
    let mut given = 0;
    for v in &values {
        let s = match ws.sheet(&v.sheet) {
            Ok(s) => s,
            // A sheet sealed does not have (as a worksheet) is skipped.
            Err(err)
                if err.is(&xlsx_edit::err_not_found())
                    || err.find::<xlsx_edit::Unreadable>().is_some() =>
            {
                continue;
            }
            Err(err) => return Err(failed(err)),
        };
        if !s
            .cell(v.row, v.col)
            .is_ok_and(|c| c.exists && c.raw.f.present)
        {
            continue; // only formula cells are spliced
        }
        // LibreOffice writes t="n" for numbers; the spliced form omits it.
        let t = if v.t == "n" { "" } else { v.t.as_str() };
        s.set_cached_value(v.row, v.col, t, &v.v).map_err(failed)?;
        // LibreOffice's answer to a function it does not have.
        if (t, v.v.as_str()) != ("e", "#NAME?") {
            given += 1;
        }
    }
    let complete = formulas(&ws).map_err(failed)? == Some(given);
    if complete {
        ws.recalculated().map_err(failed)?;
    }
    ws.flush().map_err(|err| finish_refusal(err, None))?;
    let mut keys: HashSet<String> = scope.parts.iter().map(|p| part_key(p)).collect();
    for p in ws.package().changed_parts().map_err(failed)? {
        if keys.insert(part_key(&p)) {
            scope.parts.push(p);
        }
    }
    // The request to recalculate that the plan added is gone again.
    let book = xlsx_sml::workbook_part(&ws.package())?;
    if complete && same_part(input, &ws.package(), &book).map_err(failed)? {
        scope.parts.retain(|p| part_key(p) != part_key(&book));
    }
    scope.parts.sort();
    let unchanged = plan::Unchanged::of(&ws.package(), &scope.parts);
    let mut second = Rc::default();
    let popts = plan::Options {
        dry_run: opt.dry_run,
        out: target.into(),
        ..Default::default()
    };
    let finished = tx.0.finish_sealed(&popts, &mut |out| {
        // An open sheet and its workspace hold each other: release both.
        xlsx_edit::Workspace::drop(&ws);
        if let Err(err) = xlsx_integrity::gate_scoped(input, out, &scope) {
            return Err(err
                .with_as(|g: &GateFailure| invalid_output(g, &BTreeMap::new()).into())
                .unwrap_or(err));
        }
        if !opt.dry_run && target == path {
            let cur = read_file(path)
                .map_err(|err| cli::err!(cli::CODE_IO, "", "read the workbook: {err}"))?;
            if cur != **input {
                return Err(cli::err!(
                    cli::CODE_IO,
                    "",
                    "the workbook changed on disk while the plan ran"
                )
                .into());
            }
        }
        report(out)?;
        second = out.clone();
        Ok(plan::new_result())
    });
    // An open sheet and its workspace hold each other: release both.
    xlsx_edit::Workspace::drop(&ws);
    finished.map_err(commit_error)?;
    Ok(Recalculated {
        output: second,
        parts: scope.parts,
        unchanged,
        complete,
    })
}

/// Recalculated is what recalc_commit wrote.
pub(crate) struct Recalculated {
    pub(crate) output: Rc<Vec<u8>>,
    pub(crate) parts: Vec<String>,
    pub(crate) unchanged: plan::Unchanged,
    pub(crate) complete: bool,
}

/// same_part says the part name of pkg, a workbook made from input, is as
/// input has it.
fn same_part(input: &Rc<Vec<u8>>, pkg: &opc::Package, name: &str) -> Result<bool> {
    let was = opc::open_shared(input, opc::default_limits())?;
    let same = was.has(name) && was.part(name)?.bytes()? == pkg.part(name)?.bytes()?;
    was.close()?;
    Ok(same)
}

/// formulas is how many cells of the workbook hold a formula. None: a sheet
/// cannot be read, or an array formula or a data table fills cells beside its
/// own, whose values recalc_commit does not write.
fn formulas(ws: &Rc<xlsx_edit::Workspace>) -> Result<Option<usize>> {
    let (mut n, mut others) = (0, false);
    for sheet in ws.sheets() {
        if sheet.kind != xlsx_edit::SheetKind::KindWorksheet {
            continue;
        }
        let s = match ws.sheet(&sheet.name) {
            Ok(s) => s,
            Err(err) if err.find::<xlsx_edit::Unreadable>().is_some() => return Ok(None),
            Err(err) => return Err(err),
        };
        s.each(
            1,
            1,
            xlsx_formula::MAX_ROWS,
            xlsx_formula::MAX_COLS,
            &mut |c| {
                let f = &c.raw.f;
                n += usize::from(f.present);
                others |= match f.type_ {
                    FormulaType::Normal | FormulaType::Shared => false,
                    _ => f.present && f.ref_.contains(':'),
                };
                Ok(())
            },
        )?;
        ws.release(&sheet.name);
    }
    Ok((!others).then_some(n))
}

/// TempWorkbook is a temporary workbook file, removed when it is dropped.
pub(crate) struct TempWorkbook {
    pub(crate) path: String,
}

impl TempWorkbook {
    /// write makes a new file named xlsx-recalc-*.xlsx in the system's
    /// temporary directory, readable by its owner only, holding data.
    pub(crate) fn write(data: &[u8]) -> Result<TempWorkbook> {
        use std::io::Write;
        let failed = |what: &str, err: gostd::Error| {
            cli::err!(cli::CODE_IO, "", "{what} temporary workbook: {err}")
        };
        let mut open = std::fs::OpenOptions::new();
        open.read(true).write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        let dir = gostd::os::path(&gostd::os::temp_dir()).into_owned();
        let mut tries = 0;
        let (mut file, path) = loop {
            let mut r = [0; 4];
            gostd::rand::fill(&mut r).map_err(|err| failed("create", err))?;
            let path = dir.join(format!("xlsx-recalc-{}.xlsx", u32::from_le_bytes(r)));
            let path = gostd::os::text(path.as_ref());
            match open.open(gostd::os::path(&path)) {
                Ok(file) => break (file, path),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists && tries < 10000 => {
                    tries += 1
                }
                Err(err) => return Err(failed("create", path_error("open", &path, err)).into()),
            }
        };
        let f = TempWorkbook { path };
        file.write_all(data)
            .map_err(|err| failed("write", path_error("write", &f.path, err)))?;
        Ok(f)
    }
}

impl Drop for TempWorkbook {
    fn drop(&mut self) {
        // Best-effort cleanup of a temporary file.
        let _ = std::fs::remove_file(gostd::os::path(&self.path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_temporary_workbook_goes_with_its_value() {
        let f = TempWorkbook::write(b"data").unwrap();
        let path = f.path.clone();
        assert_eq!(std::fs::read(&path).unwrap(), b"data");
        drop(f);
        assert!(!std::path::Path::new(&path).exists());
    }
}
