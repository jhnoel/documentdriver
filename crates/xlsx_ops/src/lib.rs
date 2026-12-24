//! Package ops is the xlsx plan: the operation table, the plan decoder,
//! the operations' rules and their Run (docs/xlsx-contract-draft.md, §3;
//! docs/design.md, xlsx, P2 and P3).
//!
//! # Layout
//!
//!   - opdef.go: OpDef (one operation: name, fields, rules, help), Rule,
//!     Lookup and OpOf.
//!   - table.go: Ops, the table, in the contract's order. `xlsx help ops`
//!     and `xlsx help <op>` are generated from it.
//!   - plan.go: Plan, ParsePlan (through internal/cli: every
//!     document-independent fault of the whole plan reported together)
//!     and NewPlan (tests build plans from Go values).
//!   - addresses.go: the address field types and their decoding.
//!   - values.go: cell values (value, values) and their decoding.
//!   - env.go: Env (what Run gets), Rejection and the mapping of edit
//!     errors onto contract codes.
//!   - alias.go: `as` and `$name`.
//!   - run_<name>.go: one file per operation (text.replace is
//!     run_text_replace.go): its Spec struct, its table entry and its Run.
//!     An operation is filled in by editing its own file only; shared
//!     helpers go in files of their own (write_value.go, ...).
//!
//! # Errors
//!
//! Decoding and rules: invalid_plan for the plan's shape (unknown or
//! missing field, wrong JSON type, null), invalid_operation for a value
//! that breaks a rule (a bad address, a malformed formula, a grid that
//! does not fit its range), each with the field's path, all reported
//! together. Run: a *Rejection (not_found, ambiguous, unreadable_target,
//! operation_failed) with the field at fault, the first one stopping the
//! plan. Any other error from Run is a bug (internal).
#![forbid(unsafe_code)]

mod addresses;
mod alias;
mod aliases;
mod autofilterkernel;
mod build;
mod cellplan;
mod colskernel;
mod commentdrawing;
mod commentkernel;
mod commentmove;
mod commentshared;
mod commentstate;
mod condformatkernel;
mod copytables;
mod deletekernel;
mod duplicatekernel;
mod env;
mod hyperlinkkernel;
mod mention;
mod mergekernel;
#[cfg(test)]
mod namedsources_test;
#[cfg(test)]
mod newnames_test;
mod opdef;
mod placesheet;
mod plan_;
mod refusals;
mod renameelement;
mod renameguard;
mod renamekernel;
mod renamelinks;
mod renamerefs;
mod renamerestore;
mod rules_autofilter;
mod rules_cells;
mod rules_comments;
mod rules_condformats;
mod rules_hyperlinks;
mod rules_layout;
mod rules_names;
mod rules_range_format;
mod rules_sheets;
mod rules_structure;
mod rules_tables;
mod rules_text;
mod rules_validations;
mod run_cell_merge;
mod run_cell_set;
mod run_cell_split;
mod run_column_delete;
mod run_column_format;
mod run_column_insert;
mod run_comment_add;
mod run_comment_delete;
mod run_comment_set;
mod run_document_set_properties;
mod run_name_add;
mod run_name_delete;
mod run_name_set;
mod run_range_clear;
mod run_range_delete_auto_filter;
mod run_range_delete_conditional_format;
mod run_range_delete_hyperlink;
mod run_range_delete_validation;
mod run_range_format;
mod run_range_set;
mod run_range_set_auto_filter;
mod run_range_set_conditional_format;
mod run_range_set_hyperlink;
mod run_range_set_validation;
mod run_row_delete;
mod run_row_format;
mod run_row_insert;
mod run_sheet_add;
mod run_sheet_delete;
mod run_sheet_duplicate;
mod run_sheet_rename;
mod run_sheet_reorder;
mod run_sheet_set;
mod run_table_add;
mod run_table_delete;
mod run_text_replace;
mod spankernel;
mod sqrefaddress;
mod structural;
mod table;
mod tablekernel;
mod tablestate;
mod unchanged;
mod validationkernel;
mod values;
mod viewkernel;
mod words;
mod write_value;

pub use addresses::*;
pub use alias::*;
pub use aliases::*;
pub use autofilterkernel::*;
pub use build::*;
pub use cellplan::*;
pub use colskernel::*;
pub use commentkernel::*;
pub(crate) use commentmove::move_comments;
pub(crate) use commentstate::*;
pub use condformatkernel::*;
pub(crate) use copytables::*;
pub use deletekernel::*;
pub use duplicatekernel::*;
pub use env::*;
pub use hyperlinkkernel::*;
pub(crate) use mention::*;
pub use mergekernel::*;
pub use opdef::*;
pub(crate) use placesheet::*;
pub use plan_::*;
pub use refusals::*;
pub use renameelement::*;
pub use renameguard::*;
pub use renamekernel::*;
pub use renamelinks::*;
pub use renamerefs::*;
pub(crate) use renamerestore::*;
pub(crate) use rules_autofilter::*;
pub(crate) use rules_cells::*;
pub(crate) use rules_comments::*;
pub(crate) use rules_condformats::*;
pub use rules_hyperlinks::*;
pub(crate) use rules_layout::*;
pub(crate) use rules_names::*;
pub(crate) use rules_range_format::*;
pub(crate) use rules_sheets::*;
pub(crate) use rules_structure::*;
pub(crate) use rules_tables::*;
pub(crate) use rules_text::*;
pub(crate) use rules_validations::*;
pub use run_cell_merge::*;
pub use run_cell_set::*;
pub use run_cell_split::*;
pub use run_column_delete::*;
pub use run_column_format::*;
pub use run_column_insert::*;
pub use run_comment_add::*;
pub use run_comment_delete::*;
pub use run_comment_set::*;
pub use run_document_set_properties::*;
pub use run_name_add::*;
pub use run_name_delete::*;
pub use run_name_set::*;
pub use run_range_clear::*;
pub use run_range_delete_auto_filter::*;
pub use run_range_delete_conditional_format::*;
pub use run_range_delete_hyperlink::*;
pub use run_range_delete_validation::*;
pub use run_range_format::*;
pub use run_range_set::*;
pub use run_range_set_auto_filter::*;
pub use run_range_set_conditional_format::*;
pub use run_range_set_hyperlink::*;
pub use run_range_set_validation::*;
pub use run_row_delete::*;
pub use run_row_format::*;
pub use run_row_insert::*;
pub use run_sheet_add::*;
pub use run_sheet_delete::*;
pub use run_sheet_duplicate::*;
pub use run_sheet_rename::*;
pub use run_sheet_reorder::*;
pub use run_sheet_set::*;
pub use run_table_add::*;
pub use run_table_delete::*;
pub use run_text_replace::*;
pub use spankernel::*;
pub use sqrefaddress::*;
pub(crate) use structural::*;
pub use table::*;
pub use tablekernel::*;
pub(crate) use tablestate::*;
pub use validationkernel::*;
pub use values::*;
pub use viewkernel::*;
pub use words::*;
