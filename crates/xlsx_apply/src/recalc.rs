use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
///  4. unless opt.DryRun, checks that the file at path still hashes to
///     cli.Hash(input) when target is path (in place: otherwise io,
///     "the workbook changed on disk while the plan ran"), and writes the
///     second output to target atomically (CommitSealed to target).
///
/// It returns the bytes as written (or as they would be) and the parts
/// changed from input to them, sorted: scope's and the splice's.
///
/// Errors: recalc.ErrUnavailable is operation_failed at path --recalc
/// with the hint "install LibreOffice or set DD_SOFFICE"; LibreOffice
/// failing or timing out is operation_failed at --recalc with its
/// message; nothing is written in any failure.
pub(crate) fn recalc_commit(input: &[u8], sealed: &[u8], path: &str, target: &str, scope: &mut xlsx_integrity::Scope, opt: &Options) -> std::result::Result<(Vec<u8>, Vec<String>), gostd::Error> {
    todo!()
}
