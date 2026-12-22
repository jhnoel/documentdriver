use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Options control a create.
#[derive(Clone, Default)]
pub struct Options {
    /// Out is the file to write (required); DryRun writes nothing.
    pub out: String,
    pub dry_run: bool,
    /// Recalc, when set, is apply's --recalc step (create --recalc).
    pub recalc: Option<Rc<xlsx_apply::RecalcOptions>>,
}

/// Run writes the blank workbook, with plan p applied when p is not nil
/// (chunk G16). The template is written to a temporary file and opened as
/// a plan transaction (plan.Begin); without a plan, or with a plan that
/// changes nothing, the transaction commits the template unchanged to
/// Out (plan.Tx.CommitTo, a byte copy); with one, apply.Run on the
/// temporary file with Out. A plan with base is refused (invalid_plan,
/// path base: the new workbook has no base yet). The result is apply's
/// (Base empty; Saved Out; NewBase the hash of Out); with DryRun nothing
/// is written and NewBase and Saved are empty.
pub fn run(p: Option<&xlsx_ops::Plan>, opt: &Options) -> std::result::Result<xlsx_apply::ApplyResult, gostd::Error> {
    todo!()
}
