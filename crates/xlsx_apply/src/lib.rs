//! Package apply runs an xlsx plan (docs/xlsx-contract-draft.md, §3 and
//! §4): it opens the workbook as a plan transaction (plan.Begin) with the
//! xlsx edit layer as its workspace, runs the operations in order, ends
//! the workspace (each sheet's overlay flushed into a splice patch; the
//! recalculation policy), seals the working copy once (FinishSealed),
//! holds the sealed bytes to the scoped integrity gate, and, unless a dry
//! run, writes those same bytes. It is internal/docx/apply/apply.go's
//! shape without its outcome and review run: a refusal is a *cli.Error,
//! and a plan that changes nothing writes nothing.
//!
//! The result's changed units are read back from the sealed bytes
//! through internal/xlsx/read (ranges as read --range shows them, names
//! as read --kind names lists them), never from the edit layer.
//!
//! Budget: apply of one cell.set on a sheet of N bytes with shared
//! strings of T bytes holds at most 1.3 N + T of live heap
//! (TestMemoryBudget): the sheet's original string, its index and the
//! patch's edits (no copy of the part), the shared strings never opened
//! (an edit never touches them), the sealed package (compressed) and the
//! gate's streaming scan of the changed sheet.
#![forbid(unsafe_code)]

mod apply;
mod changed;
mod deleted;
mod deleted_lines;
mod edge;
mod growing;
mod hazards;
mod order;
mod rebase;
mod recalc;
mod xfdangling;

pub use apply::*;
pub(crate) use changed::*;
pub(crate) use deleted::*;
pub(crate) use deleted_lines::*;
pub(crate) use edge::*;
pub(crate) use hazards::*;
pub(crate) use order::*;
pub(crate) use rebase::*;
pub(crate) use recalc::*;
pub(crate) use xfdangling::*;
#[cfg(test)]
mod bookentries_test;
#[cfg(test)]
mod character_references_test;
#[cfg(test)]
mod chart_test;
#[cfg(test)]
mod comments_authors_test;
#[cfg(test)]
mod comments_drawing_test;
#[cfg(test)]
mod comments_ids_test;
#[cfg(test)]
mod comments_move_test;
#[cfg(test)]
mod comments_shared_test;
#[cfg(test)]
mod damaged_books_test;
#[cfg(test)]
mod damaged_packages_test;
#[cfg(test)]
mod defects_test;
#[cfg(test)]
mod find_replace_test;
#[cfg(test)]
mod hyperlinks_dollar_test;
#[cfg(test)]
mod hyperlinks_missing_rel_test;
#[cfg(test)]
mod laws_autofilter_test;
#[cfg(test)]
mod laws_cells_test;
#[cfg(test)]
mod laws_comments_test;
#[cfg(test)]
mod laws_condformats_test;
#[cfg(test)]
mod laws_duplicate_test;
#[cfg(test)]
mod laws_hyperlinks_test;
#[cfg(test)]
mod laws_properties_test;
#[cfg(test)]
mod laws_tables_test;
#[cfg(test)]
mod laws_test;
#[cfg(test)]
mod laws_validations_test;
#[cfg(test)]
mod othershared_test;
#[cfg(test)]
mod read_kinds_test;
#[cfg(all(test, unix))]
mod recalc_flag_test;
#[cfg(test)]
mod results_test;
#[cfg(test)]
mod room_test;
#[cfg(test)]
mod scaling_shift_test;
#[cfg(test)]
mod scaling_test;
#[cfg(test)]
mod scaling_units_test;
#[cfg(test)]
mod shared_and_rows_test;
#[cfg(test)]
mod sheet_add_test;
#[cfg(test)]
mod testbook;
#[cfg(test)]
mod textreplace_long_test;
#[cfg(test)]
mod thresholds_test;
